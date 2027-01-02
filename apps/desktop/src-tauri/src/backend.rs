//! What the window can ask for. Every call reads the same config and state
//! files the CLI uses, so the two never disagree.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use netwend_core::config::{
    NO_TUNNEL_PROFILE, TOR_PROFILE, TUNNEL_PROFILE, WARP_PROFILE, no_tunnel_profile, tor_profile,
    tunnel_profile, warp_profile,
};
use netwend_core::dns_settings::{DnsSettings, DnsState};
use netwend_core::encrypted_dns::EncryptedDns;
use netwend_core::store::{Paths, begin_start, live_state, save_state, try_begin_start};
use netwend_core::tunnel::{OwnProxy, Provider, TunnelSettings};
use netwend_core::warp::Warp;
use netwend_core::{
    AppRule, Config, Engine, EngineState, Mode, Profile, ProxyAdapter, Route, Strategy,
};

use crate::apps::{InstalledApp, Launched, Outcome, Scheme};
use crate::browsers::{self, Browser, Way};
use crate::login_item::LoginItem;
use serde::Serialize;

/// The profile behind the window's chosen apps.
const APPS_PROFILE: &str = "apps";

/// The only adapter this build has.
const ADAPTER: &str = "proxy";

pub struct Backend {
    paths: Paths,
    /// Folders that hold only Netwend's own files, removed by `remove_data`.
    folders: Vec<PathBuf>,
    /// The engine lives in this process: the proxy runs for as long as the
    /// app is open, and quitting turns a WARP profile off.
    engine: Mutex<Engine<ProxyAdapter>>,
    /// Apps opened through a route that has since stopped, each with the
    /// proxy it was given: They can't connect until started again.
    left_behind: Mutex<Vec<(String, PathBuf, String)>>,
    /// Puts the proxy settings back at login when a shutdown cut a stop
    /// short; macOS and Windows.
    login_item: Option<LoginItem>,
    /// The apps a profile may carry. The window names apps by their paths,
    /// and Netwend later starts what a profile names, so a path counts only
    /// when it is in this list or already in a profile.
    installed: Box<dyn Fn() -> Vec<InstalledApp> + Send + Sync>,
    /// What the user should hear about the last start, stop, or cleanup
    /// after a crash, such as a record of what to put back that couldn't be
    /// read. Kept until the next start or stop, so every snapshot until
    /// then carries it.
    warnings: Mutex<Vec<String>>,
    /// Why what an earlier route left couldn't be put back, such as a
    /// password dialog that was canceled. Snapshots come every few seconds,
    /// so none tries again by itself: The user asks for it.
    left_over: Mutex<Option<String>>,
}

/// Everything the window shows, in one message.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    engine: EngineState,
    adapter: &'static str,
    profiles: Vec<ProfileView>,
    /// Whether Cloudflare WARP's client is installed, for WARP profiles.
    warp_installed: bool,
    /// Whether Netwend's built-in WARP client is here, for WARP profiles
    /// with chosen apps when the WARP app isn't installed.
    warp_builtin: bool,
    /// Whether the built-in client has a WARP registration.
    warp_registered: bool,
    /// Whether this build carries Arti, for the Tor route.
    tor_available: bool,
    /// Where Netwend Tunnel goes out: WARP, or the user's own way.
    tunnel_provider: Provider,
    config_path: String,
    config_exists: bool,
    state_path: String,
    version: &'static str,
    /// The system Netwend runs on: `macos`, `windows`, or `linux`.
    platform: &'static str,
    /// What went differently than asked while starting, stopping, or
    /// cleaning up; see [`Backend::warnings`]. Empty when nothing did.
    warnings: Vec<String>,
    /// Why settings an earlier route changed are still in place; see
    /// [`Backend::put_back`].
    #[serde(skip_serializing_if = "Option::is_none")]
    left_over: Option<String>,
}

/// Netwend Tunnel's way out, for Settings.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelView {
    provider: Provider,
    proxy: Option<OwnProxy>,
    /// A WireGuard configuration is kept.
    wireguard: bool,
    /// This build carries wireproxy.
    wireguard_available: bool,
}

/// A message from the core, which starts lowercase, as a sentence.
fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[derive(Debug, Serialize)]
pub struct ProfileView {
    name: String,
    mode: Mode,
    route: Route,
    apps: Vec<AppView>,
}

#[derive(Debug, Serialize)]
pub struct AppView {
    name: String,
    executable: String,
    enabled: bool,
}

/// One of Netwend's folders and how much it holds.
#[derive(Debug, Serialize)]
pub struct StoredFolder {
    path: String,
    bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    /// Same numbers as the CLI's exit codes.
    code: u8,
    message: String,
}

impl From<netwend_core::Error> for CommandError {
    fn from(error: netwend_core::Error) -> Self {
        CommandError {
            code: error.exit_code(),
            message: match &error {
                // The reason alone: What the core calls the part that
                // failed means nothing in the window.
                netwend_core::Error::Adapter(reason) => sentence(reason),
                _ => sentence(&error.to_string()),
            },
        }
    }
}

impl CommandError {
    pub(crate) fn new(code: u8, message: impl Into<String>) -> Self {
        CommandError {
            code,
            message: message.into(),
        }
    }
}

type CommandResult = Result<Snapshot, CommandError>;

impl Backend {
    pub fn new(paths: Paths) -> Self {
        let folders = [paths.state.parent(), paths.config.parent()]
            .into_iter()
            .flatten()
            .map(Path::to_owned)
            .collect();
        let adapter = ProxyAdapter::with_warp(Warp::new(data_dir(&paths)));
        Backend {
            paths,
            folders,
            engine: Mutex::new(Engine::new(adapter)),
            left_behind: Mutex::new(Vec::new()),
            login_item: None,
            installed: Box::new(crate::apps::installed),
            warnings: Mutex::new(Vec::new()),
            left_over: Mutex::new(None),
        }
    }

    pub fn at_default_locations() -> netwend_core::Result<Self> {
        let mut backend = Backend::new(Paths::resolve(None, None)?);
        backend.login_item = LoginItem::for_this_app();
        // A config that can't be read must not keep Netwend from opening, nor
        // the login item from putting settings back: The window says what is
        // wrong with it.
        let _ = backend.add_warp_profile();
        Ok(backend)
    }

    /// Earlier versions gave Discord a profile of its own, beside the one
    /// for chosen apps. Now it is a chosen app like any other, so an app
    /// profile that opens it hands it over. With no apps chosen yet, its route
    /// comes along. The profile itself stays, for the CLI. The caller remembers
    /// that this was done: Whoever takes Discord off the list afterwards meant
    /// to.
    pub fn gather_discord(&self) -> netwend_core::Result<()> {
        let mut config = Config::load_or_default(&self.paths.config)?;
        let is_discord = |app: &AppRule| app.name.to_ascii_lowercase().contains("discord");
        // Turned off in the list counts too: That was the user's doing.
        if config
            .profiles
            .get(APPS_PROFILE)
            .is_some_and(|apps| apps.mode != Mode::Application || apps.apps.iter().any(is_discord))
        {
            return Ok(());
        }
        let source = config.profiles.values().find_map(|profile| {
            let mut apps = profile.apps.iter();
            let rule = apps.find(|app| app.enabled && is_discord(app))?;
            (profile.mode == Mode::Application).then(|| Profile {
                apps: vec![rule.clone()],
                ..profile.clone()
            })
        });
        let Some(source) = source else {
            return Ok(());
        };
        match config.profiles.get_mut(APPS_PROFILE) {
            Some(apps) => apps.apps.extend(source.apps),
            None => {
                config.profiles.insert(APPS_PROFILE.to_owned(), source);
            }
        }
        config.save(&self.paths.config)
    }

