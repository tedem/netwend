//! Changing which DNS servers this computer uses, and putting them back.
//!
//! On macOS the servers belong to a network service such as Wi-Fi, set with
//! `networksetup`. Netwend changes the service the default route goes out of.
//! Before its first change it writes what the service had to
//! `dns-restore.json`, so the original settings come back even after a
//! restart or from the CLI. Changing them needs an administrator; when
//! `networksetup` alone is refused, macOS's own password dialog asks.
//!
//! Only macOS is supported so far.

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const RESTORE_FILE: &str = "dns-restore.json";

/// A public resolver with its two addresses, offered as a one-click choice.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub servers: [&'static str; 2],
    pub note: &'static str,
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        id: "cloudflare",
        name: "Cloudflare",
        servers: ["1.1.1.1", "1.0.0.1"],
        note: "Fast, logs kept for 24 hours",
    },
    Preset {
        id: "google",
        name: "Google",
        servers: ["8.8.8.8", "8.8.4.4"],
        note: "Widely used",
    },
    Preset {
        id: "quad9",
        name: "Quad9",
        servers: ["9.9.9.9", "149.112.112.112"],
        note: "Blocks known malicious domains",
    },
    Preset {
        id: "adguard",
        name: "AdGuard",
        servers: ["94.140.14.14", "94.140.15.15"],
        note: "Blocks ads and trackers",
    },
];

/// What a network service had before Netwend first changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDns {
    pub service: String,
    /// Empty means the servers came from the network (DHCP).
    pub servers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsState {
    pub supported: bool,
    /// The network service the default route uses, such as `Wi-Fi`.
    pub service: Option<String>,
    /// Servers set by hand on that service; empty when they come from the network.
    pub servers: Vec<String>,
    /// What "Restore" puts back, while a change of Netwend's is in place.
    pub saved: Option<SavedDns>,
}

pub struct DnsSettings {
    networksetup: PathBuf,
    route: PathBuf,
    /// For the administrator dialog; `None` never asks.
    osascript: Option<PathBuf>,
    restore_path: PathBuf,
}

