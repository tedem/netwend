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
//! registry, which Windows's own connections, most browsers, and many apps
//! follow. Netwend saves `ProxyEnable` and `ProxyServer`, points them at the
//! tunnel, and tells Windows they changed; no administrator is needed.
//!
//! On Linux the settings are the desktop's; `desktop_proxy` has the ones
//! Netwend knows.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::admin::{self, AdminError};
use crate::desktop_proxy::{DesktopProxy, Saved};
use crate::files::{self, Lock};
use crate::netservice::{self, Tools};
use crate::process::{self, TOOL_TIMEOUT};

const RESTORE_FILE: &str = "system-proxy-restore.json";
/// The address Netwend Tunnel's proxy listens on, as the settings show it.
const TUNNEL_HOST: &str = "127.0.0.1";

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

/// The record once Netwend has changed more than one service.
#[derive(Debug, Serialize, Deserialize)]
struct SavedServices {
    services: Vec<SavedProxy>,
}

/// What a Linux desktop had before Netwend changed it.
#[derive(Debug, Serialize, Deserialize)]
struct SavedDesktop {
    desktop: Vec<Saved>,
}

#[derive(Debug, Clone)]
pub struct SystemProxy {
    tools: Tools,
    /// The desktop's settings; on Linux only, in place of `tools`.
    desktop: Option<DesktopProxy>,
    /// For the administrator dialog; `None` never asks.
    osascript: Option<PathBuf>,
    restore_path: PathBuf,
    /// Where the lock that guards the record is.
    data_dir: PathBuf,
}

