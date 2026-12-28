//! Where Netwend Tunnel goes out. By default through Cloudflare's WARP
//! network, with the built-in client ([`crate::warp_builtin`]). The user can
//! choose their own instead:
//!
//! - a SOCKS5 or HTTP proxy, which Netwend reaches through a local relay
//!   ([`crate::relay`]);
//! - a WireGuard server, which wireproxy (github.com/windtf/wireproxy, ISC)
//!   reaches without installing a network interface. wireproxy runs as a
//!   separate process that serves a SOCKS5 proxy on 127.0.0.1, and the relay
//!   carries connections to it.
//!
//! Either way apps and this computer's proxy settings get an HTTP proxy on
//! 127.0.0.1, as with WARP, and the choice applies to every route that uses
//! Netwend Tunnel.
//!
//! A Tor profile ([`crate::Route::Tor`]) works the same way with Arti
//! (gitlab.torproject.org/tpo/core/arti, MIT or Apache-2.0), the Tor Project's
//! own client, whatever that choice is.
//!
//! The WireGuard configuration holds a private key, so it is kept in Netwend's
//! data folder, readable by the user only. A record of what runs is kept there
//! too, so a restart or the CLI can still stop it.

use std::fmt;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::files;
use crate::process::{self, TOOL_TIMEOUT};
use crate::relay::{self, Relay};
use crate::warp_builtin::{free_port, wait_until_listening};

/// Points Netwend at a wireproxy executable, for development.
pub const WIREPROXY_ENV: &str = "NETWEND_WIREPROXY";

/// Points Netwend at an arti executable, for development.
pub const ARTI_ENV: &str = "NETWEND_ARTI";

/// A proxy answers the first connection at once or not at all.
const PROXY_WAIT: Duration = Duration::ZERO;
/// WireGuard connects on the first packet, so give the handshake time.
const WIREGUARD_WAIT: Duration = Duration::from_secs(20);
/// The first time, Tor downloads its list of servers before it connects.
const TOR_WAIT: Duration = Duration::from_secs(90);
/// How long a way out other than Tor gets to open one connection.
const PATIENCE: Duration = Duration::from_secs(15);
/// Tor builds a new way through three servers for some connections, and
/// tries another when one of them doesn't answer.
const TOR_PATIENCE: Duration = Duration::from_secs(60);

/// What wireproxy's process is called, to tell it from another program
/// that got its process id.
const PROCESS_NAME: &str = "wireproxy";
/// The same for Arti. Its own name is short enough to be part of others, so
/// where the command line can be read, the configuration it runs with counts.
const ARTI_PROCESS: &str = if cfg!(windows) {
    "arti.exe"
} else {
    "arti.toml"
};

/// The way out the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    /// Cloudflare's WARP network.
    #[default]
    Warp,
    /// The user's own SOCKS5 or HTTP proxy.
    Proxy,
    /// The user's own WireGuard server.
    Wireguard,
}

/// The `[tunnel]` section of the config.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelSettings {
    #[serde(default)]
    pub provider: Provider,
    /// Kept when another provider is chosen, so switching back needs no
    /// typing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<OwnProxy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProxyScheme {
    Socks5,
    Http,
}

/// The user's own proxy.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnProxy {
    pub scheme: ProxyScheme,
    /// `host:port`, or `[v6]:port`.
    pub server: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub password: String,
}

