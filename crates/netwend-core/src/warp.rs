//! Cloudflare WARP, driven through its own command-line client, for profiles
//! with `route = "warp"`. For the whole computer, WARP tunnels all traffic,
//! UDP included, so voice and video work too. For chosen apps only, WARP runs
//! as a local proxy that those apps are pointed at; that carries TCP only.
//!
//! WARP's mode and connection are lasting settings of the user's WARP client,
//! so Netwend records what it found before changing them and puts them back on
//! turn-off. The record is a file, so a restart or the CLI can still undo it.
//! Netwend never accepts WARP's terms or registers the client for the user.
//!
//! Without the WARP app, chosen apps can still go through WARP with Netwend's
//! built-in client ([`crate::warp_builtin`]), once the user has registered it.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::files::{self, Lock};
use crate::process;
use crate::system_proxy::SystemProxy;
use crate::tunnel::{Exit, OwnTunnel};
use crate::warp_builtin::Builtin;

/// The mode Netwend asks for: a tunnel for all traffic, DNS over HTTPS.
const MODE: &str = "warp+doh";
/// Modes that already tunnel all traffic; Netwend leaves these as they are.
const TUNNEL_MODES: [&str; 4] = ["warp", "warp+doh", "warp+dot", "tunnel_only"];
/// The mode for chosen apps: WARP as a local proxy, the rest untouched.
const PROXY_MODE: &str = "proxy";
/// Where WARP's proxy listens unless the user moved it.
const DEFAULT_PROXY_PORT: u16 = 40000;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_WAIT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WarpStatus {
    pub installed: bool,
    pub connected: bool,
    /// WARP's own word for its state, such as `Connected` or `Disconnected`.
    pub status: String,
    pub mode: Option<String>,
    /// Netwend turned WARP on and will put the previous mode back.
    pub turned_on_by_netwend: bool,
}

/// What WARP carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// All of this computer's traffic.
    All,
    /// Only apps pointed at WARP's local proxy.
    Apps,
}

/// What Netwend changed, kept on disk so a restart can still undo it.
#[derive(Debug, Serialize, Deserialize)]
struct Restore {
    /// The mode WARP had before Netwend first changed anything; turning off
    /// goes back to it. `None` in records from versions that left a tunnel
    /// mode alone.
    mode: Option<String>,
    /// WARP was already connected, so turning off leaves it connected.
    #[serde(default)]
    was_connected: bool,
}

#[derive(Debug)]
pub struct Warp {
    cli: Option<PathBuf>,
    restore_file: PathBuf,
    /// Netwend's own client, used for chosen apps when the WARP app isn't
    /// installed, and for the whole internet through the system proxy.
    builtin: Builtin,
    /// This computer's proxy settings, pointed at the built-in client while
    /// it carries the whole internet.
    system_proxy: SystemProxy,
    /// The user's own way out, used in place of WARP when they chose one.
    own: OwnTunnel,
    /// Where the lock that guards the records is.
    data_dir: PathBuf,
    /// What the user should hear about what was put back; see
    /// [`Self::take_warnings`].
    warnings: Mutex<Vec<String>>,
}

impl Warp {
    pub fn new(data_dir: &Path) -> Self {
        Self::with_parts(
            find_cli(),
            Builtin::new(data_dir),
            OwnTunnel::new(data_dir),
            data_dir,
        )
    }

    fn with_parts(cli: Option<PathBuf>, builtin: Builtin, own: OwnTunnel, data_dir: &Path) -> Self {
        Warp {
            cli,
            restore_file: data_dir.join("warp-restore.json"),
            builtin,
            system_proxy: SystemProxy::new(data_dir),
            own,
            data_dir: data_dir.to_owned(),
            warnings: Mutex::new(Vec::new()),
        }
    }