impl SystemProxy {
    pub fn new(data_dir: &Path) -> Self {
        SystemProxy {
            tools: Tools::system(),
            desktop: cfg!(target_os = "linux").then(DesktopProxy::system),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            restore_path: data_dir.join(RESTORE_FILE),
            data_dir: data_dir.to_owned(),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        SystemProxy {
            tools: Tools::stand_ins(networksetup, route),
            desktop: None,
            osascript: None,
            restore_path: data_dir.join(RESTORE_FILE),
            data_dir: data_dir.to_owned(),
        }
    }

    pub fn supported() -> bool {
        cfg!(any(target_os = "macos", target_os = "linux", windows))
    }

    /// Whether Netwend changed the settings and hasn't put them back yet.
    pub fn pending(&self) -> bool {
        self.restore_path.exists()
    }

    /// The services Netwend changed, each with what it had before.
    pub fn saved(&self) -> Vec<SavedProxy> {
        let Ok(text) = fs::read_to_string(&self.restore_path) else {
            return Vec::new();
        };
        // One service is kept as versions that knew only one wrote it.
        serde_json::from_str::<SavedServices>(&text)
            .map(|saved| saved.services)
            .or_else(|_| serde_json::from_str::<SavedProxy>(&text).map(|saved| vec![saved]))
            .unwrap_or_default()
    }

    /// Points the active service's web and secure web proxies at `proxy`,
    /// and with it every service Netwend changed before and hasn't put
    /// back.
    pub fn set(&self, proxy: SocketAddr) -> Result<(), String> {
        // From reading the record to writing it nothing else may change
        // it: The CLI and the app share it.
        let _lock = self.lock()?;
        if cfg!(windows) {
            return self.set_windows(proxy);
        }
        if let Some(desktop) = &self.desktop {
            return self.set_desktop(desktop, proxy);
        }
        if !Self::supported() && self.osascript.is_some() {
            return Err("setting this computer's proxy isn't supported on this system".into());
        }
        // A change already in place keeps the original record: that is what
        // goes back.
        let mut saved = self.saved();
        let fresh = saved.is_empty();
        let active = match self.tools.active_service() {
            Ok(service) => Some(service),
            Err(error) if fresh => return Err(error),
            // No network right now: the services changed before still count.
            Err(_) => None,
        };
        if let Some(service) = &active {
            self.refuse_automatic(service)?;
        }
        if let Some(service) = &active
            && !saved.iter().any(|saved| saved.service == *service)
        {
            saved.push(self.read_service(service)?);
            self.write_saved(&saved)?;
        }
        // The tunnel may listen somewhere new. Only the active service has
        // to follow: another may be gone, or may need an administrator.
        for other in &saved {
            if Some(&other.service) != active.as_ref() {
                let _ = self.point(&other.service, proxy, false);
            }
        }
        let Some(service) = active else {
            return Ok(());
        };
        let result = self.point(&service, proxy, true);
        // The record goes only when this call wrote it and the service still
        // has what it says. An earlier change's record, or one of the two
        // proxies having taken, still needs it to go back.
        if result.is_err() && fresh && self.unchanged(&saved[0]) {
            let _ = fs::remove_file(&self.restore_path);
        }
        result
    }

    /// Points the service the default route uses now at `proxy`, when
    /// Netwend's change is in place and that service isn't part of it yet:
    /// the computer moved to another network, such as from Wi-Fi to a cable.
    /// Never asks for an administrator. Returns whether a service was added.
    pub fn follow(&self, proxy: SocketAddr) -> Result<bool, String> {
        // The settings of Windows and of a Linux desktop hold for every network.
        if cfg!(windows) || self.desktop.is_some() || !self.pending() {
            return Ok(false);
        }
        // This runs every few seconds, so it never waits for a change in
        // progress, which may be showing a password dialog: The next round
        // comes soon. Under the lock the record is looked at afresh, since
        // a stop may just have put everything back.
        let Some(_lock) = files::try_lock_records(&self.data_dir).map_err(|e| e.to_string())?
        else {
            return Ok(false);
        };
        let mut saved = self.saved();
        let Ok(service) = self.tools.active_service() else {
            return Ok(false);
        };
        if saved.is_empty() || saved.iter().any(|saved| saved.service == service) {
            return Ok(false);
        }
        self.refuse_automatic(&service)?;
        saved.push(self.read_service(&service)?);
        self.write_saved(&saved)?;
        let result = self.point(&service, proxy, false);
        if result.is_err()
            && let Some(added) = saved.pop()
            && self.unchanged(&added)
        {
            // Nothing changed, so the next call tries again.
            self.write_saved(&saved)?;
        }
        result.map(|()| true)
    }

    /// An error when `service` takes its proxy from a configuration file
    /// (PAC): macOS asks that file first, so the web proxies Netwend sets
    /// would be passed over and the route would carry nothing. The file is
    /// the user's own setting, so it is theirs to turn off.
    fn refuse_automatic(&self, service: &str) -> Result<(), String> {
        let output = run(
            &self.tools.networksetup,
            &["-getautoproxyurl".into(), service.to_owned()],
        )?;
        if parse_setting(&output).enabled {
            return Err(format!(
                "{service} uses an automatic proxy configuration, which comes before Netwend's proxy. Turn it off in System Settings, under Network, to use this route"
            ));
        }
        Ok(())
    }

    /// What `service` has now, to put back later. An error when a proxy that
    /// is on asks for a password: macOS keeps the password to itself, and
    /// setting another server turns the sign-in off, so that proxy couldn't
    /// go back as it was.
    fn read_service(&self, service: &str) -> Result<SavedProxy, String> {
        let read = |which: &str| {
            let output = run(
                &self.tools.networksetup,
                &[which.to_owned(), service.to_owned()],
            )?;
            let setting = parse_setting(&output);
            if setting.enabled && signs_in(&output) {
                return Err(format!(
                    "{service} uses a proxy with a username and password, which Netwend couldn't put back as it was. To use this route, turn that proxy off in System Settings, under Network; you may have to enter its password again later"
                ));
            }
            Ok(setting)
        };
        Ok(SavedProxy {
            web: read("-getwebproxy")?,
            secure: read("-getsecurewebproxy")?,
            service: service.to_owned(),
        })
    }

    /// Points `service`'s web and secure web proxies at `proxy`.
    fn point(&self, service: &str, proxy: SocketAddr, ask: bool) -> Result<(), String> {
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
                service.to_owned(),
                host.clone(),
                port.clone(),
            ],
            vec!["-setsecurewebproxy".into(), service.to_owned(), host, port],
        ];
        self.apply(service, &commands, &wanted, &wanted, ask)
    }

    /// Whether the service has exactly what `saved` recorded.
    fn unchanged(&self, saved: &SavedProxy) -> bool {
        let matches = |which: &str, setting: &ProxySetting| {
            self.read(&saved.service, which)
                .is_ok_and(|found| same(&found, setting))
        };
        matches("-getwebproxy", &saved.web) && matches("-getsecurewebproxy", &saved.secure)
    }

    /// For a record that is there but can't be read: what the services had
    /// is lost, but not that Netwend pointed them at a tunnel on this
    /// computer, which is gone or no longer meant for them when this is
    /// called. Turns off every web and secure web proxy that still points
    /// there, so connections go out again, and sets the record aside.
    /// Returns what to tell the user.
    fn turn_off_stale(&self) -> Result<String, String> {
        let stale = |setting: &ProxySetting| setting.enabled && setting.server == TUNNEL_HOST;
        let off = |setting: &ProxySetting| ProxySetting {
            enabled: setting.enabled && !stale(setting),
            ..setting.clone()
        };
        for service in self.tools.services().unwrap_or_default() {
            let web = self.read(&service, "-getwebproxy")?;
            let secure = self.read(&service, "-getsecurewebproxy")?;
            let commands: Vec<Vec<String>> = [
                (&web, "-setwebproxystate"),
                (&secure, "-setsecurewebproxystate"),
            ]
            .into_iter()
            .filter(|(setting, _)| stale(setting))
            .map(|(_, state)| vec![state.to_owned(), service.clone(), "off".to_owned()])
            .collect();
            if !commands.is_empty() {
                self.apply(&service, &commands, &off(&web), &off(&secure), true)?;
            }
        }
        self.set_record_aside()
    }

    /// Moves a record that can't be read out of the way, and says so.
    fn set_record_aside(&self) -> Result<String, String> {
        let aside = files::set_aside(&self.restore_path).map_err(|error| error.to_string())?;
        Ok(match aside {
            Some(aside) => format!(
                "Netwend's record of this computer's proxy settings couldn't be read, so what they were before can't be put back. The proxies that pointed at Netwend Tunnel are off; check the rest in the system's proxy settings. The record is kept as {}",
                aside.display()
            ),
            None => "Netwend's record of this computer's proxy settings couldn't be read, so what they were before can't be put back. The proxies that pointed at Netwend Tunnel are off; check the rest in the system's proxy settings".to_owned(),
        })
    }

    fn lock(&self) -> Result<Lock, String> {
        files::lock_records(&self.data_dir)
            .map_err(|error| format!("can't lock Netwend's records: {error}"))
    }

    /// Puts back what every changed service had before Netwend changed it.
    /// Does nothing when there is no change of Netwend's. A service that
    /// couldn't be put back stays in the record, for the next call.
    pub fn restore(&self) -> Result<(), String> {
        self.restore_reporting().map(|_| ())
    }

    /// [`Self::restore`], which also returns what the user should hear:
    /// that the record couldn't be read, so the settings from before are
    /// lost, where that is so.
    pub fn restore_reporting(&self) -> Result<Option<String>, String> {
        let _lock = self.lock()?;
        if cfg!(windows) {
            return self.restore_windows();
        }
        if let Some(desktop) = &self.desktop {
            return self.restore_desktop(desktop);
        }
        let all = self.saved();
        if all.is_empty() && self.pending() {
            return self.turn_off_stale().map(Some);
        }
        let mut left = Vec::new();
        let mut failure = None;
        for saved in all {
            // A service that is gone, such as an adapter taken out, has
            // nothing to put back.
            if !self.tools.has_service(&saved.service) {
                continue;
            }
            if let Err(error) = self.restore_service(&saved) {
                failure.get_or_insert(error);
                left.push(saved);
            }
        }
        match failure {
            Some(error) => {
                self.write_saved(&left)?;
                Err(error)
            }
            None => match fs::remove_file(&self.restore_path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(None),
            },
        }
    }

    fn restore_service(&self, saved: &SavedProxy) -> Result<(), String> {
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
            // The old server goes back even when it was off or there was
            // none, so the tunnel's address doesn't stay behind. Setting it
            // turns the proxy on, so its state comes after.
            commands.push(vec![
                set.to_owned(),
                service.clone(),
                setting.server.clone(),
                setting.port.to_string(),
            ]);
            commands.push(vec![
                state.to_owned(),
                service.clone(),
                if setting.enabled { "on" } else { "off" }.to_owned(),
            ]);
        }
        self.apply(service, &commands, &saved.web, &saved.secure, true)
    }

    /// Runs `commands` and reads the result back. When that didn't take,
    /// and `ask` allows, asks for an administrator and runs them once more.
    fn apply(
        &self,
        service: &str,
        commands: &[Vec<String>],
        web: &ProxySetting,
        secure: &ProxySetting,
        ask: bool,
    ) -> Result<(), String> {
        let took = || -> Result<bool, String> {
            Ok(same(&self.read(service, "-getwebproxy")?, web)
                && same(&self.read(service, "-getsecurewebproxy")?, secure))
        };
        for args in commands {
            let _ = run(&self.tools.networksetup, args);
        }
        if took()? {
            return Ok(());
        }
        let Some(osascript) = self.osascript.as_ref().filter(|_| ask) else {
            return Err(format!("the proxy settings of {service} didn't change"));
        };
        let lines: Vec<Vec<String>> = commands
            .iter()
            .map(|args| {
                std::iter::once(self.tools.networksetup.display().to_string())
                    .chain(args.iter().cloned())
                    .collect()
            })
            .collect();
        let prompt = format!("Netwend wants to change the proxy settings of {service}.");
        admin::run_as_admin(osascript, &admin::shell_line(&lines), &prompt).map_err(|error| {
            match error {
                AdminError::Canceled => "Canceled; the proxy settings were not changed".to_owned(),
                AdminError::Failed(why) => format!("changing the proxy settings failed: {why}"),
            }
        })?;
        if took()? {
            Ok(())
        } else {
            Err(format!("the proxy settings of {service} didn't change"))
        }
    }

    fn read(&self, service: &str, which: &str) -> Result<ProxySetting, String> {
        let output = run(
            &self.tools.networksetup,
            &[which.to_owned(), service.to_owned()],
        )?;
        Ok(parse_setting(&output))
    }

    fn write_saved(&self, saved: &[SavedProxy]) -> Result<(), String> {
        // One service is written as versions that knew only one read it.
        let text = match saved {
            [only] => serde_json::to_string(only),
            _ => serde_json::to_string(&SavedServices {
                services: saved.to_vec(),
            }),
        }
        .expect("saved proxy serializes");
        self.write_record(&text)
    }

    /// Writes the record whole or not at all: one cut short, by a crash or
    /// a full disk, couldn't be read, and what was there would be lost.
    fn write_record(&self, text: &str) -> Result<(), String> {
        files::write_private(&self.restore_path, text.as_bytes())
            .map_err(|error| format!("can't write {}: {error}", self.restore_path.display()))
    }

    /// Linux: points the desktop's web and secure web proxies at `proxy`,
    /// after saving what was there. A setting that is part of an earlier
    /// change keeps what the record says it had.
    fn set_desktop(&self, desktop: &DesktopProxy, proxy: SocketAddr) -> Result<(), String> {
        let wanted = desktop.wanted(proxy)?;
        let fresh = !self.pending();
        let mut saved = self.saved_desktop();
        let known = saved.len();
        for Saved { setting, .. } in &wanted {
            if !saved.iter().any(|saved| saved.setting == *setting) {
                saved.push(Saved {
                    value: desktop.read(setting)?,
                    setting: setting.clone(),
                });
            }
        }
        if saved.len() > known {
            self.write_desktop(&saved)?;
        }
        let result = desktop.write(&wanted);
        // The record goes only when this call wrote it and nothing changed;
        // otherwise it is still needed to put the settings back.
        if result.is_err() && fresh && saved.iter().all(|saved| desktop.holds(saved)) {
            let _ = fs::remove_file(&self.restore_path);
        }
        result
    }

    /// Linux: puts back what Netwend saved, if anything. What turns the proxy
    /// on was saved last and goes back first.
    fn restore_desktop(&self, desktop: &DesktopProxy) -> Result<Option<String>, String> {
        let mut saved = self.saved_desktop();
        if saved.is_empty() {
            if !self.pending() {
                return Ok(None);
            }
            // The record can't be read, so what was there is lost. The
            // tunnel the settings point at is gone: Turn the proxy off, so
            // connections go out again.
            desktop.write(&desktop.turned_off(TUNNEL_HOST))?;
            return self.set_record_aside().map(Some);
        }
        saved.reverse();
        saved.retain(|saved| desktop.has(&saved.setting));
        desktop.write(&saved)?;
        match fs::remove_file(&self.restore_path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(None),
        }
    }

    fn saved_desktop(&self) -> Vec<Saved> {
        fs::read_to_string(&self.restore_path)
            .ok()
            .and_then(|text| serde_json::from_str::<SavedDesktop>(&text).ok())
            .map(|saved| saved.desktop)
            .unwrap_or_default()
    }

    fn write_desktop(&self, saved: &[Saved]) -> Result<(), String> {
        let text = serde_json::to_string(&SavedDesktop {
            desktop: saved.to_vec(),
        })
        .expect("saved proxy serializes");
        self.write_record(&text)
    }

    /// Windows: points the web and secure web proxies at `proxy`, after
    /// saving what was there, unless a change of Netwend's is already in place.
    fn set_windows(&self, proxy: SocketAddr) -> Result<(), String> {
        let output = self.powershell(process::powershell(&windows_read_script()))?;
        // Windows asks a setup script (PAC) first, as macOS does.
        if has_setup_script(&output) {
            return Err("this computer uses a proxy setup script, which comes before Netwend's proxy. Turn it off in Windows Settings, under Network & internet, Proxy, to use this route".into());
        }
        let mut fresh = None;
        if self.saved_windows().is_none() {
            let saved = parse_windows(&output).ok_or(WINDOWS_UNREADABLE)?;
            let text = serde_json::to_string(&saved).expect("saved proxy serializes");
            self.write_record(&text)?;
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
    fn restore_windows(&self) -> Result<Option<String>, String> {
        if let Some(saved) = self.saved_windows() {
            self.write_windows(&saved)?;
            let _ = fs::remove_file(&self.restore_path);
            return Ok(None);
        }
        if !self.pending() {
            return Ok(None);
        }
        if let Ok(found) = self.read_windows()
            && found.enabled
            && found
                .server
                .as_deref()
                .is_some_and(|server| server.starts_with(&format!("http={TUNNEL_HOST}:")))
        {
            // The record can't be read, so what was there is lost. The
            // tunnel the settings point at is gone: Turn the proxy off, so
            // connections go out again.
            self.write_windows(&SavedWindowsProxy {
                enabled: false,
                server: None,
            })?;
        }
        self.set_record_aside().map(Some)
    }

    fn saved_windows(&self) -> Option<SavedWindowsProxy> {
        let text = fs::read_to_string(&self.restore_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn read_windows(&self) -> Result<SavedWindowsProxy, String> {
        let output = self.powershell(process::powershell(&windows_read_script()))?;
        parse_windows(&output).ok_or_else(|| WINDOWS_UNREADABLE.to_owned())
    }

    /// Writes `wanted`, tells Windows, and reads it back.
    fn write_windows(&self, wanted: &SavedWindowsProxy) -> Result<(), String> {
        self.powershell(windows_write(wanted))?;
        let found = self.read_windows()?;
        if found.enabled == wanted.enabled && (!wanted.enabled || found.server == wanted.server) {
            Ok(())
        } else {
            Err("this computer's proxy settings didn't change".into())
        }
    }

    fn powershell(&self, mut command: std::process::Command) -> Result<String, String> {
        let output = process::run(&mut command, TOOL_TIMEOUT)
            .map_err(|error| format!("can't run PowerShell: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "changing the proxy settings failed: {}",
                output.stderr_text().trim()
            ));
        }
        Ok(output.stdout_text())
    }
}

/// Where Windows keeps the current user's proxy settings.
const WINDOWS_KEY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

const WINDOWS_UNREADABLE: &str = "can't read this computer's proxy settings";

/// The environment names that carry what [`WINDOWS_WRITE`] writes.
const ENABLE_ENV: &str = "NETWEND_PROXY_ENABLE";
const SERVER_ENV: &str = "NETWEND_PROXY_SERVER";
const HAS_SERVER_ENV: &str = "NETWEND_PROXY_HAS_SERVER";

/// The PowerShell that prints the settings as
/// `{"enabled":true,"server":"...","script":"..."}`.
fn windows_read_script() -> String {
    format!(
        "{}$p = Get-ItemProperty -Path '{WINDOWS_KEY}'\nOut-Ascii ([pscustomobject]@{{ enabled = [bool]$p.ProxyEnable; server = $p.ProxyServer; script = $p.AutoConfigURL }})",
        process::POWERSHELL_JSON
    )
}

/// Writes the settings named in the environment, then tells Windows and the
/// apps that follow it that they changed: `INTERNET_OPTION_SETTINGS_CHANGED`
/// (39), then `INTERNET_OPTION_REFRESH` (37). The values come in through the
/// environment, so nothing in a server's name is read as PowerShell.
const WINDOWS_WRITE: &str = r#"$ErrorActionPreference = 'Stop'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings'
Set-ItemProperty -Path $key -Name ProxyEnable -Value ([int]$env:NETWEND_PROXY_ENABLE) -Type DWord
if ($env:NETWEND_PROXY_HAS_SERVER -eq '1') { Set-ItemProperty -Path $key -Name ProxyServer -Value ([string]$env:NETWEND_PROXY_SERVER) } else { Remove-ItemProperty -Path $key -Name ProxyServer -ErrorAction SilentlyContinue }
$sig = '[DllImport("wininet.dll")] public static extern bool InternetSetOption(IntPtr h, int option, IntPtr buffer, int length);'
$wininet = Add-Type -MemberDefinition $sig -Name WinInet -Namespace Netwend -PassThru
$wininet::InternetSetOption([IntPtr]::Zero, 39, [IntPtr]::Zero, 0) | Out-Null
$wininet::InternetSetOption([IntPtr]::Zero, 37, [IntPtr]::Zero, 0) | Out-Null"#;

/// The PowerShell run that writes `wanted` and tells Windows.
fn windows_write(wanted: &SavedWindowsProxy) -> std::process::Command {
    let mut command = process::powershell(WINDOWS_WRITE);
    command
        .env(ENABLE_ENV, if wanted.enabled { "1" } else { "0" })
        .env(
            HAS_SERVER_ENV,
            if wanted.server.is_some() { "1" } else { "0" },
        )
        .env(SERVER_ENV, wanted.server.as_deref().unwrap_or_default());
    command
}

/// Reads what [`windows_read_script`] prints.
fn parse_windows(output: &str) -> Option<SavedWindowsProxy> {
    serde_json::from_str(output.trim()).ok()
}

/// Whether what [`windows_read_script`] prints names a setup script (PAC).
fn has_setup_script(output: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(output.trim())
        .is_ok_and(|found| found["script"].as_str().is_some_and(|url| !url.is_empty()))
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

/// Whether `networksetup -getwebproxy` says that the proxy asks for a
/// username and password: `Authenticated Proxy Enabled: 1`.
fn signs_in(output: &str) -> bool {
    output.lines().any(|line| {
        line.trim()
            .strip_prefix("Authenticated Proxy Enabled:")
            .is_some_and(|value| matches!(value.trim(), "1" | "Yes"))
    })
}

fn run(program: &Path, args: &[String]) -> Result<String, String> {
    netservice::run(program, args)
}

#[cfg(test)]
pub(crate) mod tests {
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
    fn a_windows_setup_script_is_noticed() {
        let with = r#"{"enabled":false,"server":null,"script":"http://proxy.example/proxy.pac"}"#;
        assert!(has_setup_script(with));
        // The rest reads as before.
        assert!(parse_windows(with).is_some_and(|found| !found.enabled));
        for without in [
            r#"{"enabled":true,"server":"10.0.0.1:3128","script":null}"#,
            r#"{"enabled":true,"server":"10.0.0.1:3128","script":""}"#,
            "Get-ItemProperty : access denied",
        ] {
            assert!(!has_setup_script(without), "{without}");
        }
    }

    #[test]
    fn windows_settings_are_written_and_announced() {
        let env = |command: &std::process::Command, name: &str| {
            command
                .get_envs()
                .find(|(found, _)| *found == name)
                .and_then(|(_, value)| value)
                .map(|value| value.to_string_lossy().into_owned())
        };
        assert!(WINDOWS_WRITE.contains(&format!("$key = '{WINDOWS_KEY}'")));
        assert!(
            WINDOWS_WRITE.contains("-Name ProxyEnable -Value ([int]$env:NETWEND_PROXY_ENABLE)")
        );
        assert!(WINDOWS_WRITE.contains("InternetSetOption([IntPtr]::Zero, 39"));
        assert!(WINDOWS_WRITE.contains("Remove-ItemProperty"));
        for name in [ENABLE_ENV, SERVER_ENV, HAS_SERVER_ENV] {
            assert!(WINDOWS_WRITE.contains(&format!("$env:{name}")), "{name}");
        }

        let server = "http=127.0.0.1:41234;https=127.0.0.1:41234";
        let on = windows_write(&SavedWindowsProxy {
            enabled: true,
            server: Some(server.into()),
        });
        assert_eq!(env(&on, ENABLE_ENV).as_deref(), Some("1"));
        assert_eq!(env(&on, HAS_SERVER_ENV).as_deref(), Some("1"));
        assert_eq!(env(&on, SERVER_ENV).as_deref(), Some(server));
        // Nothing there before: The value goes away again.
        let off = windows_write(&SavedWindowsProxy {
            enabled: false,
            server: None,
        });
        assert_eq!(env(&off, ENABLE_ENV).as_deref(), Some("0"));
        assert_eq!(env(&off, HAS_SERVER_ENV).as_deref(), Some("0"));

        // A saved value never becomes part of the script, whatever quotes
        // it holds; PowerShell reads the curly ones as quotes too.
        let odd = "it's \u{2019}; Remove-Item x";
        let quoted = windows_write(&SavedWindowsProxy {
            enabled: false,
            server: Some(odd.into()),
        });
        assert_eq!(env(&quoted, SERVER_ENV).as_deref(), Some(odd));
        let script = quoted
            .get_args()
            .last()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(script, WINDOWS_WRITE);
        assert!(!quoted.get_args().any(|arg| arg == "Bypass"));
        // What is read comes back as plain ASCII, whatever the code page.
        assert!(windows_read_script().contains("Out-Ascii"));
    }

    /// The settings of a Linux desktop, with stand-ins for its tools.
    #[cfg(unix)]
    fn on_linux(dir: &Path, has_gnome: bool, has_kde: bool) -> SystemProxy {
        let mut proxy = tools(dir, false);
        proxy.desktop = Some(desktop::tools(dir, has_gnome, has_kde));
        proxy
    }

    #[cfg(unix)]
    use crate::desktop_proxy::tests as desktop;

    #[cfg(unix)]
    #[test]
    fn a_linux_desktop_goes_back_to_what_it_had() {
        for (has_gnome, has_kde) in [(true, false), (false, true), (true, true)] {
            let dir = tempfile::tempdir().unwrap();
            let proxy = on_linux(dir.path(), has_gnome, has_kde);
            let state = |name: &str| desktop::state(dir.path(), name);
            let file = |name: &str| dir.path().join("state").join(name);
            // A server of the user's own that is off stays, and stays off.
            if has_gnome {
                fs::write(file("org.gnome.system.proxy.http.host"), "'10.0.0.1'\n").unwrap();
                fs::write(file("org.gnome.system.proxy.http.port"), "3128\n").unwrap();
            }
            if has_kde {
                fs::write(file("kde.httpProxy"), "http://10.0.0.1 3128\n").unwrap();
            }

            proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
            assert!(proxy.pending());
            // A second change keeps the first record.
            proxy.set("127.0.0.1:41235".parse().unwrap()).unwrap();
            if has_gnome {
                assert_eq!(state("org.gnome.system.proxy.mode"), "'manual'");
                assert_eq!(state("org.gnome.system.proxy.http.port"), "41235");
            }
            if has_kde {
                assert_eq!(state("kde.httpProxy"), "http://127.0.0.1 41235");
            }
            assert_eq!(proxy.follow("127.0.0.1:41235".parse().unwrap()), Ok(false));

            assert_eq!(proxy.restore_reporting(), Ok(None));
            assert!(!proxy.pending());
            if has_gnome {
                assert_eq!(state("org.gnome.system.proxy.mode"), "'none'");
                assert_eq!(state("org.gnome.system.proxy.http.host"), "'10.0.0.1'");
                assert_eq!(state("org.gnome.system.proxy.http.port"), "3128");
                assert_eq!(state("org.gnome.system.proxy.https.host"), "''");
            }
            if has_kde {
                assert_eq!(state("kde.httpProxy"), "http://10.0.0.1 3128");
                assert!(!file("kde.ProxyType").exists(), "there was none");
                assert!(!file("kde.httpsProxy").exists());
            }
            // Restoring again changes nothing.
            proxy.restore().unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_desktop_with_a_configuration_file_is_left_alone() {
        for (has_kde, name, value) in [
            (false, "org.gnome.system.proxy.mode", "'auto'"),
            (true, "kde.ProxyType", "2"),
            (true, "kde.ProxyType", "3"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let proxy = on_linux(dir.path(), !has_kde, has_kde);
            fs::write(dir.path().join("state").join(name), value).unwrap();
            let error = proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap_err();
            assert!(error.contains("automatic proxy configuration"), "{error}");
            assert!(!proxy.pending());
            assert_eq!(desktop::state(dir.path(), name), value);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_desktop_that_refuses_keeps_only_a_record_it_needs() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = on_linux(dir.path(), true, true);
        let refuse = dir.path().join("state/refuse");
        fs::write(&refuse, "").unwrap();
        assert!(proxy.set("127.0.0.1:41234".parse().unwrap()).is_err());
        assert!(!proxy.pending(), "nothing changed");

        fs::remove_file(&refuse).unwrap();
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        fs::write(&refuse, "").unwrap();
        assert!(proxy.set("127.0.0.1:41235".parse().unwrap()).is_err());
        assert!(proxy.restore().is_err());
        assert!(proxy.pending(), "the original settings can still go back");

        fs::remove_file(&refuse).unwrap();
        proxy.restore().unwrap();
        assert_eq!(
            desktop::state(dir.path(), "org.gnome.system.proxy.mode"),
            "'none'"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_record_that_cannot_be_read_turns_the_dead_tunnel_off() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = on_linux(dir.path(), true, true);
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        fs::write(dir.path().join(RESTORE_FILE), "not json").unwrap();
        let warning = proxy.restore_reporting().unwrap().expect("a warning");
        assert!(warning.contains("couldn't be read"), "{warning}");
        assert!(!proxy.pending());
        let state = |name: &str| desktop::state(dir.path(), name);
        assert_eq!(state("org.gnome.system.proxy.mode"), "'none'");
        assert_eq!(state("kde.ProxyType"), "0");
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
    pub(crate) fn tools(dir: &Path, refuse: bool) -> SystemProxy {
        use std::os::unix::fs::PermissionsExt;
        let state = dir.join("state");
        fs::create_dir_all(&state).unwrap();
        for service in ["Wi-Fi", "Ethernet"] {
            for which in ["web", "secure"] {
                fs::write(state.join(format!("{service}.{which}")), "No - 0\n").unwrap();
            }
        }
        fs::write(state.join("device"), "en0").unwrap();
        if refuse {
            fs::write(state.join("refuse"), "").unwrap();
        }
        // A `-` in a service's file stands for no server. `<service>.auth`
        // makes that service's proxies ask for a password.
        // `<service>.pac` gives that service a proxy configuration file.
        // `refuse` in the state folder refuses every change, `refuse-secure`
        // only those to the secure web proxy. `gone` takes Ethernet away.
        let refuse = r#"[ -e "$s/refuse" ] && exit 0"#;
        let refuse_secure = r#"{ [ -e "$s/refuse" ] || [ -e "$s/refuse-secure" ]; } && exit 0"#;
        let networksetup = dir.join("networksetup");
        fs::write(
            &networksetup,
            format!(
                r#"#!/bin/sh
s="{state}"
f="$s/$2"
show() {{ set -- $(cat "$1"); printf 'Enabled: %s\nServer: %s\nPort: %s\n' "$1" "${{2#-}}" "$3"; [ -e "$f.auth" ] && a=1 || a=0; echo "Authenticated Proxy Enabled: $a"; }}
state() {{ set -- "$2" $(cat "$1"); [ "$1" = on ] && v=Yes || v=No; echo "$v $3 $4"; }}
case "$1" in
  -listnetworkserviceorder)
    printf '(1) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n'
    [ -e "$s/gone" ] || printf '(2) Ethernet\n(Hardware Port: Ethernet, Device: en5)\n' ;;
  -getautoproxyurl) if [ -e "$f.pac" ]; then printf 'URL: http://proxy.example/proxy.pac\nEnabled: Yes\n'; else printf 'URL: (null)\nEnabled: No\n'; fi ;;
  -getwebproxy) show "$f.web" ;;
  -getsecurewebproxy) show "$f.secure" ;;
  -setwebproxy) {refuse}; echo "Yes ${{3:--}} $4" > "$f.web" ;;
  -setsecurewebproxy) {refuse_secure}; echo "Yes ${{3:--}} $4" > "$f.secure" ;;
  -setwebproxystate) {refuse}; v=$(state "$f.web" "$3"); echo "$v" > "$f.web" ;;
  -setsecurewebproxystate) {refuse_secure}; v=$(state "$f.secure" "$3"); echo "$v" > "$f.secure" ;;
esac
"#,
                state = state.display()
            ),
        )
        .unwrap();
        let route = dir.join("route");
        fs::write(
            &route,
            format!(
                "#!/bin/sh\necho \"   interface: $(cat '{}/device')\"\n",
                state.display()
            ),
        )
        .unwrap();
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
        assert!(!proxy.saved()[0].web.enabled);

        proxy.restore().unwrap();
        assert!(!proxy.pending());
        // There was no server, so the tunnel's address goes too.
        let none = ProxySetting {
            enabled: false,
            server: String::new(),
            port: 0,
        };
        assert_eq!(proxy.read("Wi-Fi", "-getwebproxy").unwrap(), none);
        assert_eq!(proxy.read("Wi-Fi", "-getsecurewebproxy").unwrap(), none);
        // Restoring again changes nothing.
        proxy.restore().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_server_that_was_off_goes_back_off() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        fs::write(dir.path().join("state/Wi-Fi.web"), "No 10.0.0.1 3128\n").unwrap();
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        proxy.restore().unwrap();
        assert_eq!(
            proxy.read("Wi-Fi", "-getwebproxy").unwrap(),
            ProxySetting {
                enabled: false,
                server: "10.0.0.1".into(),
                port: 3128
            }
        );
    }

    #[cfg(unix)]
    #[test]
    #[cfg(unix)]
    fn a_service_with_a_configuration_file_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        fs::write(dir.path().join("state/Wi-Fi.pac"), "").unwrap();

        let error = proxy.set(tunnel).unwrap_err();
        assert!(error.contains("automatic proxy configuration"), "{error}");
        assert!(!proxy.pending());
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);

        // Nor is such a network followed to.
        fs::remove_file(dir.path().join("state/Wi-Fi.pac")).unwrap();
        proxy.set(tunnel).unwrap();
        fs::write(dir.path().join("state/Ethernet.pac"), "").unwrap();
        fs::write(dir.path().join("state/device"), "en5").unwrap();
        assert!(proxy.follow(tunnel).is_err());
        assert!(!proxy.read("Ethernet", "-getwebproxy").unwrap().enabled);
        assert_eq!(proxy.saved().len(), 1);
    }

    #[test]
    #[cfg(unix)]
    fn a_proxy_with_a_password_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        let web = dir.path().join("state/Wi-Fi.web");
        fs::write(&web, "Yes 10.0.0.1 3128\n").unwrap();
        fs::write(dir.path().join("state/Wi-Fi.auth"), "").unwrap();

        let error = proxy.set(tunnel).unwrap_err();
        assert!(error.contains("username and password"), "{error}");
        assert!(!proxy.pending());
        let found = proxy.read("Wi-Fi", "-getwebproxy").unwrap();
        assert_eq!((found.server.as_str(), found.port), ("10.0.0.1", 3128));

        // Turned off, as the message says, it is no longer in the way.
        fs::write(&web, "No 10.0.0.1 3128\n").unwrap();
        proxy.set(tunnel).unwrap();
        proxy.restore().unwrap();
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);

        // Nor is a network with such a proxy followed to.
        fs::remove_file(dir.path().join("state/Wi-Fi.auth")).unwrap();
        proxy.set(tunnel).unwrap();
        fs::write(dir.path().join("state/Ethernet.web"), "Yes 10.0.0.1 3128\n").unwrap();
        fs::write(dir.path().join("state/Ethernet.auth"), "").unwrap();
        fs::write(dir.path().join("state/device"), "en5").unwrap();
        assert!(proxy.follow(tunnel).is_err());
        assert_eq!(proxy.saved().len(), 1);
    }

    #[test]
    #[cfg(unix)]
    fn a_change_follows_the_computer_to_another_network() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        // Nothing of Netwend's in place: nothing to follow.
        assert_eq!(proxy.follow(tunnel), Ok(false));
        proxy.set(tunnel).unwrap();
        assert_eq!(proxy.follow(tunnel), Ok(false), "still on Wi-Fi");

        // From Wi-Fi to a cable.
        fs::write(dir.path().join("state/device"), "en5").unwrap();
        assert_eq!(proxy.follow(tunnel), Ok(true));
        assert_eq!(proxy.read("Ethernet", "-getwebproxy").unwrap().port, 41234);
        assert!(
            proxy
                .read("Ethernet", "-getsecurewebproxy")
                .unwrap()
                .enabled
        );
        assert_eq!(proxy.follow(tunnel), Ok(false), "already there");

        // A tunnel that listens somewhere new moves both.
        proxy.set("127.0.0.1:41235".parse().unwrap()).unwrap();
        assert_eq!(proxy.read("Wi-Fi", "-getwebproxy").unwrap().port, 41235);
        assert_eq!(proxy.read("Ethernet", "-getwebproxy").unwrap().port, 41235);

        proxy.restore().unwrap();
        assert!(!proxy.pending());
        for service in ["Wi-Fi", "Ethernet"] {
            assert!(!proxy.read(service, "-getwebproxy").unwrap().enabled);
            assert!(!proxy.read(service, "-getsecurewebproxy").unwrap().enabled);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_follow_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        proxy.set(tunnel).unwrap();
        fs::write(dir.path().join("state/device"), "en5").unwrap();

        fs::write(dir.path().join("state/refuse"), "").unwrap();
        assert!(proxy.follow(tunnel).is_err());
        assert_eq!(proxy.saved().len(), 1, "Ethernet didn't change");

        fs::remove_file(dir.path().join("state/refuse")).unwrap();
        assert_eq!(proxy.follow(tunnel), Ok(true));
        assert_eq!(proxy.saved().len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_service_that_is_gone_does_not_block_restoring() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        proxy.set(tunnel).unwrap();
        fs::write(dir.path().join("state/device"), "en5").unwrap();
        proxy.follow(tunnel).unwrap();

        // The adapter is taken out; the computer is back on Wi-Fi.
        fs::write(dir.path().join("state/device"), "en0").unwrap();
        fs::write(dir.path().join("state/gone"), "").unwrap();
        fs::write(dir.path().join("state/refuse-secure"), "").unwrap();
        assert!(proxy.restore().is_err(), "Wi-Fi couldn't go back yet");
        assert_eq!(proxy.saved().len(), 1);
        assert_eq!(proxy.saved()[0].service, "Wi-Fi");

        fs::remove_file(dir.path().join("state/refuse-secure")).unwrap();
        proxy.restore().unwrap();
        assert!(!proxy.pending());
        assert!(!proxy.read("Wi-Fi", "-getsecurewebproxy").unwrap().enabled);
    }

    #[cfg(unix)]
    #[test]
    fn a_record_of_one_service_reads_as_older_versions_wrote_it() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        let text = fs::read_to_string(dir.path().join(RESTORE_FILE)).unwrap();
        let old: SavedProxy = serde_json::from_str(&text).unwrap();
        assert_eq!(old.service, "Wi-Fi");
        assert_eq!(proxy.saved(), [old]);
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_cannot_be_read_still_turns_the_dead_tunnel_off() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        // A proxy of the user's own on the other service stays.
        fs::write(dir.path().join("state/Ethernet.web"), "Yes 10.0.0.1 3128\n").unwrap();
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        fs::write(dir.path().join(RESTORE_FILE), "not json").unwrap();

        // The caller hears that what was there before is lost, and the
        // record is kept aside for whoever wants to look.
        let warning = proxy.restore_reporting().unwrap().expect("a warning");
        assert!(warning.contains("couldn't be read"), "{warning}");
        assert!(!proxy.pending());
        let aside = dir.path().join(format!("{RESTORE_FILE}.unreadable"));
        assert_eq!(fs::read_to_string(aside).unwrap(), "not json");
        assert!(!proxy.read("Wi-Fi", "-getwebproxy").unwrap().enabled);
        assert!(!proxy.read("Wi-Fi", "-getsecurewebproxy").unwrap().enabled);
        let other = proxy.read("Ethernet", "-getwebproxy").unwrap();
        assert!(other.enabled);
        assert_eq!(other.server, "10.0.0.1");
        // Nothing more to tell, and an ordinary restore has nothing to.
        assert_eq!(proxy.restore_reporting(), Ok(None));
        proxy.set("127.0.0.1:41234".parse().unwrap()).unwrap();
        assert_eq!(proxy.restore_reporting(), Ok(None));
    }

    /// The app follows the network every few seconds while the CLI may be
    /// stopping the route: A follow never works from a record another
    /// change holds, and never waits for it.
    #[cfg(unix)]
    #[test]
    fn a_follow_stays_out_of_a_change_in_progress() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = tools(dir.path(), false);
        let tunnel: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        proxy.set(tunnel).unwrap();
        fs::write(dir.path().join("state/device"), "en5").unwrap();

        // Another thread stands in for the other process.
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let (taken, ready) = std::sync::mpsc::channel::<()>();
        let other = std::thread::spawn({
            let dir = dir.path().to_owned();
            move || {
                let _lock = files::lock_records(&dir).unwrap();
                taken.send(()).unwrap();
                let _ = held.recv();
            }
        });
        ready.recv().unwrap();
        let started = std::time::Instant::now();
        assert_eq!(proxy.follow(tunnel), Ok(false));
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert!(!proxy.read("Ethernet", "-getwebproxy").unwrap().enabled);

        drop(hold);
        other.join().unwrap();
        assert_eq!(proxy.follow(tunnel), Ok(true));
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
