//! The DNS servers of a network connection on Windows: reading them, and
//! changing them after Windows has asked for an administrator.
//!
//! Windows keeps the servers for IPv4 and IPv6 apart, and asks both. A
//! connection whose IPv4 servers were changed still asks the router's over
//! IPv6, so the two are always read and written together.
//!
//! Windows 11 also has one list, for all connections, of the servers it can
//! ask over HTTPS, and whether it does so (`Get-DnsClientDohServerAddress`).
//! Windows 10 has none.

use std::net::IpAddr;
use std::process::Command;
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use crate::admin::AdminError;
use crate::process::{self, TOOL_TIMEOUT};

/// A network connection and its DNS servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Connection {
    /// Stays the same when the connection is renamed or Windows restarts.
    pub id: String,
    /// As Windows shows it, such as `Ethernet`.
    pub name: String,
    /// What the change is addressed to. Another one after a restart.
    pub index: u32,
    pub ipv6: bool,
    /// Set by hand: the IPv4 ones, then the IPv6 ones.
    pub servers: Vec<String>,
    /// Those of `servers` that Windows keeps for the network in use only,
    /// such as one Wi-Fi network, and not for the connection.
    pub per_network: Vec<String>,
    /// Those of the network that are asked next to the ones set by hand.
    pub network: Vec<String>,
    /// Windows's list of servers it can ask over HTTPS. `None` when it can't
    /// ask any.
    pub https: Option<Vec<HttpsServer>>,
    /// Servers the person turned HTTPS on for, in Windows Settings and for
    /// this connection alone.
    pub https_by_hand: Vec<IpAddr>,
}

/// A server on Windows's list of those it can ask over HTTPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HttpsServer {
    pub server: IpAddr,
    /// Whether it's asked over HTTPS wherever it's set.
    pub on: bool,
    /// Whether it's asked without encryption when HTTPS doesn't get through.
    pub fallback: bool,
}

/// A change to that list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HttpsChange {
    /// Ask this server over HTTPS, at this address unless the list has one.
    /// Where HTTPS is blocked, names still resolve, without encryption.
    On(IpAddr, &'static str),
    /// Back to how a server on the list was.
    Back(HttpsServer),
    /// Off the list, where it wasn't before.
    Remove(IpAddr),
}

impl HttpsChange {
    pub(crate) fn server(&self) -> &IpAddr {
        match self {
            HttpsChange::On(ip, _) | HttpsChange::Remove(ip) => ip,
            HttpsChange::Back(was) => &was.server,
        }
    }
}

/// Where the connections are read and changed; tests have their own.
pub(crate) trait Connections: Send + Sync {
    /// The connection with this id, or the one this computer reaches the
    /// internet through: under a VPN, the network below it. `None` when
    /// there is none.
    fn read(&self, id: Option<&str>) -> Result<Option<Connection>, String>;

    /// Gives the connection `index` these servers in place of all it had; an
    /// empty list goes back to the network's own, and `None` leaves them. In
    /// the same step it makes the changes to HTTPS. Those may fail without
    /// an error: What Windows took shows when it's read again.
    fn write(
        &self,
        index: u32,
        servers: Option<&[IpAddr]>,
        https: &[HttpsChange],
    ) -> Result<(), AdminError>;

    /// How long to wait before reading again what hasn't changed yet.
    fn pause(&self) {
        thread::sleep(Duration::from_millis(500));
    }
}

/// The connections of this computer, through PowerShell.
pub(crate) struct System;

impl Connections for System {
    fn read(&self, id: Option<&str>) -> Result<Option<Connection>, String> {
        let output = process::run(&mut read_command(id), TOOL_TIMEOUT)
            .map_err(|error| format!("can't run PowerShell: {error}"))?;
        parse(&output.stdout_text())
            .ok_or_else(|| "can't read this computer's DNS servers".to_owned())
    }

    fn write(
        &self,
        index: u32,
        servers: Option<&[IpAddr]>,
        https: &[HttpsChange],
    ) -> Result<(), AdminError> {
        // Windows waits for the person as long as it takes.
        let output = process::run_unhurried(&mut write_command(index, servers, https))
            .map_err(|error| AdminError::Failed(format!("can't run PowerShell: {error}")))?;
        match output.stdout_text().trim() {
            "changed" => Ok(()),
            "canceled" => Err(AdminError::Canceled),
            _ => Err(AdminError::Failed(
                "Windows didn't accept the change".into(),
            )),
        }
    }
}

