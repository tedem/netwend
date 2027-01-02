mod app_menu;
mod apps;
mod backend;
mod browsers;
mod cancel;
mod check;
mod icons;
mod login_item;
mod outages;
mod pulse;
mod release;
mod settings;
mod tray;
mod update;

use backend::{Backend, CommandError, Snapshot, StoredFolder};
use netwend_core::diag::{self, DnsReport, LatencyOptions, LatencyReport};
use netwend_core::encrypted_dns::{self, EncryptedDnsState};
use netwend_core::loaded;
use netwend_core::netinfo;
use settings::{OnClose, Settings, SettingsStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Passed when the system opens Netwend at login: start in the menu bar or
/// notification area, without the window.
const HIDDEN: &str = "--hidden";

/// How often a route over the system proxy looks for a change of network.
const FOLLOW_NETWORK_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

type CommandResult = Result<Snapshot, CommandError>;

// Starting or stopping a WARP profile waits for WARP's client, and a
// snapshot may stop a profile the CLI replaced, so none of these run on the
// window's thread.
#[tauri::command(async)]
fn snapshot(backend: State<'_, Backend>) -> CommandResult {
    backend.snapshot()
}

#[tauri::command(async)]
fn put_back(backend: State<'_, Backend>) -> CommandResult {
    backend.put_back()
}

#[tauri::command(async)]
fn start(backend: State<'_, Backend>, profile: Option<String>) -> CommandResult {
    let snapshot = backend.start(profile.as_deref())?;
    QUIT_STOP.failed.store(false, Ordering::SeqCst);
    Ok(snapshot)
}

#[tauri::command(async)]
fn stop(backend: State<'_, Backend>) -> CommandResult {
    let snapshot = backend.stop()?;
    // Whatever kept an earlier quit from stopping the route is over.
    QUIT_STOP.failed.store(false, Ordering::SeqCst);
    Ok(snapshot)
}

// These end in a snapshot, which waits for a start or a stop in progress,
// and the app list can take seconds to read: off the window's thread too.
#[tauri::command(async)]
fn stored_data(backend: State<'_, Backend>) -> Vec<StoredFolder> {
    backend.stored_data()
}

#[tauri::command(async)]
fn remove_data(
    app: tauri::AppHandle,
    backend: State<'_, Backend>,
    outages: State<'_, outages::Outages>,
) -> CommandResult {
    let snapshot = backend.remove_data()?;
    // The file is gone; what is in memory would bring it back.
    app.state::<SettingsStore>().stop_outage_log();
    let _ = outages.clear();
    // Opening at login is the one thing Netwend keeps outside its folders
    // besides its login item: It goes with them. Best effort, as the files
    // are gone already.
    let launcher = app.autolaunch();
    if launcher.is_enabled().unwrap_or(false) {
        let _ = launcher.disable();
    }
    Ok(snapshot)
}

#[tauri::command(async)]
fn installed_apps(backend: State<'_, Backend>) -> Vec<apps::InstalledApp> {
    backend.installed_apps()
}

/// The app's own icon as its maker saved it, a PNG or an ICO; empty when it
/// has none. Raw bytes, which reach the window without a detour through JSON.
#[tauri::command(async)]
fn app_icon(path: PathBuf) -> tauri::ipc::Response {
    // An updated app may live beside the copy that was chosen.
    let icon = icons::of(&path).or_else(|| icons::of(&apps::copy_to_start(&path)));
    tauri::ipc::Response::new(icon.unwrap_or_default())
}

#[tauri::command(async)]
fn set_apps(backend: State<'_, Backend>, apps: Vec<String>) -> CommandResult {
    backend.set_apps(&apps)
}

#[tauri::command(async)]
fn start_apps(backend: State<'_, Backend>, route: netwend_core::Route) -> CommandResult {
    let snapshot = backend.start_apps(route)?;
    QUIT_STOP.failed.store(false, Ordering::SeqCst);
    Ok(snapshot)
}

// Checks the app's process first.
#[tauri::command(async)]
fn launch_app(
    backend: State<'_, Backend>,
    executable: PathBuf,
    restart: bool,
) -> Result<apps::Launched, CommandError> {
    backend.launch_app(&executable, restart)
}

// Reads the running processes.
#[tauri::command(async)]
fn apps_left_behind(backend: State<'_, Backend>) -> Vec<String> {
    backend.apps_left_behind()
}

// Waits for each app to quit.
#[tauri::command(async)]
fn restart_apps_left_behind(backend: State<'_, Backend>) -> Vec<apps::Launched> {
    backend.restart_apps_left_behind()
}

// Real requests can take seconds each. `sites` are the ones the user added.
#[tauri::command(async)]
fn check_connection(backend: State<'_, Backend>, sites: Vec<String>) -> check::ConnectionCheck {
    backend.check_connection(&sites)
}

/// How long the wider internet takes to answer right now, directly and
/// through Netwend.
#[tauri::command(async)]
fn pulse(backend: State<'_, Backend>, pulse: State<'_, pulse::Pulse>) -> pulse::Beats {
    backend.pulse(&pulse)
}

// Network tests block while they wait, so they run off the main thread.
#[tauri::command(async)]
fn test_latency(host: String) -> LatencyReport {
    diag::tcp_latency(host.trim(), &LatencyOptions::default())
}

#[tauri::command(async)]
fn dns_settings(
    backend: State<'_, Backend>,
) -> Result<netwend_core::dns_settings::DnsState, CommandError> {
    backend.dns_state()
}

#[tauri::command(async)]
fn set_dns(
    backend: State<'_, Backend>,
    servers: Vec<String>,
    encrypt: bool,
) -> Result<netwend_core::dns_settings::DnsState, CommandError> {
    backend.set_dns(&servers, encrypt)
}

#[tauri::command(async)]
fn restore_dns(
    backend: State<'_, Backend>,
) -> Result<netwend_core::dns_settings::DnsState, CommandError> {
    backend.restore_dns()
}

#[tauri::command(async)]
fn encrypted_dns(backend: State<'_, Backend>) -> Result<EncryptedDnsState, CommandError> {
    Ok(backend.encrypted_dns().state()?)
}

/// Writes the profile for `provider` and opens it in System Settings.
#[tauri::command(async)]
fn install_encrypted_dns(
    backend: State<'_, Backend>,
    provider: String,
) -> Result<EncryptedDnsState, CommandError> {
    let chosen = encrypted_dns::provider(&provider)
        .ok_or_else(|| CommandError::new(4, format!("unknown provider `{provider}`")))?;
    Ok(backend.encrypted_dns().download(chosen)?)
}

#[tauri::command(async)]
fn remove_encrypted_dns(backend: State<'_, Backend>) -> Result<EncryptedDnsState, CommandError> {
    Ok(backend.encrypted_dns().remove()?)
}

#[tauri::command]
fn doh_providers() -> Vec<encrypted_dns::DohProvider> {
    encrypted_dns::PROVIDERS.to_vec()
}

#[tauri::command(async)]
fn test_doh(name: String) -> Vec<encrypted_dns::DohResult> {
    encrypted_dns::test_providers(name.trim(), std::time::Duration::from_secs(4))
}

/// Measures latency under load, sending each sample to the window.
#[tauri::command(async)]
fn load_test(
    runs: State<'_, cancel::Runs>,
    on_sample: tauri::ipc::Channel<loaded::Sample>,
) -> loaded::LoadReport {
    let run = runs.begin(cancel::Kind::Load);
    let options = loaded::LoadOptions::default();
    loaded::run_with_cancel(&options, run.canceled(), |sample| {
        let _ = on_sample.send(sample);
    })
}

/// Ends the route trace or the load test in progress: Its command comes
/// back with what it has so far, and "Canceled" as its error.
#[tauri::command]
fn cancel_run(runs: State<'_, cancel::Runs>, kind: cancel::Kind) {
    runs.cancel(kind);
}

#[tauri::command]
fn settings(store: State<'_, SettingsStore>) -> Settings {
    store.get()
}

#[tauri::command]
fn set_settings(
    app: tauri::AppHandle,
    store: State<'_, SettingsStore>,
    settings: Settings,
) -> Result<Settings, String> {
    tray::set_language(&app, settings.language.resolve());
    store.set(settings)
}

/// The system's language as the app uses it: "tr" or "en".
#[tauri::command]
fn system_language() -> &'static str {
    match settings::Language::System.resolve() {
        settings::Language::Tr => "tr",
        _ => "en",
    }
}

