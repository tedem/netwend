//! macOS's network services, such as Wi-Fi: the names its settings go by.
//! DNS servers and proxies belong to a service, and Netwend changes the one
//! this computer reaches the internet through.

use std::path::{Path, PathBuf};

use crate::process::{self, TOOL_TIMEOUT};

/// The system tools that tell which service is in use.
#[derive(Debug, Clone)]
pub(crate) struct Tools {
    pub(crate) networksetup: PathBuf,
    pub(crate) route: PathBuf,
    pub(crate) ifconfig: PathBuf,
}

impl Tools {
    pub(crate) fn system() -> Self {
        Tools {
            networksetup: PathBuf::from("/usr/sbin/networksetup"),
            route: PathBuf::from("/sbin/route"),
            ifconfig: PathBuf::from("/sbin/ifconfig"),
        }
    }

    /// Other programs in place of the system's, for tests. `ifconfig` is
    /// looked for next to `networksetup`.
    pub(crate) fn stand_ins(networksetup: PathBuf, route: PathBuf) -> Self {
        Tools {
            ifconfig: networksetup.with_file_name("ifconfig"),
            networksetup,
            route,
        }
    }

    /// The service this computer reaches the internet through: the one
    /// that owns the default route's interface. While a VPN carries
    /// everything, the default route goes out of the VPN's own interface,
    /// which is no service; the first service in the system's order whose
    /// interface is connected is then the network underneath it.
    pub(crate) fn active_service(&self) -> Result<String, String> {
        let route = run(&self.route, &["-n", "get", "default"])?;
        let device = route
            .lines()
            .find_map(|line| line.trim().strip_prefix("interface:"))
            .map(|device| device.trim().to_owned())
            .ok_or("this computer has no default route")?;
        let order = run(&self.networksetup, &["-listnetworkserviceorder"])?;
        service_for_device(&order, &device)
            .or_else(|| first_connected(&order, |device| self.is_connected(device)))
            .ok_or_else(|| {
                format!("no network service uses {device}, the interface of the default route")
            })
    }

    /// Whether `device` has a link, as `ifconfig` tells: `status: active`.
    fn is_connected(&self, device: &str) -> bool {
        run(&self.ifconfig, &[device])
            .is_ok_and(|output| output.lines().any(|line| line.trim() == "status: active"))
    }

    /// Every service this computer has, disabled ones too, or `None` when
    /// they can't be listed.
    pub(crate) fn services(&self) -> Option<Vec<String>> {
        let order = run(&self.networksetup, &["-listnetworkserviceorder"]).ok()?;
        let names = service_names(&order);
        (!names.is_empty()).then_some(names)
    }

    /// Whether this computer still has a service named `service`. When
    /// that can't be told, it counts as there.
    pub(crate) fn has_service(&self, service: &str) -> bool {
        self.services()
            .is_none_or(|names| names.iter().any(|name| name == service))
    }
}

/// Runs one of the tools and returns what it printed, whatever its exit
/// code: `networksetup` reports refusals in words.
pub(crate) fn run<S: AsRef<str>>(program: &Path, args: &[S]) -> Result<String, String> {
    let mut command = process::command(program);
    command.args(args.iter().map(AsRef::as_ref));
    process::run(&mut command, TOOL_TIMEOUT)
        .map(|output| output.stdout_text())
        .map_err(|error| format!("can't run {}: {error}", program.display()))
}

/// The enabled services of `networksetup -listnetworkserviceorder`, in
/// order, each with its interface: `(1) Wi-Fi`, then
/// `(Hardware Port: Wi-Fi, Device: en0)`. Disabled services, marked `(*)`,
/// are skipped.
fn enabled_services(order: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    for line in order.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("(Hardware Port:") {
            let device = rest
                .split(',')
                .find_map(|part| part.trim().strip_prefix("Device:"))
                .map(|value| value.trim_end_matches(')').trim());
            if let (Some(service), Some(device)) = (current.take(), device) {
                found.push((service, device.to_owned()));
            }
        } else if line.starts_with('(')
            && let Some((number, name)) = line.split_once(") ")
            && number.len() > 1
            && number[1..].chars().all(|char| char.is_ascii_digit())
        {
            current = Some(name.to_owned());
        }
    }
    found
}

/// The enabled service that uses the interface `device`.
pub fn service_for_device(order: &str, device: &str) -> Option<String> {
    enabled_services(order)
        .into_iter()
        .find(|(_, found)| found == device)
        .map(|(service, _)| service)
}

/// The first enabled service, in the system's order, whose interface
/// `connected` says has a link.
fn first_connected(order: &str, connected: impl Fn(&str) -> bool) -> Option<String> {
    enabled_services(order)
        .into_iter()
        .find(|(_, device)| !device.is_empty() && connected(device))
        .map(|(service, _)| service)
}

/// Every service `networksetup -listnetworkserviceorder` lists, disabled
/// ones too. Its first line explains the asterisk, and is no service.
pub(crate) fn service_names(order: &str) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: &str = "An asterisk (*) denotes that a network service is disabled.\n(1) Ethernet\n(Hardware Port: Ethernet, Device: en0)\n\n(*) Old VPN\n(Hardware Port: VPN, Device: en1)\n\n(2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en1)\n\n(3) Kaspersky VPN\n(Hardware Port: com.example, Device: )\n";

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
    fn lists_every_service_with_disabled_ones_and_not_the_explanation() {
        assert_eq!(
            service_names(ORDER),
            ["Ethernet", "Old VPN", "Wi-Fi", "Kaspersky VPN"]
        );
        assert!(service_names("networksetup: command failed").is_empty());
    }

    #[test]
    fn under_a_vpn_the_first_connected_service_is_the_one_in_use() {
        // The cable is out; Wi-Fi carries the VPN.
        assert_eq!(
            first_connected(ORDER, |device| device == "en1").as_deref(),
            Some("Wi-Fi")
        );
        assert_eq!(
            first_connected(ORDER, |_| true).as_deref(),
            Some("Ethernet")
        );
        // A service without an interface is never it.
        assert_eq!(first_connected(ORDER, |device| device.is_empty()), None);
        assert_eq!(first_connected(ORDER, |_| false), None);
    }

    /// The default route goes out of a VPN's interface: The service of the
    /// connected network underneath is the one to change.
    #[cfg(unix)]
    #[test]
    fn a_default_route_through_a_vpn_still_has_a_service() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let order = dir.path().join("order");
        std::fs::write(&order, ORDER).unwrap();
        let networksetup = script("networksetup", &format!("cat '{}'", order.display()));
        let route = script("route", "echo '  interface: utun4'");
        let tools = Tools::stand_ins(networksetup, route);
        // No `ifconfig` to ask: as before, there is no service.
        assert!(tools.active_service().unwrap_err().contains("utun4"));

        script(
            "ifconfig",
            "[ \"$1\" = en1 ] && echo '\tstatus: active' || echo '\tstatus: inactive'",
        );
        assert_eq!(tools.active_service().as_deref(), Ok("Wi-Fi"));
        assert!(tools.has_service("Old VPN"));
        assert!(!tools.has_service("Thunderbolt"));
    }
}