    /// What the user should hear about the calls so far, such as a record
    /// of what to put back that couldn't be read. Empties the list.
    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(
            &mut *self
                .warnings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    fn warn(&self, warning: String) {
        self.warnings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(warning);
    }

    /// Keeps the CLI and the app, which share the records of what to put
    /// back, from changing a route at the same time. One thread may take it
    /// again inside itself.
    fn lock(&self) -> Result<Lock, String> {
        files::lock_records(&self.data_dir)
            .map_err(|error| format!("can't lock Netwend's records: {error}"))
    }

    /// Puts this computer's proxy settings back, and keeps what the user
    /// should hear about it.
    fn restore_proxy(&self) -> Result<(), String> {
        if let Some(warning) = self.system_proxy.restore_reporting()? {
            self.warn(warning);
        }
        Ok(())
    }

    /// Whether Cloudflare's WARP app is installed.
    pub fn installed(&self) -> bool {
        self.cli.is_some()
    }

    /// Netwend's built-in client.
    pub fn builtin(&self) -> &Builtin {
        &self.builtin
    }

    /// The user's own way out.
    pub fn own(&self) -> &OwnTunnel {
        &self.own
    }

    // Tests fake warp-cli with a shell script, so they run on Unix only.
    #[cfg(all(test, unix))]
    pub(crate) fn with_cli(cli: PathBuf, data_dir: &Path) -> Self {
        Self::with_parts(
            Some(cli),
            Builtin::with_exe(None, data_dir),
            OwnTunnel::with_exe(None, data_dir),
            data_dir,
        )
    }

    /// Without the WARP app, and with stand-ins for the tools that change
    /// this computer's proxy settings; with `refuse` they change nothing.
    #[cfg(all(test, unix))]
    pub(crate) fn with_stand_ins(data_dir: &Path, refuse: bool) -> Self {
        let mut warp = Self::with_parts(
            None,
            Builtin::with_exe(None, data_dir),
            OwnTunnel::with_exe(None, data_dir),
            data_dir,
        );
        warp.system_proxy = crate::system_proxy::tests::tools(data_dir, refuse);
        warp
    }

    /// Whether Netwend has a change of WARP's to undo, or runs its built-in
    /// client.
    pub fn has_pending_restore(&self) -> bool {
        self.restore_file.exists()
            || self.builtin.holds()
            || self.own.holds()
            || self.system_proxy.pending()
    }

    /// Starts Netwend Tunnel going out through `exit`. The other kind keeps
    /// running until [`Self::stop_other`], so a way out that doesn't
    /// answer leaves the running route as it is. Returns where its HTTP
    /// proxy listens.
    fn start_exit(&self, exit: &Exit) -> Result<SocketAddr, String> {
        if *exit == Exit::Warp {
            self.builtin.start()
        } else {
            self.own.start(exit)
        }
    }

    /// Stops the kind of Netwend Tunnel that `exit` doesn't use.
    fn stop_other(&self, exit: &Exit) -> Result<(), String> {
        if *exit == Exit::Warp {
            self.own.stop()
        } else {
            self.builtin.stop()
        }
    }

    /// What the WARP app carries for Netwend right now, if anything.
    fn app_scope(&self) -> Option<Scope> {
        let cli = self.cli.as_ref()?;
        if !self.restore_file.exists() || !self.app_status(cli).ok()?.connected {
            return None;
        }
        Some(if mode(cli).ok()? == PROXY_MODE {
            Scope::Apps
        } else {
            Scope::All
        })
    }

    /// Runs `start`, which starts Netwend Tunnel, with the WARP app put back
    /// as Netwend found it: The tunnel connects to Cloudflare itself, not
    /// through the app. When `start` fails, the app carries what it carried
    /// before again.
    fn in_place_of_app<T>(&self, start: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let carried = self.app_scope();
        self.restore_app()?;
        let result = start();
        if result.is_err()
            && let Some(scope) = carried
        {
            // Best effort: why the tunnel failed is the error worth reporting.
            let _ = self.turn_on_for(scope);
        }
        result
    }

    /// Runs Netwend Tunnel for chosen apps, which are pointed at it.
    /// What another route changed goes back: the WARP app, and the proxy
    /// settings, in case the whole internet went through Netwend Tunnel
    /// before.
    pub fn turn_on_tunnel_for_apps(&self, exit: &Exit) -> Result<SocketAddr, String> {
        let _lock = self.lock()?;
        self.in_place_of_app(|| {
            let address = self.start_exit(exit)?;
            self.restore_proxy()?;
            self.stop_other(exit)?;
            Ok(address)
        })
    }

    /// Starts Netwend Tunnel and points this computer's proxy settings at
    /// it, so browsers and apps that follow them go through Cloudflare's
    /// WARP network, or through the user's own way out. TCP only. Returns
    /// where the tunnel's proxy listens. The WARP app goes back as Netwend
    /// found it, in case it carried the route before.
    pub fn turn_on_tunnel(&self, exit: &Exit) -> Result<SocketAddr, String> {
        let _lock = self.lock()?;
        self.in_place_of_app(|| {
            // A tunnel that already ran carries another route's apps, and
            // stays when the proxy settings are refused.
            let held = if *exit == Exit::Warp {
                self.builtin.holds()
            } else {
                self.own.holds()
            };
            let address = self.start_exit(exit)?;
            if let Err(error) = self.system_proxy.set(address) {
                // Only the kind this call started goes: The other may be
                // carrying the route that still runs.
                if !held {
                    let _ = if *exit == Exit::Warp {
                        self.builtin.stop()
                    } else {
                        self.own.stop()
                    };
                }
                return Err(error);
            }
            self.stop_other(exit)?;
            Ok(address)
        })
    }

    /// Points this computer's proxy settings at `proxy`, Netwend's own, so
    /// browsers and apps that follow them go through it without a tunnel.
    /// The WARP app goes back as Netwend found it, and Netwend Tunnel stops.
    pub fn turn_on_proxy(&self, proxy: SocketAddr) -> Result<(), String> {
        let _lock = self.lock()?;
        self.in_place_of_app(|| self.system_proxy.set(proxy))?;
        // The route is on: A tunnel that doesn't stop carries nothing any
        // more, which is worth a word but no reason to undo it.
        for stopped in [self.builtin.stop(), self.own.stop()] {
            if let Err(error) = stopped {
                self.warn(error);
            }
        }
        Ok(())
    }

    /// Keeps the whole internet going through the tunnel at `tunnel` when
    /// this computer has moved to another network, whose proxy settings are
    /// its own. Returns whether a network was added. Never asks for an
    /// administrator, so it can run unattended.
    pub fn follow_network(&self, tunnel: SocketAddr) -> Result<bool, String> {
        self.system_proxy.follow(tunnel)
    }

    /// Whether the system proxy points at Netwend: at Netwend Tunnel, or at
    /// Netwend's own proxy.
    pub fn tunnels_everything(&self) -> bool {
        self.system_proxy.pending()
    }

    pub fn status(&self) -> Result<WarpStatus, String> {
        if self.builtin.holds() {
            let connected = self.builtin.running().is_some();
            return Ok(WarpStatus {
                installed: true,
                connected,
                status: if connected {
                    "Connected"
                } else {
                    "Disconnected"
                }
                .into(),
                mode: Some(BUILTIN_MODE.into()),
                turned_on_by_netwend: true,
            });
        }
        let Some(cli) = &self.cli else {
            return Ok(WarpStatus {
                installed: false,
                connected: false,
                status: "Not installed".into(),
                mode: None,
                turned_on_by_netwend: false,
            });
        };
        self.app_status(cli)
    }

    /// What the WARP app itself says, whatever Netwend Tunnel is doing.
    fn app_status(&self, cli: &Path) -> Result<WarpStatus, String> {
        let status = json(cli, &["status"])?;
        let state = status["status"].as_str().unwrap_or("Unknown").to_owned();
        Ok(WarpStatus {
            installed: true,
            connected: state == "Connected",
            status: state,
            mode: mode(cli).ok(),
            turned_on_by_netwend: self.has_pending_restore(),
        })
    }

    /// Switches WARP to a full tunnel and connects, saving what to undo.
    #[cfg(all(test, unix))]
    fn turn_on(&self) -> Result<WarpStatus, String> {
        self.turn_on_for(Scope::All)
    }

    /// Connects WARP for `scope`, saving what to undo the first time. What
    /// carried the route before stops only once WARP has connected. Fails if
    /// WARP hasn't connected within a few seconds, and then puts WARP back
    /// as it was before the call; should that fail too, the record stays, so
    /// `turn_off` can still do it.
    pub fn turn_on_for(&self, scope: Scope) -> Result<WarpStatus, String> {
        let _lock = self.lock()?;
        let Some(cli) = self.cli.as_ref() else {
            if scope == Scope::Apps && self.builtin.available() {
                self.builtin.start()?;
                // Only the chosen apps from here on: The proxy settings go
                // back, in case the whole internet went through the tunnel.
                self.restore_proxy()?;
                self.own.stop()?;
                return self.status();
            }
            return Err(if scope == Scope::All && self.builtin.available() {
                NOT_INSTALLED_FOR_ALL.into()
            } else {
                NOT_INSTALLED.into()
            });
        };
        let current = mode(cli)?;
        let wanted = match scope {
            Scope::All if TUNNEL_MODES.contains(&current.as_str()) => None,
            Scope::All => Some(MODE),
            Scope::Apps if current == PROXY_MODE => None,
            Scope::Apps => Some(PROXY_MODE),
        };
        // Only the WARP app's own record counts: a tunnel that ran before
        // says nothing about what the app had.
        let fresh = !self.restore_file.exists();
        if fresh {
            let restore = Restore {
                mode: Some(current.clone()),
                was_connected: self.app_status(cli)?.connected,
            };
            let text = serde_json::to_vec(&restore).map_err(|error| error.to_string())?;
            files::write_private(&self.restore_file, &text)
                .map_err(|error| format!("can't write {}: {error}", self.restore_file.display()))?;
        }
        let connected = self.connect_app(cli, wanted);
        if connected.is_err() {
            // Best effort: why WARP didn't connect is the error to report.
            if fresh {
                let _ = self.restore_app();
            } else if wanted.is_some() {
                let _ = run(cli, &["mode", &current]);
            }
            return connected;
        }
        // The WARP app carries the route now: Netwend Tunnel, and the proxy
        // settings that pointed at it, go back.
        self.restore_proxy()?;
        self.builtin.stop()?;
        self.own.stop()?;
        connected
    }

    /// Switches the WARP app to `wanted`, if given, connects it and waits
    /// until it says so.
    fn connect_app(&self, cli: &Path, wanted: Option<&str>) -> Result<WarpStatus, String> {
        if let Some(wanted) = wanted {
            run(cli, &["mode", wanted])?;
        }
        run(cli, &["connect"])?;

        let started = Instant::now();
        loop {
            let status = self.app_status(cli)?;
            if status.connected {
                return Ok(status);
            }
            if started.elapsed() >= CONNECT_WAIT {
                return Err(format!(
                    "WARP didn't connect within {} seconds (it says: {}). Check the WARP app",
                    CONNECT_WAIT.as_secs(),
                    status.status
                ));
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    /// Puts WARP back as Netwend found it: disconnected unless it was
    /// connected before, in the mode it had. Does nothing when Netwend has
    /// nothing to undo.
    pub fn turn_off(&self) -> Result<WarpStatus, String> {
        let _lock = self.lock()?;
        // The proxy settings first: pointed at a stopped tunnel, nothing
        // that follows them would connect.
        self.restore_proxy()?;
        self.builtin.stop()?;
        self.own.stop()?;
        self.restore_app()?;
        self.status()
    }

    /// Puts the WARP app back as Netwend found it, if Netwend changed it.
    fn restore_app(&self) -> Result<(), String> {
        let Ok(text) = fs::read(&self.restore_file) else {
            return Ok(());
        };
        let Some(cli) = self.cli.as_ref() else {
            // The built-in client was asked for by name: The WARP app may
            // well be there, so its record stays.
            if builtin_forced() {
                return Err(NOT_INSTALLED.into());
            }
            // The WARP app is gone, and its settings with it: Nothing is
            // left to put back, and a record that stayed would keep every
            // stop from finishing.
            return fs::remove_file(&self.restore_file).map_err(|error| error.to_string());
        };
        let restore: Restore = match serde_json::from_slice(&text) {
            Ok(restore) => restore,
            Err(_) => {
                // What WARP had is lost, but not that Netwend connected
                // it: It is disconnected, its mode stays, the record is
                // kept aside, and the user hears of it.
                run(cli, &["disconnect"])?;
                let aside =
                    files::set_aside(&self.restore_file).map_err(|error| error.to_string())?;
                let lost = "Netwend's record of how WARP was set before couldn't be read. WARP is disconnected; its mode stays as it is, so check it in the WARP app";
                self.warn(match aside {
                    Some(aside) => format!("{lost}. The record is kept as {}", aside.display()),
                    None => lost.to_owned(),
                });
                return Ok(());
            }
        };
        if !restore.was_connected {
            run(cli, &["disconnect"])?;
        }
        if let Some(previous) = restore.mode.filter(|mode| is_mode_name(mode))
            && mode(cli).ok().as_deref() != Some(previous.as_str())
        {
            run(cli, &["mode", &previous])?;
        }
        fs::remove_file(&self.restore_file).map_err(|error| error.to_string())
    }
}

impl Warp {
    /// Where WARP's local proxy listens when it runs for chosen apps. The WARP
    /// app's takes SOCKS5, the built-in client's HTTP.
    pub fn proxy_address(&self) -> SocketAddr {
        if let Some(address) = self.own.running() {
            return address;
        }
        if let Some(address) = self.builtin.running() {
            return address;
        }
        let port = self
            .cli
            .as_ref()
            .and_then(|cli| json(cli, &["settings"]).ok())
            .and_then(|settings| settings["settings"]["proxy_port"].as_u64())
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port != 0)
            .unwrap_or(DEFAULT_PROXY_PORT);
        SocketAddr::from(([127, 0, 0, 1], port))
    }
}

const NOT_INSTALLED: &str =
    "Cloudflare WARP isn't installed. Install it from 1.1.1.1, open it once, and finish its setup";
const NOT_INSTALLED_FOR_ALL: &str = "Netwend Tunnel carries chosen apps only. For the whole \
     computer, install Cloudflare WARP from 1.1.1.1, open it once, and finish its setup";
/// What [`WarpStatus::mode`] says while the built-in client runs.
pub const BUILTIN_MODE: &str = "built-in";

/// A mode name as `warp-cli mode` takes it; anything else is never passed on.
fn is_mode_name(mode: &str) -> bool {
    !mode.is_empty()
        && mode
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '+' || c == '_')
}

fn mode(cli: &Path) -> Result<String, String> {
    let settings = json(cli, &["settings"])?;
    settings["settings"]["operation_mode"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "WARP didn't report its mode".into())
}

fn json(cli: &Path, args: &[&str]) -> Result<serde_json::Value, String> {
    let mut all = vec!["--json"];
    all.extend(args);
    let text = run(cli, &all)?;
    serde_json::from_str(&text)
        .map_err(|_| format!("WARP gave an answer Netwend can't read: {text}"))
}

/// Runs warp-cli and returns what it printed, or why it failed.
fn run(cli: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = process::command(cli);
    command.args(args);
    let output = process::run(&mut command, COMMAND_TIMEOUT).map_err(|error| {
        if error.kind() == std::io::ErrorKind::TimedOut {
            "WARP didn't answer. Check the WARP app".to_owned()
        } else {
            format!("can't run warp-cli: {error}")
        }
    })?;
    let (out, err) = (output.stdout_text(), output.stderr_text());
    if output.status.success() {
        return Ok(out.trim().to_owned());
    }
    let said = [out.trim(), err.trim()].join(" ").trim().to_owned();
    if said.to_lowercase().contains("terms of service")
        || said.to_lowercase().contains("registration")
    {
        return Err("WARP isn't set up yet. Open the WARP app once, accept its terms, and finish its setup, then try again".into());
    }
    Err(if said.is_empty() {
        format!("warp-cli {} failed", args.join(" "))
    } else {
        format!("WARP: {said}")
    })
}

/// Set to `builtin` to use Netwend's built-in WARP client even where the
/// WARP app is installed, for trying it out.
pub const WARP_ENV: &str = "NETWEND_WARP";

fn builtin_forced() -> bool {
    std::env::var_os(WARP_ENV).is_some_and(|value| value == "builtin")
}

fn find_cli() -> Option<PathBuf> {
    if builtin_forced() {
        return None;
    }
    let candidates: Vec<PathBuf> = if cfg!(target_os = "macos") {
        vec![
            "/usr/local/bin/warp-cli".into(),
            "/Applications/Cloudflare WARP.app/Contents/Resources/warp-cli".into(),
        ]
    } else if cfg!(windows) {
        std::env::var_os("ProgramFiles")
            .map(|dir| PathBuf::from(dir).join(r"Cloudflare\Cloudflare WARP\warp-cli.exe"))
            .into_iter()
            .collect()
    } else {
        vec!["/usr/bin/warp-cli".into(), "/usr/local/bin/warp-cli".into()]
    };
    candidates.into_iter().find(|path| path.exists())
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in for warp-cli that keeps its mode and state in files and
    /// logs every call.
    pub(crate) fn fake_cli(dir: &Path, mode: &str) -> PathBuf {
        fs::write(dir.join("mode"), mode).unwrap();
        fs::write(dir.join("state"), "Disconnected").unwrap();
        let script = dir.join("warp-cli");
        let d = dir.display();
        fs::write(
            &script,
            format!(
                r#"#!/bin/sh
echo "$@" >> "{d}/calls"
[ "$1" = "--json" ] && shift
case "$1" in
  status) printf '{{"status":"%s"}}' "$(cat "{d}/state")" ;;
  settings) printf '{{"settings":{{"operation_mode":"%s"}}}}' "$(cat "{d}/mode")" ;;
  mode) printf '%s' "$2" > "{d}/mode"; echo Success ;;
  connect) printf Connected > "{d}/state"; echo Success ;;
  disconnect) printf Disconnected > "{d}/state"; echo Success ;;
  *) echo "unknown" >&2; exit 1 ;;