/// Whether the system opens Netwend when the user logs in.
#[tauri::command]
fn autostart(app: tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|error| error.to_string())?;
    launcher.is_enabled().map_err(|error| error.to_string())
}

/// The maker's website.
const WEBSITE: &str = "https://tedem.dev";

/// Opens the maker's website in the default browser. The address is fixed
/// here, so the page can't open anything else.
#[tauri::command]
fn open_website() -> Result<(), String> {
    open_in_browser(WEBSITE)
}

/// The installed version and the newest one the updater can install. Asks
/// GitHub, so the window calls this only when the settings say to look for
/// new versions, or when the user asks.
#[tauri::command]
async fn release_info(app: tauri::AppHandle) -> release::ReleaseInfo {
    release::check(&app).await
}

/// Puts the latest release in place of this one and opens it.
#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    update::install(app).await
}

/// The names of the apps open through the running route.
#[tauri::command(async)]
fn apps_on_route(backend: State<'_, Backend>) -> Vec<String> {
    backend.apps_on_route_names()
}

/// Registers Netwend's built-in WARP client with Cloudflare. The window only
/// calls this after the user has agreed to Cloudflare's terms.
#[tauri::command]
async fn register_warp(app: tauri::AppHandle) -> CommandResult {
    tauri::async_runtime::spawn_blocking(move || app.state::<Backend>().register_warp())
        .await
        .map_err(|error| backend::CommandError::new(6, error.to_string()))?
}

