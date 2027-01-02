//! Changing which DNS servers this computer uses, and putting them back.
//!
//! On macOS the servers belong to a network service such as Wi-Fi, set with
//! `networksetup`. Netwend changes the service the default route goes out of.
//! Before its first change it writes what the service had to
//! `dns-restore.json`, so the original settings come back even after a
//! restart or from the CLI. Changing them needs an administrator; when
//! `networksetup` alone is refused, macOS's own password dialog asks.
//!
//! On Windows they belong to a network connection such as Ethernet, for IPv4
//! and IPv6 apart, and Windows asks for an administrator ([`dns_windows`]).
//!
//! [`dns_windows`]: crate::dns_windows

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::admin::{self, AdminError};
use crate::dns_windows::{self, Connection, Connections, HttpsChange, HttpsServer};
use crate::encrypted_dns;
use crate::files::{self, Lock};
use crate::netservice::{self, Tools};
use crate::{Error, Result};

pub use crate::netservice::service_for_device;

const RESTORE_FILE: &str = "dns-restore.json";

/// Keeps the records of Windows connections whose adapter was out when their
/// servers should have gone back. Windows remembers an adapter's servers, so
/// Netwend's are there again when it returns.
const WAITING_FILE: &str = "dns-waiting.json";

/// A public resolver with its addresses, offered as a one-click choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    /// On Windows the IPv6 ones too: It would otherwise go on asking the
    /// network's own over IPv6.
    pub servers: Vec<&'static str>,
    pub note: &'static str,
}

/// The public resolvers to choose from on this system.
pub fn presets() -> Vec<Preset> {
    presets_with(cfg!(windows))
}

fn presets_with(ipv6: bool) -> Vec<Preset> {
    let preset = |id, name, ipv4: [&'static str; 2], six: [&'static str; 2], note| Preset {
        id,
        name,
        servers: ipv4
            .into_iter()
            .chain(six.into_iter().filter(|_| ipv6))
            .collect(),
        note,
    };
    vec![
        preset(
            "cloudflare",
            "Cloudflare",
            ["1.1.1.1", "1.0.0.1"],
            ["2606:4700:4700::1111", "2606:4700:4700::1001"],
            "Fast, logs kept for 24 hours",
        ),
        preset(
            "google",
            "Google",
            ["8.8.8.8", "8.8.4.4"],
            ["2001:4860:4860::8888", "2001:4860:4860::8844"],
            "Widely used",
        ),
        preset(
            "quad9",
            "Quad9",
            ["9.9.9.9", "149.112.112.112"],
            ["2620:fe::fe", "2620:fe::9"],
            "Blocks known malicious domains",
        ),
        preset(
            "adguard",
            "AdGuard",
            ["94.140.14.14", "94.140.15.15"],
            ["2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff"],
            "Blocks ads and trackers",
        ),
    ]
}

/// What a network service had before Netwend first changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDns {
    pub service: String,
    /// On Windows, the connection's id, which stays when its name changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    /// Empty means the servers came from the network (DHCP).
    pub servers: Vec<String>,
    /// Those of `servers` that Windows kept for one network only. Netwend
    /// can set servers for the whole connection alone, so these aren't
    /// written back: They would then hold on every other network too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub per_network: Vec<String>,
    /// How Windows asked the servers before that Netwend turned HTTPS on for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub https: Vec<SavedHttps>,
}

/// How Windows asked a server before Netwend turned HTTPS on for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHttps {
    pub server: IpAddr,
    /// Whether Windows had it on its list of servers it can ask over HTTPS.
    pub listed: bool,
    pub on: bool,
    pub fallback: bool,
}

/// Whether the servers in use are asked over HTTPS, where the network can't
/// read or change the answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DnsEncryption {
    On,
    /// At least one isn't, and choosing the servers again turns it on.
    Off,
    /// This Windows can't, or a policy forbids it.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsState {
    pub supported: bool,
    /// The network service the default route uses, such as `Wi-Fi`.
    pub service: Option<String>,
    /// Servers set by hand on that service; empty when they come from the network.
    pub servers: Vec<String>,
    /// Servers of the network that Windows asks next to those set by hand:
    /// It keeps the IPv4 and IPv6 ones apart.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub network: Vec<String>,
    /// The connection has no IPv6, so it takes IPv4 servers only.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ipv4_only: bool,
    /// Windows only, and `None` when nothing is known of the servers: They
    /// come from the network, or aren't those of a known provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption: Option<DnsEncryption>,
    /// Windows only: the known servers for which [`DnsSettings::set`] can
    /// turn HTTPS on or off. One the person turned it on for isn't among them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub encryptable: Vec<String>,
    /// What "Restore" puts back, while a change of Netwend's is in place.
    pub saved: Option<SavedDns>,
    /// What the user should hear about this call, one thing a line: that
    /// some servers from before couldn't be put back, and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// A network service and its servers, whatever the system.
struct Active {
    service: String,
    interface: Option<String>,
    servers: Vec<String>,
    per_network: Vec<String>,
    network: Vec<String>,
    ipv4_only: bool,
    https: Option<Vec<HttpsServer>>,
    https_by_hand: Vec<IpAddr>,
}

impl Active {
    fn is_encrypted(&self, ip: &IpAddr) -> bool {
        let list = self.https.iter().flatten();
        self.https_by_hand.contains(ip) || list.into_iter().any(|one| one.server == *ip && one.on)
    }

    /// Those of `servers` that can be asked over HTTPS and aren't yet.
    fn to_encrypt(&self, servers: &[String]) -> Vec<HttpsChange> {
        if self.https.is_none() {
            return Vec::new();
        }
        addresses(servers)
            .into_iter()
            .filter(|ip| !self.is_encrypted(ip))
            .filter_map(|ip| Some(HttpsChange::On(ip, encrypted_dns::url_of(&ip)?)))
            .collect()
    }