impl fmt::Debug for OwnProxy {
    /// Leaves the password out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnProxy")
            .field("scheme", &self.scheme)
            .field("server", &self.server)
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

impl OwnProxy {
    pub fn validate(&self) -> Result<(), String> {
        let (host, port) = self
            .server
            .rsplit_once(':')
            .filter(|(_, port)| !port.contains(']'))
            .ok_or_else(|| {
                format!(
                    "the proxy server `{}` needs a port, as in host:1080",
                    self.server
                )
            })?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() || host.contains(|c: char| c.is_whitespace() || "/@?#".contains(c)) {
            return Err(format!(
                "the proxy server `{}` isn't a host name or address",
                self.server
            ));
        }
        if !matches!(port.parse::<u16>(), Ok(port) if port != 0) {
            return Err(format!(
                "the proxy server `{}` has no valid port",
                self.server
            ));
        }
        if self.username.is_empty() && !self.password.is_empty() {
            return Err("the proxy has a password but no username".into());
        }
        if self.scheme == ProxyScheme::Socks5
            && (self.username.len() > 255 || self.password.len() > 255)
        {
            return Err("SOCKS5 takes a username and password of at most 255 bytes each".into());
        }
        if self.username.contains(':') && self.scheme == ProxyScheme::Http {
            return Err("an HTTP proxy's username can't contain `:`".into());
        }
        Ok(())
    }
}

impl TunnelSettings {
    pub fn is_default(&self) -> bool {
        *self == TunnelSettings::default()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.provider == Provider::Proxy && self.proxy.is_none() {
            return Err("tunnel.provider = \"proxy\" needs a [tunnel.proxy] section".into());
        }
        if let Some(proxy) = &self.proxy {
            proxy
                .validate()
                .map_err(|reason| format!("tunnel.proxy: {reason}"))?;
        }
        Ok(())
    }

    /// The way out a running profile uses.
    pub fn exit(&self) -> Exit {
        match (self.provider, &self.proxy) {
            (Provider::Proxy, Some(proxy)) => Exit::Proxy(proxy.clone()),
            (Provider::Wireguard, _) => Exit::Wireguard,
            _ => Exit::Warp,
        }
    }
}

/// What Netwend Tunnel goes out through while a profile runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Exit {
    #[default]
    Warp,
    Proxy(OwnProxy),
    Wireguard,
    /// The Tor network, for a Tor profile. Never the user's setting.
    Tor,
}

/// The user's own way out, or Tor, while Netwend runs it.
#[derive(Debug)]
pub struct OwnTunnel {
    wireproxy: Option<PathBuf>,
    /// The user's WireGuard configuration.
    wireguard: PathBuf,
    /// wireproxy's own configuration, which reads the user's.
    wireproxy_config: PathBuf,
    run_file: PathBuf,
    log: PathBuf,
    tor: TorFiles,
    running: Mutex<Option<Running>>,
}

/// Arti, and where it keeps its things: all in Netwend's data folder.
#[derive(Debug)]
struct TorFiles {
    exe: Option<PathBuf>,
    config: PathBuf,
    /// What Arti remembers, such as the servers it enters the network by.
    /// Keeping them is safer than choosing new ones each time.
    dir: PathBuf,
    log: PathBuf,
}

#[derive(Debug)]
struct Running {
    exit: Exit,
    relay: Relay,
    /// wireproxy, for WireGuard, or Arti, for Tor: Stopping it also waits for
    /// it, so nothing of it is left behind.
    client: Option<Child>,
}

/// What runs, kept on disk so another Netwend process can stop it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Run {
    /// wireproxy's process, for WireGuard.
    wireproxy: Option<u32>,
    /// Arti's process, for Tor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arti: Option<u32>,
}

impl OwnTunnel {
    pub fn new(data_dir: &Path) -> Self {
        let mut own = Self::with_exe(find_client("wireproxy", WIREPROXY_ENV), data_dir);
        own.tor.exe = find_client("arti", ARTI_ENV);
        own
    }

    pub(crate) fn with_exe(wireproxy: Option<PathBuf>, data_dir: &Path) -> Self {
        OwnTunnel {
            wireproxy,
            wireguard: data_dir.join("wireguard.conf"),
            wireproxy_config: data_dir.join("wireproxy.conf"),
            run_file: data_dir.join("own-tunnel.json"),
            log: data_dir.join("wireproxy.log"),
            tor: TorFiles {
                exe: None,
                config: data_dir.join("arti.toml"),
                dir: data_dir.join("tor"),
                log: data_dir.join("arti.log"),
            },
            running: Mutex::new(None),
        }
    }

    /// Whether this build carries wireproxy, for WireGuard.
    pub fn wireguard_available(&self) -> bool {
        self.wireproxy.is_some()
    }