    /// Configs written before the WARP, Netwend Tunnel, Tor, or no-tunnel profiles
    /// existed get them, so the window can offer them. A config without a file
    /// already has them.
    fn add_warp_profile(&self) -> netwend_core::Result<()> {
        if !self.paths.config.exists() {
            return Ok(());
        }
        let mut config = Config::load_or_default(&self.paths.config)?;
        // A profile for chosen apps doesn't count: The window needs one for
        // the whole computer.
        let has_warp = config.profiles.contains_key(WARP_PROFILE)
            || config
                .profiles
                .values()
                .any(|profile| profile.route == Route::Warp && profile.mode == Mode::Global);
        let missing = |name: &str, route: Route| {
            let mut profiles = config.profiles.values();
            !config.profiles.contains_key(name)
                && !profiles.any(|profile| profile.route == route && profile.mode == Mode::Global)
        };
        // The file is written only when a profile was added: Saving drops
        // the comments of a config written by hand.
        let add_tunnel = missing(TUNNEL_PROFILE, Route::Tunnel);
        let add_tor = missing(TOR_PROFILE, Route::Tor);
        let add_no_tunnel = missing(NO_TUNNEL_PROFILE, Route::NoTunnel);
        if !has_warp {
            config
                .profiles
                .insert(WARP_PROFILE.to_owned(), warp_profile());
        }
        if add_tunnel {
            config
                .profiles
                .insert(TUNNEL_PROFILE.to_owned(), tunnel_profile());
        }
        if add_tor {
            config
                .profiles
                .insert(TOR_PROFILE.to_owned(), tor_profile());
        }
        if add_no_tunnel {
            config
                .profiles
                .insert(NO_TUNNEL_PROFILE.to_owned(), no_tunnel_profile());
        }
        if !has_warp || add_tunnel || add_tor || add_no_tunnel {
            config.save(&self.paths.config)?;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> CommandResult {
        // Read the state file only while holding the engine, so a start or
        // stop in progress (the built-in WARP client takes seconds to start)
        // has saved its state first, and isn't mistaken for the CLI's doing.
        let mut engine = lock(&self.engine);
        let mut on_disk = live_state(&self.paths.state);
        // Netwend stopped without putting the proxy settings back, such as
        // after a crash: they point at a tunnel that is gone. wireproxy, for
        // the user's own WireGuard, may still run too.
        //
        // Not while a start is in progress, in the CLI or in the Netwend
        // that runs at login: What it has changed so far isn't in the state
        // file yet, and isn't left behind. This app's own start never shows
        // here, since it holds the engine until its state is saved.
        // Looking for something left behind comes first: Taking the lock
        // makes its file, and with it a folder that was just removed.
        if on_disk == EngineState::Stopped && *engine.state() == EngineState::Stopped {
            let warp = self.warp();
            let left = warp.tunnels_everything() || warp.own().holds();
            if !left {
                *lock(&self.left_over) = None;
            } else if lock(&self.left_over).is_none()
                && let Some(_cleaning) = try_begin_start(&self.data_dir())?
            {
                // A start may have finished just before the lock was taken.
                on_disk = live_state(&self.paths.state);
                if on_disk == EngineState::Stopped {
                    let cleaned = warp.turn_off();
                    self.add_warnings(warp.take_warnings());
                    *lock(&self.left_over) = cleaned.err().map(|error| sentence(&error));
                }
            }
        }
        // Only now: What a crash left goes back even when the config can't
        // be read.
        let config = Config::load_or_default(&self.paths.config)?;
        if self.warp_let_go(&config, &on_disk) {
            save_state(&self.paths.state, &EngineState::Stopped)?;
            on_disk = EngineState::Stopped;
        }
        // The CLI can stop or replace what this app started; follow it.
        if *engine.state() != EngineState::Stopped && *engine.state() != on_disk {
            if on_disk == EngineState::Stopped {
                if lock(&self.left_over).is_none() {
                    let stopped = engine.stop().map(drop);
                    self.add_warnings(engine.adapter().take_warnings());
                    *lock(&self.left_over) =
                        stopped.err().map(|error| CommandError::from(error).message);
                }
            } else {
                // Another profile runs now. Close this app's proxy, but leave
                // what that profile set up, such as WARP, to it.
                *engine = Engine::new(ProxyAdapter::with_warp(self.warp()));
            }
        }
        Ok(self.view(&config, on_disk))
    }

    pub fn start(&self, profile: Option<&str>) -> CommandResult {
        let config = Config::load_or_default(&self.paths.config)?;
        let before = self.apps_on_route();
        // Says that a start is in progress until its state is saved, so no
        // other Netwend takes what it changes for what a crash left behind.
        // Another process's start is waited for here, before the engine is
        // held: Snapshots, a stop, and quitting go on meanwhile, even while
        // the CLI sits at a password prompt.
        let starting = begin_start(&self.data_dir())?;
        let mut engine = lock(&self.engine);
        let started = engine.start(&config, profile).cloned();
        *lock(&self.warnings) = engine.adapter().take_warnings();
        let state = started?;
        *lock(&self.left_over) = None;
        save_state(&self.paths.state, &state)?;
        drop(starting);
        drop(engine);
        // This computer's proxy settings changed: should a shutdown cut
        // their stop short, the next login puts them back. The route runs
        // without it, as before, if it can't be written.
        if let Some(item) = &self.login_item
            && self.warp().tunnels_everything()
        {
            let _ = item.install();
        }
        // Apps of the profile that ran before keep the proxy they were
        // given. Where that is gone they are left behind.
        let now = self.running_proxy().ok().flatten();
        *lock(&self.left_behind) = before
            .into_iter()
            .filter(|(_, _, url)| Some(url) != now.as_ref())
            .collect();
        Ok(self.view(&config, state))
    }

    pub fn stop(&self) -> CommandResult {
        let before = self.apps_on_route();
        let everything = self.warp().tunnels_everything();
        let mut engine = lock(&self.engine);
        let stopped = engine.stop().map(drop);
        *lock(&self.warnings) = engine.adapter().take_warnings();
        stopped?;
        save_state(&self.paths.state, &EngineState::Stopped)?;
        drop(engine);
        self.forget_login_item(everything);
        *lock(&self.left_behind) = before;
        self.put_back()
    }

    /// Tries once more to put back what an earlier route left behind.
    pub fn put_back(&self) -> CommandResult {
        *lock(&self.left_over) = None;
        self.snapshot()
    }

    /// Adds to what the snapshots tell the user, each thing once.
    fn add_warnings(&self, new: Vec<String>) {
        let mut warnings = lock(&self.warnings);
        for warning in new {
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
    }

    /// Takes away a login item that is good for one login only, once the
    /// route it was added for (`everything`: the whole internet's) has
    /// stopped and nothing is left for it to put back.
    fn forget_login_item(&self, everything: bool) {
        if everything
            && let Some(item) = &self.login_item
            && item.runs_once()
            && !self.warp().tunnels_everything()
        {
            let _ = item.remove();
        }
    }

    /// The running profile's apps that run pointed at its proxy, each with
    /// that proxy.
    fn apps_on_route(&self) -> Vec<(String, PathBuf, String)> {
        let EngineState::Running { profile, .. } = live_state(&self.paths.state) else {
            return Vec::new();
        };
        let Ok(Some(url)) = self.running_proxy() else {
            return Vec::new();
        };
        let Ok(config) = Config::load_or_default(&self.paths.config) else {
            return Vec::new();
        };
        let Ok(profile) = config.profile(&profile) else {
            return Vec::new();
        };
        profile
            .apps
            .iter()
            .filter(|app| app.enabled && crate::apps::on_route(&app.executable, &url))
            .map(|app| (app.name.clone(), app.executable.clone(), url.clone()))
            .collect()
    }

    /// The names of the running profile's apps that are open through its
    /// route: stopping it leaves them unable to connect.
    pub fn apps_on_route_names(&self) -> Vec<String> {
        let apps = self.apps_on_route();
        apps.into_iter().map(|(name, _, _)| name).collect()
    }

    /// The names of the apps still open through a route that has stopped.
    pub fn apps_left_behind(&self) -> Vec<String> {
        let mut left = lock(&self.left_behind);
        left.retain(|(_, path, url)| crate::apps::on_route(path, url));
        left.iter().map(|(name, _, _)| name.clone()).collect()
    }

    /// Quits the apps left behind and opens them again: those the running
    /// profile is for through its proxy, the others with none.
    pub fn restart_apps_left_behind(&self) -> Vec<Launched> {
        let left = std::mem::take(&mut *lock(&self.left_behind));
        let chosen: Vec<PathBuf> = self
            .running_apps()
            .map(|apps| apps.into_iter().map(|app| app.executable).collect())
            .unwrap_or_default();
        let now = self.running_proxy().ok().flatten();
        let hidden = self.runs_through_tor();
        left.iter()
            .filter_map(|(name, path, url)| {
                let now = now.as_deref().filter(|_| chosen.contains(path));
                crate::apps::restart(name, path, url, now, hidden)
            })
            .collect()
    }

    /// Called when the app quits: The proxy goes away with the process, so
    /// the state file must not keep claiming it runs.
    ///
    /// A stop that fails is reported, and the state file stays as it was:
    /// What the route changed is still there, so the file must not say that
    /// nothing runs. The next Netwend to open finds a route whose proxy is
    /// gone and puts the rest back, or shows the route as on, to be stopped
    /// again.
    pub fn shut_down(&self) -> Result<(), String> {
        let mut engine = lock(&self.engine);
        if *engine.state() == EngineState::Stopped {
            return Ok(());
        }
        let everything = self.warp().tunnels_everything();
        engine
            .stop()
            .map_err(|error| sentence(&error.to_string()))?;
        save_state(&self.paths.state, &EngineState::Stopped)
            .map_err(|error| sentence(&error.to_string()))?;
        drop(engine);
        self.forget_login_item(everything);
        Ok(())
    }

    /// Puts back what the route changed, whatever still runs: Netwend is being
    /// uninstalled. An open Netwend sees the stop and follows it.
    pub fn undo(&self) {
        let _ = self.warp().turn_off();
        let _ = save_state(&self.paths.state, &EngineState::Stopped);
        if let Some(item) = &self.login_item {
            let _ = item.remove();
        }
    }

    /// Puts the DNS servers back before an uninstall, after which nothing
    /// could. Returns whether none of Netwend's are left.
    pub fn undo_dns(&self) -> bool {
        let settings = self.dns_settings();
        // Looked at first: A restore moves such a record out of the way.
        let unreadable = settings.unreadable();
        let restored = !settings.restore_pending() || settings.restore().is_ok();
        // An adapter that is out keeps them, and has them when it returns.
        restored && !unreadable && settings.waits_for().is_none()
    }

    /// Called every few seconds: while this computer's proxy settings point
    /// at Netwend, points those of the network it has moved to there too. Holds the engine, so it never crosses a start or a stop.
    /// Returns whether that network refused, such as for want of an
    /// administrator: Its traffic then goes out directly.
    pub fn follow_network(&self) -> bool {
        let engine = lock(&self.engine);
        let EngineState::Running {
            profile,
            proxy: Some(address),
            ..
        } = engine.state()
        else {
            return false;
        };
        let warp = self.warp();
        if !warp.tunnels_everything() {
            return false;
        }
        let on_route = Config::load_or_default(&self.paths.config)
            .is_ok_and(|config| config.profile(profile).is_ok_and(|p| p.uses_system_proxy()));
        if on_route && let Ok(address) = address.parse() {
            // The next call tries a refused network again.
            return warp.follow_network(address).is_err();
        }
        false
    }

    /// Netwend's folders that exist, with their sizes. Only folders inside a
    /// folder named `netwend` count, so nothing else can ever be listed.
    pub fn stored_data(&self) -> Vec<StoredFolder> {
        let mut folders: Vec<&PathBuf> = self
            .folders
            .iter()
            .filter(|folder| is_netwend_folder(folder) && folder.is_dir())
            .collect();
        folders.sort();
        folders.dedup();
        // A folder inside another listed folder goes with it.
        let nested = |folder: &&PathBuf| {
            folders
                .iter()
                .any(|other| other != folder && folder.starts_with(other))
        };
        let top: Vec<&PathBuf> = folders.iter().filter(|f| !nested(f)).copied().collect();
        top.into_iter()
            .map(|folder| StoredFolder {
                path: folder.display().to_string(),
                bytes: size_of(folder),
            })
            .collect()
    }

    /// Sends real requests the way the running profile carries traffic, and
    /// asks WARP how it is doing. Holds no lock while it waits.
    /// Besides the wider internet, only `sites` are asked: the ones the user
    /// added.
    pub fn check_connection(&self, sites: &[String]) -> crate::check::ConnectionCheck {
        let proxy = self.running_proxy().ok().flatten();
        crate::check::run(
            proxy.as_deref(),
            self.runs_through_tor(),
            &self.warp(),
            sites,
        )
    }

    /// The address Cloudflare sees: of this computer's own connection or,
    /// with `through`, of whatever goes through the running route's proxy.
    pub fn public_info(
        &self,
        through: bool,
    ) -> Result<netwend_core::netinfo::PublicInfo, CommandError> {
        let proxy = if through {
            let proxy = self.running_proxy()?;
            Some(proxy.ok_or_else(|| CommandError::new(6, "Start a profile first"))?)
        } else {
            None
        };
        // Tor builds its path through three servers first.
        let seconds = if proxy.is_some() { 20 } else { 5 };
        Ok(netwend_core::netinfo::public_info(
            proxy.as_deref(),
            std::time::Duration::from_secs(seconds),
        ))
    }

    /// One beat of the connection's pulse: directly, and the way the running
    /// profile carries traffic.
    pub fn pulse(&self, pulse: &crate::pulse::Pulse) -> crate::pulse::Beats {
        use crate::pulse::Way;
        let way = match self.running_proxy() {
            Ok(Some(proxy)) if self.runs_through_tor() => Way::Hidden(proxy),
            Ok(Some(proxy)) => Way::Proxy(proxy),
            _ if matches!(live_state(&self.paths.state), EngineState::Running { .. }) => Way::Whole,
            _ => Way::Off,
        };
        pulse.beats(way, crate::check::INTERNET_URL)
    }

    /// Whether the running profile goes through Tor.
    pub fn runs_through_tor(&self) -> bool {
        let EngineState::Running { profile, .. } = live_state(&self.paths.state) else {
            return false;
        };
        Config::load_or_default(&self.paths.config).is_ok_and(|config| {
            config
                .profile(&profile)
                .is_ok_and(|profile| profile.route == Route::Tor)
        })
    }

    /// The URL apps of the running profile should use: Netwend's proxy, or
    /// WARP's (the app's or the built-in one's) while it runs for chosen apps. `None` when nothing listens.
    fn running_proxy(&self) -> Result<Option<String>, CommandError> {
        let EngineState::Running {
            profile,
            proxy: Some(address),
            ..
        } = live_state(&self.paths.state)
        else {
            return Ok(None);
        };
        let config = Config::load_or_default(&self.paths.config)?;
        let scheme = match config.profile(&profile).map(|profile| profile.route) {
            // The built-in WARP client and the user's own way out serve HTTP;
            // the WARP app's proxy SOCKS5.
            Ok(Route::Warp) if !self.warp().builtin().holds() && !self.warp().own().holds() => {
                Scheme::Socks5
            }
            _ => Scheme::Http,
        };
        Ok(Some(scheme.url(&address)))
    }

    /// Apps in the usual folders, for the picker.
    pub fn installed_apps(&self) -> Vec<InstalledApp> {
        (self.installed)()
    }

    /// The browsers whose cookies can be deleted, on macOS; none elsewhere.
    pub fn cookie_browsers(&self) -> Vec<Browser> {
        if !cfg!(target_os = "macos") {
            return Vec::new();
        }
        browsers::among(&self.installed_apps())
    }

    /// Opens the browser at `path` where its cookies are deleted. One of the
    /// running route's apps that isn't open yet starts through that route:
    /// Opening it here must not put it outside.
    pub fn open_cookie_page(&self, path: &str) -> Result<(), CommandError> {
        let browser = self
            .cookie_browsers()
            .into_iter()
            .find(|browser| browser.path == path && browser.way != Way::Guide)
            .ok_or_else(|| {
                CommandError::new(
                    4,
                    format!("{path} isn't an app Netwend found on this computer"),
                )
            })?;
        let app = Path::new(&browser.path);
        let routed = live_state(&self.paths.state) != EngineState::Stopped
            && self
                .running_apps()?
                .iter()
                .any(|rule| rule.executable == app);
        if routed {
            let launched = self.launch_app(app, false)?;
            if matches!(launched.outcome, Outcome::Failed | Outcome::Missing) {
                return Err(CommandError::new(6, launched.message));
            }
        }
        crate::apps::open(app, browsers::page(browser.way))
            .map_err(|message| CommandError::new(6, message))
    }

    /// Saves which apps are the chosen ones. The profile behind them is made
    /// the first time; its route is set when it starts.
    pub fn set_apps(&self, apps: &[String]) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        let rules = self.app_rules(apps, &config)?;
        let profile = config
            .profiles
            .entry(APPS_PROFILE.to_owned())
            .or_insert_with(|| Profile {
                mode: Mode::Application,
                ..Profile::default()
            });
        if profile.mode != Mode::Application {
            return Err(CommandError::new(
                4,
                format!("A profile named {APPS_PROFILE} already exists"),
            ));
        }
        profile.apps = rules;
        config.save(&self.paths.config)?;
        self.snapshot()
    }

    /// Starts the chosen apps on `route`. When that fails, the profile keeps
    /// the route it had, which may still be running.
    pub fn start_apps(&self, route: Route) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        let profile = config
            .profiles
            .get_mut(APPS_PROFILE)
            .filter(|profile| profile.mode == Mode::Application)
            .ok_or_else(|| CommandError::new(4, "Choose at least one app"))?;
        if profile.route == route {
            return self.start(Some(APPS_PROFILE));
        }
        let before = profile.clone();
        profile.route = route;
        // A profile that came from another route has the strategy that was
        // the default when it was saved.
        profile.strategy = Strategy::default();
        config.save(&self.paths.config)?;
        self.start(Some(APPS_PROFILE)).inspect_err(|_| {
            // Best effort: Why it didn't start is the error to report.
            if let Ok(mut config) = Config::load_or_default(&self.paths.config) {
                config.profiles.insert(APPS_PROFILE.to_owned(), before);
                let _ = config.save(&self.paths.config);
            }
        })
    }

    /// The apps of the running profile that are turned on.
    fn running_apps(&self) -> Result<Vec<AppRule>, CommandError> {
        let EngineState::Running { profile, .. } = live_state(&self.paths.state) else {
            return Err(CommandError::new(3, "Start a profile first"));
        };
        let config = Config::load_or_default(&self.paths.config)?;
        let apps = &config.profile(&profile)?.apps;
        Ok(apps.iter().filter(|app| app.enabled).cloned().collect())
    }

    /// Opens one of the running profile's apps, the one at `executable`,
    /// through its route. With `restart`, an app already open some other way
    /// is quit and opened again.
    pub fn launch_app(&self, executable: &Path, restart: bool) -> Result<Launched, CommandError> {
        let apps = self.running_apps()?;
        let app = apps
            .iter()
            .find(|app| app.executable == executable)
            .ok_or_else(|| CommandError::new(3, "This app isn't one of the chosen apps"))?;
        let url = self.running_proxy()?.ok_or_else(|| {
            CommandError::new(
                6,
                "The profile is running, but nothing listens for its apps",
            )
        })?;
        Ok(crate::apps::launch(
            &app.name,
            &app.executable,
            &url,
            restart,
            self.runs_through_tor(),
        ))
    }

    /// Registers Netwend's built-in WARP client, accepting Cloudflare's
    /// terms. Call only once the user has agreed to them.
    pub fn register_warp(&self) -> CommandResult {
        self.warp()
            .builtin()
            .register()
            .map_err(|message| CommandError::new(6, message))?;
        self.snapshot()
    }

    /// Where Netwend Tunnel goes out, as Settings shows it.
    pub fn tunnel_settings(&self) -> Result<TunnelView, CommandError> {
        let config = Config::load_or_default(&self.paths.config)?;
        let warp = self.warp();
        Ok(TunnelView {
            provider: config.tunnel.provider,
            proxy: config.tunnel.proxy,
            wireguard: warp.own().has_wireguard(),
            wireguard_available: warp.own().wireguard_available(),
        })
    }

    /// Chooses where Netwend Tunnel goes out. `proxy` replaces the kept
    /// proxy when given; `wireguard`, a WireGuard configuration, replaces
    /// the kept one once wireproxy accepts it. A running profile keeps its
    /// way out until it connects again.
    pub fn set_tunnel(
        &self,
        provider: Provider,
        proxy: Option<OwnProxy>,
        wireguard: Option<String>,
    ) -> Result<TunnelView, CommandError> {
        let invalid = |message: String| CommandError::new(4, sentence(&message));
        if let Some(proxy) = &proxy {
            proxy.validate().map_err(invalid)?;
        }
        let warp = self.warp();
        if let Some(text) = wireguard.filter(|text| !text.trim().is_empty()) {
            warp.own().save_wireguard(&text).map_err(invalid)?;
        }
        let mut config = Config::load_or_default(&self.paths.config)?;
        let proxy = proxy.or(config.tunnel.proxy.take());
        match provider {
            Provider::Proxy if proxy.is_none() => {
                return Err(invalid("enter your proxy's server first".into()));
            }
            Provider::Wireguard if !warp.own().has_wireguard() => {
                return Err(invalid("paste your WireGuard configuration first".into()));
            }
            _ => {}
        }
        config.tunnel = TunnelSettings { provider, proxy };
        config.save(&self.paths.config)?;
        self.tunnel_settings()
    }

    /// Forgets the user's WireGuard configuration, and goes back to WARP if
    /// it was the way out.
    pub fn remove_wireguard(&self) -> Result<TunnelView, CommandError> {
        let mut config = Config::load_or_default(&self.paths.config)?;
        if config.tunnel.provider == Provider::Wireguard {
            config.tunnel.provider = Provider::Warp;
            config.save(&self.paths.config)?;
        }
        self.warp()
            .own()
            .remove_wireguard()
            .map_err(|message| CommandError::new(6, message))?;
        self.tunnel_settings()
    }

    /// Netwend's handle on Cloudflare WARP; its undo record lives with the
    /// other state.
    fn warp(&self) -> Warp {
        Warp::new(data_dir(&self.paths))
    }

    /// Whether a profile on WARP, or on Netwend Tunnel for chosen apps, is
    /// recorded as running but no longer holds it.
    /// Starting one always leaves a record of what to put back, so without it
    /// something else (another Netwend, or the CLI) has already put WARP back,
    /// and showing the profile as on would leave no way to connect again.
    fn warp_let_go(&self, config: &Config, state: &EngineState) -> bool {
        let EngineState::Running { profile, .. } = state else {
            return false;
        };
        config
            .profiles
            .get(profile)
            .is_some_and(|profile| match profile.route {
                Route::Warp => true,
                Route::Tunnel | Route::Tor => profile.mode == Mode::Application,
                Route::Direct | Route::NoTunnel => false,
            })
            && !self.warp().has_pending_restore()
    }

    fn dns_settings(&self) -> DnsSettings {
        DnsSettings::new(data_dir(&self.paths))
    }

    /// Where Netwend keeps its state, and the app its settings.
    pub fn data_dir(&self) -> std::path::PathBuf {
        data_dir(&self.paths).to_owned()
    }

    pub fn encrypted_dns(&self) -> EncryptedDns {
        EncryptedDns::new(data_dir(&self.paths))
    }

    pub fn dns_state(&self) -> Result<DnsState, CommandError> {
        Ok(self.dns_settings().state()?)
    }

    /// Sets this computer's DNS servers; an empty list goes back to the
    /// network's own. The first change records what to restore. On Windows,
    /// `encrypt` says whether they are asked over HTTPS.
    pub fn set_dns(&self, servers: &[String], encrypt: bool) -> Result<DnsState, CommandError> {
        let parsed = servers
            .iter()
            .map(|server| {
                server
                    .trim()
                    .parse()
                    .map_err(|_| CommandError::new(4, format!("`{server}` isn't an IP address")))
            })
            .collect::<Result<Vec<std::net::IpAddr>, _>>()?;
        Ok(self.dns_settings().set(&parsed, encrypt)?)
    }

    pub fn restore_dns(&self) -> Result<DnsState, CommandError> {
        Ok(self.dns_settings().restore()?)
    }

    /// Stops the engine and deletes every folder `stored_data` lists. The app
    /// itself isn't touched: It carries on with default settings.
    pub fn remove_data(&self) -> CommandResult {
        if self.dns_settings().restore_pending() {
            // Deleting the record would lose the DNS servers to go back to.
            return Err(CommandError::new(
                3,
                "Restore your DNS servers first, so Netwend can put them back",
            ));
        }
        if let Some(name) = self.dns_settings().waits_for() {
            return Err(CommandError::new(
                3,
                format!(
                    "{name} isn't connected and still has the DNS servers that Netwend set. Connect it, then choose \"Restore\" on the \"DNS\" screen first"
                ),
            ));
        }
        // A route that runs is stopped first, which puts back what it
        // changed. Only what is still left after that keeps the files.
        self.stop()?;
        if self.warp().has_pending_restore() {
            // Deleting the record would lose what there is to go back to.
            return Err(CommandError::new(
                3,
                "Netwend still has settings to put back. Stop the route again first",
            ));
        }
        let mut failures = Vec::new();
        for folder in self.stored_data() {
            let path = PathBuf::from(&folder.path);
            if let Err(error) = fs::remove_dir_all(&path) {
                failures.push(format!("{}: {error}", folder.path));
                continue;
            }
            // On Windows the folders sit inside a `netwend` folder of their own.
            if let Some(parent) = path.parent().filter(|parent| is_netwend_folder(parent)) {
                let _ = fs::remove_dir(parent);
            }
        }
        if let Some(item) = &self.login_item
            && let Err(error) = item.remove()
        {
            failures.push(format!("{}: {error}", item.place()));
        }
        if !failures.is_empty() {
            return Err(CommandError::new(
                3,
                format!("Some files couldn't be removed. {}", failures.join("; ")),
            ));
        }
        let config = Config::load_or_default(&self.paths.config)?;
        Ok(self.view(&config, EngineState::Stopped))
    }

    fn view(&self, config: &Config, engine: EngineState) -> Snapshot {
        let profiles = config
            .profiles
            .iter()
            .map(|(name, profile)| ProfileView {
                name: name.clone(),
                mode: profile.mode,
                route: profile.route,
                apps: profile
                    .apps
                    .iter()
                    .map(|app| AppView {
                        name: app.name.clone(),
                        executable: app.executable.display().to_string(),
                        enabled: app.enabled,
                    })
                    .collect(),
            })
            .collect();
        let warp = self.warp();
        Snapshot {
            engine,
            adapter: ADAPTER,
            profiles,
            warp_installed: warp.installed(),
            warp_builtin: warp.builtin().available(),
            warp_registered: warp.builtin().registered(),
            tor_available: warp.own().tor_available(),
            tunnel_provider: config.tunnel.provider,
            config_path: self.paths.config.display().to_string(),
            config_exists: self.paths.config.exists(),
            state_path: self.paths.state.display().to_string(),
            version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            warnings: lock(&self.warnings).clone(),
            left_over: lock(&self.left_over).clone(),
        }
    }

    /// One enabled rule per app path, named after the app. A path counts
    /// only when it is an app the picker lists, or one a profile in
    /// `config` already carries: Netwend starts what a profile names, so
    /// the window can't name just any program.
    fn app_rules(&self, paths: &[String], config: &Config) -> Result<Vec<AppRule>, CommandError> {
        if paths.is_empty() {
            return Err(CommandError::new(4, "Choose at least one app"));
        }
        // On Windows a program's name also comes from this list, by its
        // Start menu shortcut, such as "Google Chrome" for `chrome.exe`.
        let known = (self.installed)();
        let saved = |path: &str| {
            let mut apps = config.profiles.values().flat_map(|profile| &profile.apps);
            apps.any(|app| app.executable.to_string_lossy().eq_ignore_ascii_case(path))
        };
        let mut rules: Vec<AppRule> = Vec::new();
        for path in paths {
            let listed = known.iter().find(|app| app.path.eq_ignore_ascii_case(path));
            if listed.is_none() && !saved(path) {
                return Err(CommandError::new(
                    4,
                    format!("{path} isn't an app Netwend found on this computer"),
                ));
            }
            // The shortcut's name is the one people know on Windows; on
            // macOS the bundle's own name is.
            let app = listed
                .filter(|_| cfg!(windows))
                .cloned()
                .unwrap_or_else(|| crate::apps::describe(Path::new(path)));
            let executable = PathBuf::from(path);
            if rules.iter().any(|rule| rule.executable == executable) {
                continue;
            }
            rules.push(AppRule {
                name: name_of_its_own(&app.name, &executable, &rules),
                executable,
                enabled: true,
            });
        }
        Ok(rules)
    }
}

/// The lock on `mutex`, also after a thread panicked while holding it: What
/// it guards is still the truth about what runs, and quitting has to reach
/// it to put this computer's settings back.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `name`, or where an app in `rules` already has it, `name` with the
/// folder of `executable` added: A profile names each app once, and two
/// copies of one app are told apart by where they are.
fn name_of_its_own(name: &str, executable: &Path, rules: &[AppRule]) -> String {
    let taken = |name: &str| rules.iter().any(|rule| rule.name == name);
    if !taken(name) {
        return name.to_owned();
    }
    let folder = executable.parent().unwrap_or(Path::new("")).display();
    let placed = format!("{name} ({folder})");
    if !taken(&placed) {
        return placed;
    }
    (2..)
        .map(|number| format!("{placed} {number}"))
        .find(|numbered| !taken(numbered))
        .unwrap_or(placed)
}

/// The folder that holds the state file, and with it WARP's undo record.
fn data_dir(paths: &Paths) -> &Path {
    paths.state.parent().unwrap_or(Path::new("."))
}

/// Whether `path` is, or is inside, a folder named `netwend`.
fn is_netwend_folder(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case("netwend"))
}