/// The environment name that carries the id of the connection to read.
const INTERFACE_ENV: &str = "NETWEND_DNS_INTERFACE";

/// The environment name that carries the script to run as an administrator.
const CHANGE_ENV: &str = "NETWEND_DNS_CHANGE";

/// Prints the connection `$env:NETWEND_DNS_INTERFACE`, or without one those
/// that have a default route, the one in use first, as a JSON list. Servers
/// set by hand are in the registry, for the connection or for the network
/// it's in; `used` is what Windows really asks. `https` is Windows's list of
/// servers it can ask over HTTPS, and stays null where it has none or a policy
/// (1 is "prohibit") forbids it. What Windows Settings turns on for one
/// connection or network isn't on that list but in the registry, where flag 1
/// or 2 means on.
const READ: &str = r#"$all = [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()
if ($env:NETWEND_DNS_INTERFACE) {
  $found = @($all | Where-Object { $_.Id -eq $env:NETWEND_DNS_INTERFACE })
} else {
  $found = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | ForEach-Object {
    $i = $_.InterfaceIndex
    $all | Where-Object { $_.Supports('IPv4') -and $_.GetIPProperties().GetIPv4Properties().Index -eq $i }
  })
}
$physical = @(Get-NetAdapter -Physical -ErrorAction SilentlyContinue | ForEach-Object { $_.InterfaceGuid })
function Get-ByHand($id, $tree) {
  $k = Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$tree\Parameters\Interfaces\$id" -ErrorAction SilentlyContinue
  if ($k.NameServer) { @{ servers = [string]$k.NameServer; perNetwork = $false } }
  else { @{ servers = [string]$k.ProfileNameServer; perNetwork = [bool]$k.ProfileNameServer } }
}
function Get-HttpsByHand($id) {
  foreach ($kind in 'DohInterfaceSettings', 'DohProfileSettings') {
    foreach ($tree in 'Doh', 'Doh6') {
      Get-ChildItem -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\InterfaceSpecificParameters\$id\$kind\$tree" -ErrorAction SilentlyContinue | Where-Object { $_.GetValue('DohFlags') -band 3 } | ForEach-Object { $_.PSChildName }
    }
  }
}
$policy = (Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient' -ErrorAction SilentlyContinue).DoHPolicy
$https = $null
if ($policy -ne 1 -and (Get-Command Get-DnsClientDohServerAddress -ErrorAction SilentlyContinue)) {
  $https = @(Get-DnsClientDohServerAddress -ErrorAction SilentlyContinue | ForEach-Object { ($_.ServerAddress, [int]$_.AutoUpgrade, [int]$_.AllowFallbackToUdp) -join ' ' }) -join [char]10
}
Out-Ascii @($found | ForEach-Object {
  $p = $_.GetIPProperties()
  $four = Get-ByHand $_.Id 'Tcpip'
  $six = Get-ByHand $_.Id 'Tcpip6'
  [pscustomobject]@{
    id = $_.Id
    name = $_.Name
    index = if ($_.Supports('IPv4')) { $p.GetIPv4Properties().Index } else { $p.GetIPv6Properties().Index }
    kind = [int]$_.NetworkInterfaceType
    physical = $physical -contains $_.Id
    ipv6 = $_.Supports('IPv6')
    ipv4ByHand = $four.servers
    ipv6ByHand = $six.servers
    ipv4PerNetwork = $four.perNetwork
    ipv6PerNetwork = $six.perNetwork
    used = [string]($p.DnsAddresses -join ',')
    https = $https
    httpsByHand = [string](@(Get-HttpsByHand $_.Id) -join ',')
  }
})"#;

/// Runs `$env:NETWEND_DNS_CHANGE` in a PowerShell of its own, after Windows
/// has asked for an administrator, and prints `changed`, `canceled`, or
/// `failed`. 1223 is Windows's number for "the user canceled".
const WRITE: &str = r#"$ErrorActionPreference = 'Stop'
$s = New-Object Diagnostics.ProcessStartInfo (Join-Path $PSHOME 'powershell.exe')
$s.Arguments = '-NoProfile -NonInteractive -Command "' + $env:NETWEND_DNS_CHANGE + '"'
$s.Verb = 'runas'
$s.UseShellExecute = $true
$s.WindowStyle = 'Hidden'
try { $p = [Diagnostics.Process]::Start($s) } catch {
  $e = $_.Exception
  while ($e) {
    if ($e.NativeErrorCode -eq 1223) { 'canceled'; exit 0 }
    $e = $e.InnerException
  }
  throw
}
$p.WaitForExit()
if ($p.ExitCode -eq 0) { 'changed' } else { 'failed' }"#;

fn read_command(id: Option<&str>) -> Command {
    let script = format!("{}{READ}", process::POWERSHELL_JSON);
    let mut command = process::powershell(&script);
    match id {
        Some(id) => command.env(INTERFACE_ENV, id),
        None => command.env_remove(INTERFACE_ENV),
    };
    command
}

fn write_command(index: u32, servers: Option<&[IpAddr]>, https: &[HttpsChange]) -> Command {
    let mut command = process::powershell(WRITE);
    command.env(CHANGE_ENV, change(index, servers, https));
    command
}

/// The script that runs as an administrator. Windows starts it with an
/// environment of its own, so the values are part of it: only numbers,
/// addresses, and Netwend's own URLs, which can't hold anything else. It has
/// no double quotes, since it's passed on between two.
///
/// The reset comes first because setting servers of one kind leaves those
/// of the other as they are. HTTPS comes last, each change on its own: The
/// servers are set even where Windows refuses it.
fn change(index: u32, servers: Option<&[IpAddr]>, https: &[HttpsChange]) -> String {
    let mut steps = String::new();
    if let Some(servers) = servers {
        steps +=
            &format!("Set-DnsClientServerAddress -InterfaceIndex {index} -ResetServerAddresses; ");
        if !servers.is_empty() {
            let list: Vec<String> = servers.iter().map(|ip| format!("'{ip}'")).collect();
            steps += &format!(
                "Set-DnsClientServerAddress -InterfaceIndex {index} -ServerAddresses @({}); ",
                list.join(",")
            );
        }
    }
    for change in https {
        let step = match change {
            HttpsChange::On(ip, url) => format!("Set-Https '{ip}' $true $true '{url}'"),
            HttpsChange::Back(HttpsServer {
                server,
                on,
                fallback,
            }) => format!("Set-Https '{server}' ${on} ${fallback}"),
            HttpsChange::Remove(ip) => {
                format!("Remove-DnsClientDohServerAddress -ServerAddress '{ip}' -Confirm:$false")
            }
        };
        steps += &format!("try {{ {step} }} catch {{ }}; ");
    }
    let helper = if https.is_empty() { "" } else { SET_HTTPS };
    format!(
        "$ErrorActionPreference = 'Stop'; {helper}try {{ Import-Module (Join-Path $PSHOME 'Modules\\DnsClient'); {steps}exit 0 }} catch {{ exit 1 }}"
    )
}

/// Changes a server on Windows's list, and adds it when it isn't there and a
/// URL is given. One on the list keeps its own URL, which the script reads
/// from Windows: It may be the person's, and has no place in a script.
const SET_HTTPS: &str = "function Set-Https($ip, $on, $fallback, $url) { $d = Get-DnsClientDohServerAddress -ServerAddress $ip -ErrorAction SilentlyContinue; if ($d) { Set-DnsClientDohServerAddress -ServerAddress $ip -DohTemplate $d.DohTemplate -AllowFallbackToUdp $fallback -AutoUpgrade $on } elseif ($url) { Add-DnsClientDohServerAddress -ServerAddress $ip -DohTemplate $url -AllowFallbackToUdp $fallback -AutoUpgrade $on } }; ";

/// A connection as [`READ`] prints it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Printed {
    id: String,
    name: String,
    index: u32,
    /// Windows's number for the kind of connection.
    kind: u32,
    /// Whether a real adapter is behind it.
    physical: bool,
    ipv6: bool,
    ipv4_by_hand: String,
    ipv6_by_hand: String,
    /// Whether those set by hand are for the network in use only.
    ipv4_per_network: bool,
    ipv6_per_network: bool,
    used: String,
    /// Windows's list of servers it can ask over HTTPS, one a line: the
    /// address, then 1 or 0 for "on" and for "fallback".
    #[serde(default)]
    https: Option<String>,
    #[serde(default)]
    https_by_hand: String,
}