/// Where Netwend Tunnel goes out, for Settings.
#[tauri::command]
fn tunnel_settings(
    backend: State<'_, Backend>,
) -> Result<backend::TunnelView, backend::CommandError> {
    backend.tunnel_settings()
}

/// Chooses where Netwend Tunnel goes out. Checking a WireGuard
/// configuration runs wireproxy, so this waits off the main thread.
#[tauri::command]
async fn set_tunnel(
    app: tauri::AppHandle,
    provider: netwend_core::tunnel::Provider,
    proxy: Option<netwend_core::tunnel::OwnProxy>,
    wireguard: Option<String>,
) -> Result<backend::TunnelView, backend::CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Backend>()
            .set_tunnel(provider, proxy, wireguard)
    })
    .await
    .map_err(|error| backend::CommandError::new(6, error.to_string()))?
}

#[tauri::command]
fn remove_wireguard(
    backend: State<'_, Backend>,
) -> Result<backend::TunnelView, backend::CommandError> {
    backend.remove_wireguard()
}

/// Opens Cloudflare's terms, which registering the built-in WARP accepts.
#[tauri::command]
fn open_warp_terms() -> Result<(), String> {
    open_in_browser(netwend_core::warp_builtin::TERMS_URL)
}

/// Opens a release page of Netwend's repository, and nothing else.
#[tauri::command]
fn open_release(url: String) -> Result<(), String> {
    if !release::is_release_page(&url) {
        return Err("Only Netwend's release pages open".into());
    }
    open_in_browser(&url)
}

fn open_in_browser(url: &str) -> Result<(), String> {
    let program = if cfg!(windows) {
        // By its full path, in the Windows folder itself: A bare name would
        // first be looked for next to Netwend's own program.
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        std::path::PathBuf::from(windows).join("explorer.exe")
    } else if cfg!(target_os = "macos") {
        "open".into()
    } else {
        "xdg-open".into()
    };
    let mut opener = std::process::Command::new(program)
        .arg(url)
        .spawn()
        .map_err(|error| error.to_string())?;
    // Waited for out of the way, so the opener doesn't stay behind as a
    // finished process for as long as Netwend runs.
    std::thread::spawn(move || {
        let _ = opener.wait();
    });
    Ok(())
}

/// Set once the window has answered what to do with the apps that are open
/// through the route, or once there is nothing to ask, so the quit that
/// follows isn't asked again.
static QUIT_ANSWERED: AtomicBool = AtomicBool::new(false);

