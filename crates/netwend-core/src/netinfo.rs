//! What this computer's network connection is made of, read from the system:
//! the interface in use, its addresses, router, DHCP lease, DNS servers, MTU
//! and any tunnels; plus measurements that need nothing but the system's own
//! tools: router latency over ping, the path MTU to a host, which TCP ports a
//! host answers on, and the public address Cloudflare sees.
//!
//! Nothing here changes a setting.

use std::net::IpAddr;
use std::thread;
use std::time::Duration;

use serde::Serialize;

use crate::diag::{self, LatencyStats};
use crate::process::{self, TOOL_TIMEOUT};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interface {
    /// The system's name for it, such as `en1`.
    pub name: String,
    /// `Wi-Fi`, `Ethernet`, or what the system calls it.
    pub kind: String,
    pub mtu: Option<u32>,
    pub ipv4: Option<String>,
    pub prefix: Option<u8>,
    /// It has a global IPv6 address.
    pub ipv6: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dhcp {
    pub server: Option<String>,
    pub lease_seconds: Option<u64>,
}

/// A point-to-point interface with an address: a VPN or WARP.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tunnel {
    pub name: String,
    pub address: Option<String>,
    pub mtu: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub supported: bool,
    pub interface: Option<Interface>,
    pub gateway: Option<String>,
    pub dhcp: Option<Dhcp>,
    pub dns: Vec<String>,
    /// The interface traffic to the internet leaves by; a tunnel's name when a
    /// VPN carries it.
    pub internet_via: Option<String>,
    pub tunnels: Vec<Tunnel>,
    pub error: Option<String>,
}

/// Reads the connection this computer uses for the internet.
pub fn network_info() -> NetworkInfo {
    let mut info = NetworkInfo {
        supported: true,
        interface: None,
        gateway: None,
        dhcp: None,
        dns: crate::dns::system_resolvers()
            .iter()
            .map(IpAddr::to_string)
            .collect(),
        internet_via: None,
        tunnels: Vec::new(),
        error: None,
    };
    if cfg!(target_os = "macos") {
        macos(&mut info);
    } else if cfg!(windows) {
        windows(&mut info);
    } else {
        info.supported = false;
    }
    info
}

/// What one of the system's tools printed, or `None` when it can't be run
/// or doesn't answer in time.
fn output(program: &str, args: &[&str]) -> Option<String> {
    let mut command = process::command(program);
    command.args(args);
    let output = process::run(&mut command, TOOL_TIMEOUT).ok()?;
    Some(output.stdout_text())
}

fn macos(info: &mut NetworkInfo) {
    let Some(route) = output("/sbin/route", &["-n", "get", "default"]) else {
        info.error = Some("can't run route".into());
        return;
    };
    let (gateway, device) = parse_route(&route);
    let Some(device) = device else {
        info.error = Some("this computer has no default route".into());
        return;
    };
    info.gateway = gateway;
    let ifconfig = output("/sbin/ifconfig", &[]).unwrap_or_default();
    let blocks = parse_ifconfig(&ifconfig);
    let ports = output("/usr/sbin/networksetup", &["-listallhardwareports"]).unwrap_or_default();
    if let Some(block) = blocks.iter().find(|block| block.name == device) {
        info.interface = Some(Interface {
            name: block.name.clone(),
            kind: hardware_port(&ports, &block.name).unwrap_or_else(|| "Network".into()),
            mtu: block.mtu,
            ipv4: block.ipv4.clone(),
            prefix: block.prefix,
            ipv6: block.global_ipv6,
        });
    }
    if let Some(packet) = output("/usr/sbin/ipconfig", &["getpacket", &device]) {
        info.dhcp = parse_dhcp(&packet);
    }
    info.tunnels = blocks
        .iter()
        .filter(|block| block.point_to_point && block.up && block.ipv4.is_some())
        .map(|block| Tunnel {
            name: block.name.clone(),
            address: block.ipv4.clone(),
            mtu: block.mtu,
        })
        .collect();
    info.internet_via = output("/sbin/route", &["-n", "get", "1.1.1.1"])
        .and_then(|text| parse_route(&text).1)
        .or(Some(device));
}