impl Printed {
    fn https_servers(&self) -> Option<Vec<HttpsServer>> {
        let line = |line: &str| {
            let mut words = line.split_whitespace();
            Some(HttpsServer {
                server: words.next()?.parse().ok()?,
                on: words.next()? == "1",
                fallback: words.next()? == "1",
            })
        };
        Some(self.https.as_deref()?.lines().filter_map(line).collect())
    }
}

/// Windows's numbers for a cable and for Wi-Fi.
const ETHERNET: u32 = 6;
const WIFI: u32 = 71;

impl Printed {
    /// How far this is from a network of its own, such as Ethernet. A VPN
    /// takes the default route, but it's the network below it whose servers
    /// are meant, as on macOS. A virtual switch also has no adapter, yet it
    /// can be the only way out, so it comes before a VPN.
    fn distance(&self) -> u8 {
        if self.physical {
            0
        } else if matches!(self.kind, ETHERNET | WIFI) {
            1
        } else {
            2
        }
    }
}

/// Reads what [`READ`] prints: `None` when it can't be read, `Some(None)`
/// when there is no such connection.
fn parse(output: &str) -> Option<Option<Connection>> {
    let printed: Vec<Printed> = serde_json::from_str(output.trim()).ok()?;
    // Of several at the same distance, the first is the one in use.
    let chosen = printed.into_iter().min_by_key(Printed::distance);
    Some(chosen.map(|found| {
        let used: Vec<IpAddr> = found.used.split(',').filter_map(address).collect();
        let (mut servers, mut per_network, mut network) = (Vec::new(), Vec::new(), Vec::new());
        for (by_hand, for_network, v6) in [
            (&found.ipv4_by_hand, found.ipv4_per_network, false),
            (&found.ipv6_by_hand, found.ipv6_per_network, true),
        ] {
            let asked = used.iter().filter(|ip| ip.is_ipv6() == v6).copied();
            let set: Vec<IpAddr> = by_hand
                .split([',', ' '])
                .filter_map(address)
                .filter(|ip| ip.is_ipv6() == v6)
                .collect();
            if set.is_empty() {
                network.extend(asked.filter(|ip| !is_filler(ip)));
                continue;
            }
            // What Windows asks counts. A connection that isn't up asks none.
            let asked: Vec<IpAddr> = asked.collect();
            let set = if asked.is_empty() { set } else { asked };
            if for_network {
                per_network.extend(set.iter().copied());
            }
            servers.extend(set);
        }
        if servers.is_empty() {
            // All come from the network; there is nothing they are next to.
            network.clear();
        }
        let text = |list: Vec<IpAddr>| list.iter().map(IpAddr::to_string).collect();
        Connection {
            https: found.https_servers(),
            https_by_hand: found.https_by_hand.split(',').filter_map(address).collect(),
            id: found.id,
            name: found.name,
            index: found.index,
            ipv6: found.ipv6,
            servers: text(servers),
            per_network: text(per_network),
            network: text(network),
        }
    }))
}