impl DnsSettings {
    pub fn new(data_dir: &Path) -> Self {
        DnsSettings {
            networksetup: PathBuf::from("/usr/sbin/networksetup"),
            route: PathBuf::from("/sbin/route"),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        DnsSettings {
            networksetup,
            route,
            osascript: None,
            restore_path: data_dir.join(RESTORE_FILE),
        }
    }

    pub fn supported() -> bool {
        cfg!(target_os = "macos")
    }

    pub fn saved(&self) -> Option<SavedDns> {
        let text = fs::read_to_string(&self.restore_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Whether a change of Netwend's is in place that Restore can undo. A
    /// record that cannot be read undoes nothing, so it does not count.
    pub fn restore_pending(&self) -> bool {
        self.saved().is_some()
    }

    pub fn state(&self) -> Result<DnsState> {
        if !Self::supported() && self.osascript.is_some() {
            return Ok(DnsState {
                supported: false,
                service: None,
                servers: Vec::new(),
                saved: None,
            });
        }
        let service = self.active_service()?;
        let servers = self.servers_of(&service)?;
        Ok(DnsState {
            supported: true,
            service: Some(service),
            servers,
            saved: self.saved(),
        })
    }

    /// Sets the active service's DNS servers; an empty list goes back to the
    /// network's own. The first change records what was there.
    pub fn set(&self, servers: &[IpAddr]) -> Result<DnsState> {
        self.ensure_supported()?;
        if servers.len() > 4 {
            return Err(Error::InvalidConfig("at most four DNS servers".into()));
        }
        let service = self.active_service()?;
        // A change made on another network is put back first: the record
        // holds one service, and the screen shows the active one.
        if let Some(saved) = self.saved()
            && saved.service != service
        {
            self.put_back(&saved)?;
            self.remove_saved()?;
        }
        let recorded_now = self.saved().is_none();
        if recorded_now {
            let before = SavedDns {
                service: service.clone(),
                servers: self.servers_of(&service)?,
            };
            self.write_saved(&before)?;
        }
        let wanted: Vec<String> = servers.iter().map(IpAddr::to_string).collect();
        if let Err(error) = self.apply(&service, &wanted) {
            // Nothing changed, so there is nothing to undo.
            if recorded_now {
                let _ = fs::remove_file(&self.restore_path);
            }
            return Err(error);
        }
        self.state()
    }

    /// Puts back what the service had before Netwend's first change.
    pub fn restore(&self) -> Result<DnsState> {
        self.ensure_supported()?;
        let Some(saved) = self.saved() else {
            // A record that cannot be read says nothing about what was
            // there: it is dropped, and the servers stay as they are.
            if self.restore_path.exists() {
                self.remove_saved()?;
            }
            return self.state();
        };
        self.put_back(&saved)?;
        self.remove_saved()?;
        self.state()
    }

    /// Gives the recorded service its servers back. A service that is gone,
    /// such as an adapter taken out, has nothing left to put back.
    fn put_back(&self, saved: &SavedDns) -> Result<()> {
        if !self.exists(&saved.service) {
            return Ok(());
        }
        self.apply(&saved.service, &saved.servers)
    }

    /// Whether this computer still has `service`, enabled or not. It counts
    /// as there when the list of services cannot be read.
    fn exists(&self, service: &str) -> bool {
        let Ok(order) = run(&self.networksetup, &["-listnetworkserviceorder".into()]) else {
            return true;
        };
        let services = service_names(&order);
        services.is_empty() || services.iter().any(|name| name == service)
    }

    fn remove_saved(&self) -> Result<()> {
        fs::remove_file(&self.restore_path).map_err(|source| Error::Io {
            path: self.restore_path.clone(),
            source,
        })
    }

    fn ensure_supported(&self) -> Result<()> {
        if Self::supported() || self.osascript.is_none() {
            Ok(())
        } else {
            Err(Error::Unsupported(
                "changing DNS servers is only supported on macOS so far".into(),
            ))
        }
    }

    fn write_saved(&self, saved: &SavedDns) -> Result<()> {
        if let Some(parent) = self.restore_path.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::Io {
                path: parent.to_owned(),
                source,
            })?;
        }
        let text = serde_json::to_string(saved).expect("saved DNS serializes");
        fs::write(&self.restore_path, text).map_err(|source| Error::Io {
            path: self.restore_path.clone(),
            source,
        })
    }

    /// Sets `servers` on `service` and reads them back. When that didn't
    /// take, asks for an administrator and tries once more.
    fn apply(&self, service: &str, servers: &[String]) -> Result<()> {
        let mut args = vec!["-setdnsservers".to_owned(), service.to_owned()];
        if servers.is_empty() {
            args.push("Empty".to_owned());
        } else {
            args.extend(servers.iter().cloned());
        }
        let _ = run(&self.networksetup, &args);
        if self.servers_of(service)? == servers {
            return Ok(());
        }
        let Some(osascript) = &self.osascript else {
            return Err(Error::Adapter(format!(
                "the DNS servers of {service} did not change"
            )));
        };
        let command = std::iter::once(self.networksetup.display().to_string())
            .chain(args.iter().cloned())
            .map(|part| shell_quote(&part))
            .collect::<Vec<_>>()
            .join(" ");
        let script = format!(
            "do shell script \"{}\" with prompt \"Netwend wants to change the DNS servers of {}.\" with administrator privileges",
            applescript_escape(&command),
            applescript_escape(service)
        );
        let output = crate::process::command(osascript)
            .args(["-e", &script])
            .output()
            .map_err(|error| Error::Adapter(format!("cannot ask for permission: {error}")))?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(if message.contains("-128") {
                Error::Adapter("Cancelled; nothing was changed".into())
            } else {
                Error::Adapter(format!("changing DNS failed: {}", message.trim()))
            });
        }
        if self.servers_of(service)? == servers {
            Ok(())
        } else {
            Err(Error::Adapter(format!(
                "the DNS servers of {service} did not change"
            )))
        }
    }

    /// Servers set by hand on `service`, in order; empty when automatic.
    fn servers_of(&self, service: &str) -> Result<Vec<String>> {
        let output = run(
            &self.networksetup,
            &["-getdnsservers".to_owned(), service.to_owned()],
        )?;
        Ok(output
            .lines()
            .map(str::trim)
            .filter(|line| line.parse::<IpAddr>().is_ok())
            .map(str::to_owned)
            .collect())
    }

    /// The service that owns the default route's interface.
    fn active_service(&self) -> Result<String> {
        let route = run(&self.route, &["-n".into(), "get".into(), "default".into()])?;
        let device = route
            .lines()
            .find_map(|line| line.trim().strip_prefix("interface:"))
            .map(|device| device.trim().to_owned())
            .ok_or_else(|| Error::Adapter("this computer has no default route".into()))?;
        let order = run(&self.networksetup, &["-listnetworkserviceorder".into()])?;
        service_for_device(&order, &device).ok_or_else(|| {
            Error::Adapter(format!(
                "no network service uses {device}, the interface of the default route"
            ))
        })
    }
}