/// Sets `$r` to the default route Windows uses: Of several, such as Wi-Fi
/// next to a cable or a VPN, the one with the lowest metric carries the
/// traffic, not the first one listed.
pub(crate) const WINDOWS_DEFAULT_ROUTE: &str = r"$r = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | Select-Object -First 1
";

/// PowerShell's own objects as JSON, so the words don't depend on the
/// system's language.
const WINDOWS_SCRIPT: &str = r#"if ($r) {
  $c = Get-NetIPConfiguration -InterfaceIndex $r.InterfaceIndex
  $i = Get-NetIPInterface -InterfaceIndex $r.InterfaceIndex -AddressFamily IPv4
  $a = Get-NetAdapter -InterfaceIndex $r.InterfaceIndex -ErrorAction SilentlyContinue
  Out-Ascii ([pscustomobject]@{
    name = $c.InterfaceAlias
    media = [string]$a.PhysicalMediaType
    ipv4 = @($c.IPv4Address)[0].IPAddress
    prefix = @($c.IPv4Address)[0].PrefixLength
    ipv6 = [bool]$c.IPv6Address
    gateway = $r.NextHop
    mtu = $i.NlMtu
    dhcp = [string]$i.Dhcp
  })
}"#;

fn windows(info: &mut NetworkInfo) {
    let script = format!(
        "{}{WINDOWS_DEFAULT_ROUTE}{WINDOWS_SCRIPT}",
        process::POWERSHELL_JSON
    );
    let Ok(output) = process::run(&mut process::powershell(&script), TOOL_TIMEOUT) else {
        info.error = Some("can't run PowerShell".into());
        return;
    };
    match parse_windows(&output.stdout_text()) {
        Some((interface, gateway, dhcp)) => {
            info.internet_via = Some(interface.name.clone());
            info.interface = Some(interface);
            info.gateway = gateway;
            info.dhcp = dhcp.then_some(Dhcp {
                server: None,
                lease_seconds: None,
            });
        }
        None => info.error = Some("this computer has no default route".into()),
    }
}

pub fn parse_windows(text: &str) -> Option<(Interface, Option<String>, bool)> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    let media = text("media").unwrap_or_default();
    let kind = if media.contains("802.11") || media.to_lowercase().contains("wireless") {
        "Wi-Fi"
    } else if media.contains("802.3") {
        "Ethernet"
    } else {
        "Network"
    };
    Some((
        Interface {
            name: text("name")?,
            kind: kind.into(),
            mtu: value.get("mtu").and_then(|v| v.as_u64()).map(|v| v as u32),
            ipv4: text("ipv4"),
            prefix: value
                .get("prefix")
                .and_then(|v| v.as_u64())
                .map(|v| v as u8),
            ipv6: value.get("ipv6").and_then(|v| v.as_bool()).unwrap_or(false),
        },
        text("gateway"),
        text("dhcp").is_some_and(|dhcp| dhcp.eq_ignore_ascii_case("enabled")),
    ))
}

/// `route -n get`: the gateway and the interface.
pub fn parse_route(text: &str) -> (Option<String>, Option<String>) {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name))
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    (field("gateway:"), field("interface:"))
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct IfBlock {
    pub name: String,
    pub mtu: Option<u32>,
    pub ipv4: Option<String>,
    pub prefix: Option<u8>,
    pub global_ipv6: bool,
    pub up: bool,
    pub point_to_point: bool,
}

