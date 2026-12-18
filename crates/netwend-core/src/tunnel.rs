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
//! Netwend Tunnel. The WireGuard configuration holds a private key, so it is
//! kept in Netwend's data folder, readable by the user only. A record of what
//! runs is kept there too, so a restart or the CLI can still stop it.

use std::fmt;
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::relay::{self, Relay};
use crate::warp_builtin::{free_port, wait_until_listening};

/// Points Netwend at a wireproxy executable, for development.
pub const WIREPROXY_ENV: &str = "NETWEND_WIREPROXY";

/// A proxy answers the first connection at once or not at all.
const PROXY_WAIT: Duration = Duration::ZERO;
/// WireGuard connects on the first packet, so give the handshake time.
const WIREGUARD_WAIT: Duration = Duration::from_secs(20);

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
                "the proxy server `{}` is not a host name or address",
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
            return Err("an HTTP proxy's username cannot contain `:`".into());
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
}

/// The user's own way out, while Netwend runs it.
#[derive(Debug)]
pub struct OwnTunnel {
    wireproxy: Option<PathBuf>,
    /// The user's WireGuard configuration.
    wireguard: PathBuf,
    /// wireproxy's own configuration, which reads the user's.
    wireproxy_config: PathBuf,
    run_file: PathBuf,
    log: PathBuf,
    running: Mutex<Option<Running>>,
}

#[derive(Debug)]
struct Running {
    exit: Exit,
    relay: Relay,
}

/// What runs, kept on disk so another Netwend process can stop it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Run {
    /// wireproxy's process, for WireGuard.
    wireproxy: Option<u32>,
}

impl OwnTunnel {
    pub fn new(data_dir: &Path) -> Self {
        Self::with_exe(find_wireproxy(), data_dir)
    }

    pub(crate) fn with_exe(wireproxy: Option<PathBuf>, data_dir: &Path) -> Self {
        OwnTunnel {
            wireproxy,
            wireguard: data_dir.join("wireguard.conf"),
            wireproxy_config: data_dir.join("wireproxy.conf"),
            run_file: data_dir.join("own-tunnel.json"),
            log: data_dir.join("wireproxy.log"),
            running: Mutex::new(None),
        }
    }