    /// Whether this build carries Arti, for Tor.
    pub fn tor_available(&self) -> bool {
        self.tor.exe.is_some()
    }

    /// Whether the user has given a WireGuard configuration.
    pub fn has_wireguard(&self) -> bool {
        self.wireguard.is_file()
    }

    /// Checks and keeps the user's WireGuard configuration, readable by the
    /// user only. The one kept before stays if the new one is refused.
    pub fn save_wireguard(&self, text: &str) -> Result<(), String> {
        check_wireguard(text)?;
        let exe = self.wireproxy.as_ref().ok_or(NO_WIREPROXY)?;
        if let Some(dir) = self.wireguard.parent() {
            fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let candidate = self.wireguard.with_extension("conf.new");
        write_private(&candidate, text.as_bytes())?;
        let test_config = self.wireproxy_config.with_extension("conf.test");
        let checked = write_private(&test_config, wireproxy_config(&candidate, 1080).as_bytes())
            .and_then(|()| configtest(exe, &test_config));
        let _ = fs::remove_file(&test_config);
        if let Err(error) = checked {
            let _ = fs::remove_file(&candidate);
            return Err(error);
        }
        fs::rename(&candidate, &self.wireguard).map_err(|error| error.to_string())
    }

    /// Forgets the user's WireGuard configuration.
    pub fn remove_wireguard(&self) -> Result<(), String> {
        match fs::remove_file(&self.wireguard) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    /// Whether Netwend runs the user's way out, or did and hasn't cleaned
    /// up after it yet.
    pub fn holds(&self) -> bool {
        self.run_file.exists() || self.running.lock().unwrap().is_some()
    }

    /// Whether what [`Self::holds`] is about is Tor.
    pub fn holds_tor(&self) -> bool {
        self.read_run().is_some_and(|run| run.arti.is_some())
    }

    fn read_run(&self) -> Option<Run> {
        serde_json::from_slice(&fs::read(&self.run_file).ok()?).ok()
    }

    /// Where the relay listens, while it runs in this process.
    pub fn running(&self) -> Option<SocketAddr> {
        self.running
            .lock()
            .unwrap()
            .as_ref()
            .map(|running| running.relay.address())
    }

    /// Starts `exit`, or finds it running, and waits until a connection goes
    /// through. Returns where its HTTP proxy listens.
    pub fn start(&self, exit: &Exit) -> Result<SocketAddr, String> {
        // A client that has ended carries nothing: It is started again.
        if let Some(running) = self.running.lock().unwrap().as_mut()
            && running.exit == *exit
            && running
                .client
                .as_mut()
                .is_none_or(|client| matches!(client.try_wait(), Ok(None)))
        {
            return Ok(running.relay.address());
        }
        // The new way out is tried before anything stops, so one that doesn't
        // answer leaves the way out that runs as it is.
        let (upstream, mut client) = match exit {
            Exit::Warp => return Err("Cloudflare WARP isn't the user's own tunnel".into()),
            Exit::Proxy(proxy) => {
                relay::probe(proxy, PROXY_WAIT)
                    .map_err(|error| format!("Your proxy didn't answer: {error}"))?;
                (proxy.clone(), None)
            }
            Exit::Wireguard => {
                let (upstream, mut child) = self.start_wireproxy()?;
                if let Err(error) = relay::probe(&upstream, WIREGUARD_WAIT) {
                    let said = self.log_tail();
                    process::stop_child(&mut child);
                    return Err(if said.is_empty() {
                        format!("Your WireGuard server didn't answer: {error}")
                    } else {
                        format!(
                            "Your WireGuard server didn't answer: {error}. wireproxy said: {said}"
                        )
                    });
                }
                (upstream, Some(child))
            }
            Exit::Tor => {
                let (upstream, mut child) = self.start_arti()?;
                if let Err(error) = relay::probe(&upstream, TOR_WAIT) {
                    let said = files::last_line(&self.tor.log);
                    process::stop_child(&mut child);
                    let blocked = "Tor didn't connect. Your network may block it";
                    return Err(if said.is_empty() {
                        format!("{blocked}: {error}")
                    } else {
                        format!("{blocked}: {error}. Arti said: {said}")
                    });
                }
                (upstream, Some(child))
            }
        };
        // Until the record is written `stop` doesn't know of the new
        // client, so each failure up to there stops it by hand.
        if let Err(error) = self.stop() {
            if let Some(child) = client.as_mut() {
                process::stop_child(child);
            }
            return Err(error);
        }
        let pid = client.as_ref().map(Child::id);
        let run = Run {
            wireproxy: pid.filter(|_| *exit == Exit::Wireguard),
            arti: pid.filter(|_| *exit == Exit::Tor),
        };
        let text = serde_json::to_vec(&run).map_err(|error| error.to_string())?;
        if let Err(error) = files::write_private(&self.run_file, &text) {
            if let Some(child) = client.as_mut() {
                process::stop_child(child);
            }
            return Err(format!("can't write {}: {error}", self.run_file.display()));
        }
        let patience = if *exit == Exit::Tor {
            TOR_PATIENCE
        } else {
            PATIENCE
        };
        let relay = match Relay::start(upstream, patience) {
            Ok(relay) => relay,
            Err(error) => {
                if let Some(child) = client.as_mut() {
                    process::stop_child(child);
                }
                let _ = self.stop();
                return Err(format!("can't open Netwend Tunnel's local proxy: {error}"));
            }
        };
        let address = relay.address();
        *self.running.lock().unwrap() = Some(Running {
            exit: exit.clone(),
            relay,
            client,
        });
        Ok(address)
    }

    /// Stops the relay if it runs in this process, and wireproxy or Arti
    /// wherever it was started.
    pub fn stop(&self) -> Result<(), String> {
        let running = self.running.lock().unwrap().take();
        if let Some(mut running) = running
            && let Some(child) = running.client.as_mut()
        {
            process::stop_child(child);
        }
        let run = self.read_run();
        // One that another Netwend process started is found by the record.
        if let Some(pid) = run.and_then(|run| run.wireproxy) {
            process::stop_pid(pid, PROCESS_NAME).map_err(|_| "wireproxy didn't stop".to_owned())?;
        }
        if let Some(pid) = run.and_then(|run| run.arti) {
            process::stop_pid(pid, ARTI_PROCESS).map_err(|_| "Tor didn't stop".to_owned())?;
        }
        match fs::remove_file(&self.run_file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    fn start_wireproxy(&self) -> Result<(OwnProxy, Child), String> {
        let exe = self.wireproxy.as_ref().ok_or(NO_WIREPROXY)?;
        if !self.has_wireguard() {
            return Err(NO_WIREGUARD.into());
        }
        let port = free_port()?;
        write_private(
            &self.wireproxy_config,
            wireproxy_config(&self.wireguard, port).as_bytes(),
        )?;
        // The log names the user's server: for this user only.
        let log = files::create_log(&self.log).map_err(|error| error.to_string())?;
        let log_err = log.try_clone().map_err(|error| error.to_string())?;
        let mut child = crate::process::command(exe)
            .arg("-c")
            .arg(&self.wireproxy_config)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .spawn()
            .map_err(|error| format!("can't run wireproxy: {error}"))?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if let Err(error) = wait_until_listening(address, &mut child) {
            let said = self.log_tail();
            process::stop_child(&mut child);
            return Err(if said.is_empty() {
                error
            } else {
                format!("{error}. wireproxy said: {said}")
            });
        }
        let upstream = OwnProxy {
            scheme: ProxyScheme::Socks5,
            server: address.to_string(),
            username: String::new(),
            password: String::new(),
        };
        Ok((upstream, child))
    }

    /// Starts Arti with a SOCKS5 proxy on 127.0.0.1. It answers before it
    /// has reached the Tor network.
    fn start_arti(&self) -> Result<(OwnProxy, Child), String> {
        let tor = &self.tor;
        let exe = tor.exe.as_ref().ok_or(NO_TOR)?;
        files::create_private_dir(&tor.dir)
            .map_err(|error| format!("can't make {}: {error}", tor.dir.display()))?;
        let port = free_port()?;
        write_private(&tor.config, arti_config(&tor.dir, port).as_bytes())?;
        let log = files::create_log(&tor.log).map_err(|error| error.to_string())?;
        let log_err = log.try_clone().map_err(|error| error.to_string())?;
        let mut child = process::command(exe)
            .arg("proxy")
            .arg("-c")
            .arg(&tor.config)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .spawn()
            .map_err(|error| format!("can't run Arti: {error}"))?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if wait_until_listening(address, &mut child).is_err() {
            let said = files::last_line(&tor.log);
            process::stop_child(&mut child);
            return Err(if said.is_empty() {
                "Tor didn't start".into()
            } else {
                format!("Tor didn't start. Arti said: {said}")
            });
        }
        let upstream = OwnProxy {
            scheme: ProxyScheme::Socks5,
            server: address.to_string(),
            username: String::new(),
            password: String::new(),
        };
        Ok((upstream, child))
    }

    /// The last line wireproxy wrote.
    fn log_tail(&self) -> String {
        files::last_line(&self.log)
    }
}

const NO_TOR: &str = "This build of Netwend has no Tor";
const NO_WIREPROXY: &str = "This build of Netwend can't connect to WireGuard";
const NO_WIREGUARD: &str =
    "Add your WireGuard configuration first: Settings, Netwend Tunnel, WireGuard";

/// A quick look before wireproxy reads it: the parts every client
/// configuration has.
fn check_wireguard(text: &str) -> Result<(), String> {
    let has = |section: &str| {
        text.lines()
            .any(|line| line.trim().eq_ignore_ascii_case(section))
    };
    let has_key = |key: &str| {
        text.lines().any(|line| {
            line.split_once('=')
                .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(key))
        })
    };
    if !has("[Interface]") || !has("[Peer]") {
        return Err("A WireGuard configuration has an [Interface] and a [Peer] section".into());
    }
    for key in ["PrivateKey", "Address", "PublicKey", "Endpoint"] {
        if !has_key(key) {
            return Err(format!("The WireGuard configuration has no {key}"));
        }
    }
    Ok(())
}

/// wireproxy's configuration: the user's WireGuard file, and a SOCKS5 proxy
/// on 127.0.0.1 only.
fn wireproxy_config(wireguard: &Path, port: u16) -> String {
    format!(
        "WGConfig = {}\n\n[Socks5]\nBindAddress = 127.0.0.1:{port}\n",
        wireguard.display()
    )
}

/// Arti's configuration: a SOCKS5 proxy on 127.0.0.1 only, and every file it
/// writes inside `dir`. The rest stays as the Tor Project set it, so this
/// client looks like any other. Its log names no sites.
fn arti_config(dir: &Path, port: u16) -> String {
    // A path as it is: Arti would read `~` and `$` in a plain one.
    let path = |name: &str| {
        let path = dir.join(name).display().to_string();
        format!("{{ literal = {} }}", toml::Value::String(path))
    };
    format!(
        "[proxy]\nsocks_listen = \"127.0.0.1:{port}\"\n\n[logging]\nconsole = \"warn\"\n\n[storage]\ncache_dir = {}\nstate_dir = {}\nport_info_file = {}\n",
        path("cache"),
        path("state"),
        path("port_info.json"),
    )
}

fn configtest(exe: &Path, config: &Path) -> Result<(), String> {
    let mut command = process::command(exe);
    command.arg("-n").arg("-c").arg(config);
    let output = process::run(&mut command, TOOL_TIMEOUT)
        .map_err(|error| format!("can't run wireproxy: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = output.stderr_text() + &output.stdout_text();
    let line = said
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("it gave no reason")
        .trim()
        .to_owned();
    Err(format!("wireproxy can't use this configuration: {line}"))
}

/// Writes a file only the user can read, from the moment it exists.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    files::write_private(path, bytes)
        .map_err(|error| format!("can't write {}: {error}", path.display()))
}

/// The client `name` next to Netwend's own executable, where the app bundle
/// puts it, or the one the environment variable `variable` names. An empty
/// file is a stand-in left by a build without it, and doesn't count.
fn find_client(name: &str, variable: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::var_os(variable)
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(file))),
        )
        .find(|path| fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxy(server: &str) -> OwnProxy {
        OwnProxy {
            scheme: ProxyScheme::Socks5,
            server: server.into(),
            username: String::new(),
            password: String::new(),
        }
    }

    #[test]
    fn a_proxy_needs_a_host_and_port() {
        assert!(proxy("proxy.example.com:1080").validate().is_ok());
        assert!(proxy("[2001:db8::1]:1080").validate().is_ok());
        assert!(proxy("proxy.example.com").validate().is_err());
        assert!(proxy(":1080").validate().is_err());
        assert!(proxy("socks5://host:1080").validate().is_err());
        assert!(proxy("host:0").validate().is_err());
        let mut lonely_password = proxy("host:1080");
        lonely_password.password = "secret".into();
        assert!(lonely_password.validate().is_err());
    }

    #[test]
    fn the_password_stays_out_of_debug_output() {
        let mut with_password = proxy("host:1080");
        with_password.username = "me".into();
        with_password.password = "secret".into();
        assert!(!format!("{with_password:?}").contains("secret"));
    }

    #[test]
    fn the_proxy_choice_needs_a_proxy() {
        let settings = TunnelSettings {
            provider: Provider::Proxy,
            proxy: None,
        };
        assert!(settings.validate().is_err());
        assert_eq!(settings.exit(), Exit::Warp);
        let settings = TunnelSettings {
            provider: Provider::Proxy,
            proxy: Some(proxy("host:1080")),
        };
        assert_eq!(settings.exit(), Exit::Proxy(proxy("host:1080")));
    }

    #[test]
    fn a_wireguard_file_needs_its_parts() {
        let good = "[Interface]\nPrivateKey = a\nAddress = 10.0.0.2/32\n\n[Peer]\nPublicKey = b\nEndpoint = vpn.example.com:51820\n";
        assert!(check_wireguard(good).is_ok());
        assert!(check_wireguard("[Interface]\nPrivateKey = a\n").is_err());
        assert!(check_wireguard(&good.replace("Endpoint", "#Endpoint")).is_err());
    }

    #[test]
    fn wireproxy_listens_on_loopback_only() {
        let config = wireproxy_config(Path::new("/data/wireguard.conf"), 4000);
        assert!(config.contains("WGConfig = /data/wireguard.conf"));
        assert!(config.contains("BindAddress = 127.0.0.1:4000"));
    }

    #[test]
    fn the_own_proxy_starts_and_stops() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::with_exe(None, dir.path());
        // Nothing listens on this port, so the proxy never answers.
        let error = own.start(&Exit::Proxy(proxy("127.0.0.1:9"))).unwrap_err();
        assert!(error.starts_with("Your proxy didn't answer"), "{error}");
        assert!(!own.holds());
        assert!(own.start(&Exit::Wireguard).is_err());
        assert!(!own.holds());
    }

    #[test]
    fn a_wireguard_that_does_not_start_leaves_the_proxy_running() {
        use std::io::{Read, Write};
        // A proxy that says yes to every request.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n");
            }
        });
        let exit = Exit::Proxy(OwnProxy {
            scheme: ProxyScheme::Http,
            ..proxy(&server.to_string())
        });
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::with_exe(None, dir.path());
        let address = own.start(&exit).unwrap();

        // This build has no wireproxy, so WireGuard can't start.
        assert!(own.start(&Exit::Wireguard).is_err());
        assert!(own.holds());
        assert_eq!(own.running(), Some(address));
        assert_eq!(own.start(&exit).unwrap(), address);

        own.stop().unwrap();
        assert!(!own.holds());
    }

    /// Runs a real wireproxy against a WireGuard server. Needs
    /// `NETWEND_WIREPROXY`, `NETWEND_TEST_WIREGUARD` (a client
    /// configuration) and `NETWEND_TUNNEL_PROBE` (a plain HTTP `host:port`
    /// only reachable through the tunnel).
    #[test]
    #[ignore = "needs wireproxy and a WireGuard server"]
    fn wireguard_end_to_end() {
        use std::io::{Read, Write};
        let config = std::env::var("NETWEND_TEST_WIREGUARD").expect("NETWEND_TEST_WIREGUARD");
        let target = std::env::var(crate::relay::PROBE_ENV).expect("NETWEND_TUNNEL_PROBE");
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::new(dir.path());
        assert!(own.wireguard_available(), "set NETWEND_WIREPROXY");
        own.save_wireguard(&fs::read_to_string(config).unwrap())
            .unwrap();
        let address = own.start(&Exit::Wireguard).unwrap();
        assert!(own.holds());
        assert_eq!(
            own.start(&Exit::Wireguard).unwrap(),
            address,
            "found running"
        );

        let mut client = std::net::TcpStream::connect(address).unwrap();
        write!(
            client,
            "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n"
        )
        .unwrap();
        let mut established = [0; 39];
        client.read_exact(&mut established).unwrap();
        assert!(established.starts_with(b"HTTP/1.1 200"));
        write!(
            client,
            "GET / HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        println!("{}", answer.lines().next().unwrap_or_default());
        assert!(answer.starts_with("HTTP/1."));

        own.stop().unwrap();
        assert!(!own.holds());
        assert!(std::net::TcpStream::connect(address).is_err());
    }

    /// A stand-in for wireproxy named `wireproxy`, so `ps` reports it as
    /// one: a SOCKS5 proxy that says yes to every request.
    #[cfg(unix)]
    fn fake_wireproxy(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let script = bin.join("wireproxy");
        fs::write(
            &script,
            r#"#!/bin/sh
[ "$1" = "-n" ] && exit 0
port="$(sed -n 's/^BindAddress = .*://p' "$2")"
echo "listening on $port"
exec python3 -c '
import socket, sys, threading
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(sys.argv[1]))); s.listen()
def serve(c):
    try:
        c.recv(64); c.sendall(b"\x05\x00")
        c.recv(512); c.sendall(b"\x05\x00\x00\x01\x00\x00\x00\x00\x00\x00")
        c.recv(64)
    except Exception: pass
while True:
    c, _ = s.accept(); threading.Thread(target=serve, args=(c,), daemon=True).start()
' "$port" wireproxy
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    /// wireproxy is stopped and waited for by the process that started it,
    /// its log and the record of it are private, and another process finds
    /// it by the record.
    #[cfg(unix)]
    #[test]
    fn wireproxy_starts_privately_and_leaves_nothing_behind() {
        use std::os::unix::fs::PermissionsExt;
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let gone = |pid: u32| {
            let left = crate::process::command("ps")
                .args(["-p", &pid.to_string(), "-o", "pid="])
                .output()
                .unwrap();
            String::from_utf8_lossy(&left.stdout).trim().is_empty()
        };
        let pid_of = |dir: &Path| -> u32 {
            let run: Run =
                serde_json::from_slice(&fs::read(dir.join("own-tunnel.json")).unwrap()).unwrap();
            run.wireproxy.unwrap()
        };
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::with_exe(Some(fake_wireproxy(dir.path())), dir.path());
        own.save_wireguard(
            "[Interface]\nPrivateKey = a\nAddress = 10.0.0.2/32\n[Peer]\nPublicKey = b\nEndpoint = 192.0.2.1:51820\n",
        )
        .unwrap();
        assert_eq!(mode(dir.path().join("wireguard.conf")), 0o600);

        let address = own.start(&Exit::Wireguard).unwrap();
        assert_eq!(own.running(), Some(address));
        assert_eq!(mode(dir.path().join("wireproxy.log")), 0o600);
        assert_eq!(mode(dir.path().join("own-tunnel.json")), 0o600);
        let pid = pid_of(dir.path());
        own.stop().unwrap();
        assert!(!own.holds());
        assert!(gone(pid), "stopped and waited for");

        // Another process, such as the CLI, stops it by the record.
        own.start(&Exit::Wireguard).unwrap();
        let pid = pid_of(dir.path());
        let other = OwnTunnel::with_exe(None, dir.path());
        other.stop().unwrap();
        assert!(!crate::process::is_running_as(pid, PROCESS_NAME));
        own.stop().unwrap();
        assert!(gone(pid));
    }

    /// A client that has ended carries nothing, so the next start runs a
    /// new one.
    #[cfg(unix)]
    #[test]
    fn a_wireproxy_that_ended_is_started_again() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::with_exe(Some(fake_wireproxy(dir.path())), dir.path());
        own.save_wireguard(
            "[Interface]\nPrivateKey = a\nAddress = 10.0.0.2/32\n[Peer]\nPublicKey = b\nEndpoint = 192.0.2.1:51820\n",
        )
        .unwrap();
        let pid = || {
            let run = fs::read(dir.path().join("own-tunnel.json")).unwrap();
            serde_json::from_slice::<Run>(&run).unwrap().wireproxy
        };
        let address = own.start(&Exit::Wireguard).unwrap();
        let first = pid();
        assert_eq!(own.start(&Exit::Wireguard).unwrap(), address);
        assert_eq!(pid(), first, "found running");

        if let Some(running) = own.running.lock().unwrap().as_mut() {
            process::stop_child(running.client.as_mut().unwrap());
        }
        own.start(&Exit::Wireguard).unwrap();
        assert_ne!(pid(), first, "started again");
        own.stop().unwrap();
    }

    #[test]
    fn arti_listens_on_loopback_and_stays_in_its_folder() {
        let dir = Path::new("/data $HOME/~me/tor");
        let config: toml::Table = arti_config(dir, 4000).parse().unwrap();
        assert_eq!(
            config["proxy"]["socks_listen"].as_str(),
            Some("127.0.0.1:4000")
        );
        let storage = config["storage"].as_table().unwrap();
        for file in ["cache_dir", "state_dir", "port_info_file"] {
            let path = storage[file]["literal"].as_str().unwrap();
            assert!(Path::new(path).starts_with(dir), "{path}");
        }
    }

    #[test]
    fn a_build_without_tor_says_so_and_starts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::with_exe(None, dir.path());
        assert!(!own.tor_available());
        assert_eq!(own.start(&Exit::Tor).unwrap_err(), NO_TOR);
        assert!(!own.holds());
    }

    /// Connects to the real Tor network. Needs `NETWEND_ARTI`.
    #[test]
    #[ignore = "needs arti and the network"]
    fn tor_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnTunnel::new(dir.path());
        assert!(own.tor_available(), "set NETWEND_ARTI");
        let address = own.start(&Exit::Tor).unwrap();
        assert_eq!(own.start(&Exit::Tor).unwrap(), address, "found running");

        // The Tor Project's own check of where a request came from.
        let output = crate::process::curl()
            .args(["-sS", "-m", "60", "-x", &format!("http://{address}")])
            .arg("https://check.torproject.org/api/ip")
            .output()
            .unwrap();
        let answer = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(answer.contains("\"IsTor\":true"), "{answer}");

        // Another process stops it by the record.
        let run: Run =
            serde_json::from_slice(&fs::read(dir.path().join("own-tunnel.json")).unwrap()).unwrap();
        let pid = run.arti.unwrap();
        assert!(crate::process::is_running_as(pid, ARTI_PROCESS));
        OwnTunnel::with_exe(None, dir.path()).stop().unwrap();
        assert!(!crate::process::is_running_as(pid, ARTI_PROCESS));
        // What ended is started again, not taken for running.
        let again = own.start(&Exit::Tor).unwrap();
        assert!(std::net::TcpStream::connect(again).is_ok());
        own.stop().unwrap();
        assert!(!own.holds());
        assert!(std::net::TcpStream::connect(again).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_wireguard_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wireguard.conf");
        write_private(&path, b"[Interface]\n").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