    /// What takes HTTPS off those of `servers` that Netwend turned it on
    /// for, as `saved` says. One the person turned it on for keeps it.
    fn to_decrypt(&self, servers: &[String], saved: Option<&SavedDns>) -> Vec<HttpsChange> {
        let servers = addresses(servers);
        let listed = self.https.as_deref().unwrap_or_default();
        let back = saved.map_or_else(Vec::new, |saved| https_back(listed, saved));
        back.into_iter()
            .filter(|change| servers.contains(change.server()))
            .collect()
    }

    fn encryptable(&self, saved: Option<&SavedDns>) -> Vec<String> {
        let all: Vec<String> = encrypted_dns::servers().map(|ip| ip.to_string()).collect();
        let on = self.to_encrypt(&all);
        let off = self.to_decrypt(&all, saved);
        let changes = on.iter().chain(&off);
        changes.map(|change| change.server().to_string()).collect()
    }

    fn encryption(&self) -> Option<DnsEncryption> {
        self.interface.as_ref()?;
        let servers = addresses(&self.servers);
        if servers.iter().all(|ip| self.is_encrypted(ip)) {
            // One of the network's next to them is still asked in the open.
            let on = !servers.is_empty() && self.network.is_empty();
            return on.then_some(DnsEncryption::On);
        }
        let known = servers
            .iter()
            .any(|ip| !self.is_encrypted(ip) && encrypted_dns::url_of(ip).is_some());
        known.then_some(if self.https.is_some() {
            DnsEncryption::Off
        } else {
            DnsEncryption::Unavailable
        })
    }
}

impl From<Connection> for Active {
    fn from(found: Connection) -> Self {
        Active {
            service: found.name,
            interface: Some(found.id),
            servers: found.servers,
            per_network: found.per_network,
            network: found.network,
            ipv4_only: !found.ipv6,
            https: found.https,
            https_by_hand: found.https_by_hand,
        }
    }
}

/// How often a change on Windows is looked for before it counts as refused.
const WINDOWS_LOOKS: usize = 4;

pub struct DnsSettings {
    /// Set on Windows, where it takes the place of `tools`.
    windows: Option<Box<dyn Connections>>,
    tools: Tools,
    /// For the administrator dialog; `None` never asks.
    osascript: Option<PathBuf>,
    restore_path: PathBuf,
    waiting_path: PathBuf,
    /// Where the lock that guards the record is.
    data_dir: PathBuf,
}

impl DnsSettings {
    pub fn new(data_dir: &Path) -> Self {
        DnsSettings {
            windows: cfg!(windows).then(|| Box::new(dns_windows::System) as Box<dyn Connections>),
            tools: Tools::system(),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
            restore_path: data_dir.join(RESTORE_FILE),
            waiting_path: data_dir.join(WAITING_FILE),
            data_dir: data_dir.to_owned(),
        }
    }

    /// Uses other programs in place of the system's, for tests.
    pub fn with_tools(networksetup: PathBuf, route: PathBuf, data_dir: &Path) -> Self {
        DnsSettings {
            windows: None,
            tools: Tools::stand_ins(networksetup, route),
            osascript: None,
            restore_path: data_dir.join(RESTORE_FILE),
            waiting_path: data_dir.join(WAITING_FILE),
            data_dir: data_dir.to_owned(),
        }
    }

    pub fn supported() -> bool {
        cfg!(any(target_os = "macos", windows))
    }