/// An address without the connection it's on: `fe80::1%12` is `fe80::1`.
fn address(text: &str) -> Option<IpAddr> {
    text.split('%').next()?.trim().parse().ok()
}

/// Whether this is one of the three addresses, `fec0:0:0:ffff::1` to `::3`,
/// that Windows lists when it has no IPv6 server. Nothing answers there.
fn is_filler(ip: &IpAddr) -> bool {
    matches!(ip, IpAddr::V6(v6) if v6.segments()[..4] == [0xfec0, 0, 0, 0xffff])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().unwrap()).collect()
    }

    fn printed(four: &str, six: &str, used: &str) -> Connection {
        let text = format!(
            r#"[{{"id":"{{A-1}}","name":"Kablosuz A\u011f","index":12,"kind":71,"physical":true,"ipv6":true,"ipv4ByHand":"{four}","ipv6ByHand":"{six}","ipv4PerNetwork":false,"ipv6PerNetwork":false,"used":"{used}"}}]"#
        );
        parse(&format!("{text}\r\n")).unwrap().unwrap()
    }

    #[test]
    fn servers_of_the_network_next_to_those_set_by_hand_are_found() {
        let found = printed("1.1.1.1,1.0.0.1", "", "fe80::1%12,1.1.1.1,1.0.0.1");
        assert_eq!(found.name, "Kablosuz Ağ");
        assert_eq!(found.index, 12);
        assert_eq!(found.servers, ["1.1.1.1", "1.0.0.1"]);
        assert_eq!(found.network, ["fe80::1"]);
    }

    #[test]
    fn reads_servers_of_both_kinds() {
        let found = printed(
            "1.1.1.1",
            "2606:4700:4700::1111",
            "2606:4700:4700::1111,1.1.1.1",
        );
        assert_eq!(found.servers, ["1.1.1.1", "2606:4700:4700::1111"]);
        assert!(found.network.is_empty());

        // What Windows asks comes before what the registry says.
        let other = printed("1.1.1.1", "", "9.9.9.9");
        assert_eq!(other.servers, ["9.9.9.9"]);
        // A connection that isn't up asks nobody.
        assert_eq!(printed("1.1.1.1 1.0.0.1", "", "").servers.len(), 2);
    }

    #[test]
    fn servers_set_for_one_network_are_told_apart() {
        let text = r#"[{"id":"{A-1}","name":"Wi-Fi","index":12,"kind":71,"physical":true,"ipv6":true,"ipv4ByHand":"192.168.1.2","ipv6ByHand":"2620:fe::fe","ipv4PerNetwork":true,"ipv6PerNetwork":false,"used":"192.168.1.2,2620:fe::fe"}]"#;
        let found = parse(text).unwrap().unwrap();
        assert_eq!(found.servers, ["192.168.1.2", "2620:fe::fe"]);
        assert_eq!(found.per_network, ["192.168.1.2"]);
        assert!(printed("1.1.1.1", "", "1.1.1.1").per_network.is_empty());
    }

    #[test]
    fn servers_of_the_network_alone_are_automatic() {
        let found = printed("", "", "192.168.1.1,fe80::1%12");
        assert!(found.servers.is_empty() && found.network.is_empty());
        // Without an IPv6 server, Windows lists three that don't exist.
        let filler = printed("1.1.1.1", "", "1.1.1.1,fec0:0:0:ffff::1%1");
        assert!(filler.network.is_empty());
    }

    #[test]
    fn under_a_vpn_the_network_below_it_is_chosen() {
        let chosen = |list: &[(&str, u32, bool)]| {
            let text: Vec<String> = list
                .iter()
                .map(|(name, kind, physical)| {
                    format!(
                        r#"{{"id":"{name}","name":"{name}","index":1,"kind":{kind},"physical":{physical},"ipv6":true,"ipv4ByHand":"","ipv6ByHand":"","ipv4PerNetwork":false,"ipv6PerNetwork":false,"used":""}}"#
                    )
                })
                .collect();
            let found = parse(&format!("[{}]", text.join(","))).unwrap();
            found.unwrap().name
        };
        let vpn = ("VPN", 53, false);
        assert_eq!(chosen(&[vpn, ("Ethernet", 6, true)]), "Ethernet");
        // Some VPNs say that they are a cable.
        let tap = ("TAP", 6, false);
        assert_eq!(chosen(&[tap, ("Wi-Fi", 71, true)]), "Wi-Fi");
        assert_eq!(chosen(&[vpn, ("vEthernet", 6, false)]), "vEthernet");
        // Of two networks, the one in use; a VPN when there is nothing else.
        let both = [("Ethernet", 6, true), ("Wi-Fi", 71, true)];
        assert_eq!(chosen(&both), "Ethernet");
        assert_eq!(chosen(&[vpn]), "VPN");
    }

    #[test]
    fn a_missing_connection_is_told_from_an_unreadable_one() {
        assert_eq!(parse("[]\r\n"), Some(None));
        assert_eq!(parse(""), None);
        assert_eq!(parse("Get-NetRoute : access denied"), None);
    }

    #[test]
    fn the_change_replaces_servers_of_both_kinds() {
        let servers = ips(&["1.1.1.1", "2606:4700:4700::1111"]);
        let script = change(12, Some(&servers), &[]);
        let reset = script
            .find("-InterfaceIndex 12 -ResetServerAddresses")
            .unwrap();
        let set = script
            .find("-InterfaceIndex 12 -ServerAddresses @('1.1.1.1','2606:4700:4700::1111')")
            .unwrap();
        assert!(reset < set);
        let automatic = change(12, Some(&[]), &[]);
        assert!(automatic.contains("-ResetServerAddresses"));
        assert!(!automatic.contains("-ServerAddresses"));
        // It's passed on between double quotes.
        assert!(!script.contains('"') && !automatic.contains('"'));
    }

    fn https_changes() -> [HttpsChange; 3] {
        let server = "8.8.8.8".parse().unwrap();
        [
            HttpsChange::On(
                "1.1.1.1".parse().unwrap(),
                "https://cloudflare-dns.com/dns-query",
            ),
            HttpsChange::Back(HttpsServer {
                server,
                on: false,
                fallback: true,
            }),
            HttpsChange::Remove("94.140.14.14".parse().unwrap()),
        ]
    }

    #[test]
    fn https_changes_in_the_same_script_and_cannot_stop_it() {
        let script = change(12, None, &https_changes());
        // The servers stay when only HTTPS changes.
        assert!(!script.contains("Set-DnsClientServerAddress"));
        for step in [
            "try { Set-Https '1.1.1.1' $true $true 'https://cloudflare-dns.com/dns-query' } catch { }",
            "try { Set-Https '8.8.8.8' $false $true } catch { }",
            "try { Remove-DnsClientDohServerAddress -ServerAddress '94.140.14.14' -Confirm:$false } catch { }",
        ] {
            assert!(script.contains(step), "{step}");
        }
        assert!(!script.contains('"'));
    }

    #[test]
    fn reads_which_servers_are_asked_over_https() {
        let text = |https: &str| {
            format!(
                r#"[{{"id":"{{A-1}}","name":"Wi-Fi","index":12,"kind":71,"physical":true,"ipv6":true,"ipv4ByHand":"1.1.1.1","ipv6ByHand":"","ipv4PerNetwork":false,"ipv6PerNetwork":false,"used":"1.1.1.1","https":{https},"httpsByHand":"9.9.9.9,2620:fe::fe"}}]"#
            )
        };
        let found = parse(&text(r#""1.1.1.1 1 0\n2620:fe::fe 0 1""#));
        let found = found.unwrap().unwrap();
        let server = |ip: &str, on, fallback| HttpsServer {
            server: ip.parse().unwrap(),
            on,
            fallback,
        };
        assert_eq!(
            found.https.unwrap(),
            [
                server("1.1.1.1", true, false),
                server("2620:fe::fe", false, true)
            ]
        );
        assert_eq!(found.https_by_hand, ips(&["9.9.9.9", "2620:fe::fe"]));
        // Windows 10 has no such list.
        assert_eq!(parse(&text("null")).unwrap().unwrap().https, None);
    }

    #[test]
    fn values_reach_the_scripts_through_the_environment() {
        let value = |command: &Command, name: &str| {
            command
                .get_envs()
                .find(|(found, _)| *found == name)
                .and_then(|(_, value)| value)
                .map(|value| value.to_string_lossy().into_owned())
        };
        let read = read_command(Some("{A-1}"));
        assert_eq!(value(&read, INTERFACE_ENV).as_deref(), Some("{A-1}"));
        assert!(READ.contains(&format!("$env:{INTERFACE_ENV}")));
        let write = write_command(12, Some(&[]), &[]);
        assert_eq!(value(&write, CHANGE_ENV), Some(change(12, Some(&[]), &[])));
        assert!(WRITE.contains(&format!("$env:{CHANGE_ENV}")));
    }

    /// On a real Windows: reads what is there and changes nothing.
    #[cfg(windows)]
    #[test]
    fn reads_this_computer() {
        let found = System.read(None).unwrap().expect("a default route");
        assert!(!found.name.is_empty() && found.index > 0);
        // Windows 11 and Server 2022 come with Cloudflare's servers on the
        // list; an older Windows has no list.
        if let Some(list) = &found.https {
            let cloudflare: IpAddr = "1.1.1.1".parse().unwrap();
            assert!(list.iter().any(|one| one.server == cloudflare));
        }
        let again = System.read(Some(&found.id)).unwrap();
        assert_eq!(again, Some(found));
        assert_eq!(System.read(Some("{no-such-connection}")), Ok(None));
    }

    /// On a real Windows: the scripts of a change are valid PowerShell. They
    /// aren't run.
    #[cfg(windows)]
    #[test]
    fn the_scripts_of_a_change_can_be_read() {
        let servers = ips(&["1.1.1.1", "::1"]);
        let change = change(1, Some(&servers), &https_changes());
        for script in [WRITE.to_owned(), change] {
            let mut check =
                process::powershell("[scriptblock]::Create($env:NETWEND_DNS_CHANGE) | Out-Null");
            check.env(CHANGE_ENV, &script);
            let output = process::run(&mut check, TOOL_TIMEOUT).unwrap();
            assert!(output.stderr_text().is_empty(), "{}", output.stderr_text());
        }
    }
}