fn run(program: &Path, args: &[String]) -> Result<String> {
    let output = crate::process::command(program)
        .args(args)
        .output()
        .map_err(|error| Error::Adapter(format!("cannot run {}: {error}", program.display())))?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads `networksetup -listnetworkserviceorder`; disabled services, marked
/// `(*)`, are skipped.
pub fn service_for_device(order: &str, device: &str) -> Option<String> {
    let mut current: Option<String> = None;
    for line in order.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("(Hardware Port:") {
            let found = rest
                .split(',')
                .find_map(|part| part.trim().strip_prefix("Device:"))
                .map(|value| value.trim_end_matches(')').trim());
            if found == Some(device)
                && let Some(service) = current.take()
            {
                return Some(service);
            }
            current = None;
        } else if line.starts_with('(')
            && let Some((number, name)) = line.split_once(") ")
            && number[1..].chars().all(|char| char.is_ascii_digit())
        {
            current = Some(name.to_owned());
        }
    }
    None
}

/// Every service `networksetup -listnetworkserviceorder` lists, disabled
/// ones too.
fn service_names(order: &str) -> Vec<String> {
    order
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('(') && !line.starts_with("(Hardware Port:"))
        .filter_map(|line| line.split_once(") "))
        .filter(|(number, _)| {
            let number = &number[1..];
            number == "*"
                || (!number.is_empty() && number.chars().all(|char| char.is_ascii_digit()))
        })
        .map(|(_, name)| name.to_owned())
        .collect()
}