    pub fn saved(&self) -> Option<SavedDns> {
        let text = fs::read_to_string(&self.restore_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// The records of connections whose adapter was out; Windows only.
    fn waiting(&self) -> Vec<SavedDns> {
        fs::read_to_string(&self.waiting_path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write_waiting(&self, waiting: &[SavedDns]) -> Result<()> {
        if waiting.is_empty() {
            return match fs::remove_file(&self.waiting_path) {
                Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(Error::Io {
                    path: self.waiting_path.clone(),
                    source,
                }),
                _ => Ok(()),
            };
        }
        let text = serde_json::to_string(waiting).expect("saved DNS serializes");
        crate::config::write_atomic(&self.waiting_path, text.as_bytes())
    }

    /// Takes the record of this connection off the waiting ones.
    fn stop_waiting(&self, interface: Option<&str>) -> Result<()> {
        let mut waiting = self.waiting();
        waiting.retain(|saved| saved.interface.as_deref() != interface);
        self.write_waiting(&waiting)
    }

    /// Whether the connection of a record from Windows is there. One that
    /// can't be asked about counts as gone: Its record then stays.
    fn is_there(&self, saved: &SavedDns) -> bool {
        match (&self.windows, &saved.interface) {
            (Some(windows), Some(id)) => windows.read(Some(id)).is_ok_and(|found| found.is_some()),
            _ => false,
        }
    }

    /// What Restore puts back now: the last change, or one whose adapter was
    /// out and has returned.
    fn to_restore(&self) -> Option<SavedDns> {
        self.saved().or_else(|| {
            self.waiting()
                .into_iter()
                .find(|saved| self.is_there(saved))
        })
    }

    /// The name of a connection whose adapter was out when its servers should
    /// have gone back, and whose record still waits for it; Windows only.
    pub fn waits_for(&self) -> Option<String> {
        let first = self.waiting().into_iter().next();
        first.map(|saved| saved.service)
    }

    /// Whether a record is there that can't be read, so that nobody knows
    /// what to put back.
    pub fn unreadable(&self) -> bool {
        (self.restore_path.exists() && self.saved().is_none())
            || (self.waiting_path.exists() && self.waiting().is_empty())
    }

    /// Whether a change of Netwend's is in place that Restore can undo. A
    /// record that can't be read undoes nothing, so it doesn't count.
    pub fn restore_pending(&self) -> bool {
        self.to_restore().is_some()
    }

    pub fn state(&self) -> Result<DnsState> {
        if !Self::supported() && self.osascript.is_some() {
            return Ok(DnsState {
                supported: false,
                service: None,
                servers: Vec::new(),
                network: Vec::new(),
                ipv4_only: false,
                encryption: None,
                encryptable: Vec::new(),
                saved: None,
                warning: None,
            });
        }
        let active = self.active()?;
        Ok(DnsState {
            supported: true,
            encryption: active.encryption(),
            encryptable: active.encryptable(self.saved().as_ref()),
            service: Some(active.service),
            servers: active.servers,
            network: active.network,
            ipv4_only: active.ipv4_only,
            saved: self.to_restore(),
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
    /// network's own. The first change records what was there. On Windows,
    /// `encrypt` says whether the servers are asked over HTTPS: With `false`,
    /// what Netwend turned on for them goes off again. macOS needs a profile
    /// for that, see [`encrypted_dns`].
    pub fn set(&self, servers: &[IpAddr], encrypt: bool) -> Result<DnsState> {
        self.ensure_supported()?;
        if servers.len() > 4 {
            return Err(Error::InvalidConfig("at most four DNS servers".into()));
        }
        // From reading the record to writing it nothing else may change
        // it: The CLI and the app share it.
        let _lock = self.lock()?;
        let mut active = self.active()?;
        let wanted = wanted(servers, &active)?;
        // A record that can't be read says nothing about what was there.
        // It is kept aside, and the servers in place now are the ones this
        // change records.
        let mut warnings: Vec<String> = self.set_unreadable_aside()?.into_iter().collect();
        // A change made on another network is put back first: The record
        // holds one service, and the screen shows the active one.
        if let Some(saved) = self.saved()
            && !is_for(&saved, &active)
        {
            warnings.extend(self.put_back(&saved)?);
            self.remove_saved()?;
            // HTTPS holds for every connection, so it may be off here now.
            active = self.active()?;
        }
        // This connection has Netwend's servers from before its adapter was
        // taken out: What it had before those is what Restore goes back to.
        if self.saved().is_none()
            && let Some(earlier) = self.waiting().iter().find(|saved| is_for(saved, &active))
        {
            self.write_saved(earlier)?;
            self.stop_waiting(earlier.interface.as_deref())?;
        }
        let recorded_now = self.saved().is_none();
        if recorded_now {
            let before = SavedDns {
                service: active.service.clone(),
                interface: active.interface.clone(),
                servers: active.servers.clone(),
                per_network: active.per_network.clone(),
                https: Vec::new(),
            };
            self.write_saved(&before)?;
        }
        let https = if encrypt {
            active.to_encrypt(&wanted)
        } else {
            active.to_decrypt(&wanted, self.saved().as_ref())
        };
        self.record_https(&active, &https)?;
        let target = (active.service.as_str(), active.interface.as_deref());
        if let Err(error) = self.apply(target, &wanted, &https) {
            // Nothing changed, so there is nothing to undo. On Windows a
            // change can fail halfway, and then the record is still needed.
            let same = |now: Active| now.servers == active.servers && now.https == active.https;
            if recorded_now && self.active().is_ok_and(same) {
                let _ = fs::remove_file(&self.restore_path);
            }
            return Err(error);
        }
        let mut state = self.state_with(warnings)?;
        if encrypt && !https.is_empty() && state.encryption == Some(DnsEncryption::Off) {
            let told = "Windows set the DNS servers but didn't turn on HTTPS for them, so your network can still read and change the answers";
            state.warning = Some(match state.warning {
                Some(before) => format!("{before}\n{told}"),
                None => told.to_owned(),
            });
        }
        Ok(state)
    }

    /// Adds to the record how Windows asks the servers that HTTPS is about to
    /// be turned on for. One that a record already has keeps what it says:
    /// Windows's list holds for every connection, so what is there now may be
    /// Netwend's own.
    fn record_https(&self, active: &Active, changes: &[HttpsChange]) -> Result<()> {
        let Some(mut saved) = self.saved().filter(|_| !changes.is_empty()) else {
            return Ok(());
        };
        let waiting = self.waiting();
        for change in changes {
            let HttpsChange::On(ip, _) = change else {
                continue;
            };
            if saved.https.iter().any(|known| known.server == *ip) {
                continue;
            }
            let earlier = waiting.iter().flat_map(|other| &other.https);
            let mut list = active.https.iter().flatten();
            let now = list.find(|one| one.server == *ip);
            saved.https.push(
                earlier
                    .into_iter()
                    .find(|known| known.server == *ip)
                    .cloned()
                    .unwrap_or(SavedHttps {
                        server: *ip,
                        listed: now.is_some(),
                        on: now.is_some_and(|one| one.on),
                        fallback: now.is_some_and(|one| one.fallback),
                    }),
            );
        }
        self.write_saved(&saved)
    }

    /// Puts back what the service had before Netwend's first change, and
    /// what an adapter that was out then and has returned had.
    pub fn restore(&self) -> Result<DnsState> {
        self.ensure_supported()?;
        let _lock = self.lock()?;
        let mut warnings = Vec::new();
        if let Some(saved) = self.saved() {
            warnings.extend(self.put_back(&saved)?);
            self.remove_saved()?;
        } else {
            // A record that can't be read says nothing about what was
            // there: The servers stay as they are, the record is kept
            // aside, and the caller hears of it.
            warnings.extend(self.set_unreadable_aside()?);
        }
        for returned in self.waiting() {
            if self.is_there(&returned) {
                warnings.extend(self.put_back(&returned)?);
                self.stop_waiting(returned.interface.as_deref())?;
            }
        }
        self.state_with(warnings)
    }

    fn state_with(&self, warnings: Vec<String>) -> Result<DnsState> {
        Ok(DnsState {
            warning: (!warnings.is_empty()).then(|| warnings.join("\n")),
            ..self.state()?
        })
    }

    /// Gives the recorded service its servers back, and returns what the
    /// user should hear. A service that is gone from macOS has nothing left
    /// to put back. On Windows its adapter may only be out, and the record
    /// then waits for it.
    fn put_back(&self, saved: &SavedDns) -> Result<Option<String>> {
        if let Some(windows) = &self.windows {
            // A record without an id isn't one from Windows.
            let Some(id) = &saved.interface else {
                return Ok(None);
            };
            if windows.read(Some(id)).map_err(Error::Adapter)?.is_none() {
                let mut waiting = self.waiting();
                if !waiting
                    .iter()
                    .any(|other| other.interface == saved.interface)
                {
                    waiting.push(saved.clone());
                    self.write_waiting(&waiting)?;
                }
                return Ok(Some(format!(
                    "{} isn't connected, so its DNS servers weren't put back. Connect it, then choose \"Restore\" again",
                    saved.service
                )));
            }
            return put_back_on_windows(windows.as_ref(), saved);
        }
        if self.tools.has_service(&saved.service) {
            self.apply((saved.service.as_str(), None), &saved.servers, &[])?;
        }
        Ok(None)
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
                "changing DNS servers is only supported on macOS and Windows so far".into(),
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
    /// take, asks for an administrator and tries once more. `https` is for
    /// Windows only.
    fn apply(
        &self,
        (service, interface): (&str, Option<&str>),
        servers: &[String],
        https: &[HttpsChange],
    ) -> Result<()> {
        if let Some(windows) = &self.windows {
            let target = (service, interface);
            return apply_on_windows(windows.as_ref(), target, servers, https, |found| {
                found.servers.clone()
            });
        }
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
            return Err(unchanged(service));
        };
        let line: Vec<String> = std::iter::once(self.tools.networksetup.display().to_string())
            .chain(args.iter().cloned())
            .collect();
        let prompt = format!("Netwend wants to change the DNS servers of {service}.");
        admin::run_as_admin(osascript, &admin::shell_line(&[line]), &prompt).map_err(refused)?;
        if self.servers_of(service)? == servers {
            Ok(())
        } else {
            Err(unchanged(service))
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
    fn active(&self) -> Result<Active> {
        if let Some(windows) = &self.windows {
            return match windows.read(None).map_err(Error::Adapter)? {
                Some(found) => Ok(found.into()),
                None => Err(Error::Adapter(
                    "no network connection reaches the internet".into(),
                )),
            };
        }
        let service = self.tools.active_service().map_err(Error::Adapter)?;
        Ok(Active {
            servers: self.servers_of(&service)?,
            service,
            interface: None,
            per_network: Vec::new(),
            network: Vec::new(),
            ipv4_only: false,
            https: None,
            https_by_hand: Vec::new(),
        })
    }
}

fn addresses(servers: &[String]) -> Vec<IpAddr> {
    servers.iter().filter_map(|ip| ip.parse().ok()).collect()
}

/// Whether the record is about this service.
fn is_for(saved: &SavedDns, active: &Active) -> bool {
    match &active.interface {
        Some(_) => saved.interface == active.interface,
        None => saved.service == active.service,
    }
}

/// The servers to set, as they read back afterward: on Windows the IPv4
/// ones first, and without the IPv6 ones where the connection has no IPv6.
fn wanted(servers: &[IpAddr], active: &Active) -> Result<Vec<String>> {
    let text = |list: &[IpAddr]| list.iter().map(IpAddr::to_string).collect();
    if active.interface.is_none() {
        return Ok(text(servers));
    }
    let (mut sorted, six): (Vec<IpAddr>, Vec<IpAddr>) = servers.iter().partition(|ip| ip.is_ipv4());
    if !active.ipv4_only {
        sorted.extend(six);
    } else if sorted.is_empty() && !six.is_empty() {
        return Err(Error::InvalidConfig(
            "this connection has no IPv6, so it needs an IPv4 address".into(),
        ));
    }
    Ok(text(&sorted))
}

/// The servers set by hand for the connection itself, whatever network it's in.
fn of_connection(found: &Connection) -> Vec<String> {
    let for_network = |ip: &&String| found.per_network.contains(ip);
    let own = found.servers.iter().filter(|ip| !for_network(ip));
    own.cloned().collect()
}

/// Gives a Windows connection its servers back. Those it had for one network
/// only aren't set for the whole connection: Windows may use them again by
/// itself, and when it doesn't, the user hears which they were. HTTPS goes
/// back to how it was too.
fn put_back_on_windows(windows: &dyn Connections, saved: &SavedDns) -> Result<Option<String>> {
    let for_network = |ip: &&String| saved.per_network.contains(ip);
    let own = saved.servers.iter().filter(|ip| !for_network(ip));
    let own: Vec<String> = own.cloned().collect();
    let interface = saved.interface.as_deref();
    let found = windows.read(interface).map_err(Error::Adapter)?;
    let left = |now: Connection| https_back(now.https.as_deref().unwrap_or_default(), saved);
    let https = found.map_or_else(Vec::new, left);
    let target = (saved.service.as_str(), interface);
    apply_on_windows(windows, target, &own, &https, of_connection)?;
    if saved.per_network.is_empty() && https.is_empty() {
        return Ok(None);
    }
    let now = windows.read(interface).map_err(Error::Adapter)?;
    let mut warnings = Vec::new();
    let in_use = |now: &Connection| saved.per_network.iter().all(|ip| now.servers.contains(ip));
    if !saved.per_network.is_empty() && !now.as_ref().is_some_and(in_use) {
        warnings.push(format!(
            "The DNS servers {} were for one network only, so Netwend didn't set them for every network. If that network doesn't use them again, enter them in Windows Settings",
            saved.per_network.join(", ")
        ));
    }
    if now.is_some_and(|now| !left(now).is_empty()) {
        warnings.push(
            "Windows put the DNS servers back but still asks the ones Netwend set over HTTPS wherever they're used".to_owned(),
        );
    }
    Ok((!warnings.is_empty()).then(|| warnings.join("\n")))
}

/// What is left to do until Windows, whose list is `list`, asks the recorded
/// servers as before.
fn https_back(list: &[HttpsServer], saved: &SavedDns) -> Vec<HttpsChange> {
    let back = |before: &SavedHttps| {
        let now = list.iter().find(|one| one.server == before.server)?;
        if !before.listed {
            return Some(HttpsChange::Remove(before.server));
        }
        let was = HttpsServer {
            server: before.server,
            on: before.on,
            fallback: before.fallback,
        };
        (*now != was).then_some(HttpsChange::Back(was))
    };
    saved.https.iter().filter_map(back).collect()
}

/// Sets `servers` on the connection `interface`, makes the changes to HTTPS
/// in the same step, and reads the servers back with `set`, for a moment
/// again and again: Windows takes the change over in its own time.
fn apply_on_windows(
    windows: &dyn Connections,
    (service, interface): (&str, Option<&str>),
    servers: &[String],
    https: &[HttpsChange],
    set: fn(&Connection) -> Vec<String>,
) -> Result<()> {
    let read = || windows.read(interface).map_err(Error::Adapter);
    let found = read()?.ok_or_else(|| unchanged(service))?;
    // IPv4 alone also matches while the network's IPv6 servers are asked:
    // Nothing would change, so nobody is asked for permission either.
    let there = set(&found) == servers;
    if there && https.is_empty() {
        return Ok(());
    }
    let wanted = addresses(servers);
    let wanted = (!there).then_some(wanted.as_slice());
    windows.write(found.index, wanted, https).map_err(refused)?;
    for look in 0..WINDOWS_LOOKS {
        if look > 0 {
            windows.pause();
        }
        if read()?.is_some_and(|now| set(&now) == servers) {
            return Ok(());
        }
    }
    Err(unchanged(service))
}

fn unchanged(service: &str) -> Error {
    Error::Adapter(format!("the DNS servers of {service} didn't change"))
}

fn refused(error: AdminError) -> Error {
    Error::Adapter(match error {
        AdminError::Canceled => "Canceled; nothing was changed".into(),
        AdminError::Failed(why) => format!("changing DNS failed: {why}"),
    })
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

        let changed = settings.set(&ips(&["1.1.1.1", "1.0.0.1"]), true).unwrap();
        assert_eq!(changed.servers, ["1.1.1.1", "1.0.0.1"]);
        assert_eq!(
            changed.saved,
            Some(SavedDns {
                service: "Wi-Fi".into(),
                interface: None,
                servers: vec!["192.168.1.1".into()],
                per_network: Vec::new(),
                https: Vec::new(),
            })
        );

        // A second change keeps the first record: Restore goes to the original.
        settings.set(&ips(&["9.9.9.9"]), true).unwrap();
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
        settings.set(&ips(&["1.1.1.1"]), true).unwrap();

        // The computer moves to the cable.
        fs::write(dir.path().join("device"), "en0").unwrap();
        let changed = settings.set(&ips(&["9.9.9.9"]), true).unwrap();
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
                interface: None,
                servers: Vec::new(),
                per_network: Vec::new(),
                https: Vec::new(),
            })
        );

        assert!(settings.restore().unwrap().servers.is_empty());
        assert!(!settings.restore_pending());
    }

    #[test]
    fn automatic_servers_come_back_as_automatic() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "", false);
        settings.set(&ips(&["8.8.8.8"]), true).unwrap();
        let restored = settings.restore().unwrap();
        assert!(restored.servers.is_empty());
    }

    #[test]
    fn a_refused_change_is_an_error_and_restore_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", true);
        assert!(settings.set(&ips(&["1.1.1.1"]), true).is_err());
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
        let changed = settings.set(&ips(&["9.9.9.9"]), true).unwrap();
        assert!(changed.warning.is_some());
        assert_eq!(settings.saved().unwrap().servers, ["1.1.1.1"]);
    }

    #[test]
    fn a_service_that_is_gone_does_not_block_restoring() {
        let dir = tempfile::tempdir().unwrap();
        let settings = tools(dir.path(), "192.168.1.1\n", false);
        settings.set(&ips(&["1.1.1.1"]), true).unwrap();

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
        settings.set(&ips(&["9.9.9.9"]), true).unwrap();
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

#[cfg(test)]
mod windows_tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Stand-in for the connections of a Windows computer. The first one
    /// carries the default route.
    #[derive(Default)]
    struct Fake {
        connections: Vec<Connection>,
        /// How a change goes: as asked when `None`.
        fails: Option<AdminError>,
        /// The change fails after the old servers were taken away.
        halfway: bool,
        /// Servers that Windows uses again for the network in use once the
        /// connection has none of its own.
        of_network: Vec<String>,
        refuses_https: bool,
        asked: usize,
    }

    fn change_https(list: &mut Vec<HttpsServer>, changes: &[HttpsChange]) {
        for change in changes {
            let (ip, new) = match change {
                HttpsChange::On(ip, _) => (ip, Some((true, true))),
                HttpsChange::Back(was) => (&was.server, Some((was.on, was.fallback))),
                HttpsChange::Remove(ip) => (ip, None),
            };
            list.retain(|one| one.server != *ip);
            list.extend(new.map(|(on, fallback)| HttpsServer {
                server: *ip,
                on,
                fallback,
            }));
        }
    }

    struct Shared(Arc<Mutex<Fake>>);

    impl Connections for Shared {
        fn read(&self, id: Option<&str>) -> std::result::Result<Option<Connection>, String> {
            let fake = self.0.lock().unwrap();
            let mut all = fake.connections.iter();
            Ok(match id {
                Some(id) => all.find(|found| found.id == id).cloned(),
                None => all.next().cloned(),
            })
        }

        fn write(
            &self,
            index: u32,
            servers: Option<&[IpAddr]>,
            https: &[HttpsChange],
        ) -> std::result::Result<(), AdminError> {
            let mut fake = self.0.lock().unwrap();
            fake.asked += 1;
            let (fails, halfway) = (fake.fails.clone(), fake.halfway);
            let of_network = fake.of_network.clone();
            let mut all = fake.connections.iter_mut();
            let found = all.find(|found| found.index == index).unwrap();
            if servers.is_some() && (fails.is_none() || halfway) {
                found.servers.clear();
            }
            if let Some(error) = fails {
                return Err(error);
            }
            if !fake.refuses_https {
                // One list for every connection.
                for connection in &mut fake.connections {
                    change_https(connection.https.as_mut().unwrap(), https);
                }
            }
            let Some(servers) = servers else {
                return Ok(());
            };
            let mut all = fake.connections.iter_mut();
            let found = all.find(|found| found.index == index).unwrap();
            found.servers = servers.iter().map(IpAddr::to_string).collect();
            found.per_network.clear();
            if servers.is_empty() {
                found.servers.clone_from(&of_network);
                found.per_network = of_network;
            }
            Ok(())
        }

        fn pause(&self) {}
    }

    fn connection(name: &str, index: u32, servers: &[&str]) -> Connection {
        Connection {
            id: format!("{{{name}}}"),
            name: name.into(),
            index,
            ipv6: true,
            servers: servers.iter().map(|&ip| ip.into()).collect(),
            per_network: Vec::new(),
            network: Vec::new(),
            // Windows knows Cloudflare's and not AdGuard's.
            https: Some(vec![HttpsServer {
                server: "1.1.1.1".parse().unwrap(),
                on: false,
                fallback: false,
            }]),
            https_by_hand: Vec::new(),
        }
    }

    fn settings(dir: &Path, connections: Vec<Connection>) -> (DnsSettings, Arc<Mutex<Fake>>) {
        let fake = Arc::new(Mutex::new(Fake {
            connections,
            ..Fake::default()
        }));
        let settings = DnsSettings {
            windows: Some(Box::new(Shared(fake.clone()))),
            ..DnsSettings::with_tools(PathBuf::new(), PathBuf::new(), dir)
        };
        (settings, fake)
    }

    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().unwrap()).collect()
    }

    #[test]
    fn a_choice_on_windows_replaces_ipv6_servers_too() {
        for preset in presets_with(true) {
            let servers = ips(&preset.servers);
            assert_eq!(servers.iter().filter(|ip| ip.is_ipv4()).count(), 2);
            assert_eq!(servers.iter().filter(|ip| ip.is_ipv6()).count(), 2);
        }
        assert!(presets_with(false).iter().all(|p| p.servers.len() == 2));
    }

    #[test]
    fn a_change_on_windows_is_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, fake) = settings(dir.path(), vec![connection("Ethernet", 12, &[])]);
        // The IPv4 ones come first, as they read back.
        let changed = settings
            .set(&ips(&["2620:fe::fe", "9.9.9.9"]), true)
            .unwrap();
        assert_eq!(changed.servers, ["9.9.9.9", "2620:fe::fe"]);
        assert_eq!(
            changed.saved.unwrap().interface.as_deref(),
            Some("{Ethernet}")
        );
        // After a restart it has another number, and a new name.
        {
            let mut fake = fake.lock().unwrap();
            fake.connections[0].index = 7;
            fake.connections[0].name = "Cable".into();
        }
        let restored = settings.restore().unwrap();
        assert!(restored.servers.is_empty());
        assert!(!settings.restore_pending());
    }

    #[test]
    fn https_comes_with_the_servers_and_goes_with_restore() {
        let dir = tempfile::tempdir().unwrap();
        let wifi = connection("Wi-Fi", 3, &[]);
        let before = wifi.https.clone();
        let (settings, fake) = settings(dir.path(), vec![wifi]);
        assert_eq!(settings.state().unwrap().encryption, None);
        // Both in one step, so Windows asks the person once.
        let changed = settings
            .set(&ips(&["1.1.1.1", "94.140.14.14"]), true)
            .unwrap();
        assert_eq!(changed.encryption, Some(DnsEncryption::On));
        assert_eq!(changed.warning, None);
        assert_eq!(fake.lock().unwrap().asked, 1);
        // A second choice doesn't take the first one's HTTPS for the
        // computer's own.
        settings.set(&ips(&["8.8.8.8"]), true).unwrap();
        settings.set(&ips(&["1.1.1.1"]), true).unwrap();
        let restored = settings.restore().unwrap();
        assert_eq!(restored.warning, None);
        assert_eq!(fake.lock().unwrap().connections[0].https, before);
    }

    #[test]
    fn https_stays_off_when_it_is_not_wanted() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, fake) = settings(dir.path(), vec![connection("Wi-Fi", 3, &[])]);
        let offered = |ip: &str| {
            let state = settings.state().unwrap();
            state.encryptable.iter().any(|one| one == ip)
        };
        assert!(offered("1.1.1.1"));
        let plain = settings.set(&ips(&["1.1.1.1"]), false).unwrap();
        assert_eq!(plain.encryption, Some(DnsEncryption::Off));
        assert_eq!(plain.warning, None);

        // What Netwend turned on earlier goes off again, listed or not.
        let both = ips(&["1.1.1.1", "94.140.14.14"]);
        let before = fake.lock().unwrap().connections[0].https.clone();
        settings.set(&both, true).unwrap();
        assert!(offered("1.1.1.1"));
        let plain = settings.set(&both, false).unwrap();
        assert_eq!(plain.encryption, Some(DnsEncryption::Off));
        assert_eq!(fake.lock().unwrap().connections[0].https, before);

        // What the person turned on doesn't, and there is nothing to choose.
        fake.lock().unwrap().connections[0].https_by_hand = both.clone();
        let own = settings.set(&both, false).unwrap();
        assert_eq!(own.encryption, Some(DnsEncryption::On));
        assert!(!offered("1.1.1.1") && offered("8.8.8.8"));

        // Nor is there on Windows 10.
        fake.lock().unwrap().connections[0].https = None;
        assert!(settings.state().unwrap().encryptable.is_empty());
    }

    #[test]
    fn https_comes_on_for_another_connection_too() {
        let dir = tempfile::tempdir().unwrap();
        let both = vec![connection("Ethernet", 1, &[]), connection("Wi-Fi", 2, &[])];
        let (settings, fake) = settings(dir.path(), both);
        settings.set(&ips(&["1.1.1.1"]), true).unwrap();
        fake.lock().unwrap().connections.swap(0, 1);
        let changed = settings.set(&ips(&["1.1.1.1"]), true).unwrap();
        assert_eq!(changed.service.as_deref(), Some("Wi-Fi"));
        assert_eq!(changed.encryption, Some(DnsEncryption::On));
    }

    #[test]
    fn servers_from_an_older_version_get_https_without_being_set_again() {
        let dir = tempfile::tempdir().unwrap();
        let wifi = connection("Wi-Fi", 3, &["1.1.1.1"]);
        let (settings, fake) = settings(dir.path(), vec![wifi]);
        // As 0.8.0 wrote it.
        let old = r#"{"service":"Wi-Fi","interface":"{Wi-Fi}","servers":[]}"#;
        fs::write(dir.path().join(RESTORE_FILE), old).unwrap();
        assert_eq!(
            settings.state().unwrap().encryption,
            Some(DnsEncryption::Off)
        );
        let changed = settings.set(&ips(&["1.1.1.1"]), true).unwrap();
        assert_eq!(changed.encryption, Some(DnsEncryption::On));
        let restored = settings.restore().unwrap();
        assert!(restored.servers.is_empty());
        let fake = fake.lock().unwrap();
        assert!(!fake.connections[0].https.as_ref().unwrap()[0].on);
    }

    #[test]
    fn https_the_person_turned_on_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let mut wifi = connection("Wi-Fi", 3, &["1.1.1.1", "8.8.8.8"]);
        wifi.https.as_mut().unwrap()[0].on = true;
        wifi.https_by_hand = ips(&["8.8.8.8"]);
        let (settings, fake) = settings(dir.path(), vec![wifi]);
        let changed = settings.set(&ips(&["1.1.1.1", "8.8.8.8"]), true).unwrap();
        assert_eq!(changed.encryption, Some(DnsEncryption::On));
        assert_eq!(fake.lock().unwrap().asked, 0);
        // A server of the network next to them is asked in the open.
        fake.lock().unwrap().connections[0].network = vec!["fe80::1".into()];
        assert_eq!(settings.state().unwrap().encryption, None);
    }

    #[test]
    fn https_that_windows_lacks_or_refuses_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, fake) = settings(dir.path(), vec![connection("Wi-Fi", 3, &[])]);
        fake.lock().unwrap().refuses_https = true;
        let changed = settings.set(&ips(&["1.1.1.1"]), true).unwrap();
        assert_eq!(changed.servers, ["1.1.1.1"]);
        assert_eq!(changed.encryption, Some(DnsEncryption::Off));
        assert!(changed.warning.unwrap().contains("HTTPS"));

        // Windows 10: The servers change, and nothing more is tried.
        fake.lock().unwrap().connections[0].https = None;
        let changed = settings.set(&ips(&["8.8.8.8"]), true).unwrap();
        assert_eq!(changed.encryption, Some(DnsEncryption::Unavailable));
        assert_eq!(changed.warning, None);
        // Servers of nobody Netwend knows.
        let other = settings.set(&ips(&["192.0.2.1"]), true).unwrap();
        assert_eq!(other.encryption, None);
    }

    #[test]
    fn a_canceled_change_of_https_leaves_no_record() {
        let dir = tempfile::tempdir().unwrap();
        let wifi = connection("Wi-Fi", 3, &["1.1.1.1"]);
        let (settings, fake) = settings(dir.path(), vec![wifi]);
        fake.lock().unwrap().fails = Some(AdminError::Canceled);
        assert!(settings.set(&ips(&["1.1.1.1"]), true).is_err());
        assert!(!settings.restore_pending());
    }

    #[test]
    fn a_connection_without_ipv6_takes_ipv4_servers_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut only = connection("Ethernet", 12, &[]);
        only.ipv6 = false;
        let (settings, _) = settings(dir.path(), vec![only]);
        let changed = settings
            .set(&ips(&["9.9.9.9", "2620:fe::fe"]), true)
            .unwrap();
        assert!(changed.ipv4_only);
        assert_eq!(changed.servers, ["9.9.9.9"]);
        assert!(settings.set(&ips(&["2620:fe::fe"]), true).is_err());
    }

    #[test]
    fn a_change_on_another_connection_puts_the_first_one_back() {
        let dir = tempfile::tempdir().unwrap();
        let both = vec![
            connection("Wi-Fi", 3, &["192.168.1.1"]),
            connection("Ethernet", 12, &[]),
        ];
        let (settings, fake) = settings(dir.path(), both);
        settings.set(&ips(&["9.9.9.9"]), true).unwrap();
        fake.lock().unwrap().connections.reverse();
        let changed = settings.set(&ips(&["8.8.8.8"]), true).unwrap();
        assert_eq!(changed.service.as_deref(), Some("Ethernet"));
        assert_eq!(changed.saved.unwrap().service, "Ethernet");
        assert_eq!(fake.lock().unwrap().connections[1].servers, ["192.168.1.1"]);
    }

    #[test]
    fn an_adapter_that_was_out_gets_its_servers_back_when_it_returns() {
        let dir = tempfile::tempdir().unwrap();
        let wifi = connection("Wi-Fi", 3, &[]);
        let cable = connection("Ethernet", 12, &["192.168.1.1"]);
        let (settings, fake) = settings(dir.path(), vec![cable, wifi]);
        settings.set(&ips(&["8.8.8.8"]), true).unwrap();

        // The cable adapter is taken out.
        let out = fake.lock().unwrap().connections.remove(0);
        let asked = fake.lock().unwrap().asked;
        let restored = settings.restore().unwrap();
        let warning = restored.warning.expect("the user hears of it");
        assert!(warning.starts_with("Ethernet isn't connected"), "{warning}");
        assert_eq!(fake.lock().unwrap().asked, asked);
        // Nothing can be restored while it's out, but the record waits.
        assert!(!settings.restore_pending());
        assert_eq!(settings.waits_for().as_deref(), Some("Ethernet"));
        assert_eq!(settings.restore().unwrap().warning, None);

        // It returns with Netwend's servers: Restore is there again.
        fake.lock().unwrap().connections.insert(0, out);
        assert_eq!(settings.state().unwrap().saved.unwrap().service, "Ethernet");
        let restored = settings.restore().unwrap();
        assert_eq!(restored.servers, ["192.168.1.1"]);
        assert_eq!((restored.saved, restored.warning), (None, None));
        assert_eq!(settings.waits_for(), None);
        assert!(!dir.path().join(WAITING_FILE).exists());
    }

    #[test]
    fn a_change_on_an_adapter_that_returned_keeps_its_first_record() {
        let dir = tempfile::tempdir().unwrap();
        let wifi = connection("Wi-Fi", 3, &[]);
        let cable = connection("Ethernet", 12, &["192.168.1.1"]);
        let (settings, fake) = settings(dir.path(), vec![cable, wifi]);
        settings.set(&ips(&["8.8.8.8"]), true).unwrap();
        let out = fake.lock().unwrap().connections.remove(0);
        // A change on Wi-Fi while the cable adapter is out.
        assert!(
            settings
                .set(&ips(&["1.1.1.1"]), true)
                .unwrap()
                .warning
                .is_some()
        );

        fake.lock().unwrap().connections.insert(0, out);
        let changed = settings.set(&ips(&["9.9.9.9"]), true).unwrap();
        assert_eq!(changed.saved.unwrap().servers, ["192.168.1.1"]);
        assert!(!dir.path().join(WAITING_FILE).exists());
        assert_eq!(settings.restore().unwrap().servers, ["192.168.1.1"]);
    }

    #[test]
    fn servers_of_one_network_are_not_set_for_all_of_them() {
        // Whether Windows goes back to them by itself or not.
        for of_network in [vec!["192.168.1.2".to_owned()], Vec::new()] {
            let dir = tempfile::tempdir().unwrap();
            let mut wifi = connection("Wi-Fi", 3, &["192.168.1.2"]);
            wifi.per_network = wifi.servers.clone();
            let (settings, fake) = settings(dir.path(), vec![wifi]);
            fake.lock().unwrap().of_network.clone_from(&of_network);
            settings.set(&ips(&["9.9.9.9"]), true).unwrap();

            let restored = settings.restore().unwrap();
            assert_eq!(restored.servers, of_network);
            assert!(of_connection(&fake.lock().unwrap().connections[0]).is_empty());
            assert!(!settings.restore_pending());
            match restored.warning {
                None => assert!(!of_network.is_empty()),
                Some(warning) => assert!(
                    of_network.is_empty() && warning.contains("192.168.1.2"),
                    "{warning}"
                ),
            }
        }
    }

    #[test]
    fn a_canceled_change_leaves_no_record_and_a_halfway_one_does() {
        let dir = tempfile::tempdir().unwrap();
        let ethernet = connection("Ethernet", 12, &["192.168.1.1"]);
        let (settings, fake) = settings(dir.path(), vec![ethernet]);
        fake.lock().unwrap().fails = Some(AdminError::Canceled);
        let error = settings
            .set(&ips(&["9.9.9.9"]), true)
            .unwrap_err()
            .to_string();
        assert!(error.contains("nothing was changed"), "{error}");
        assert!(!settings.restore_pending());

        {
            let mut fake = fake.lock().unwrap();
            fake.fails = Some(AdminError::Failed("no".into()));
            fake.halfway = true;
        }
        assert!(settings.set(&ips(&["9.9.9.9"]), true).is_err());
        assert!(settings.restore_pending());
        fake.lock().unwrap().fails = None;
        assert_eq!(settings.restore().unwrap().servers, ["192.168.1.1"]);
    }
}