/// `ifconfig`: one block a interface.
pub fn parse_ifconfig(text: &str) -> Vec<IfBlock> {
    let mut blocks: Vec<IfBlock> = Vec::new();
    for line in text.lines() {
        if !line.starts_with(['\t', ' ']) && line.contains(": flags=") {
            let (name, rest) = line.split_once(": flags=").unwrap_or_default();
            let flags = rest
                .split('<')
                .nth(1)
                .and_then(|f| f.split('>').next())
                .unwrap_or("");
            blocks.push(IfBlock {
                name: name.to_owned(),
                mtu: rest
                    .split_whitespace()
                    .skip_while(|word| *word != "mtu")
                    .nth(1)
                    .and_then(|mtu| mtu.parse().ok()),
                up: flags.split(',').any(|flag| flag == "UP"),
                point_to_point: flags.split(',').any(|flag| flag == "POINTOPOINT"),
                ..IfBlock::default()
            });
            continue;
        }
        let Some(block) = blocks.last_mut() else {
            continue;
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["inet", address, rest @ ..] if block.ipv4.is_none() => {
                block.ipv4 = Some((*address).to_owned());
                block.prefix = rest
                    .iter()
                    .skip_while(|word| **word != "netmask")
                    .nth(1)
                    .and_then(|mask| u32::from_str_radix(mask.trim_start_matches("0x"), 16).ok())
                    .map(u32::count_ones)
                    .map(|bits| bits as u8);
            }
            ["inet6", address, ..] => {
                let address = address.split('%').next().unwrap_or("");
                if let Ok(IpAddr::V6(v6)) = address.parse::<IpAddr>() {
                    let first = v6.segments()[0];
                    // Global unicast is 2000::/3.
                    if first & 0xe000 == 0x2000 {
                        block.global_ipv6 = true;
                    }
                }
            }
            _ => {}
        }
    }
    blocks
}

/// `networksetup -listallhardwareports`: what `device` is, such as Wi-Fi.
pub fn hardware_port(text: &str, device: &str) -> Option<String> {
    let mut port = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("Hardware Port:") {
            port = Some(name.trim().to_owned());
        } else if line.strip_prefix("Device:").map(str::trim) == Some(device) {
            return port;
        }
    }
    None
}