/// Set while Netwend finds out whether to ask, and while the window is
/// asking. A second quit meanwhile goes ahead, so a window that can't ask
/// never keeps Netwend from quitting.
static QUIT_ASKED: AtomicBool = AtomicBool::new(false);

/// The stop of the route before a quit, and how it ended.
struct QuitStop {
    running: AtomicBool,
    done: AtomicBool,
    /// Set once a quit was held back because the route couldn't be stopped.
    /// The next quit goes ahead anyway: Netwend never keeps anyone from
    /// quitting. A route started or stopped since then counts anew.
    failed: AtomicBool,
}

static QUIT_STOP: QuitStop = QuitStop::new();

impl QuitStop {
    const fn new() -> Self {
        QuitStop {
            running: AtomicBool::new(false),
            done: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        }
    }

    /// Whether nothing is left to try.
    fn settled(&self) -> bool {
        self.done.load(Ordering::SeqCst) || self.failed.load(Ordering::SeqCst)
    }

    /// Returns whether the quit goes ahead now. Otherwise `stop` runs on a
    /// thread of its own, once however often the quit is asked for, and
    /// `then` gets how it ended.
    fn goes_ahead(
        &'static self,
        stop: impl FnOnce() -> Result<(), String> + Send + 'static,
        then: impl FnOnce(Result<(), String>) + Send + 'static,
    ) -> bool {
        if self.settled() {
            return true;
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return false;
        }
        std::thread::spawn(move || {
            let stopped = stop();
            let ended = if stopped.is_ok() {
                &self.done
            } else {
                &self.failed
            };
            ended.store(true, Ordering::SeqCst);
            self.running.store(false, Ordering::SeqCst);
            then(stopped);
        });
        false
    }
}

/// The question was dismissed: The next quit asks again.
#[tauri::command]
fn cancel_quit() {
    QUIT_ASKED.store(false, Ordering::SeqCst);
}

// Waits for each app to quit.
#[tauri::command(async)]
fn quit(app: tauri::AppHandle, backend: State<'_, Backend>, restart: bool) {
    if restart {
        // Stopping first notes which apps the route leaves behind.
        let _ = backend.stop();
        backend.restart_apps_left_behind();
    }
    QUIT_ANSWERED.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// Whether a quit goes ahead now. With apps open through the running route
/// it waits: The window comes forward and asks about them first, since they
/// can't connect once Netwend is gone.
///
/// Finding those apps reads the running processes, which takes a moment and
/// on Windows seconds, so it happens off this thread, the window's: The quit
/// is held back meanwhile, and asked for again once there is nothing to ask.
fn may_quit(app: &tauri::AppHandle) -> bool {
    if QUIT_ANSWERED.load(Ordering::SeqCst) || app.get_webview_window("main").is_none() {
        return true;
    }
    if QUIT_ASKED.swap(true, Ordering::SeqCst) {
        return true;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let names = app.state::<Backend>().apps_on_route_names();
        let asked = !names.is_empty() && {
            tray::show(&app);
            app.emit("quit-requested", names).is_ok()
        };
        if !asked {
            QUIT_ANSWERED.store(true, Ordering::SeqCst);
            app.exit(0);
        }
    });
    false
}

/// Stops the route before Netwend quits, and returns whether the quit goes
/// ahead. A stop that fails holds the quit back once, with the window in
/// front saying why (`quit-failed`), since this computer's settings may
/// still point at a route that is about to go. The quit after that goes
/// ahead whatever happens: What is left is put back by the next Netwend to
/// open, or at the next login.
///
/// The stop may wait for a start in progress or for a password dialog, so it
/// runs off this thread, the window's: The quit is held back meanwhile, and
/// asked for again once the route has stopped.
fn stopped_for_quit(app: &tauri::AppHandle) -> bool {
    let (stopping, app) = (app.clone(), app.clone());
    QUIT_STOP.goes_ahead(
        move || stopping.state::<Backend>().shut_down(),
        move |stopped| {
            if let Err(message) = stopped {
                // The question about open apps is settled; this is another one.
                QUIT_ASKED.store(false, Ordering::SeqCst);
                tray::show(&app);
                if app.emit("quit-failed", message).is_ok() {
                    return;
                }
            }
            app.exit(0);
        },
    )
}