/// Total size of the files under `path`. Links are counted, not followed.
fn size_of(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    fs::read_dir(path)
        .map(|entries| entries.flatten().map(|entry| size_of(&entry.path())).sum())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwend_core::store::load_state;
    use std::fs;
    use std::net::TcpStream;

    const CONFIG: &str = r#"
schema_version = 1
active_profile = "default"

[proxy]
listen = "127.0.0.1:0"

[profiles.default]

[profiles.everything]
mode = "global"

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/nonexistent/Discord.app"
"#;

    fn backend(dir: &std::path::Path) -> Backend {
        let config = dir.join("config.toml");
        fs::write(&config, CONFIG).unwrap();
        with_apps(Backend::new(
            Paths::resolve(Some(&config), Some(dir)).unwrap(),
        ))
    }

    /// The apps the tests' computer has, in place of the real ones.
    const APPS: [&str; 4] = [
        "/Applications/Browser.app",
        "/Users/me/Applications/Browser.app",
        "/Applications/Discord.app",
        "/Applications/Slack.app",
    ];

    fn with_apps(mut backend: Backend) -> Backend {
        backend.installed = Box::new(|| {
            let apps = APPS
                .iter()
                .map(|path| crate::apps::describe(Path::new(path)));
            apps.collect()
        });
        backend
    }

    fn proxy_of(snapshot: &Snapshot) -> String {
        match &snapshot.engine {
            EngineState::Running {
                proxy: Some(proxy), ..
            } => proxy.clone(),
            other => panic!("expected a running proxy, got {other:?}"),
        }
    }

    #[test]
    fn fresh_install_is_stopped_with_the_default_profile() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::resolve(Some(&dir.path().join("none.toml")), Some(dir.path())).unwrap();
        let snapshot = Backend::new(paths).snapshot().unwrap();
        assert_eq!(snapshot.engine, EngineState::Stopped);
        assert!(!snapshot.config_exists);
    }

    /// The run record of the user's own way out with no process in it, as a
    /// crash leaves it.
    fn leave_a_tunnel_behind(dir: &std::path::Path) -> PathBuf {
        let record = dir.join("own-tunnel.json");
        fs::write(&record, "{}").unwrap();
        record
    }

    /// A connection whose adapter is out, with a record of the DNS servers it
    /// goes back to.
    fn leave_an_adapter_out(dir: &Path) -> PathBuf {
        let record = dir.join("dns-waiting.json");
        let text = r#"[{"service":"Dock","interface":"{gone}","servers":["192.168.1.1"]}]"#;
        fs::write(&record, text).unwrap();
        record
    }

    #[test]
    fn files_with_dns_servers_to_go_back_to_are_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let record = leave_an_adapter_out(dir.path());
        let error = backend.remove_data().unwrap_err();
        assert!(error.message.starts_with("Dock isn't connected"));
        assert!(record.exists());
    }

    #[test]
    fn an_uninstall_hears_of_dns_servers_that_stay() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        assert!(backend.undo_dns());
        let record = leave_an_adapter_out(dir.path());
        assert!(!backend.undo_dns());
        assert!(record.exists());

        // Nor does a record that can't be read put anything back.
        for name in ["dns-restore.json", "dns-waiting.json"] {
            fs::write(dir.path().join(name), "{").unwrap();
            assert!(!backend.undo_dns());
            fs::remove_file(dir.path().join(name)).unwrap();
        }
        assert!(backend.undo_dns());
    }

    /// Whether another thread, as another process would, finds a start in
    /// progress.
    fn start_in_progress(dir: &Path) -> bool {
        std::thread::scope(|scope| {
            let looking = scope.spawn(|| try_begin_start(dir).unwrap().is_none());
            looking.join().unwrap()
        })
    }

    #[test]
    fn what_a_start_in_progress_has_changed_is_not_taken_for_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let record = leave_a_tunnel_behind(dir.path());

        // As the CLI's start leaves it before its state is saved. The lock
        // is a thread's own, so another one looks on.
        let starting = begin_start(dir.path()).unwrap();
        std::thread::scope(|scope| {
            let looking = scope.spawn(|| backend.snapshot().unwrap().engine);
            assert_eq!(looking.join().unwrap(), EngineState::Stopped);
        });
        assert!(record.exists());

        // No start any more, and still nothing runs: It was a crash.
        drop(starting);
        backend.snapshot().unwrap();
        assert!(!record.exists());
        assert!(!start_in_progress(dir.path()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_cookie_page_opens_only_for_a_browser_that_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut backend = backend(dir.path());
        backend.installed = Box::new(|| {
            ["/Applications/Discord.app", "/Applications/Safari.app"]
                .map(|path| crate::apps::describe(Path::new(path)))
                .to_vec()
        });
        assert_eq!(backend.cookie_browsers().len(), 1);
        for path in ["/Applications/Discord.app", "/Applications/Safari.app"] {
            assert_eq!(backend.open_cookie_page(path).unwrap_err().code, 4);
        }
    }

    #[test]
    fn looking_at_the_state_does_not_bring_a_removed_folder_back() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        backend.remove_data().unwrap();
        backend.snapshot().unwrap();
        assert!(!dir.path().join("netwend").exists());
    }

    #[test]
    fn what_could_not_be_put_back_is_tried_again_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        // A folder where the record belongs can't be removed as a file.
        let record = dir.path().join("own-tunnel.json");
        fs::create_dir(&record).unwrap();
        let first = backend.snapshot().unwrap();
        assert!(first.left_over.is_some());

        // It could be put back now, but the next look doesn't try.
        fs::remove_dir(&record).unwrap();
        leave_a_tunnel_behind(dir.path());
        assert!(backend.snapshot().unwrap().left_over.is_some());
        assert!(record.exists());
        assert!(backend.put_back().unwrap().left_over.is_none());
        assert!(!record.exists());
    }

    #[test]
    fn a_start_lets_go_of_its_mark_whether_it_works_or_not() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.start(Some("everything")).unwrap();
        assert!(!start_in_progress(dir.path()));
        assert!(backend.start(Some("nope")).is_err());
        assert!(!start_in_progress(dir.path()));
        backend.stop().unwrap();
    }

    #[test]
    fn a_warning_stays_in_the_snapshots_until_the_next_start_or_stop() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        assert_eq!(
            serde_json::to_value(backend.snapshot().unwrap()).unwrap()["warnings"],
            serde_json::json!([])
        );

        backend.add_warnings(vec!["The record couldn't be read".into()]);
        // Heard again changes nothing; a poll doesn't use it up.
        backend.add_warnings(vec!["The record couldn't be read".into()]);
        for _ in 0..2 {
            let snapshot = backend.snapshot().unwrap();
            assert_eq!(snapshot.warnings, ["The record couldn't be read"]);
        }
        assert!(
            backend
                .start(Some("everything"))
                .unwrap()
                .warnings
                .is_empty()
        );
        backend.add_warnings(vec!["Another".into()]);
        assert!(backend.stop().unwrap().warnings.is_empty());
    }

    #[test]
    fn a_config_that_cannot_be_read_still_lets_a_crash_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let record = leave_a_tunnel_behind(dir.path());
        assert!(backend.warp().own().holds());
        fs::write(&backend.paths.config, "not = [toml").unwrap();

        // The config is what the window hears about; the record is gone.
        assert_eq!(backend.snapshot().unwrap_err().code, 4);
        assert!(!record.exists());
    }

    #[test]
    fn undoing_stops_even_a_route_that_runs() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let proxy = proxy_of(&backend.start(Some("everything")).unwrap());
        let record = leave_a_tunnel_behind(dir.path());

        // The uninstaller runs a Netwend of its own.
        let other = Paths::resolve(Some(&backend.paths.config), Some(dir.path())).unwrap();
        Backend::new(other).undo();
        assert!(!record.exists());
        assert_eq!(load_state(&backend.paths.state), EngineState::Stopped);

        // The open one follows.
        assert_eq!(backend.snapshot().unwrap().engine, EngineState::Stopped);
        assert_proxy_closed(&proxy);
    }

    #[test]
    fn start_opens_the_proxy_and_stop_closes_it() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());

        let proxy = proxy_of(&backend.start(Some("everything")).unwrap());
        assert!(TcpStream::connect(&proxy).is_ok());
        assert_eq!(proxy_of(&backend.snapshot().unwrap()), proxy);

        assert_eq!(backend.stop().unwrap().engine, EngineState::Stopped);
        assert_proxy_closed(&proxy);
    }

    /// Nothing proxies on `address` any more. Tests run in parallel and may
    /// bind a freed port at once, so a listener there is asked to proxy
    /// rather than counted as ours.
    fn assert_proxy_closed(address: &str) {
        use std::io::{Read, Write};
        if let Ok(mut client) = TcpStream::connect(address) {
            // A socket the other side already reset can refuse even this.
            let _ = client.set_read_timeout(Some(std::time::Duration::from_millis(300)));
            // A target that accepts, so a live proxy would answer 200.
            let target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let request = format!("CONNECT {} HTTP/1.1\r\n\r\n", target.local_addr().unwrap());
            let _ = client.write_all(request.as_bytes());
            let mut start = [0u8; 12];
            let read = client.read(&mut start).unwrap_or(0);
            assert_ne!(
                &start[..read],
                b"HTTP/1.1 200",
                "a proxy still answers on {address}"
            );
        }
    }

    #[test]
    fn a_stop_from_the_cli_closes_the_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let proxy = proxy_of(&backend.start(Some("everything")).unwrap());

        // What `netwend stop` does.
        save_state(&backend.paths.state, &EngineState::Stopped).unwrap();

        assert_eq!(backend.snapshot().unwrap().engine, EngineState::Stopped);
        assert_proxy_closed(&proxy);
    }

    #[test]
    fn quitting_leaves_the_state_file_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.start(Some("everything")).unwrap();
        backend.shut_down().unwrap();
        assert_eq!(live_state(&backend.paths.state), EngineState::Stopped);
    }

    #[test]
    fn errors_carry_the_cli_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());

        let error = backend.start(Some("nope")).unwrap_err();
        assert_eq!(error.code, 5);
        assert_eq!(error.message, "Profile `nope` doesn't exist");

        assert_eq!(backend.snapshot().unwrap().engine, EngineState::Stopped);
    }

    fn apps_of(snapshot: &Snapshot) -> &ProfileView {
        let mut profiles = snapshot.profiles.iter();
        profiles.find(|p| p.name == APPS_PROFILE).unwrap()
    }

    #[test]
    fn two_apps_of_one_name_are_both_kept() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        // The same app chosen twice is one app.
        let chosen = [APPS[0], APPS[1], APPS[0]].map(String::from);
        let snapshot = backend.set_apps(&chosen).unwrap();
        let apps = &apps_of(&snapshot).apps;
        let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Browser", "Browser (/Users/me/Applications)"]);
        // The profile is saved in a form that reads back.
        assert_eq!(
            backend.snapshot().unwrap().profiles.len(),
            snapshot.profiles.len()
        );
    }

    #[test]
    fn the_chosen_apps_are_saved_and_start_on_the_route_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        // Nothing chosen yet.
        assert_eq!(backend.start_apps(Route::Direct).unwrap_err().code, 4);
        assert_eq!(backend.set_apps(&[]).unwrap_err().code, 4);

        backend.set_apps(&[APPS[2].into()]).unwrap();
        let snapshot = backend.set_apps(&[APPS[2].into(), APPS[3].into()]).unwrap();
        let apps = apps_of(&snapshot);
        assert_eq!((apps.mode, apps.route), (Mode::Application, Route::Direct));
        assert_eq!(apps.apps.len(), 2);

        let running = backend.start_apps(Route::Direct).unwrap();
        assert!(matches!(
            &running.engine,
            EngineState::Running { profile, .. } if profile == APPS_PROFILE
        ));

        // A route that can't start leaves the running one, and the saved
        // profile, as they were.
        assert!(backend.start_apps(Route::NoTunnel).is_err());
        let after = backend.snapshot().unwrap();
        assert_eq!(apps_of(&after).route, Route::Direct);
        assert_eq!(after.engine, running.engine);
        backend.stop().unwrap();
    }

    #[test]
    fn a_profile_named_like_the_chosen_apps_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let text = format!("{CONFIG}\n[profiles.apps]\nmode = \"global\"\n");
        fs::write(&backend.paths.config, &text).unwrap();
        assert_eq!(backend.set_apps(&[APPS[2].into()]).unwrap_err().code, 4);
        assert_eq!(backend.start_apps(Route::Direct).unwrap_err().code, 4);
        backend.gather_discord().unwrap();
        assert_eq!(fs::read_to_string(&backend.paths.config).unwrap(), text);
    }

    #[test]
    fn a_running_app_profile_opens_its_apps_through_the_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.start(Some("chat")).unwrap();
        // The app isn't installed in the test, so it is reported, not started.
        let config = Config::load_or_default(&backend.paths.config).unwrap();
        let discord = config.profile("chat").unwrap().apps[0].executable.clone();
        let launched = backend.launch_app(&discord, false).unwrap();
        assert_eq!(launched.name, "Discord");
        // Only an app of the profile is opened.
        let other = backend.launch_app(Path::new("/nonexistent/Other.app"), false);
        assert_eq!(other.unwrap_err().code, 3);
        assert_eq!(
            backend
                .running_proxy()
                .unwrap()
                .map(|url| url.starts_with("http://")),
            Some(true)
        );
    }

    #[test]
    fn an_old_config_gets_a_warp_profile() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.add_warp_profile().unwrap();
        let config = Config::load_or_default(&backend.paths.config).unwrap();
        assert_eq!(config.profile(WARP_PROFILE).unwrap().route, Route::Warp);
        let added = config.profile(NO_TUNNEL_PROFILE).unwrap();
        assert_eq!(added.route, Route::NoTunnel);
        assert_eq!(config.profile(TOR_PROFILE).unwrap().route, Route::Tor);
        // The rest of the file is kept.
        assert!(config.profiles.contains_key("chat"));
    }

    #[test]
    fn stopping_a_profile_whose_apps_are_not_open_leaves_none_behind() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.start(Some("chat")).unwrap();
        backend.stop().unwrap();
        assert!(backend.apps_left_behind().is_empty());
        assert!(backend.restart_apps_left_behind().is_empty());
    }

    #[test]
    fn discord_moves_from_its_own_profile_to_the_chosen_apps() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        // The test config's `chat` profile opens Discord.
        backend.gather_discord().unwrap();
        let snapshot = backend.snapshot().unwrap();
        assert_eq!(apps_of(&snapshot).apps[0].name, "Discord");
        assert!(snapshot.profiles.iter().any(|p| p.name == "chat"));

        // It joins apps that were chosen before, and once is enough.
        backend.set_apps(&[APPS[3].into()]).unwrap();
        backend.gather_discord().unwrap();
        let gathered = fs::read_to_string(&backend.paths.config).unwrap();
        backend.gather_discord().unwrap();
        let snapshot = backend.snapshot().unwrap();
        let apps = &apps_of(&snapshot).apps;
        let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Slack", "Discord"]);
        assert_eq!(fs::read_to_string(&backend.paths.config).unwrap(), gathered);
    }

    /// A backend whose files sit in `<dir>/netwend`, as they do for real.
    fn installed(dir: &Path) -> Backend {
        let home = dir.join("netwend");
        fs::create_dir_all(&home).unwrap();
        let config = home.join("config.toml");
        fs::write(&config, CONFIG).unwrap();
        with_apps(Backend::new(
            Paths::resolve(Some(&config), Some(&home)).unwrap(),
        ))
    }

    #[test]
    fn stored_data_lists_netwend_folders_with_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        fs::create_dir_all(dir.path().join("netwend/logs")).unwrap();
        fs::write(dir.path().join("netwend/logs/data"), [0u8; 1000]).unwrap();

        let stored = backend.stored_data();
        assert_eq!(stored.len(), 1);
        assert!(stored[0].path.ends_with("netwend"));
        assert_eq!(stored[0].bytes, 1000 + CONFIG.len() as u64);
    }

    #[test]
    fn stored_data_never_lists_a_folder_outside_netwend() {
        let dir = tempfile::tempdir().unwrap();
        // The test config sits straight in a temp folder, not in `netwend`.
        assert!(backend(dir.path()).stored_data().is_empty());
    }

    #[test]
    fn remove_data_stops_the_proxy_and_deletes_the_folders() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        let proxy = proxy_of(&backend.start(Some("everything")).unwrap());

        let snapshot = backend.remove_data().unwrap();

        assert_eq!(snapshot.engine, EngineState::Stopped);
        assert!(!snapshot.config_exists);
        assert_proxy_closed(&proxy);
        assert!(!dir.path().join("netwend").exists());
        assert!(dir.path().exists());
        assert!(backend.stored_data().is_empty());
    }

    #[test]
    fn remove_data_takes_the_login_item_away() {
        let dir = tempfile::tempdir().unwrap();
        let mut backend = backend(dir.path());
        let item = LoginItem::at(&dir.path().join("LaunchAgents"), "/netwend".into());
        item.install().unwrap();
        let file = PathBuf::from(item.place());
        backend.login_item = Some(item);
        backend.remove_data().unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn remove_data_stops_a_route_that_holds_a_tunnel_first() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        let proxy = proxy_of(&backend.start(Some("everything")).unwrap());
        // Netwend Tunnel holds a record while it runs. It used to make
        // removing refuse, with a word about WARP's settings.
        leave_a_tunnel_behind(&dir.path().join("netwend"));

        let snapshot = backend.remove_data().unwrap();
        assert_eq!(snapshot.engine, EngineState::Stopped);
        assert_proxy_closed(&proxy);
        assert!(!dir.path().join("netwend").exists());
    }

    #[test]
    fn a_config_with_its_profiles_is_not_written_again() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        // Profiles named like the built-in ones, on other routes.
        let text = format!(
            "# Kept by hand.\n{CONFIG}\n[profiles.warp]\nmode = \"global\"\nroute = \"warp\"\n\n[profiles.tunnel]\nmode = \"global\"\n\n[profiles.tor]\nmode = \"global\"\n\n[profiles.no-tunnel]\nmode = \"global\"\n"
        );
        fs::write(&backend.paths.config, &text).unwrap();
        backend.add_warp_profile().unwrap();
        assert_eq!(fs::read_to_string(&backend.paths.config).unwrap(), text);
    }

    #[test]
    fn only_apps_found_here_or_saved_before_can_be_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let error = backend.set_apps(&["/usr/bin/true".into()]).unwrap_err();
        assert_eq!(error.code, 4);
        assert!(error.message.contains("/usr/bin/true"), "{}", error.message);
        // The test config's `chat` profile carries an app that isn't
        // installed any more: It stays a valid choice.
        let saved = "/nonexistent/Discord.app";
        let snapshot = backend.set_apps(&[saved.into(), APPS[3].into()]).unwrap();
        assert_eq!(apps_of(&snapshot).apps[0].executable, saved);
    }

    #[test]
    fn a_warp_profile_without_its_undo_record_shows_as_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.add_warp_profile().unwrap();
        let running = EngineState::Running {
            profile: WARP_PROFILE.to_owned(),
            mode: Mode::Global,
            proxy: None,
        };
        save_state(&backend.paths.state, &running).unwrap();
        assert_eq!(backend.snapshot().unwrap().engine, EngineState::Stopped);
        assert_eq!(load_state(&backend.paths.state), EngineState::Stopped);
    }

    #[test]
    fn a_warp_profile_with_its_undo_record_stays_running() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.add_warp_profile().unwrap();
        let running = EngineState::Running {
            profile: WARP_PROFILE.to_owned(),
            mode: Mode::Global,
            proxy: None,
        };
        save_state(&backend.paths.state, &running).unwrap();
        fs::write(
            data_dir(&backend.paths).join("warp-restore.json"),
            r#"{"mode":"dot"}"#,
        )
        .unwrap();
        assert_eq!(backend.snapshot().unwrap().engine, running);
    }

    #[test]
    fn remove_data_keeps_a_pending_dns_undo() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        let record = dir.path().join("netwend/dns-restore.json");
        fs::write(&record, r#"{"service":"Wi-Fi","servers":[]}"#).unwrap();
        assert_eq!(backend.remove_data().unwrap_err().code, 3);
        assert!(record.exists());
    }

    #[test]
    fn snapshot_serializes_the_shape_the_window_expects() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let snapshot = backend.start(Some("everything")).unwrap();
        let json = serde_json::to_value(&snapshot).unwrap();

        assert_eq!(json["engine"]["state"], "running");
        assert_eq!(json["engine"]["mode"], "global");
        assert!(json["engine"]["proxy"].is_string());
        assert_eq!(json["adapter"], "proxy");
        assert_eq!(json["platform"], std::env::consts::OS);
        assert_eq!(json["profiles"][0]["name"], "chat");
        assert_eq!(json["profiles"][0]["apps"][0]["enabled"], true);
    }
}
