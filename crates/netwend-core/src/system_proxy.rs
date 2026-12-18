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
//! On Windows the settings are the current user's Internet Settings in the
//! registry, which Windows' own connections, most browsers and many apps
//! follow. Netwend saves `ProxyEnable` and `ProxyServer`, points them at the
//! tunnel, and tells Windows they changed; no administrator is needed.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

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

/// What the current user's Internet Settings had on Windows before Netwend
/// changed them. `server` is `None` when there was no `ProxyServer` at all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWindowsProxy {
    pub enabled: bool,
    pub server: Option<String>,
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
    /// Reads and writes the settings on Windows.
    powershell: PathBuf,
    restore_path: PathBuf,
}

impl SystemProxy {
    pub fn new(data_dir: &Path) -> Self {
        SystemProxy {
            networksetup: PathBuf::from("/usr/sbin/networksetup"),
            route: PathBuf::from("/sbin/route"),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            powershell: PathBuf::from("powershell"),
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        SystemProxy {
            networksetup,
            route,
            osascript: None,
            powershell: PathBuf::from("powershell"),
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    pub fn supported() -> bool {
        cfg!(any(target_os = "macos", windows))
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
        if cfg!(windows) {
            return self.set_windows(proxy);
        }
        if !Self::supported() && self.osascript.is_some() {
            return Err("setting this computer's proxy is not supported on this system".into());
        }
        // A change already in place keeps the original record: that is what
        // goes back.
        let (saved, fresh) = match self.saved() {
            Some(saved) => (saved, false),
            None => {
                let service = self.active_service()?;
                let saved = SavedProxy {
                    web: self.read(&service, "-getwebproxy")?,
                    secure: self.read(&service, "-getsecurewebproxy")?,
                    service,
                };
                self.write_saved(&saved)?;
                (saved, true)
            }
        };
        let service = saved.service.clone();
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
        // The record goes only when this call wrote it and the service still
        // has what it says. An earlier change's record, or one of the two
        // proxies having taken, still needs it to go back.
        if result.is_err() && fresh && self.unchanged(&saved) {
            let _ = fs::remove_file(&self.restore_path);
        }
        result
    }

    /// Whether the service has exactly what `saved` recorded.
    fn unchanged(&self, saved: &SavedProxy) -> bool {
        let matches = |which: &str, setting: &ProxySetting| {
            self.read(&saved.service, which)
                .is_ok_and(|found| same(&found, setting))
        };
        matches("-getwebproxy", &saved.web) && matches("-getsecurewebproxy", &saved.secure)
    }

    /// Puts back what the service had before Netwend changed it. Does
    /// nothing when there is no change of Netwend's.
    pub fn restore(&self) -> Result<(), String> {
        if cfg!(windows) {
            return self.restore_windows();
        }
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
        let output = crate::process::command(osascript)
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

    /// Windows: points the web and secure web proxies at `proxy`, after
    /// saving what was there, unless a change of Netwend's is already in place.
    fn set_windows(&self, proxy: SocketAddr) -> Result<(), String> {
        let mut fresh = None;
        if self.saved_windows().is_none() {
            let saved = self.read_windows()?;
            if let Some(parent) = self.restore_path.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            let text = serde_json::to_string(&saved).expect("saved proxy serializes");
            fs::write(&self.restore_path, text).map_err(|error| error.to_string())?;
            fresh = Some(saved);
        }
        let wanted = SavedWindowsProxy {
            enabled: true,
            server: Some(format!("http={proxy};https={proxy}")),
        };
        let result = self.write_windows(&wanted);
        // The record goes only when this call wrote it and the settings are
        // still what it says; otherwise it is still needed to put them back.
        if result.is_err()
            && let Some(saved) = fresh
            && self.read_windows().is_ok_and(|found| found == saved)
        {
            let _ = fs::remove_file(&self.restore_path);
        }
        result
    }

    /// Windows: puts back what Netwend saved, if anything.
    fn restore_windows(&self) -> Result<(), String> {
        if let Some(saved) = self.saved_windows() {
            self.write_windows(&saved)?;
        }
        let _ = fs::remove_file(&self.restore_path);
        Ok(())
    }

    fn saved_windows(&self) -> Option<SavedWindowsProxy> {
        let text = fs::read_to_string(&self.restore_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn read_windows(&self) -> Result<SavedWindowsProxy, String> {
        let output = self.powershell(WINDOWS_READ)?;
        parse_windows(&output)
            .ok_or_else(|| "cannot read this computer's proxy settings".to_owned())
    }

    /// Writes `wanted`, tells Windows, and reads it back.
    fn write_windows(&self, wanted: &SavedWindowsProxy) -> Result<(), String> {
        self.powershell(&windows_write_script(wanted))?;
        let found = self.read_windows()?;
        if found.enabled == wanted.enabled && (!wanted.enabled || found.server == wanted.server) {
            Ok(())
        } else {
            Err("this computer's proxy settings did not change".into())
        }
    }

    fn powershell(&self, script: &str) -> Result<String, String> {
        let mut command = crate::process::command(&self.powershell);
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ]);
        let output = command
            .output()
            .map_err(|error| format!("cannot run PowerShell: {error}"))?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "changing the proxy settings failed: {}",
                message.trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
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

/// Where Windows keeps the current user's proxy settings.
const WINDOWS_KEY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// Prints the settings as `{"enabled":true,"server":"..."}`.
const WINDOWS_READ: &str = r#"$p = Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings'
[pscustomobject]@{ enabled = [bool]$p.ProxyEnable; server = $p.ProxyServer } | ConvertTo-Json -Compress"#;

/// Tells Windows and the apps that follow it that the settings changed:
/// `INTERNET_OPTION_SETTINGS_CHANGED` (39), then `INTERNET_OPTION_REFRESH` (37).
const WINDOWS_NOTIFY: &str = r#"$sig = '[DllImport("wininet.dll")] public static extern bool InternetSetOption(IntPtr h, int option, IntPtr buffer, int length);'
$wininet = Add-Type -MemberDefinition $sig -Name WinInet -Namespace Netwend -PassThru
$wininet::InternetSetOption([IntPtr]::Zero, 39, [IntPtr]::Zero, 0) | Out-Null
$wininet::InternetSetOption([IntPtr]::Zero, 37, [IntPtr]::Zero, 0) | Out-Null"#;

/// The PowerShell that writes `wanted` and tells Windows.
fn windows_write_script(wanted: &SavedWindowsProxy) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let key = quote(WINDOWS_KEY);
    let server = match &wanted.server {
        Some(server) => format!(
            "Set-ItemProperty -Path {key} -Name ProxyServer -Value {}",
            quote(server)
        ),
        None => format!(
            "Remove-ItemProperty -Path {key} -Name ProxyServer -ErrorAction SilentlyContinue"
        ),
    };
    format!(
        "$ErrorActionPreference = 'Stop'\nSet-ItemProperty -Path {key} -Name ProxyEnable -Value {} -Type DWord\n{server}\n{WINDOWS_NOTIFY}",
        u8::from(wanted.enabled)
    )
}

/// Reads what [`WINDOWS_READ`] prints.
fn parse_windows(output: &str) -> Option<SavedWindowsProxy> {
    serde_json::from_str(output.trim()).ok()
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
    let output = crate::process::command(program)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_settings() {
        assert_eq!(
            parse_windows("{\"enabled\":true,\"server\":\"http=127.0.0.1:8080\"}\r\n"),
            Some(SavedWindowsProxy {
                enabled: true,
                server: Some("http=127.0.0.1:8080".into())
            })
        );
        assert_eq!(
            parse_windows("{\"enabled\":false,\"server\":null}"),
            Some(SavedWindowsProxy {
                enabled: false,
                server: None
            })
        );
        assert_eq!(parse_windows("Get-ItemProperty : access denied"), None);
    }

    #[test]
    fn windows_settings_are_written_and_announced() {
        let on = windows_write_script(&SavedWindowsProxy {
            enabled: true,
            server: Some("http=127.0.0.1:41234;https=127.0.0.1:41234".into()),
        });
        assert!(on.contains("-Name ProxyEnable -Value 1 -Type DWord"));
        assert!(
            on.contains("-Name ProxyServer -Value 'http=127.0.0.1:41234;https=127.0.0.1:41234'")
        );
        assert!(on.contains("InternetSetOption([IntPtr]::Zero, 39"));
        // Nothing there before: the value goes away again.
        let off = windows_write_script(&SavedWindowsProxy {
            enabled: false,
            server: None,
        });
        assert!(off.contains("-Name ProxyEnable -Value 0"));
        assert!(off.contains("Remove-ItemProperty"));
        // A quote in a saved value stays inside its string.
        let quoted = windows_write_script(&SavedWindowsProxy {
            enabled: false,
            server: Some("it's".into()),
        });
        assert!(quoted.contains("'it''s'"));
    }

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
        if refuse {
            fs::write(state.join("refuse"), "").unwrap();
        }
        // `refuse` in the state folder refuses every change, `refuse-secure`
        // only those to the secure web proxy.
        let refuse = r#"[ -e "$s/refuse" ] && exit 0"#;
        let refuse_secure = r#"{ [ -e "$s/refuse" ] || [ -e "$s/refuse-secure" ]; } && exit 0"#;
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
  -setsecurewebproxy) {refuse_secure}; echo "Yes $3 $4" > "$s/secure" ;;
  -setwebproxystate) {refuse}; set -- "$3" $(cat "$s/web"); [ "$1" = on ] && v=Yes || v=No; echo "$v $3 $4" > "$s/web" ;;
  -setsecurewebproxystate) {refuse_secure}; set -- "$3" $(cat "$s/secure"); [ "$1" = on ] && v=Yes || v=No; echo "$v $3 $4" > "$s/secure" ;;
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

    #[cfg(unix)]
    #[test]
    fn a_refused_second_change_keeps_the_first_record() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();

        fs::write(dir.path().join("state/refuse"), "").unwrap();
        assert!(proxy.set("127.0.0.1:41235".parse().unwrap()).is_err());
        assert!(proxy.pending(), "the original settings can still go back");

        fs::remove_file(dir.path().join("state/refuse")).unwrap();
        proxy.restore().unwrap();
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);
    }

    #[cfg(unix)]
    #[test]
    fn a_change_that_half_took_keeps_its_record() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        fs::write(dir.path().join("state/refuse-secure"), "").unwrap();
        assert!(proxy.set("127.0.0.1:41234".parse().unwrap()).is_err());
        assert!(proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);
        assert!(proxy.pending(), "the web proxy still has to go back");

        fs::remove_file(dir.path().join("state/refuse-secure")).unwrap();
        proxy.restore().unwrap();
        assert!(!proxy.pending());
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);
    }
}