#[tauri::command]
fn close_window(app: tauri::AppHandle, quit: bool) {
    if quit {
        app.exit(0);
    } else if let Some(window) = app.get_webview_window("main") {
        tray::hide(&window);
    }
}

/// Shows in the menu bar or notification area whether a connection is up.
#[tauri::command]
fn set_tray_state(app: tauri::AppHandle, connected: bool, status: String) {
    tray::set_state(&app, connected, &status);
}

/// Puts what the window offers in the menus: `connection` in the icon's and
/// in the one of that name in the menu bar, and `more` only in the icon's.
#[tauri::command]
fn set_menus(
    app: tauri::AppHandle,
    connection: Vec<tray::Item>,
    more: Vec<tray::Item>,
) -> Result<(), String> {
    app_menu::set_items(&app, &connection).map_err(|error| error.to_string())?;
    let all = [connection, more].concat();
    tray::set_items(&app, &all).map_err(|error| error.to_string())
}

/// Brings the window to the front, from the icon too.
#[tauri::command]
fn show_window(app: tauri::AppHandle) {
    tray::show(&app);
}

/// Clears the chosen network caches; macOS asks for a password once.
#[tauri::command(async)]
fn flush_caches(
    caches: Vec<netwend_core::cache::Cache>,
) -> Result<Vec<netwend_core::cache::Cache>, CommandError> {
    Ok(netwend_core::cache::Flusher::default().flush(&caches)?)
}

/// The browsers whose cookies can be deleted, on macOS.
#[tauri::command(async)]
fn cookie_browsers(backend: State<'_, Backend>) -> Vec<browsers::Browser> {
    backend.cookie_browsers()
}

/// Opens the browser at `path` where its cookies are deleted.
#[tauri::command(async)]
fn open_cookie_page(backend: State<'_, Backend>, path: String) -> Result<(), CommandError> {
    backend.open_cookie_page(&path)
}

#[tauri::command]
fn dns_presets() -> Vec<netwend_core::dns_settings::Preset> {
    netwend_core::dns_settings::presets()
}

/// Asks this computer's resolver and the public ones directly, in parallel.
#[tauri::command(async)]
fn compare_resolvers() -> Vec<netwend_core::dns::ResolverReport> {
    use netwend_core::dns;
    dns::compare(
        &dns::system_resolvers(),
        &dns::NAMES,
        std::time::Duration::from_secs(2),
    )
}

/// The connection this computer uses, with the router's ping times.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct NetworkReport {
    network: netinfo::NetworkInfo,
    router: Option<netinfo::PingReport>,
}

#[tauri::command(async)]
fn network_info() -> NetworkReport {
    let network = netinfo::network_info();
    let router = network
        .gateway
        .as_deref()
        .map(|gateway| netinfo::ping(gateway, 5));
    NetworkReport { network, router }
}

/// Pings `host` ten times, for finding where a connection is slow.
#[tauri::command(async)]
fn ping(host: String) -> netinfo::PingReport {
    // The core refuses a host that `ping` would read as an option.
    netinfo::ping(host.trim(), 10)
}

/// Opens the page where the router is set up in the default browser. The
/// address is read from the system here, so the window can't name another.
#[tauri::command(async)]
fn open_router_page() -> Result<(), String> {
    let gateway = netinfo::network_info()
        .gateway
        .ok_or("This network has no router with a page of its own")?;
    open_in_browser(&netinfo::router_page(&gateway)?)
}

#[tauri::command(async)]
fn public_info(
    backend: State<'_, Backend>,
    through: bool,
) -> Result<netinfo::PublicInfo, CommandError> {
    backend.public_info(through)
}

#[tauri::command(async)]
fn path_mtu(host: String) -> netinfo::MtuReport {
    // The core refuses a host that `ping` would read as an option.
    netinfo::path_mtu(host.trim())
}

#[tauri::command(async)]
fn check_ports(host: String, ports: Vec<u16>) -> Result<Vec<netinfo::PortResult>, String> {
    if ports.is_empty() || ports.len() > 32 {
        return Err("Choose between 1 and 32 ports.".into());
    }
    Ok(netinfo::check_ports(
        host.trim(),
        &ports,
        std::time::Duration::from_secs(3),
    ))
}

