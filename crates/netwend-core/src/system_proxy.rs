//! Pointing this computer's proxy settings at Netwend Tunnel, and putting
//! them back.
//!
//! On macOS the settings belong to a network service such as Wi-Fi, set
//! with `networksetup`. Netwend changes the web and secure web proxies of
//! the service the default route goes out of, so browsers and apps that
//! follow the system proxy go through the tunnel. Before the change it
//! writes what the service had to `system-proxy-restore.json`, so the
//! original settings come back even after a crash or from the CLI. Changing
//! them may need an administrator; when `networksetup` alone is refused,
//! macOS's own password dialog asks.
//!
//! Only macOS is supported so far.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::dns_settings::{applescript_escape, service_for_device, shell_quote};

const RESTORE_FILE: &str = "system-proxy-restore.json";

/// One of a service's proxies, as `networksetup -getwebproxy` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxySetting {
    pub enabled: bool,
    pub server: String,
    pub port: u16,
}

/// What a network service had before Netwend changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProxy {
    pub service: String,
    pub web: ProxySetting,
    pub secure: ProxySetting,
}

#[derive(Debug, Clone)]
pub struct SystemProxy {
    networksetup: PathBuf,
    route: PathBuf,
    /// For the administrator dialog; `None` never asks.
    osascript: Option<PathBuf>,
    restore_path: PathBuf,
}

