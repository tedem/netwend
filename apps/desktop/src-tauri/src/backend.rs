//! What the window can ask for. Every call reads the same config and state
//! files the CLI uses, so the two never disagree.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use netwend_core::config::{TUNNEL_PROFILE, WARP_PROFILE, tunnel_profile, warp_profile};
use netwend_core::dns_settings::{DnsSettings, DnsState};
use netwend_core::encrypted_dns::EncryptedDns;
use netwend_core::store::{Paths, live_state, save_state};
use netwend_core::tunnel::{OwnProxy, Provider, TunnelSettings};
use netwend_core::warp::Warp;
use netwend_core::{AppRule, Config, Engine, EngineState, Mode, Profile, ProxyAdapter, Route};

use crate::apps::{InstalledApp, Launched, Scheme};
use crate::login_item::LoginItem;
use serde::Serialize;

/// Where Discord installs on macOS, and the name of the profile Netwend
/// gives it.
const DISCORD_APP: &str = "/Applications/Discord.app";
const DISCORD_PROFILE: &str = "discord";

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
}

/// Everything the window shows, in one message.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    engine: EngineState,
    adapter: &'static str,
    active_profile: String,
    profiles: Vec<ProfileView>,
    /// Whether Cloudflare WARP's client is installed, for WARP profiles.
    warp_installed: bool,
    /// Whether Netwend's built-in WARP client is here, for WARP profiles
    /// with chosen apps when the WARP app isn't installed.
    warp_builtin: bool,
    /// Whether the built-in client has a WARP registration.
    warp_registered: bool,
    /// Where Netwend Tunnel goes out: WARP, or the user's own way.
    tunnel_provider: Provider,
    config_path: String,
    config_exists: bool,
    state_path: String,
    version: &'static str,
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
            message: error.to_string(),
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
        }
    }

    pub fn at_default_locations() -> netwend_core::Result<Self> {
        let mut backend = Backend::new(Paths::resolve(None, None)?);
        // An earlier version opened Discord in a browser window, whose cache
        // the browser kept here on macOS.
        if let Some(dirs) = netwend_core::store::project_dirs() {
            backend.folders.push(dirs.cache_dir().to_owned());
        }
        backend.login_item = LoginItem::for_this_app();
        // A config that can't be read must not keep Netwend from opening, nor
        // the login item from putting settings back: The window says what is
        // wrong with it.
        let _ = backend.add_warp_profile();
        if cfg!(target_os = "macos") {
            let _ = backend.add_discord_profile(Path::new(DISCORD_APP));
        }
        Ok(backend)
    }

    /// Gives Discord a profile of its own, so the Overview's Discord route
    /// works without the user making one. Only when Discord is installed at
    /// `discord` and no profile opens it yet.
    fn add_discord_profile(&self, discord: &Path) -> netwend_core::Result<()> {
        if !discord.is_dir() {
            return Ok(());
        }
        let mut config = Config::load_or_default(&self.paths.config)?;
        let carried = config.profiles.values().any(|profile| {
            profile.mode == Mode::Application
                && profile.apps.iter().any(|app| {
                    app.name.eq_ignore_ascii_case("discord") || app.executable == discord
                })
        });
        if carried || config.profiles.contains_key(DISCORD_PROFILE) {
            return Ok(());
        }
        config.profiles.insert(
            DISCORD_PROFILE.to_owned(),
            Profile {
                mode: Mode::Application,
                route: Route::Warp,
                apps: vec![AppRule {
                    name: "Discord".into(),
                    executable: discord.to_owned(),
                    enabled: true,
                }],
                ..Profile::default()
            },
        );
        config.save(&self.paths.config)
    }

    /// Configs written before WARP or Netwend Tunnel profiles existed get
    /// them, so the Overview can offer them. A config without a file
    /// already has them.
    fn add_warp_profile(&self) -> netwend_core::Result<()> {
        if !self.paths.config.exists() {
            return Ok(());
        }
        let mut config = Config::load_or_default(&self.paths.config)?;
        // A profile for chosen apps on WARP doesn't count: The Overview
        // needs one for the whole computer.
        let has_warp = config.profiles.contains_key(WARP_PROFILE)
            || config
                .profiles
                .values()
                .any(|profile| profile.route == Route::Warp && profile.mode == Mode::Global);
        let has_tunnel = config
            .profiles
            .values()
            .any(|profile| profile.route == Route::Tunnel);
        if !has_warp {
            config
                .profiles
                .insert(WARP_PROFILE.to_owned(), warp_profile());
        }
        if !has_tunnel && !config.profiles.contains_key(TUNNEL_PROFILE) {
            config
                .profiles
                .insert(TUNNEL_PROFILE.to_owned(), tunnel_profile());
        }
        if !has_warp || !has_tunnel {
            config.save(&self.paths.config)?;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> CommandResult {
        // Read the state file only while holding the engine, so a start or
        // stop in progress (the built-in WARP client takes seconds to start)
        // has saved its state first, and isn't mistaken for the CLI's doing.
        let mut engine = self.engine.lock().unwrap();
        let mut on_disk = live_state(&self.paths.state);
        // Netwend stopped without putting the proxy settings back, such as
        // after a crash: they point at a tunnel that is gone. wireproxy, for
        // the user's own WireGuard, may still run too.
        if on_disk == EngineState::Stopped
            && *engine.state() == EngineState::Stopped
            && (self.warp().tunnels_everything() || self.warp().own().holds())
        {
            self.warp()
                .turn_off()
                .map_err(|message| CommandError::new(6, message))?;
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
                engine.stop()?;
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
        let mut engine = self.engine.lock().unwrap();
        let state = engine.start(&config, profile)?.clone();
        save_state(&self.paths.state, &state)?;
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
        // given. Where that is gone they are left behind, except those the
        // new profile opens itself.
        let now = self.running_proxy().ok().flatten();
        let reopened: Vec<PathBuf> = match &state {
            EngineState::Running { profile, .. } => config
                .profile(profile)
                .map(|profile| {
                    let enabled = profile.apps.iter().filter(|app| app.enabled);
                    enabled.map(|app| app.executable.clone()).collect()
                })
                .unwrap_or_default(),
            EngineState::Stopped => Vec::new(),
        };
        *self.left_behind.lock().unwrap() = before
            .into_iter()
            .filter(|(_, path, url)| Some(url) != now.as_ref() && !reopened.contains(path))
            .collect();
        Ok(self.view(&config, state))
    }

    pub fn stop(&self) -> CommandResult {
        let before = self.apps_on_route();
        let mut engine = self.engine.lock().unwrap();
        engine.stop()?;
        save_state(&self.paths.state, &EngineState::Stopped)?;
        drop(engine);
        *self.left_behind.lock().unwrap() = before;
        self.snapshot()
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
        let mut left = self.left_behind.lock().unwrap();
        left.retain(|(_, path, url)| crate::apps::on_route(path, url));
        left.iter().map(|(name, _, _)| name.clone()).collect()
    }

    /// Quits the apps left behind and opens them again with no proxy.
    pub fn restart_apps_directly(&self) -> Vec<Launched> {
        let apps = std::mem::take(&mut *self.left_behind.lock().unwrap());
        crate::apps::restart_direct(&apps)
    }

    /// Called when the app quits: The proxy goes away with the process, so
    /// the state file must not keep claiming it runs.
    pub fn shut_down(&self) {
        let mut engine = self.engine.lock().unwrap();
        if *engine.state() != EngineState::Stopped {
            let _ = engine.stop();
            let _ = save_state(&self.paths.state, &EngineState::Stopped);
        }
    }

    /// Puts back everything Netwend changed, whatever still runs: Netwend is
    /// being uninstalled. An open Netwend sees the stop and follows it.
    pub fn undo(&self) {
        let _ = self.warp().turn_off();
        let _ = save_state(&self.paths.state, &EngineState::Stopped);
        if let Some(item) = &self.login_item {
            let _ = item.remove();
        }
    }

    /// Called every few seconds: while the whole internet goes through
    /// Netwend Tunnel, points the network this computer has moved to at it
    /// too. Holds the engine, so it never crosses a start or a stop.
    /// Returns whether that network refused, such as for want of an
    /// administrator: Its traffic then goes out directly.
    pub fn follow_network(&self) -> bool {
        let engine = self.engine.lock().unwrap();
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
        let on_tunnel = Config::load_or_default(&self.paths.config).is_ok_and(|config| {
            config
                .profile(profile)
                .is_ok_and(|p| p.route == Route::Tunnel)
        });
        if on_tunnel && let Ok(address) = address.parse() {
            // The next call tries a refused network again.
            return warp.follow_network(address).is_err();
        }
        false
    }

    pub fn use_profile(&self, name: &str) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        config.profile(name)?;
        name.clone_into(&mut config.active_profile);
        config.save(&self.paths.config)?;
        self.snapshot()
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
    pub fn check_connection(&self) -> crate::check::ConnectionCheck {
        let proxy = self.running_proxy().ok().flatten();
        crate::check::run(proxy.as_deref(), &self.warp())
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
        crate::apps::installed()
    }

    /// Adds a profile that carries only `apps`, through Netwend's proxy or
    /// through WARP.
    pub fn create_profile(&self, name: &str, route: Route, apps: &[String]) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        let name = name.trim();
        if name.is_empty()
            || name.len() > 32
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(CommandError::new(
                4,
                "Use lowercase letters, digits, and dashes for the name, up to 32",
            ));
        }
        if config.profiles.contains_key(name) {
            return Err(CommandError::new(
                4,
                format!("A profile named {name} already exists"),
            ));
        }
        config.profiles.insert(
            name.to_owned(),
            Profile {
                mode: Mode::Application,
                route,
                apps: app_rules(apps)?,
                ..Profile::default()
            },
        );
        config.validate()?;
        config.save(&self.paths.config)?;
        self.snapshot()
    }

    /// Replaces the apps of a profile made for chosen apps.
    pub fn set_profile_apps(&self, name: &str, apps: &[String]) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        let profile = config.profiles.get_mut(name).ok_or_else(|| {
            CommandError::from(netwend_core::Error::UnknownProfile(name.to_owned()))
        })?;
        if profile.mode != Mode::Application {
            return Err(CommandError::new(
                4,
                format!("{name} carries every app, not a list"),
            ));
        }
        profile.apps = app_rules(apps)?;
        config.validate()?;
        config.save(&self.paths.config)?;
        self.snapshot()
    }

    /// Deletes a profile made for chosen apps. The others are built in.
    pub fn delete_profile(&self, name: &str) -> CommandResult {
        let mut config = Config::load_or_default(&self.paths.config)?;
        if config.profile(name)?.mode != Mode::Application {
            return Err(CommandError::new(
                4,
                format!("{name} is built in and can't be deleted"),
            ));
        }
        if matches!(live_state(&self.paths.state), EngineState::Running { profile, .. } if profile == name)
        {
            return Err(CommandError::new(3, format!("Turn {name} off first")));
        }
        config.profiles.remove(name);
        if config.active_profile == name {
            config.active_profile = netwend_core::config::DEFAULT_PROFILE.to_owned();
        }
        config.save(&self.paths.config)?;
        self.snapshot()
    }

    /// Opens the running profile's apps pointed at its route.
    /// Opens the running profile's apps through its route. With `restart`,
    /// an app already open some other way is quit and opened again.
    pub fn launch_apps(&self, restart: bool) -> Result<Vec<Launched>, CommandError> {
        let EngineState::Running { profile, .. } = live_state(&self.paths.state) else {
            return Err(CommandError::new(3, "Start a profile first"));
        };
        let config = Config::load_or_default(&self.paths.config)?;
        let apps: Vec<(String, PathBuf)> = config
            .profile(&profile)?
            .apps
            .iter()
            .filter(|app| app.enabled)
            .map(|app| (app.name.clone(), app.executable.clone()))
            .collect();
        if apps.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.running_proxy()?.ok_or_else(|| {
            CommandError::new(
                6,
                "The profile is running, but nothing listens for its apps",
            )
        })?;
        Ok(crate::apps::launch_all(&apps, &url, restart))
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

    /// Whether a WARP profile is recorded as running but no longer holds WARP.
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
            .is_some_and(|profile| profile.route == Route::Warp)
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
    /// network's own. The first change records what to restore.
    pub fn set_dns(&self, servers: &[String]) -> Result<DnsState, CommandError> {
        let parsed = servers
            .iter()
            .map(|server| {
                server
                    .trim()
                    .parse()
                    .map_err(|_| CommandError::new(4, format!("`{server}` isn't an IP address")))
            })
            .collect::<Result<Vec<std::net::IpAddr>, _>>()?;
        Ok(self.dns_settings().set(&parsed)?)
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
        if self.warp().has_pending_restore() {
            // Deleting the record would lose the WARP mode to go back to.
            return Err(CommandError::new(
                3,
                "Stop the WARP profile first, so Netwend can put your WARP settings back",
            ));
        }
        if discord_window_open(&self.discord_profile_dir()) {
            return Err(CommandError::new(
                3,
                "Close the Discord window first: it is still using its files",
            ));
        }
        self.stop()?;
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

    /// The browser profile an earlier version opened Discord's web app in.
    fn discord_profile_dir(&self) -> PathBuf {
        data_dir(&self.paths).join("discord-window")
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
            active_profile: config.active_profile.clone(),
            profiles,
            warp_installed: warp.installed(),
            warp_builtin: warp.builtin().available(),
            warp_registered: warp.builtin().registered(),
            tunnel_provider: config.tunnel.provider,
            config_path: self.paths.config.display().to_string(),
            config_exists: self.paths.config.exists(),
            state_path: self.paths.state.display().to_string(),
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

/// One enabled rule per app path, named after the app.
fn app_rules(paths: &[String]) -> Result<Vec<AppRule>, CommandError> {
    if paths.is_empty() {
        return Err(CommandError::new(4, "Choose at least one app"));
    }
    // On Windows a program's name comes from its Start menu shortcut, such
    // as "Google Chrome" for `chrome.exe`.
    let known = if cfg!(windows) {
        crate::apps::installed()
    } else {
        Vec::new()
    };
    let mut rules: Vec<AppRule> = Vec::new();
    for path in paths {
        let app = known
            .iter()
            .find(|app| app.path.eq_ignore_ascii_case(path))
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

/// Whether a browser still has the Discord window's profile open. Chromium
/// marks an open profile with a lock: a link naming the owning process on
/// macOS and Linux, a file it holds open on Windows.
fn discord_window_open(profile_dir: &Path) -> bool {
    if cfg!(windows) {
        let lock = profile_dir.join("lockfile");
        lock.exists() && fs::remove_file(&lock).is_err()
    } else {
        let Ok(target) = fs::read_link(profile_dir.join("SingletonLock")) else {
            return false;
        };
        // The link reads `<host>-<pid>`; a lock left by a crash names a
        // process that is gone.
        let pid = target
            .to_string_lossy()
            .rsplit('-')
            .next()
            .and_then(|pid| pid.parse::<u32>().ok());
        pid.is_some_and(|pid| {
            netwend_core::process::command("kill")
                .args(["-0", &pid.to_string()])
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
    }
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

[profiles.rules]
mode = "rule-based"

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/nonexistent/Discord.app"
"#;

    fn backend(dir: &std::path::Path) -> Backend {
        let config = dir.join("config.toml");
        fs::write(&config, CONFIG).unwrap();
        Backend::new(Paths::resolve(Some(&config), Some(dir)).unwrap())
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
        assert_eq!(snapshot.active_profile, "default");
        assert!(!snapshot.config_exists);
    }

    /// The run record of the user's own way out with no process in it, as a
    /// crash leaves it.
    fn leave_a_tunnel_behind(dir: &std::path::Path) -> PathBuf {
        let record = dir.join("own-tunnel.json");
        fs::write(&record, "{}").unwrap();
        record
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
        backend.shut_down();
        assert_eq!(live_state(&backend.paths.state), EngineState::Stopped);
    }

    #[test]
    fn use_profile_saves_the_choice() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        assert_eq!(backend.use_profile("chat").unwrap().active_profile, "chat");
        assert_eq!(backend.snapshot().unwrap().active_profile, "chat");
    }

    #[test]
    fn errors_carry_the_cli_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());

        let error = backend.start(Some("nope")).unwrap_err();
        assert_eq!(error.code, 5);
        assert_eq!(error.message, "profile `nope` doesn't exist");

        assert_eq!(backend.start(Some("rules")).unwrap_err().code, 8);
        assert_eq!(backend.snapshot().unwrap().engine, EngineState::Stopped);
    }

    #[test]
    fn two_apps_of_one_name_are_both_kept() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let snapshot = backend
            .create_profile(
                "browsers",
                Route::Direct,
                &[
                    "/Applications/Browser.app".into(),
                    "/Users/me/Applications/Browser.app".into(),
                    // The same app chosen twice is one app.
                    "/Applications/Browser.app".into(),
                ],
            )
            .unwrap();
        let profile = snapshot
            .profiles
            .iter()
            .find(|profile| profile.name == "browsers")
            .unwrap();
        let names: Vec<_> = profile.apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Browser", "Browser (/Users/me/Applications)"]);
        // The profile is saved in a form that reads back.
        assert_eq!(
            backend.snapshot().unwrap().profiles.len(),
            snapshot.profiles.len()
        );
    }

    #[test]
    fn a_profile_for_chosen_apps_is_created_edited_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());

        let snapshot = backend
            .create_profile(
                "discord-warp",
                Route::Warp,
                &["/Applications/Discord.app".into()],
            )
            .unwrap();
        let profile = snapshot
            .profiles
            .iter()
            .find(|p| p.name == "discord-warp")
            .unwrap();
        assert_eq!(profile.mode, Mode::Application);
        assert_eq!(profile.route, Route::Warp);
        assert_eq!(profile.apps[0].name, "Discord");

        let edited = backend
            .set_profile_apps(
                "discord-warp",
                &[
                    "/Applications/Discord.app".into(),
                    "/Applications/Slack.app".into(),
                ],
            )
            .unwrap();
        let profile = edited
            .profiles
            .iter()
            .find(|p| p.name == "discord-warp")
            .unwrap();
        assert_eq!(profile.apps.len(), 2);

        assert_eq!(
            backend
                .set_profile_apps("discord-warp", &[])
                .unwrap_err()
                .code,
            4
        );
        assert_eq!(
            backend
                .create_profile("Bad Name", Route::Direct, &["/a.app".into()])
                .unwrap_err()
                .code,
            4
        );
        assert_eq!(
            backend
                .create_profile("discord-warp", Route::Direct, &["/a.app".into()])
                .unwrap_err()
                .code,
            4
        );
        assert_eq!(backend.delete_profile("everything").unwrap_err().code, 4);

        let after = backend.delete_profile("discord-warp").unwrap();
        assert!(after.profiles.iter().all(|p| p.name != "discord-warp"));
    }

    #[test]
    fn a_running_app_profile_opens_its_apps_through_the_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        backend.start(Some("chat")).unwrap();
        // The app isn't installed in the test, so it is reported, not started.
        let launched = backend.launch_apps(false).unwrap();
        assert_eq!(launched.len(), 1);
        assert_eq!(launched[0].name, "Discord");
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
        assert!(backend.restart_apps_directly().is_empty());
    }

    #[test]
    fn discord_gets_a_profile_of_its_own_once() {
        let dir = tempfile::tempdir().unwrap();
        let backend = backend(dir.path());
        let missing = dir.path().join("Nowhere/Discord.app");
        backend.add_discord_profile(&missing).unwrap();
        let config = Config::load_or_default(&backend.paths.config).unwrap();
        assert!(!config.profiles.contains_key(DISCORD_PROFILE));

        // The test config's `chat` profile already opens Discord.
        let discord = dir.path().join("Discord.app");
        fs::create_dir_all(&discord).unwrap();
        backend.add_discord_profile(&discord).unwrap();
        let config = Config::load_or_default(&backend.paths.config).unwrap();
        assert!(!config.profiles.contains_key(DISCORD_PROFILE));

        backend.delete_profile("chat").unwrap();
        backend.add_discord_profile(&discord).unwrap();
        let config = Config::load_or_default(&backend.paths.config).unwrap();
        let profile = config.profile(DISCORD_PROFILE).unwrap();
        assert_eq!(profile.route, Route::Warp);
        assert_eq!(profile.apps[0].executable, discord);
    }

    /// A backend whose files sit in `<dir>/netwend`, as they do for real.
    fn installed(dir: &Path) -> Backend {
        let home = dir.join("netwend");
        fs::create_dir_all(&home).unwrap();
        let config = home.join("config.toml");
        fs::write(&config, CONFIG).unwrap();
        Backend::new(Paths::resolve(Some(&config), Some(&home)).unwrap())
    }

    #[test]
    fn stored_data_lists_netwend_folders_with_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        fs::create_dir_all(dir.path().join("netwend/discord-window")).unwrap();
        fs::write(dir.path().join("netwend/discord-window/data"), [0u8; 1000]).unwrap();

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
    fn remove_data_keeps_a_pending_warp_undo() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        fs::write(
            dir.path().join("netwend/warp-restore.json"),
            r#"{"mode":"dot"}"#,
        )
        .unwrap();
        assert_eq!(backend.remove_data().unwrap_err().code, 3);
        assert!(dir.path().join("netwend/warp-restore.json").exists());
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

    #[cfg(unix)]
    #[test]
    fn remove_data_waits_for_an_open_discord_window() {
        let dir = tempfile::tempdir().unwrap();
        let backend = installed(dir.path());
        let window = dir.path().join("netwend/discord-window");
        fs::create_dir_all(&window).unwrap();
        let lock = window.join("SingletonLock");

        // A lock naming a live process: this test's own.
        std::os::unix::fs::symlink(format!("host-{}", std::process::id()), &lock).unwrap();
        assert_eq!(backend.remove_data().unwrap_err().code, 3);
        assert!(window.exists());

        // A lock left behind by a crash doesn't block.
        fs::remove_file(&lock).unwrap();
        std::os::unix::fs::symlink("host-999999999", &lock).unwrap();
        backend.remove_data().unwrap();
        assert!(!window.exists());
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
        assert_eq!(json["activeProfile"], "default");
        assert_eq!(json["profiles"][0]["name"], "chat");
        assert_eq!(json["profiles"][0]["apps"][0]["enabled"], true);
    }
}