/// Traces the route to `host`, sending each hop to the window as it comes.
#[tauri::command(async)]
fn trace_route(
    runs: State<'_, cancel::Runs>,
    host: String,
    on_hop: tauri::ipc::Channel<netwend_core::trace::Hop>,
) -> netwend_core::trace::TraceReport {
    use netwend_core::trace;
    let run = runs.begin(cancel::Kind::Route);
    let options = trace::TraceOptions::default();
    trace::trace_with_cancel(host.trim(), &options, run.canceled(), |hop| {
        let _ = on_hop.send(hop.clone());
    })
}

/// The outages of the last 30 days, and when Netwend was looking.
#[tauri::command(async)]
fn outage_log(outages: State<'_, outages::Outages>) -> outages::View {
    outages.view()
}

#[tauri::command(async)]
fn clear_outage_log(outages: State<'_, outages::Outages>) -> Result<(), String> {
    outages.clear()
}

/// Times one connection to `host` on port 443, for the live monitor.
#[tauri::command(async)]
fn probe(host: String) -> diag::Probe {
    diag::probe(host.trim(), 443, std::time::Duration::from_secs(2))
}

#[tauri::command(async)]
fn lookup_dns(host: String) -> DnsReport {
    diag::dns_lookup(host.trim())
}

pub fn run() {
    // The proxy takes two open files for each connection; what an app gets
    // by default runs out with one browser. Without it Netwend still runs.
    let _ = netwend_core::net::raise_descriptor_limit();
    let backend = Backend::at_default_locations().expect("can't resolve Netwend's data folders");
    // The login item: put back what a shutdown left, and quit.
    if std::env::args().any(|arg| arg == login_item::RESTORE) {
        let _ = backend.snapshot();
        return;
    }
    // The Windows uninstaller: put everything back, and quit.
    if std::env::args().any(|arg| arg == login_item::UNDO) {
        backend.undo();
        // The uninstaller says so when the DNS servers stay.
        if std::env::args().any(|arg| arg == login_item::UNDO_DNS) && !backend.undo_dns() {
            std::process::exit(1);
        }
        return;
    }
    let preferences = SettingsStore::open(&backend.data_dir());
    // Once: Whoever takes Discord off the chosen apps afterwards meant to.
    if !preferences.discord_gathered() && backend.gather_discord().is_ok() {
        preferences.set_discord_gathered();
    }
    let outages = outages::Outages::open(&backend.data_dir());
    tauri::Builder::default()
        // First, as it must be: A second Netwend ends here, before it sets
        // anything up. The `--restore` and `--undo` runs above never get
        // this far, so they run beside an open Netwend as they should.
        .plugin(tauri_plugin_single_instance::init(|app, args, _folder| {
            // Opened again by hand: Bring the window back. The system
            // opening Netwend at login asks for no window.
            if !args.iter().any(|arg| arg == HIDDEN) {
                tray::show(app);
            }
        }))
        .manage(backend)
        .manage(cancel::Runs::default())
        .manage(pulse::Pulse::default())
        .manage(preferences)
        .manage(outages)
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start,
            stop,
            put_back,
            stored_data,
            remove_data,
            check_connection,
            pulse,
            installed_apps,
            app_icon,
            set_apps,
            start_apps,
            launch_app,
            apps_left_behind,
            restart_apps_left_behind,
            test_latency,
            lookup_dns,
            probe,
            outage_log,
            clear_outage_log,
            compare_resolvers,
            trace_route,
            dns_settings,
            set_dns,
            restore_dns,
            dns_presets,
            flush_caches,
            cookie_browsers,
            open_cookie_page,
            set_tray_state,
            set_menus,
            show_window,
            network_info,
            ping,
            open_router_page,
            public_info,
            path_mtu,
            check_ports,
            encrypted_dns,
            install_encrypted_dns,
            remove_encrypted_dns,
            doh_providers,
            test_doh,
            load_test,
            cancel_run,
            settings,
            set_settings,
            system_language,
            open_website,
            release_info,
            open_release,
            install_update,
            apps_on_route,
            register_warp,
            open_warp_terms,
            tunnel_settings,
            set_tunnel,
            remove_wireguard,
            autostart,
            set_autostart,
            close_window,
            quit,
            cancel_quit
        ])
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let language = app.state::<SettingsStore>().get().language.resolve();
            tray::install(app.handle(), language)?;
            // A stop that a crash or a shutdown cut short left this
            // computer's proxy settings pointing at a tunnel that is gone:
            // Put them back now, without waiting for the window.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let _ = handle.state::<Backend>().snapshot();
            });
            // Proxy settings belong to a network on macOS, so a
            // route over them follows the computer from one to the next.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // The window is told once for each network that refuses.
                let mut told = false;
                loop {
                    std::thread::sleep(FOLLOW_NETWORK_EVERY);
                    let refused = handle.state::<Backend>().follow_network();
                    if refused && !told {
                        let _ = handle.emit("network-not-followed", ());
                    }
                    told = refused;
                }
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle.state::<outages::Outages>().follow(
                    || handle.state::<SettingsStore>().get().outage_log,
                    || handle.state::<Backend>().runs_through_tor(),
                );
            });
            // The window is made hidden (`tauri.conf.json`), so that opening
            // at login shows nothing for a moment either.
            if let Some(window) = app.get_webview_window("main") {
                if std::env::args().any(|arg| arg == HIDDEN) {
                    tray::hide(&window);
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing hides the window to the menu bar or notification area,
            // quits, or asks which, as the settings say. Quitting is also in
            // the icon's menu (and ⌘Q on macOS).
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let app = window.app_handle();
                match app.state::<SettingsStore>().get().on_close {
                    OnClose::Tray => {
                        if let Some(window) = app.get_webview_window(window.label()) {
                            tray::hide(&window);
                        }
                    }
                    OnClose::Quit => app.exit(0),
                    // The window asks, then calls `close_window`.
                    OnClose::Ask => {
                        let _ = window.emit("close-requested", ());
                    }
                }
            }
            // Full screen is off; should it be entered some other way, leave it.
            WindowEvent::Resized(_) if window.is_fullscreen().unwrap_or(false) => {
                let _ = window.set_fullscreen(false);
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while starting Netwend")
        .run(|app, event| match event {
            RunEvent::ExitRequested { code, api, .. }
                if code != Some(tauri::RESTART_EXIT_CODE)
                    && !(may_quit(app) && stopped_for_quit(app)) =>
            {
                api.prevent_exit();
            }
            // Reached without the request above when the system ends
            // Netwend, and after an update: Stop what still runs. After a
            // stop that failed it isn't tried a third time.
            RunEvent::Exit => {
                app.state::<outages::Outages>().save();
                if !QUIT_STOP.settled() {
                    let _ = app.state::<Backend>().shut_down();
                }
            }
            // A click on the Dock icon, or opening the app again, brings the
            // window back.
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => tray::show(app),
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_quit_does_not_wait_for_the_stop() {
        static STOP: QuitStop = QuitStop::new();
        let (release, held) = channel();
        let (tell, told) = channel();
        let stop = move || held.recv().map_err(|error| error.to_string());
        // Held back at once, while the stop still runs.
        assert!(!STOP.goes_ahead(stop, move |stopped| tell.send(stopped).unwrap()));
        // Asked again meanwhile, nothing stops a second time.
        assert!(!STOP.goes_ahead(|| panic!("stops twice"), |_| ()));
        release.send(()).unwrap();
        assert_eq!(told.recv().unwrap(), Ok(()));
        assert!(STOP.goes_ahead(|| panic!("stops twice"), |_| ()));
    }

    #[test]
    fn a_stop_that_fails_holds_a_quit_back_only_once() {
        static STOP: QuitStop = QuitStop::new();
        let (tell, told) = channel();
        let then = move |stopped| tell.send(stopped).unwrap();
        assert!(!STOP.goes_ahead(|| Err("no".into()), then));
        assert_eq!(told.recv().unwrap(), Err("no".into()));
        assert!(STOP.goes_ahead(|| panic!("stops twice"), |_| ()));
    }
}
