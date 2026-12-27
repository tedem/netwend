//! Changing which DNS servers this computer uses, and putting them back.
//!
//! On macOS the servers belong to a network service such as Wi-Fi, set with
//! `networksetup`. Netwend changes the service the default route goes out of.
//! Before its first change it writes what the service had to
//! `dns-restore.json`, so the original settings come back even after a
//! restart or from the CLI. Changing them needs an administrator; when
//! `networksetup` alone is refused, macOS's own password dialog asks.
//!
//! Only macOS is supported so far; on Windows the servers are changed in
//! Settings.

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::admin::{self, AdminError};
use crate::files::{self, Lock};
use crate::netservice::{self, Tools};
use crate::{Error, Result};

pub use crate::netservice::service_for_device;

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
    /// What the user should hear about this call: that Netwend's record of
    /// the servers from before couldn't be read, so they can't be put back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

pub struct DnsSettings {
    tools: Tools,
    /// For the administrator dialog; `None` never asks.
    osascript: Option<PathBuf>,
    restore_path: PathBuf,
    /// Where the lock that guards the record is.
    data_dir: PathBuf,
}

impl DnsSettings {
    pub fn new(data_dir: &Path) -> Self {
        DnsSettings {
            tools: Tools::system(),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            restore_path: data_dir.join(RESTORE_FILE),
            data_dir: data_dir.to_owned(),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        DnsSettings {
            tools: Tools::stand_ins(networksetup, route),
            osascript: None,
            restore_path: data_dir.join(RESTORE_FILE),
            data_dir: data_dir.to_owned(),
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
    /// record that can't be read undoes nothing, so it doesn't count.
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
                warning: None,
            });
        }
        let service = self.active_service()?;
        let servers = self.servers_of(&service)?;
        Ok(DnsState {
            supported: true,
            service: Some(service),
            servers,
            saved: self.saved(),
            warning: None,
        })
    }

    fn lock(&self) -> Result<Lock> {
        files::lock_records(&self.data_dir).map_err(|source| Error::Io {
            path: self.data_dir.clone(),
            source,
        })
    }

    /// Moves a record that is there but can't be read out of the way, and
    /// returns what to tell the user. `None` when there is no such record.
    fn set_unreadable_aside(&self) -> Result<Option<String>> {
        if self.saved().is_some() || !self.restore_path.exists() {
            return Ok(None);
        }
        let aside = files::set_aside(&self.restore_path).map_err(|source| Error::Io {
            path: self.restore_path.clone(),
            source,
        })?;
        let lost = "Netwend's record of the DNS servers from before couldn't be read, so they can't be put back: Set them yourself, or choose Automatic";
        Ok(Some(match aside {
            Some(aside) => format!("{lost}. The record is kept as {}", aside.display()),
            None => lost.to_owned(),
        }))
    }

    /// Sets the active service's DNS servers; an empty list goes back to the
    /// network's own. The first change records what was there.
    pub fn set(&self, servers: &[IpAddr]) -> Result<DnsState> {
        self.ensure_supported()?;
        if servers.len() > 4 {
            return Err(Error::InvalidConfig("at most four DNS servers".into()));
        }
        // From reading the record to writing it nothing else may change
        // it: The CLI and the app share it.
        let _lock = self.lock()?;
        let service = self.active_service()?;
        // A record that can't be read says nothing about what was there.
        // It is kept aside, and the servers in place now are the ones this
        // change records.
        let warning = self.set_unreadable_aside()?;
        // A change made on another network is put back first: The record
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
        Ok(DnsState {
            warning,
            ..self.state()?
        })
    }

    /// Puts back what the service had before Netwend's first change.
    pub fn restore(&self) -> Result<DnsState> {
        self.ensure_supported()?;
        let _lock = self.lock()?;
        let Some(saved) = self.saved() else {
            // A record that can't be read says nothing about what was
            // there: The servers stay as they are, the record is kept
            // aside, and the caller hears of it.
            let warning = self.set_unreadable_aside()?;
            return Ok(DnsState {
                warning,
                ..self.state()?
            });
        };
        self.put_back(&saved)?;
        self.remove_saved()?;
        self.state()
    }

    /// Gives the recorded service its servers back. A service that is gone,
    /// such as an adapter taken out, has nothing left to put back.
    fn put_back(&self, saved: &SavedDns) -> Result<()> {
        if !self.tools.has_service(&saved.service) {
            return Ok(());
        }
        self.apply(&saved.service, &saved.servers)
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
        let text = serde_json::to_string(saved).expect("saved DNS serializes");
        // Whole or not at all: A record cut short couldn't be read, and the
        // servers to go back to would be lost.
        crate::config::write_atomic(&self.restore_path, text.as_bytes())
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
        let _ = run(&self.tools.networksetup, &args);
        if self.servers_of(service)? == servers {
            return Ok(());
        }
        let Some(osascript) = &self.osascript else {
            return Err(Error::Adapter(format!(
                "the DNS servers of {service} didn't change"
            )));
        };
        let line: Vec<String> = std::iter::once(self.tools.networksetup.display().to_string())
            .chain(args.iter().cloned())
            .collect();
        let prompt = format!("Netwend wants to change the DNS servers of {service}.");
        admin::run_as_admin(osascript, &admin::shell_line(&[line]), &prompt).map_err(|error| {
            Error::Adapter(match error {
                AdminError::Canceled => "Canceled; nothing was changed".into(),
                AdminError::Failed(why) => format!("changing DNS failed: {why}"),
            })
        })?;
        if self.servers_of(service)? == servers {
            Ok(())
        } else {
            Err(Error::Adapter(format!(
                "the DNS servers of {service} didn't change"
            )))
        }
    }

    /// Servers set by hand on `service`, in order; empty when automatic.
    fn servers_of(&self, service: &str) -> Result<Vec<String>> {
        let output = run(
            &self.tools.networksetup,
            &["-getdnsservers".to_owned(), service.to_owned()],
        )?;
        Ok(output
            .lines()
            .map(str::trim)
            .filter(|line| line.parse::<IpAddr>().is_ok())
            .map(str::to_owned)
            .collect())
    }

    /// The service this computer reaches the internet through.
    fn active_service(&self) -> Result<String> {
        self.tools.active_service().map_err(Error::Adapter)
    }
}