    /// Whether this build carries wireproxy, for WireGuard.
    pub fn wireguard_available(&self) -> bool {
        self.wireproxy.is_some()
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

    /// Whether Netwend runs the user's way out, or did and has not cleaned
    /// up after it yet.
    pub fn holds(&self) -> bool {
        self.run_file.exists() || self.running.lock().unwrap().is_some()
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
        if let Some(running) = self.running.lock().unwrap().as_ref()
            && running.exit == *exit
        {
            return Ok(running.relay.address());
        }
        // The new way out is tried before anything stops, so one that does
        // not answer leaves the way out that runs as it is.
        let (upstream, wireproxy) = match exit {
            Exit::Warp => return Err("Cloudflare WARP is not the user's own tunnel".into()),
            Exit::Proxy(proxy) => {
                relay::probe(proxy, PROXY_WAIT)
                    .map_err(|error| format!("Your proxy did not answer: {error}"))?;
                (proxy.clone(), None)
            }
            Exit::Wireguard => {
                let (upstream, pid) = self.start_wireproxy()?;
                if let Err(error) = relay::probe(&upstream, WIREGUARD_WAIT) {
                    let said = self.log_tail();
                    stop_wireproxy(pid);
                    return Err(if said.is_empty() {
                        format!("Your WireGuard server did not answer: {error}")
                    } else {
                        format!(
                            "Your WireGuard server did not answer: {error}. wireproxy said: {said}"
                        )
                    });
                }
                (upstream, Some(pid))
            }
        };
        // Until the record is written `stop` does not know of the new
        // wireproxy, so each failure up to there stops it by hand.
        if let Err(error) = self.stop() {
            if let Some(pid) = wireproxy {
                stop_wireproxy(pid);
            }
            return Err(error);
        }
        let text = serde_json::to_vec(&Run { wireproxy }).map_err(|error| error.to_string())?;
        if let Err(error) = crate::config::write_atomic(&self.run_file, &text) {
            if let Some(pid) = wireproxy {
                stop_wireproxy(pid);
            }
            return Err(error.to_string());
        }
        let relay = match Relay::start(upstream) {
            Ok(relay) => relay,
            Err(error) => {
                let _ = self.stop();
                return Err(format!("cannot open Netwend Tunnel's local proxy: {error}"));
            }
        };
        let address = relay.address();
        *self.running.lock().unwrap() = Some(Running {
            exit: exit.clone(),
            relay,
        });
        Ok(address)
    }

    /// Stops the relay if it runs in this process, and wireproxy wherever it
    /// was started.
    pub fn stop(&self) -> Result<(), String> {
        drop(self.running.lock().unwrap().take());
        let run: Option<Run> = fs::read(&self.run_file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok());
        if let Some(pid) = run.and_then(|run| run.wireproxy)
            && is_wireproxy(pid)
        {
            kill(pid)?;
        }
        match fs::remove_file(&self.run_file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    fn start_wireproxy(&self) -> Result<(OwnProxy, u32), String> {
        let exe = self.wireproxy.as_ref().ok_or(NO_WIREPROXY)?;
        if !self.has_wireguard() {
            return Err(NO_WIREGUARD.into());
        }
        let port = free_port()?;
        write_private(
            &self.wireproxy_config,
            wireproxy_config(&self.wireguard, port).as_bytes(),
        )?;
        let log = fs::File::create(&self.log).map_err(|error| error.to_string())?;
        let log_err = log.try_clone().map_err(|error| error.to_string())?;
        let mut child = crate::process::command(exe)
            .arg("-c")
            .arg(&self.wireproxy_config)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .spawn()
            .map_err(|error| format!("cannot run wireproxy: {error}"))?;
        let pid = child.id();
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if let Err(error) = wait_until_listening(address, &mut child) {
            let said = self.log_tail();
            if is_wireproxy(pid) {
                let _ = kill(pid);
            }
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
        Ok((upstream, pid))
    }

    /// The last line wireproxy wrote.
    fn log_tail(&self) -> String {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        text.lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

const NO_WIREPROXY: &str = "This build of Netwend cannot connect to WireGuard";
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

fn configtest(exe: &Path, config: &Path) -> Result<(), String> {
    let output = crate::process::command(exe)
        .arg("-n")
        .arg("-c")
        .arg(config)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run wireproxy: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr).to_string()
        + &String::from_utf8_lossy(&output.stdout);
    let line = said
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("it gave no reason")
        .trim()
        .to_owned();
    Err(format!("wireproxy cannot use this configuration: {line}"))
}

/// Writes a file only the user can read, from the moment it exists:
/// through a temporary file next to it, then renamed over it.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let _ = fs::remove_file(&tmp);
    let written = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written.map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The wireproxy next to Netwend's own executable, where the app bundle
/// puts it, or the one `NETWEND_WIREPROXY` names. An empty file is a
/// stand-in left by a build without it, and does not count.
fn find_wireproxy() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "wireproxy.exe"
    } else {
        "wireproxy"
    };
    std::env::var_os(WIREPROXY_ENV)
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(name))),
        )
        .find(|path| fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
}

/// Whether `pid` is a running wireproxy, so a reused process id is never
/// touched.
/// Stops the wireproxy started as `pid`, if that process still is one.
fn stop_wireproxy(pid: u32) {
    if is_wireproxy(pid) {
        let _ = kill(pid);
    }
}

fn is_wireproxy(pid: u32) -> bool {
    let output = if cfg!(windows) {
        crate::process::command("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
    } else {
        crate::process::command("ps")
            .args(["-p", &pid.to_string(), "-o", "command="])
            .output()
    };
    output.is_ok_and(|output| {
        String::from_utf8_lossy(&output.stdout)
            .to_lowercase()
            .contains("wireproxy")
    })
}

fn kill(pid: u32) -> Result<(), String> {
    let mut command = if cfg!(windows) {
        let mut command = crate::process::command("taskkill");
        command.args(["/PID", &pid.to_string(), "/F"]);
        command
    } else {
        let mut command = crate::process::command("kill");
        command.arg(pid.to_string());
        command
    };
    let status = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("cannot stop wireproxy: {error}"))?;
    if !status.success() && is_wireproxy(pid) {
        return Err("wireproxy did not stop".into());
    }
    Ok(())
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
        assert!(error.starts_with("Your proxy did not answer"), "{error}");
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

        // This build has no wireproxy, so WireGuard cannot start.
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