esac
"#
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(name)).unwrap_or_default()
    }

    #[test]
    fn turning_on_and_off_puts_the_previous_mode_back() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());

        let on = warp.turn_on().unwrap();
        assert!(on.connected);
        assert!(on.turned_on_by_netwend);
        assert_eq!(on.mode.as_deref(), Some("warp+doh"));

        let off = warp.turn_off().unwrap();
        assert!(!off.connected);
        assert!(!off.turned_on_by_netwend);
        assert_eq!(read(dir.path(), "mode"), "dot");
    }

    #[test]
    fn a_tunnel_mode_the_user_chose_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "warp"), dir.path());

        warp.turn_on().unwrap();
        warp.turn_off().unwrap();
        assert_eq!(read(dir.path(), "mode"), "warp");
        assert!(!read(dir.path(), "calls").contains("mode warp+doh"));
    }

    #[test]
    fn turning_on_twice_keeps_the_first_mode_to_restore() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());

        warp.turn_on().unwrap();
        warp.turn_on().unwrap();
        warp.turn_off().unwrap();
        assert_eq!(read(dir.path(), "mode"), "dot");
    }

    #[test]
    fn chosen_apps_get_the_proxy_mode_and_the_old_mode_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "warp"), dir.path());

        let on = warp.turn_on_for(Scope::Apps).unwrap();
        assert!(on.connected);
        assert_eq!(read(dir.path(), "mode"), "proxy");
        assert_eq!(warp.proxy_address().port(), DEFAULT_PROXY_PORT);

        // Moving to the whole computer and off again still ends where it began.
        warp.turn_on_for(Scope::All).unwrap();
        assert_eq!(read(dir.path(), "mode"), "warp+doh");
        warp.turn_off().unwrap();
        assert_eq!(read(dir.path(), "mode"), "warp");
    }

    #[test]
    fn a_tunnel_that_ran_before_does_not_hide_what_the_app_had() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());
        // Netwend Tunnel's record, as the Proxy route leaves it; the process
        // id isn't a running client's.
        let run_file = dir.path().join("warp-builtin.json");
        fs::write(&run_file, r#"{"pid":4000000,"port":9,"http":true}"#).unwrap();
        assert!(warp.has_pending_restore());

        let on = warp.turn_on().unwrap();
        assert_eq!(on.mode.as_deref(), Some("warp+doh"), "the app's own status");
        assert!(!run_file.exists(), "the tunnel stopped");
        assert!(warp.restore_file.exists());

        let off = warp.turn_off().unwrap();
        assert!(!off.connected);
        assert_eq!(read(dir.path(), "mode"), "dot");
    }

    #[test]
    fn a_tunnel_that_does_not_start_leaves_the_app_carrying_the_route() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());
        warp.turn_on().unwrap();

        // No tunnel in this build, so both fail.
        assert!(warp.turn_on_tunnel(&Exit::Warp).is_err());
        assert!(warp.turn_on_tunnel_for_apps(&Exit::Warp).is_err());
        assert_eq!(read(dir.path(), "mode"), "warp+doh");
        assert_eq!(read(dir.path(), "state"), "Connected");

        // The first mode is still the one to go back to.
        warp.turn_off().unwrap();
        assert_eq!(read(dir.path(), "mode"), "dot");
        assert_eq!(read(dir.path(), "state"), "Disconnected");
    }

    #[test]
    fn a_warp_that_does_not_connect_goes_back_and_the_tunnel_stays() {
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_cli(dir.path(), "dot");
        let warp = Warp::with_cli(cli.clone(), dir.path());
        // Netwend Tunnel's record, as a route through it leaves it.
        let run_file = dir.path().join("warp-builtin.json");
        fs::write(&run_file, r#"{"pid":4000000,"port":9,"http":true}"#).unwrap();
        // A WARP that takes the mode but refuses to connect.
        let script = fs::read_to_string(&cli).unwrap();
        fs::write(
            &cli,
            script.replace("\n  connect) ", "\n  connect) exit 1; "),
        )
        .unwrap();

        assert!(warp.turn_on().is_err());
        assert_eq!(read(dir.path(), "mode"), "dot");
        assert!(!warp.restore_file.exists());
        assert!(run_file.exists(), "the tunnel wasn't stopped");
    }

    #[test]
    fn the_tunnel_takes_over_from_the_app_and_puts_it_back() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp {
            cli: Some(fake_cli(dir.path(), "dot")),
            ..with_builtin(dir.path())
        };
        warp.builtin().register().unwrap();
        warp.turn_on().unwrap();

        let address = warp.turn_on_tunnel_for_apps(&Exit::Warp).unwrap();
        assert_eq!(warp.builtin().running(), Some(address));
        assert!(!warp.restore_file.exists());
        assert_eq!(read(dir.path(), "mode"), "dot");
        assert_eq!(read(dir.path(), "state"), "Disconnected");

        // And back: the app connects, then the tunnel stops.
        warp.turn_on().unwrap();
        assert_eq!(warp.builtin().running(), None);
        assert_eq!(read(dir.path(), "state"), "Connected");
        warp.turn_off().unwrap();
        assert_eq!(read(dir.path(), "mode"), "dot");
    }

    #[test]
    fn never_accepts_terms_or_registers() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());
        warp.turn_on().unwrap();
        warp.turn_off().unwrap();
        let calls = read(dir.path(), "calls");
        assert!(!calls.contains("accept-tos"), "{calls}");
        assert!(!calls.contains("registration"), "{calls}");
    }

    #[test]
    fn a_connection_that_was_already_up_stays_up() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());
        fs::write(dir.path().join("state"), "Connected").unwrap();

        warp.turn_on().unwrap();
        let off = warp.turn_off().unwrap();
        assert!(off.connected);
        assert_eq!(read(dir.path(), "mode"), "dot");
        assert!(!read(dir.path(), "calls").contains("disconnect"));
    }

    #[test]
    fn turning_off_without_a_record_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "warp"), dir.path());
        fs::write(dir.path().join("state"), "Connected").unwrap();
        assert!(warp.turn_off().unwrap().connected);
        assert!(!read(dir.path(), "calls").contains("disconnect"));
    }

    #[test]
    fn a_tampered_restore_file_is_never_passed_to_warp() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "warp"), dir.path());
        fs::write(&warp.restore_file, r#"{"mode":"--accept-tos"}"#).unwrap();
        warp.turn_off().unwrap();
        assert!(!read(dir.path(), "calls").contains("accept-tos"));
        assert!(!warp.has_pending_restore());
    }

    /// A record that can't be read: WARP is disconnected, its mode stays,
    /// and the record is kept aside with a word to the user.
    #[test]
    fn an_unreadable_record_is_kept_aside_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "proxy"), dir.path());
        fs::write(dir.path().join("state"), "Connected").unwrap();
        fs::write(&warp.restore_file, "{ not a record").unwrap();

        assert!(!warp.turn_off().unwrap().connected);
        assert_eq!(read(dir.path(), "mode"), "proxy");
        assert!(!warp.has_pending_restore());
        let aside = dir.path().join("warp-restore.json.unreadable");
        assert_eq!(fs::read_to_string(aside).unwrap(), "{ not a record");
        let warnings = warp.take_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("couldn't be read"));
        assert!(warp.take_warnings().is_empty(), "told once");
    }

    /// The CLI and the app share the records: While one changes a route,
    /// the other waits rather than reading a half-made change.
    #[test]
    fn a_change_waits_for_one_in_progress_elsewhere() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_cli(fake_cli(dir.path(), "dot"), dir.path());
        let done = AtomicBool::new(false);
        thread::scope(|scope| {
            let held = warp.lock().unwrap();
            // The same thread may go on, as a change that calls another.
            warp.turn_on().unwrap();
            scope.spawn(|| {
                warp.turn_off().unwrap();
                done.store(true, Ordering::SeqCst);
            });
            thread::sleep(Duration::from_millis(300));
            assert!(!done.load(Ordering::SeqCst), "the other waits");
            drop(held);
        });
        assert!(done.load(Ordering::SeqCst));
        assert_eq!(read(dir.path(), "mode"), "dot");
    }

    #[test]
    fn missing_client_reports_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_parts(
            None,
            Builtin::with_exe(None, dir.path()),
            OwnTunnel::with_exe(None, dir.path()),
            dir.path(),
        );
        assert!(!warp.status().unwrap().installed);
        assert!(warp.turn_on().unwrap_err().contains("isn't installed"));
    }

    #[test]
    fn a_record_left_by_an_uninstalled_warp_does_not_block_turning_off() {
        let dir = tempfile::tempdir().unwrap();
        let warp = Warp::with_parts(
            None,
            Builtin::with_exe(None, dir.path()),
            OwnTunnel::with_exe(None, dir.path()),
            dir.path(),
        );
        fs::write(&warp.restore_file, r#"{"mode":"dot"}"#).unwrap();
        assert!(!warp.turn_off().unwrap().installed);
        assert!(!warp.has_pending_restore());
    }

    fn with_builtin(dir: &Path) -> Warp {
        Warp::with_parts(
            None,
            Builtin::with_exe(Some(crate::warp_builtin::tests::fake_usque(dir)), dir),
            OwnTunnel::with_exe(None, dir),
            dir,
        )
    }

    #[test]
    fn the_builtin_client_carries_chosen_apps_only() {
        let dir = tempfile::tempdir().unwrap();
        let warp = with_builtin(dir.path());
        assert!(warp.turn_on().unwrap_err().contains("chosen apps only"));
        assert!(
            warp.turn_on_for(Scope::Apps)
                .unwrap_err()
                .contains("registration")
        );
        assert!(!warp.has_pending_restore());
    }

    #[test]
    fn the_builtin_client_runs_until_turned_off() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let warp = with_builtin(dir.path());
        warp.builtin().register().unwrap();

        let status = warp.turn_on_for(Scope::Apps).unwrap();
        assert!(status.connected);
        assert_eq!(status.mode.as_deref(), Some(BUILTIN_MODE));
        assert!(warp.has_pending_restore());
        assert_eq!(Some(warp.proxy_address()), warp.builtin().running());

        let status = warp.turn_off().unwrap();
        assert!(!status.installed);
        assert!(!warp.has_pending_restore());
    }
}