/// `ipconfig getpacket`: the DHCP server and lease.
pub fn parse_dhcp(text: &str) -> Option<Dhcp> {
    let value = |name: &str| {
        text.lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split_once(':'))
            .map(|(_, value)| value.trim().to_owned())
    };
    let server = value("server_identifier");
    let lease_seconds = value("lease_time")
        .and_then(|lease| u64::from_str_radix(lease.trim_start_matches("0x"), 16).ok());
    (server.is_some() || lease_seconds.is_some()).then_some(Dhcp {
        server,
        lease_seconds,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingReport {
    pub host: String,
    pub sent: u32,
    pub received: u32,
    /// The time of each reply, in order.
    pub samples_ms: Vec<f64>,
    pub stats: Option<LatencyStats>,
    pub error: Option<String>,
}

/// Pings `host` `count` times with the system's ping: ICMP echo, which
/// routers answer even when they open no ports.
pub fn ping(host: &str, count: u32) -> PingReport {
    let mut report = PingReport {
        host: host.to_owned(),
        sent: count,
        received: 0,
        samples_ms: Vec::new(),
        stats: None,
        error: None,
    };
    let host = match process::host_argument(host) {
        Ok(host) => host,
        Err(error) => {
            report.error = Some(error);
            return report;
        }
    };
    let count_text = count.to_string();
    let mut command = ping_command();
    if cfg!(windows) {
        command.args(["-n", &count_text, "-w", "1000", host]);
    } else {
        command.args(["-c", &count_text, "-i", "0.2", "-W", "1000", host]);
    }
    // Every packet may take its whole second, and the name its time to
    // be looked up.
    let timeout = Duration::from_secs(u64::from(count) * 2 + 10);
    match process::run(&mut command, timeout) {
        Ok(output) => {
            let errors = output.stderr_text();
            let samples = parse_ping_times(&output.stdout_text());
            report.received = samples.len() as u32;
            report.stats = LatencyStats::from_samples(&samples);
            report.samples_ms = samples;
            if report.samples_ms.is_empty() {
                report.error = Some(if errors.contains("No route to host") {
                    "No route to host. If this is your router, macOS may be keeping Netwend off the local network: allow it in System Settings, Privacy & Security, Local Network.".into()
                } else if let Some(line) = errors.lines().find(|line| !line.trim().is_empty()) {
                    line.trim().to_owned()
                } else {
                    "No reply".into()
                });
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            report.error = Some("ping didn't finish in time".into());
        }
        Err(error) => report.error = Some(format!("can't run ping: {error}")),
    }
    report
}

/// The system's ping, by its full path.
fn ping_command() -> std::process::Command {
    if cfg!(windows) {
        process::command(process::system_tool("ping.exe"))
    } else if cfg!(target_os = "macos") {
        process::command("/sbin/ping")
    } else {
        process::command("ping")
    }
}

/// Reply times from ping's output, in whatever language the system speaks:
/// macOS writes `ttl=57 time=1.234 ms`, an English Windows `time=3ms TTL=64`
/// or `time<1ms`, a German one `Zeit=3ms`, a Turkish one `süre=3ms`, a
/// French one `temps=3 ms`. So the words aren't read at all: A reply is a
/// line with `ttl=` in it, and its time the number that `=` or `<` comes
/// before and `ms` after.
pub fn parse_ping_times(text: &str) -> Vec<f64> {
    text.lines()
        .filter(|line| line.to_ascii_lowercase().contains("ttl="))
        .filter_map(reply_time)
        .collect()
}

/// The first `=3ms`, `=1.234 ms` or `<1ms` of `line`, in milliseconds.
fn reply_time(line: &str) -> Option<f64> {
    line.char_indices()
        .filter(|(_, char)| matches!(char, '=' | '<'))
        .find_map(|(at, sign)| {
            let rest = &line[at + 1..];
            let digits = rest
                .find(|char: char| !char.is_ascii_digit() && char != '.' && char != ',')
                .unwrap_or(rest.len());
            let unit = rest[digits..].trim_start().get(..2)?;
            if !unit.eq_ignore_ascii_case("ms") {
                return None;
            }
            let value: f64 = rest[..digits].replace(',', ".").parse().ok()?;
            // "<1ms" means under a millisecond.
            Some(if sign == '<' { value / 2.0 } else { value })
        })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MtuReport {
    pub host: String,
    /// The largest packet that reaches `host` unfragmented, in bytes.
    pub mtu: Option<u32>,
    pub error: Option<String>,
}

/// Header bytes ping adds to its payload: 20 for IPv4, 8 for ICMP.
const HEADERS: u32 = 28;

/// Finds the largest packet that reaches `host` without being split, by
/// pinging with "don't fragment" set and halving the gap.
pub fn path_mtu(host: &str) -> MtuReport {
    let host = match process::host_argument(host) {
        Ok(host) => host,
        Err(error) => {
            return MtuReport {
                host: host.to_owned(),
                mtu: None,
                error: Some(error),
            };
        }
    };
    path_mtu_with(host, |payload| fits(host, payload) || fits(host, payload))
}

/// The search, with the ping passed in so it can be tested.
pub fn path_mtu_with(host: &str, mut fits: impl FnMut(u32) -> bool) -> MtuReport {
    let mut report = MtuReport {
        host: host.to_owned(),
        mtu: None,
        error: None,
    };
    let (mut low, mut high) = (548, 1472);
    if !fits(low) {
        report.error = Some(format!(
            "{host} doesn't answer ping, so the path can't be measured"
        ));
        return report;
    }
    if fits(high) {
        report.mtu = Some(high + HEADERS);
        return report;
    }
    // `low` fits and `high` doesn't.
    while high - low > 1 {
        let middle = (low + high) / 2;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    report.mtu = Some(low + HEADERS);
    report
}

fn fits(host: &str, payload: u32) -> bool {
    let size = payload.to_string();
    let mut command = ping_command();
    if cfg!(windows) {
        command.args(["-f", "-l", &size, "-n", "1", "-w", "1000", host]);
    } else {
        command.args(["-D", "-c", "1", "-W", "1000", "-s", &size, host]);
    }
    process::run(&mut command, TOOL_TIMEOUT).is_ok_and(|output| {
        output.status.success() && !parse_ping_times(&output.stdout_text()).is_empty()
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortResult {
    pub port: u16,
    pub open: bool,
    pub ms: Option<f64>,
    pub error: Option<String>,
}

/// Tries a TCP connection to each of `ports` on `host`, in parallel.
pub fn check_ports(host: &str, ports: &[u16], timeout: Duration) -> Vec<PortResult> {
    let handles: Vec<_> = ports
        .iter()
        .map(|&port| {
            let host = host.to_owned();
            thread::spawn(move || {
                let probe = diag::probe(&host, port, timeout);
                PortResult {
                    port,
                    open: probe.ms.is_some(),
                    ms: probe.ms,
                    error: probe.error.map(|error| {
                        if probe.timed_out {
                            "No answer in time".into()
                        } else {
                            error
                        }
                    }),
                }
            })
        })
        .collect();
    handles
        .into_iter()
        .zip(ports)
        .map(|(handle, &port)| {
            handle.join().unwrap_or(PortResult {
                port,
                open: false,
                ms: None,
                error: Some("the check stopped".into()),
            })
        })
        .collect()
}

/// The ports a router's own page is on, the usual one first: Routers sign
/// the encrypted one themselves, which browsers warn about.
const ROUTER_PAGES: [(u16, &str); 2] = [(80, "http"), (443, "https")];

/// The address of the page where the router at `gateway` is set up, if it
/// has one that this computer reaches. Only a router of a home or an office
/// counts: one with an address of a private network.
pub fn router_page(gateway: &str) -> Result<String, String> {
    let address = match gateway.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) if address.is_private() => address,
        _ => return Err("This network has no router with a page of its own".into()),
    };
    let ports = ROUTER_PAGES.map(|(port, _)| port);
    let results = check_ports(gateway, &ports, Duration::from_secs(3));
    page_scheme(&results)
        .map(|scheme| format!("{scheme}://{address}/"))
        .ok_or_else(|| "The router doesn't answer with a page".into())
}

/// How to open the page, by what the ports of [`ROUTER_PAGES`] answered.
fn page_scheme(results: &[PortResult]) -> Option<&'static str> {
    let scheme = |port: u16| {
        ROUTER_PAGES
            .iter()
            .find(|page| page.0 == port)
            .map(|page| page.1)
    };
    if let Some(open) = results.iter().find(|result| result.open) {
        return scheme(open.port);
    }
    // macOS says this to an app it keeps off the local network. It says
    // nothing about the router, and the browser has a permission of its own.
    results
        .iter()
        .find(|result| {
            let error = result.error.as_deref().unwrap_or_default();
            error.contains("No route to host")
        })
        .and_then(|result| scheme(result.port))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicInfo {
    /// The address websites see.
    pub ip: Option<String>,
    /// Country code, as Cloudflare places the address.
    pub country: Option<String>,
    /// The Cloudflare data center that answered, such as `IST`.
    pub colo: Option<String>,
    /// Whether the request arrived through WARP.
    pub warp: Option<bool>,
    pub error: Option<String>,
}

/// Asks Cloudflare's trace page which address and data center it sees. One
/// request to 1.1.1.1 over HTTPS with the system's curl, which macOS and
/// Windows 10 and later both have; nothing about this computer is sent. With
/// `proxy`, a URL, the request goes through it, as a browser's would.
pub fn public_info(proxy: Option<&str>, timeout: Duration) -> PublicInfo {
    let seconds = timeout.as_secs().max(1).to_string();
    let mut command = process::curl();
    command.args(["-s", "-m", &seconds]);
    if let Some(proxy) = proxy {
        command.args(["-x", proxy]);
    }
    command.arg("https://1.1.1.1/cdn-cgi/trace");
    // curl ends itself after `seconds`; this is for one that doesn't.
    let result = process::run(&mut command, timeout + Duration::from_secs(5));
    match result {
        Ok(output) if output.status.success() => {
            let mut info = parse_trace(&output.stdout_text());
            if info.ip.is_none() {
                info.error = Some("Cloudflare's answer had no address in it".into());
            }
            info
        }
        Ok(_) => PublicInfo::failed("can't reach 1.1.1.1"),
        Err(error) => PublicInfo::failed(&format!("can't run curl: {error}")),
    }
}

impl PublicInfo {
    fn failed(error: &str) -> Self {
        PublicInfo {
            ip: None,
            country: None,
            colo: None,
            warp: None,
            error: Some(error.to_owned()),
        }
    }
}

/// Cloudflare's trace page: `key=value` lines.
pub fn parse_trace(text: &str) -> PublicInfo {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))
            .map(str::to_owned)
    };
    PublicInfo {
        ip: field("ip"),
        country: field("loc"),
        colo: field("colo"),
        warp: field("warp").map(|warp| warp != "off"),
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IFCONFIG: &str = "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
\tinet 127.0.0.1 netmask 0xff000000
en1: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
\tinet6 fe80::18d4:4229:aac2:820%en1 prefixlen 64 secured scopeid 0xf
\tinet6 2a02:4e0:2db2:f5a:1018:390e:1a2f:e0f prefixlen 64 autoconf secured
\tinet 192.168.1.127 netmask 0xffffff00 broadcast 192.168.1.255
\tstatus: active
utun4: flags=8050<POINTOPOINT,RUNNING,MULTICAST> mtu 1280
utun6: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1280
\tinet 172.16.0.2 --> 172.16.0.2 netmask 0xffffffff
";

    #[test]
    fn reads_interfaces_from_ifconfig() {
        let blocks = parse_ifconfig(IFCONFIG);
        assert_eq!(blocks.len(), 4);
        let wifi = &blocks[1];
        assert_eq!(wifi.name, "en1");
        assert_eq!(wifi.mtu, Some(1500));
        assert_eq!(wifi.ipv4.as_deref(), Some("192.168.1.127"));
        assert_eq!(wifi.prefix, Some(24));
        assert!(wifi.global_ipv6 && wifi.up && !wifi.point_to_point);
        let warp = &blocks[3];
        assert!(warp.point_to_point && warp.up);
        assert_eq!((warp.mtu, warp.prefix), (Some(1280), Some(32)));
        assert!(!blocks[2].up, "utun4 is down");
        assert!(!blocks[0].global_ipv6);
    }

    #[test]
    fn reads_the_route_and_the_hardware_port() {
        let route = "   route to: default\ndestination: default\n    gateway: 192.168.1.1\n  interface: en1\n";
        assert_eq!(
            parse_route(route),
            (Some("192.168.1.1".into()), Some("en1".into()))
        );
        let ports = "\nHardware Port: Ethernet\nDevice: en0\nEthernet Address: d0\n\nHardware Port: Wi-Fi\nDevice: en1\n";
        assert_eq!(hardware_port(ports, "en1").as_deref(), Some("Wi-Fi"));
        assert_eq!(hardware_port(ports, "en9"), None);
    }

    #[test]
    fn reads_the_dhcp_lease() {
        let packet = "yiaddr = 192.168.1.127\nserver_identifier (ip): 192.168.1.1\nlease_time (uint32): 0x15180\n";
        assert_eq!(
            parse_dhcp(packet),
            Some(Dhcp {
                server: Some("192.168.1.1".into()),
                lease_seconds: Some(86_400),
            })
        );
        assert_eq!(parse_dhcp("nothing here"), None);
    }

    #[test]
    fn reads_windows_configuration_json() {
        let json = r#"{"name":"Wi-Fi","media":"Native 802.11","ipv4":"10.0.0.5","prefix":24,"ipv6":true,"gateway":"10.0.0.1","mtu":1500,"dhcp":"Enabled"}"#;
        let (interface, gateway, dhcp) = parse_windows(json).unwrap();
        assert_eq!(interface.kind, "Wi-Fi");
        assert_eq!((interface.mtu, interface.prefix), (Some(1500), Some(24)));
        assert_eq!(gateway.as_deref(), Some("10.0.0.1"));
        assert!(dhcp && interface.ipv6);
        assert!(parse_windows("").is_none());
    }

    #[test]
    fn reads_ping_times_on_both_systems() {
        let mac = "64 bytes from 1.1.1.1: icmp_seq=0 ttl=64 time=58.689 ms\n64 bytes from 1.1.1.1: icmp_seq=1 ttl=64 time=61.268 ms\n";
        assert_eq!(parse_ping_times(mac), [58.689, 61.268]);
        let windows = "Reply from 10.0.0.1: bytes=32 time=3ms TTL=64\nReply from 10.0.0.1: bytes=32 time<1ms TTL=64\nRequest timed out.\n";
        assert_eq!(parse_ping_times(windows), [3.0, 0.5]);
    }

    /// Windows writes ping's lines in the system's language, and in the
    /// console's code page, so letters outside ASCII may arrive as
    /// anything.
    #[test]
    fn reads_ping_times_in_other_languages() {
        let german = "\nPing wird ausgef\u{fffd}hrt f\u{fffd}r 1.1.1.1 mit 32 Bytes Daten:\nAntwort von 1.1.1.1: Bytes=32 Zeit=14ms TTL=57\nAntwort von 1.1.1.1: Bytes=32 Zeit<1ms TTL=57\nZeit\u{fffd}berschreitung der Anforderung.\nAntwort von 192.168.1.1: Zielhost nicht erreichbar.\n\nPing-Statistik f\u{fffd}r 1.1.1.1:\n    Pakete: Gesendet = 4, Empfangen = 3, Verloren = 1\n    (25% Verlust),\nCa. Zeitangaben in Millisek.:\n    Minimum = 0ms, Maximum = 14ms, Mittelwert = 7ms\n";
        assert_eq!(parse_ping_times(german), [14.0, 0.5]);

        let turkish = "\n1.1.1.1 ping i\u{15f}lemi 32 bayt veri ile:\n1.1.1.1 cevab\u{131}: bayt=32 s\u{fc}re=21ms TTL=57\n1.1.1.1 cevab\u{131}: bayt=32 s\u{fffd}re<1ms TTL=57\n\u{130}stek zaman a\u{15f}\u{131}m\u{131}na u\u{11f}rad\u{131}.\n\n1.1.1.1 i\u{e7}in Ping istatisti\u{11f}i:\n    Paket: Giden = 3, Gelen = 2, Kaybolan = 1 (%33 kay\u{131}p),\nMilisaniye t\u{fc}r\u{fc}nden yakla\u{15f}\u{131}k tur s\u{fc}releri:\n    En D\u{fc}\u{15f}\u{fc}k = 0ms, En Y\u{fc}ksek = 21ms, Ortalama = 10ms\n";
        assert_eq!(parse_ping_times(turkish), [21.0, 0.5]);

        // French puts a space before the unit.
        let french = "R\u{e9}ponse de 1.1.1.1 : octets=32 temps=9 ms TTL=57\nR\u{e9}ponse de 1.1.1.1 : octets=32 temps<1ms TTL=57\n";
        assert_eq!(parse_ping_times(french), [9.0, 0.5]);
        // A line without a reply in it is never one, whatever it counts.
        assert!(parse_ping_times("Minimum = 0ms, Maximum = 14ms\nttl=64\n").is_empty());
    }

    #[test]
    fn a_host_that_reads_as_an_option_is_never_pinged() {
        let report = ping("-f", 1);
        assert_eq!(report.received, 0);
        assert!(report.error.unwrap().contains("isn't a host"));
        assert!(path_mtu("-s 9999").error.unwrap().contains("isn't a host"));
        assert!(ping("a b", 1).error.is_some());
    }

    #[test]
    fn windows_picks_the_route_with_the_lowest_metric() {
        assert!(WINDOWS_DEFAULT_ROUTE.contains("$_.RouteMetric + $_.InterfaceMetric"));
        assert!(WINDOWS_SCRIPT.contains("$r.InterfaceIndex"));
        assert!(WINDOWS_SCRIPT.contains("Out-Ascii"));
        // A name outside ASCII comes escaped, as JSON allows.
        let json = r#"{"name":"Kablosuz A\u011f","media":"Native 802.11","ipv4":"10.0.0.5","prefix":24,"ipv6":false,"gateway":"10.0.0.1","mtu":1500,"dhcp":"Disabled"}"#;
        let (interface, _, dhcp) = parse_windows(json).unwrap();
        assert_eq!(interface.name, "Kablosuz A\u{11f}");
        assert!(!dhcp);
    }

    #[test]
    fn path_mtu_finds_the_largest_packet_that_fits() {
        // A WARP-like tunnel: 1280 bytes, so 1252 of payload.
        let report = path_mtu_with("host", |payload| payload <= 1252);
        assert_eq!(report.mtu, Some(1280));
        assert_eq!(path_mtu_with("host", |_| true).mtu, Some(1500));
        let silent = path_mtu_with("host", |_| false);
        assert_eq!(silent.mtu, None);
        assert!(silent.error.is_some());
    }

    #[test]
    fn reads_cloudflares_trace() {
        let trace = "HTTP/1.1 200 OK\r\n\r\nfl=1\nh=1.1.1.1\nip=203.0.113.9\nts=1\nvisit_scheme=http\ncolo=IST\nloc=TR\nwarp=on\n";
        let info = parse_trace(trace);
        assert_eq!(info.ip.as_deref(), Some("203.0.113.9"));
        assert_eq!(info.country.as_deref(), Some("TR"));
        assert_eq!(info.colo.as_deref(), Some("IST"));
        assert_eq!(info.warp, Some(true));
        assert_eq!(parse_trace("warp=off").warp, Some(false));
    }

    #[test]
    fn only_a_private_network_has_a_router_page() {
        // Nothing is asked for these, so the test reaches no network.
        for other in [
            "1.1.1.1",
            "127.0.0.1",
            "example.com",
            "link#14",
            "fe80::1",
            "",
        ] {
            assert!(router_page(other).unwrap_err().contains("no router"));
        }
    }

    #[test]
    fn the_router_page_opens_the_way_it_answers() {
        let result = |port, open, error: &str| PortResult {
            port,
            open,
            ms: None,
            error: (!open).then(|| error.to_owned()),
        };
        let refused = "Connection refused (os error 61)";
        let kept_off = "No route to host (os error 65)";
        let both = [result(80, true, ""), result(443, true, "")];
        assert_eq!(page_scheme(&both), Some("http"));
        let encrypted = [result(80, false, refused), result(443, true, "")];
        assert_eq!(page_scheme(&encrypted), Some("https"));
        let none = [result(80, false, refused), result(443, false, refused)];
        assert_eq!(page_scheme(&none), None);
        let blocked = [result(80, false, kept_off), result(443, false, kept_off)];
        assert_eq!(page_scheme(&blocked), Some("http"));
    }

    #[test]
    fn open_and_closed_ports_are_told_apart() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap().port();
        // Port 1: nothing listens there, and tests never bind it.
        let results = check_ports("127.0.0.1", &[open, 1], Duration::from_secs(1));
        assert!(results[0].open && results[0].ms.is_some());
        assert!(!results[1].open && results[1].error.is_some());
    }
}