impl SystemProxy {
    pub fn new(data_dir: &Path) -> Self {
        SystemProxy {
            networksetup: PathBuf::from("/usr/sbin/networksetup"),
            route: PathBuf::from("/sbin/route"),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        SystemProxy {
            networksetup,
            route,
            osascript: None,
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    pub fn supported() -> bool {
        cfg!(target_os = "macos")
    }

    /// Whether Netwend changed the settings and has not put them back yet.
    pub fn pending(&self) -> bool {
        self.restore_path.exists()
    }

    pub fn saved(&self) -> Option<SavedProxy> {
        let text = fs::read_to_string(&self.restore_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Points the active service's web and secure web proxies at `proxy`.
    pub fn set(&self, proxy: SocketAddr) -> Result<(), String> {
        if !Self::supported() && self.osascript.is_some() {
            return Err("setting this computer's proxy is only supported on macOS so far".into());
        }
        // A change already in place keeps the original record: that is what
        // goes back.
        let service = match self.saved() {
            Some(saved) => saved.service,
            None => {
                let service = self.active_service()?;
                let saved = SavedProxy {
                    web: self.read(&service, "-getwebproxy")?,
                    secure: self.read(&service, "-getsecurewebproxy")?,
                    service: service.clone(),
                };
                self.write_saved(&saved)?;
                service
            }
        };
        let host = proxy.ip().to_string();
        let port = proxy.port().to_string();
        let wanted = ProxySetting {
            enabled: true,
            server: host.clone(),
            port: proxy.port(),
        };
        let commands = vec![
            vec![
                "-setwebproxy".into(),
                service.clone(),
                host.clone(),
                port.clone(),
            ],
            vec!["-setsecurewebproxy".into(), service.clone(), host, port],
        ];
        let result = self.apply(&service, &commands, &wanted, &wanted);
        if result.is_err() {
            // Nothing changed, so there is nothing to put back.
            let _ = fs::remove_file(&self.restore_path);
        }
        result
    }

    /// Puts back what the service had before Netwend changed it. Does
    /// nothing when there is no change of Netwend's.
    pub fn restore(&self) -> Result<(), String> {
        let Some(saved) = self.saved() else {
            let _ = fs::remove_file(&self.restore_path);
            return Ok(());
        };
        let service = &saved.service;
        let mut commands = Vec::new();
        for (setting, set, state) in [
            (&saved.web, "-setwebproxy", "-setwebproxystate"),
            (
                &saved.secure,
                "-setsecurewebproxy",
                "-setsecurewebproxystate",
            ),
        ] {
            // The old server goes back even when it was off, then its state.
            if !setting.server.is_empty() {
                commands.push(vec![
                    set.to_owned(),
                    service.clone(),
                    setting.server.clone(),
                    setting.port.to_string(),
                ]);
            }
            commands.push(vec![
                state.to_owned(),
                service.clone(),
                if setting.enabled { "on" } else { "off" }.to_owned(),
            ]);
        }
        self.apply(service, &commands, &saved.web, &saved.secure)?;
        fs::remove_file(&self.restore_path).map_err(|error| error.to_string())
    }

    /// Runs `commands` and reads the result back. When that didn't take,
    /// asks for an administrator and runs them once more.
    fn apply(
        &self,
        service: &str,
        commands: &[Vec<String>],
        web: &ProxySetting,
        secure: &ProxySetting,
    ) -> Result<(), String> {
        let took = || -> Result<bool, String> {
            Ok(same(&self.read(service, "-getwebproxy")?, web)
                && same(&self.read(service, "-getsecurewebproxy")?, secure))
        };
        for args in commands {
            let _ = run(&self.networksetup, args);
        }
        if took()? {
            return Ok(());
        }
        let Some(osascript) = &self.osascript else {
            return Err(format!("the proxy settings of {service} did not change"));
        };
        let script = commands
            .iter()
            .map(|args| {
                std::iter::once(self.networksetup.display().to_string())
                    .chain(args.iter().cloned())
                    .map(|part| shell_quote(&part))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" && ");
        let script = format!(
            "do shell script \"{}\" with prompt \"Netwend wants to change the proxy settings of {}.\" with administrator privileges",
            applescript_escape(&script),
            applescript_escape(service)
        );
        let output = Command::new(osascript)
            .args(["-e", &script])
            .output()
            .map_err(|error| format!("cannot ask for permission: {error}"))?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(if message.contains("-128") {
                "Cancelled; the proxy settings were not changed".into()
            } else {
                format!("changing the proxy settings failed: {}", message.trim())
            });
        }
        if took()? {
            Ok(())
        } else {
            Err(format!("the proxy settings of {service} did not change"))
        }
    }

    fn read(&self, service: &str, which: &str) -> Result<ProxySetting, String> {
        let output = run(&self.networksetup, &[which.to_owned(), service.to_owned()])?;
        Ok(parse_setting(&output))
    }

    fn write_saved(&self, saved: &SavedProxy) -> Result<(), String> {
        if let Some(parent) = self.restore_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let text = serde_json::to_string(saved).expect("saved proxy serializes");
        fs::write(&self.restore_path, text).map_err(|error| error.to_string())
    }

    /// The service that owns the default route's interface.
    fn active_service(&self) -> Result<String, String> {
        let route = run(&self.route, &["-n".into(), "get".into(), "default".into()])?;
        let device = route
            .lines()
            .find_map(|line| line.trim().strip_prefix("interface:"))
            .map(|device| device.trim().to_owned())
            .ok_or("this computer has no default route")?;
        let order = run(&self.networksetup, &["-listnetworkserviceorder".into()])?;
        service_for_device(&order, &device).ok_or_else(|| {
            format!("no network service uses {device}, the interface of the default route")
        })
    }
}

/// Whether `found` is `wanted`; a proxy that is off matches whatever server
/// it keeps.
fn same(found: &ProxySetting, wanted: &ProxySetting) -> bool {
    found.enabled == wanted.enabled
        && (!wanted.enabled || (found.server == wanted.server && found.port == wanted.port))
}

/// Reads `networksetup -getwebproxy`:
/// `Enabled: Yes`, `Server: 127.0.0.1`, `Port: 8080`, ...
fn parse_setting(output: &str) -> ProxySetting {
    let field = |name: &str| {
        output.lines().find_map(|line| {
            line.trim()
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(':'))
                .map(|value| value.trim().to_owned())
        })
    };
    ProxySetting {
        enabled: field("Enabled").is_some_and(|value| value.eq_ignore_ascii_case("yes")),
        server: field("Server").unwrap_or_default(),
        port: field("Port")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
    }
}

fn run(program: &Path, args: &[String]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_networksetup_output() {
        let on = parse_setting(
            "Enabled: Yes\nServer: 127.0.0.1\nPort: 8080\nAuthenticated Proxy Enabled: 0\n",
        );
        assert_eq!(
            on,
            ProxySetting {
                enabled: true,
                server: "127.0.0.1".into(),
                port: 8080
            }
        );
        let off = parse_setting("Enabled: No\nServer: \nPort: 0\nAuthenticated Proxy Enabled: 0\n");
        assert!(!off.enabled);
        assert!(off.server.is_empty());
    }

    /// Stand-ins for `networksetup` and `route` that keep Wi-Fi's two
    /// proxies in files. With `refuse`, setting them does nothing, like a
    /// user without the right.
    #[cfg(unix)]
    fn tools(dir: &Path, refuse: bool) -> SystemProxy {
        use std::os::unix::fs::PermissionsExt;
        let state = dir.join("state");
        fs::create_dir_all(&state).unwrap();
        for which in ["web", "secure"] {
            fs::write(state.join(which), "No\n\n0\n").unwrap();
        }
        let refuse = if refuse { "exit 0" } else { ":" };
        let networksetup = dir.join("networksetup");
        fs::write(
            &networksetup,
            format!(
                r#"#!/bin/sh
s="{state}"
show() {{ set -- $(cat "$s/$1"); printf 'Enabled: %s\nServer: %s\nPort: %s\n' "$1" "$2" "$3"; }}
case "$1" in
  -listnetworkserviceorder) printf '(1) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n' ;;
  -getwebproxy) show web ;;
  -getsecurewebproxy) show secure ;;
  -setwebproxy) {refuse}; echo "Yes $3 $4" > "$s/web" ;;
  -setsecurewebproxy) {refuse}; echo "Yes $3 $4" > "$s/secure" ;;
  -setwebproxystate) {refuse}; set -- "$3" $(cat "$s/web"); [ "$1" = on ] && v=Yes || v=No; echo "$v $3 $4" > "$s/web" ;;
  -setsecurewebproxystate) {refuse}; set -- "$3" $(cat "$s/secure"); [ "$1" = on ] && v=Yes || v=No; echo "$v $3 $4" > "$s/secure" ;;
esac
"#,
                state = state.display()
            ),
        )
        .unwrap();
        let route = dir.join("route");
        fs::write(&route, "#!/bin/sh\necho '   interface: en0'\n").unwrap();
        for tool in [&networksetup, &route] {
            fs::set_permissions(tool, fs::Permissions::from_mode(0o755)).unwrap();
        }
        SystemProxy::with_tools(networksetup, route, dir)
    }

    #[cfg(unix)]
    #[test]
    fn a_change_is_recorded_and_restore_puts_the_original_back() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        proxy.set(tunnel).unwrap();
        assert!(proxy.pending());
        let web = proxy.read("Wi-Fi", "-getwebproxy").unwrap();
        assert!(web.enabled);
        assert_eq!(web.port, 41234);
        assert!(proxy.read("Wi-Fi", "-getsecurewebproxy").unwrap().enabled);

        // A second change keeps the first record.
        proxy.set("127.0.0.1:41235".parse().unwrap()).unwrap();
        assert!(!proxy.saved().unwrap().web.enabled);

        proxy.restore().unwrap();
        assert!(!proxy.pending());
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);
        assert!(!proxy.read("Wi-Fi", "-getsecurewebproxy").unwrap().enabled);
        // Restoring again changes nothing.
        proxy.restore().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_change_leaves_nothing_to_restore() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), true);
        assert!(proxy.set("127.0.0.1:41234".parse().unwrap()).is_err());
        assert!(!proxy.pending());
    }
}