pub(crate) fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub(crate) fn applescript_escape(text: &str) -> String {
    text.replace('\\', r"\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    const ORDER: &str = "An asterisk (*) denotes that a network service is disabled.\n(1) Ethernet\n(Hardware Port: Ethernet, Device: en0)\n\n(*) Old VPN\n(Hardware Port: VPN, Device: en1)\n\n(2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en1)\n\n(3) Kaspersky VPN\n(Hardware Port: com.example, Device: )\n";

    /// Stand-ins for `networksetup` and `route` that keep Wi-Fi's servers in
    /// the file `servers` and another service's in `servers-<service>`. The
    /// default route uses Wi-Fi, or the device named in the file `device`. With `refuse`, setting servers does nothing, like a user
    /// without the right.
    // Fakes the system tool with a shell script, so it runs on Unix only.
    #[cfg(unix)]
    fn tools(dir: &Path, servers: &str, refuse: bool) -> DnsSettings {
        fs::write(dir.join("servers"), servers).unwrap();
        fs::write(dir.join("order"), ORDER).unwrap();
        let d = dir.display();
        let set = if refuse {
            "echo 'requires admin privileges'".to_owned()
        } else {
            r#"shift 2; if [ "$1" = Empty ]; then : > "$f"; else printf '%s\n' "$@" > "$f"; fi"#
                .to_owned()
        };
        let networksetup = dir.join("networksetup");
        fs::write(
            &networksetup,
            format!(
                r#"#!/bin/sh
f="{d}/servers"
[ "$2" = Wi-Fi ] || f="{d}/servers-$2"
case "$1" in
  -listnetworkserviceorder) cat "{d}/order" ;;
  -getdnsservers) if [ -s "$f" ]; then cat "$f"; else echo "There aren't any DNS Servers set on $2."; fi ;;
  -setdnsservers) {set} ;;
esac
"#
            ),
        )
        .unwrap();
        let route = dir.join("route");
        fs::write(
            &route,
            format!(
                "#!/bin/sh\necho '   route to: default'\necho \"  interface: $(cat '{d}/device' 2>/dev/null || echo en1)\"\n"
            ),
        )
        .unwrap();
        for script in [&networksetup, &route] {
            fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        DnsSettings::with_tools(networksetup, route, dir)
    }

    #[cfg(unix)]
    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().unwrap()).collect()
    }

    #[test]
    fn finds_the_service_of_a_device_and_skips_disabled_ones() {
        assert_eq!(service_for_device(ORDER, "en1").as_deref(), Some("Wi-Fi"));
        assert_eq!(
            service_for_device(ORDER, "en0").as_deref(),
            Some("Ethernet")
        );
        assert_eq!(service_for_device(ORDER, "utun3"), None);
    }

    #[test]
    #[cfg(unix)]
    fn reads_automatic_and_manual_servers() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "", false);
        let state = settings.state().unwrap();
        assert_eq!(state.service.as_deref(), Some("Wi-Fi"));
        assert!(state.servers.is_empty());
        assert_eq!(state.saved, None);
    }

    #[test]
    #[cfg(unix)]
    fn a_change_is_recorded_and_restore_puts_the_original_back() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);

        let changed = settings.set(&ips(&["1.1.1.1", "1.0.0.1"])).unwrap();
        assert_eq!(changed.servers, ["1.1.1.1", "1.0.0.1"]);
        assert_eq!(
            changed.saved,
            Some(SavedDns {
                service: "Wi-Fi".into(),
                servers: vec!["192.168.1.1".into()],
            })
        );

        // A second change keeps the first record: Restore goes to the original.
        settings.set(&ips(&["9.9.9.9"])).unwrap();
        assert_eq!(settings.saved().unwrap().servers, ["192.168.1.1"]);

        let restored = settings.restore().unwrap();
        assert_eq!(restored.servers, ["192.168.1.1"]);
        assert_eq!(restored.saved, None);
        assert!(!settings.restore_pending());
    }

    #[test]
    #[cfg(unix)]
    fn a_change_on_another_network_goes_to_that_network() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);
        settings.set(&ips(&["1.1.1.1"])).unwrap();

        // The computer moves to the cable.
        fs::write(dir.path().join("device"), "en0").unwrap();
        let changed = settings.set(&ips(&["9.9.9.9"])).unwrap();
        assert_eq!(changed.service.as_deref(), Some("Ethernet"));
        assert_eq!(changed.servers, ["9.9.9.9"]);
        // Wi-Fi has its own servers again, and Restore is for the cable.
        assert_eq!(
            fs::read_to_string(dir.path().join("servers")).unwrap(),
            "192.168.1.1\n"
        );
        assert_eq!(
            changed.saved,
            Some(SavedDns {
                service: "Ethernet".into(),
                servers: Vec::new(),
            })
        );

        assert!(settings.restore().unwrap().servers.is_empty());
        assert!(!settings.restore_pending());
    }

    #[test]
    #[cfg(unix)]
    fn automatic_servers_come_back_as_automatic() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "", false);
        settings.set(&ips(&["8.8.8.8"])).unwrap();
        let restored = settings.restore().unwrap();
        assert!(restored.servers.is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_refused_change_is_an_error_and_restore_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", true);
        assert!(settings.set(&ips(&["1.1.1.1"])).is_err());
        assert_eq!(
            fs::read_to_string(dir.path().join("servers")).unwrap(),
            "192.168.1.1\n"
        );
        assert!(!settings.restore_pending());
    }

    #[test]
    #[cfg(unix)]
    fn a_record_that_cannot_be_read_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "1.1.1.1\n", false);
        fs::write(dir.path().join(RESTORE_FILE), "{ not a record").unwrap();
        // Nothing can be undone, so nothing waits to be.
        assert!(!settings.restore_pending());
        assert_eq!(settings.state().unwrap().saved, None);

        assert_eq!(settings.restore().unwrap().servers, ["1.1.1.1"]);
        assert!(!dir.path().join(RESTORE_FILE).exists());

        // A change after it records what is there now.
        fs::write(dir.path().join(RESTORE_FILE), "{ not a record").unwrap();
        settings.set(&ips(&["9.9.9.9"])).unwrap();
        assert_eq!(settings.saved().unwrap().servers, ["1.1.1.1"]);
    }

    #[test]
    fn lists_every_service_with_disabled_ones() {
        assert_eq!(
            service_names(ORDER),
            ["Ethernet", "Old VPN", "Wi-Fi", "Kaspersky VPN"]
        );
        assert!(service_names("networksetup: command failed").is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_service_that_is_gone_does_not_block_restoring() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);
        settings.set(&ips(&["1.1.1.1"])).unwrap();

        // The Wi-Fi adapter is taken out; the cable carries the route.
        fs::write(
            dir.path().join("order"),
            "(1) Ethernet\n(Hardware Port: Ethernet, Device: en0)\n",
        )
        .unwrap();
        fs::write(dir.path().join("device"), "en0").unwrap();
        let restored = settings.restore().unwrap();
        assert_eq!(restored.service.as_deref(), Some("Ethernet"));
        assert!(!settings.restore_pending());
        // Nothing was written to the service that is gone.
        assert_eq!(
            fs::read_to_string(dir.path().join("servers")).unwrap(),
            "1.1.1.1\n"
        );

        // With a list that cannot be read the service counts as there, and
        // gets its servers back.
        settings.set(&ips(&["9.9.9.9"])).unwrap();
        fs::write(dir.path().join("order"), "").unwrap();
        let _ = settings.restore();
        assert_eq!(
            fs::read_to_string(dir.path().join("servers-Ethernet")).unwrap(),
            ""
        );
    }

    #[test]
    #[cfg(unix)]
    fn restore_without_a_change_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);
        assert_eq!(settings.restore().unwrap().servers, ["192.168.1.1"]);
    }

    #[test]
    fn quoting_survives_odd_service_names() {
        assert_eq!(shell_quote("Joe's Wi-Fi"), r"'Joe'\''s Wi-Fi'");
        assert_eq!(applescript_escape(r#"a "b" \c"#), r#"a \"b\" \\c"#);
    }
}