fn run(program: &Path, args: &[String]) -> Result<String> {
    netservice::run(program, args).map_err(Error::Adapter)
}

// Every test fakes the system's tools with shell scripts, so they run on
// Unix only.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const ORDER: &str = "An asterisk (*) denotes that a network service is disabled.\n(1) Ethernet\n(Hardware Port: Ethernet, Device: en0)\n\n(*) Old VPN\n(Hardware Port: VPN, Device: en1)\n\n(2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en1)\n\n(3) Kaspersky VPN\n(Hardware Port: com.example, Device: )\n";

    /// Stand-ins for `networksetup` and `route` that keep Wi-Fi's servers in
    /// the file `servers` and another service's in `servers-<service>`. The
    /// default route uses Wi-Fi, or the device named in the file `device`. With `refuse`, setting servers does nothing, like a user
    /// without the right.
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

    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().unwrap()).collect()
    }

    #[test]
    fn reads_automatic_and_manual_servers() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "", false);
        let state = settings.state().unwrap();
        assert_eq!(state.service.as_deref(), Some("Wi-Fi"));
        assert!(state.servers.is_empty());
        assert_eq!(state.saved, None);
    }

    #[test]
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
    fn automatic_servers_come_back_as_automatic() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "", false);
        settings.set(&ips(&["8.8.8.8"])).unwrap();
        let restored = settings.restore().unwrap();
        assert!(restored.servers.is_empty());
    }

    #[test]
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
    fn a_record_that_cannot_be_read_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "1.1.1.1\n", false);
        fs::write(dir.path().join(RESTORE_FILE), "{ not a record").unwrap();
        // Nothing can be undone, so nothing waits to be.
        assert!(!settings.restore_pending());
        assert_eq!(settings.state().unwrap().saved, None);

        // Restore changes nothing, says why, and keeps the record aside.
        let restored = settings.restore().unwrap();
        assert_eq!(restored.servers, ["1.1.1.1"]);
        let warning = restored.warning.expect("the caller hears of it");
        assert!(warning.contains("couldn't be read"), "{warning}");
        assert!(!dir.path().join(RESTORE_FILE).exists());
        let aside = dir.path().join(format!("{RESTORE_FILE}.unreadable"));
        assert_eq!(fs::read_to_string(&aside).unwrap(), "{ not a record");
        // Nothing left to tell the next time.
        assert_eq!(settings.restore().unwrap().warning, None);

        // A change after it records what is there now, and says so too.
        fs::write(dir.path().join(RESTORE_FILE), "{ not a record").unwrap();
        let changed = settings.set(&ips(&["9.9.9.9"])).unwrap();
        assert!(changed.warning.is_some());
        assert_eq!(settings.saved().unwrap().servers, ["1.1.1.1"]);
    }

    #[test]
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

        // With a list that can't be read the service counts as there, and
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
    fn restore_without_a_change_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);
        assert_eq!(settings.restore().unwrap().servers, ["192.168.1.1"]);
    }
}
