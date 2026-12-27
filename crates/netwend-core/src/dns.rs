//! Compares DNS resolvers by asking each one directly.
//!
//! Each query is a plain DNS message over UDP port 53 to the resolver's own
//! address, so the system resolver and its cache are bypassed and nothing on
//! the system changes. Resolvers keep their own caches: Popular names usually
//! come back from cache, which is what everyday browsing sees too.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::process::{self, TOOL_TIMEOUT};

/// A public resolver Netwend can compare.
#[derive(Debug, Clone, Copy)]
pub struct Provider {
    pub name: &'static str,
    pub address: Ipv4Addr,
}

pub const PROVIDERS: [Provider; 4] = [
    Provider {
        name: "Cloudflare",
        address: Ipv4Addr::new(1, 1, 1, 1),
    },
    Provider {
        name: "Google",
        address: Ipv4Addr::new(8, 8, 8, 8),
    },
    Provider {
        name: "Quad9",
        address: Ipv4Addr::new(9, 9, 9, 9),
    },
    Provider {
        name: "AdGuard",
        address: Ipv4Addr::new(94, 140, 14, 14),
    },
];

/// Names each resolver is asked for; the first one's answer is shown.
/// Well-known sites only, so a comparison tells nobody which apps this
/// computer runs, and asks nothing of Netwend's maker.
pub const NAMES: [&str; 5] = [
    "www.wikipedia.org",
    "www.google.com",
    "cloudflare.com",
    "github.com",
    "www.microsoft.com",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub name: String,
    /// Time to the answer; `None` when no answer came.
    pub ms: Option<f64>,
    pub addresses: Vec<String>,
    /// DNS response code; Success is 0, and 3 is "no such name".
    pub rcode: Option<u8>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolverReport {
    pub name: String,
    pub address: String,
    /// The resolver this computer uses now, rather than a public one.
    pub system: bool,
    pub answers: Vec<Answer>,
    /// Median time over the answered queries.
    pub median_ms: Option<f64>,
    pub answered: usize,
}

/// Asks every resolver for every name, resolvers in parallel.
pub fn compare(system: &[IpAddr], names: &[&str], timeout: Duration) -> Vec<ResolverReport> {
    let mut targets: Vec<(String, IpAddr, bool)> = system
        .iter()
        .map(|address| ("This computer's resolver".to_owned(), *address, true))
        .collect();
    targets.extend(PROVIDERS.iter().map(|provider| {
        (
            provider.name.to_owned(),
            IpAddr::V4(provider.address),
            false,
        )
    }));

    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let handles: Vec<_> = targets
        .into_iter()
        .map(|(name, address, system)| {
            let names = names.clone();
            thread::spawn(move || {
                let server = SocketAddr::new(address, 53);
                let answers: Vec<Answer> = names
                    .iter()
                    .map(|query| ask(server, query, timeout))
                    .collect();
                let mut times: Vec<f64> = answers.iter().filter_map(|answer| answer.ms).collect();
                times.sort_by(f64::total_cmp);
                ResolverReport {
                    name,
                    address: address.to_string(),
                    system,
                    median_ms: median(&times),
                    answered: times.len(),
                    answers,
                }
            })
        })
        .collect();
    handles
        .into_iter()
        .filter_map(|handle| handle.join().ok())
        .collect()
}

fn median(sorted: &[f64]) -> Option<f64> {
    match sorted.len() {
        0 => None,
        count if count % 2 == 1 => Some(sorted[count / 2]),
        count => Some((sorted[count / 2 - 1] + sorted[count / 2]) / 2.0),
    }
}

/// Sends one A query for `name` to `server` and waits for its answer.
pub fn ask(server: SocketAddr, name: &str, timeout: Duration) -> Answer {
    let mut answer = Answer {
        name: name.to_owned(),
        ms: None,
        addresses: Vec::new(),
        rcode: None,
        error: None,
    };
    let id = query_id();
    let query = match build_query(id, name) {
        Ok(query) => query,
        Err(error) => {
            answer.error = Some(error);
            return answer;
        }
    };
    let bind: SocketAddr = if server.is_ipv4() {
        "0.0.0.0:0".parse().expect("valid")
    } else {
        "[::]:0".parse().expect("valid")
    };
    let result = (|| -> std::io::Result<(f64, Vec<u8>)> {
        let socket = UdpSocket::bind(bind)?;
        socket.connect(server)?;
        socket.set_read_timeout(Some(timeout))?;
        let started = Instant::now();
        socket.send(&query)?;
        let mut buffer = [0u8; 1500];
        loop {
            let read = socket.recv(&mut buffer)?;
            // A late answer to an earlier query isn't this one.
            if read >= 2 && u16::from_be_bytes([buffer[0], buffer[1]]) == id {
                return Ok((
                    started.elapsed().as_secs_f64() * 1000.0,
                    buffer[..read].to_vec(),
                ));
            }
        }
    })();
    match result {
        Ok((ms, response)) => match parse_response(&response) {
            Ok((rcode, addresses)) => {
                answer.ms = Some(ms);
                answer.rcode = Some(rcode);
                answer.addresses = addresses;
            }
            Err(error) => answer.error = Some(error),
        },
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            answer.error = Some("No answer in time".to_owned());
        }
        Err(error) => answer.error = Some(error.to_string()),
    }
    answer
}

fn query_id() -> u16 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0);
    (nanos ^ (nanos >> 16)) as u16
}

/// A standard query: one question, recursion desired, type A, class IN.
pub fn build_query(id: u16, name: &str) -> Result<Vec<u8>, String> {
    let mut message = Vec::with_capacity(32 + name.len());
    message.extend_from_slice(&id.to_be_bytes());
    message.extend_from_slice(&[0x01, 0x00]); // recursion desired
    message.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0]); // one question
    let invalid = || format!("`{name}` isn't a valid name");
    let start = message.len();
    for label in name.trim_end_matches('.').split('.') {
        // A label with letters outside ASCII, as in `münchen.de`, goes
        // out the way the DNS spells it: `xn--mnchen-3ya`.
        let label = if label.is_ascii() {
            label.to_owned()
        } else {
            format!(
                "xn--{}",
                punycode(&label.to_lowercase()).ok_or_else(invalid)?
            )
        };
        let plain = label
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'.');
        if label.is_empty() || label.len() > 63 || !plain {
            return Err(invalid());
        }
        message.push(label.len() as u8);
        message.extend_from_slice(label.as_bytes());
    }
    message.push(0);
    // A whole name is at most 255 bytes as it is sent, which is 253
    // characters as it is written.
    if message.len() - start > 255 {
        return Err(invalid());
    }
    message.extend_from_slice(&[0, 1, 0, 1]); // type A, class IN
    Ok(message)
}

/// Spells a label with letters outside ASCII in ASCII, as RFC 3492
/// (Punycode) says, without the `xn--` in front. `None` when the label is
/// too long to count.
fn punycode(label: &str) -> Option<String> {
    const BASE: u32 = 36;
    const T_MIN: u32 = 1;
    const T_MAX: u32 = 26;
    let digit = |value: u32| -> char {
        // 0 to 25 are the letters, 26 to 35 the digits.
        (if value < 26 {
            b'a' + value as u8
        } else {
            b'0' + (value - 26) as u8
        }) as char
    };
    let adapt = |mut delta: u32, points: u32, first: bool| -> u32 {
        delta /= if first { 700 } else { 2 };
        delta += delta / points;
        let mut k = 0;
        while delta > ((BASE - T_MIN) * T_MAX) / 2 {
            delta /= BASE - T_MIN;
            k += BASE;
        }
        k + (BASE * delta) / (delta + 38)
    };

    let input: Vec<u32> = label.chars().map(u32::from).collect();
    let mut output: String = label.chars().filter(char::is_ascii).collect();
    let basic = output.len() as u32;
    let mut handled = basic;
    if basic > 0 {
        output.push('-');
    }
    let (mut n, mut delta, mut bias) = (0x80u32, 0u32, 72u32);
    while (handled as usize) < input.len() {
        let next = input.iter().copied().filter(|point| *point >= n).min()?;
        delta = delta.checked_add((next - n).checked_mul(handled + 1)?)?;
        n = next;
        for point in &input {
            if *point < n {
                delta = delta.checked_add(1)?;
            }
            if *point == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias {
                        T_MIN
                    } else if k >= bias + T_MAX {
                        T_MAX
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    output.push(digit(t + (q - t) % (BASE - t)));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                output.push(digit(q));
                bias = adapt(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        n = n.checked_add(1)?;
    }
    Some(output)
}

/// Reads the response code and the IPv4 addresses in the answer section.
pub fn parse_response(message: &[u8]) -> Result<(u8, Vec<String>), String> {
    let bad = || "The answer was malformed".to_owned();
    if message.len() < 12 {
        return Err(bad());
    }
    let rcode = message[3] & 0x0f;
    let questions = u16::from_be_bytes([message[4], message[5]]);
    let answers = u16::from_be_bytes([message[6], message[7]]);
    let mut at = 12;
    for _ in 0..questions {
        at = skip_name(message, at).ok_or_else(bad)? + 4;
    }
    let mut addresses = Vec::new();
    for _ in 0..answers {
        at = skip_name(message, at).ok_or_else(bad)?;
        let header = message.get(at..at + 10).ok_or_else(bad)?;
        let kind = u16::from_be_bytes([header[0], header[1]]);
        let length = u16::from_be_bytes([header[8], header[9]]) as usize;
        at += 10;
        let data = message.get(at..at + length).ok_or_else(bad)?;
        if kind == 1 && length == 4 {
            addresses.push(Ipv4Addr::new(data[0], data[1], data[2], data[3]).to_string());
        }
        at += length;
    }
    Ok((rcode, addresses))
}

/// Returns the offset just past a name, following no pointers.
fn skip_name(message: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = *message.get(at)?;
        if length & 0xc0 == 0xc0 {
            return Some(at + 2);
        }
        if length == 0 {
            return Some(at + 1);
        }
        at += 1 + length as usize;
    }
}

/// The resolver this computer sends ordinary lookups to, if it can be read.
///
/// On macOS that is the first name server of the first general resolver in
/// `scutil --dns`; resolvers scoped to one domain, such as a local
/// development server's, are left out. On Windows it is the first server
/// of the interface the default route goes out of. Elsewhere, and where
/// those give nothing, the first of `/etc/resolv.conf`.
pub fn system_resolvers() -> Vec<IpAddr> {
    let mut found: Vec<IpAddr> = Vec::new();
    if cfg!(target_os = "macos") {
        let mut command = process::command("/usr/sbin/scutil");
        command.arg("--dns");
        if let Ok(output) = process::run(&mut command, TOOL_TIMEOUT) {
            found = general_resolver(&output.stdout_text());
        }
    } else if cfg!(windows) {
        let script = format!(
            "{}{}{WINDOWS_RESOLVERS}",
            process::POWERSHELL_JSON,
            crate::netinfo::WINDOWS_DEFAULT_ROUTE
        );
        if let Ok(output) = process::run(&mut process::powershell(&script), TOOL_TIMEOUT) {
            found = parse_windows_resolvers(&output.stdout_text());
        }
    }
    if found.is_empty()
        && let Ok(text) = std::fs::read_to_string("/etc/resolv.conf")
    {
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("nameserver")
                && let Ok(address) = rest.trim().parse::<IpAddr>()
            {
                found.push(address);
            }
        }
    }
    found.truncate(1);
    found
        .into_iter()
        .map(|address| match address {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(address),
            v4 => v4,
        })
        .collect()
}

/// Prints the IPv4 DNS servers of the default route's interface as a JSON
/// list; `$r` is that route.
const WINDOWS_RESOLVERS: &str = "if ($r) { Out-Ascii @((Get-DnsClientServerAddress -InterfaceIndex $r.InterfaceIndex -AddressFamily IPv4).ServerAddresses) }";

/// Reads what [`WINDOWS_RESOLVERS`] prints: a list of addresses, or one
/// address on its own.
fn parse_windows_resolvers(text: &str) -> Vec<IpAddr> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
        return Vec::new();
    };
    let one = [value.clone()];
    value
        .as_array()
        .map_or(&one[..], Vec::as_slice)
        .iter()
        .filter_map(|address| address.as_str()?.parse().ok())
        .collect()
}

/// Name servers of the first `resolver #` section that has no `domain`.
fn general_resolver(scutil: &str) -> Vec<IpAddr> {
    let mut section: Vec<IpAddr> = Vec::new();
    let mut scoped = false;
    let mut inside = false;
    for line in scutil.lines() {
        let line = line.trim();
        if line.starts_with("DNS configuration (for scoped") {
            break;
        }
        if line.starts_with("resolver #") {
            if inside && !scoped && !section.is_empty() {
                return section;
            }
            inside = true;
            scoped = false;
            section.clear();
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if key == "domain" {
                scoped = true;
            } else if key.starts_with("nameserver[")
                && let Ok(address) = value.trim().parse::<IpAddr>()
            {
                section.push(address);
            }
        }
    }
    if inside && !scoped {
        section
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A response for `discord.com` with two A records, the way resolvers
    /// write them: the answers point back at the question's name.
    fn response(id: u16) -> Vec<u8> {
        let mut message = build_query(id, "discord.com").unwrap();
        message[2] = 0x81;
        message[3] = 0x80;
        message[7] = 2;
        for last in [1u8, 2] {
            message
                .extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 162, 159, 128, last]);
        }
        message
    }

    #[test]
    fn a_query_spells_the_name_in_labels() {
        let query = build_query(0x1234, "discord.com").unwrap();
        assert_eq!(&query[..2], &[0x12, 0x34]);
        assert_eq!(&query[12..25], b"\x07discord\x03com\x00");
        assert_eq!(&query[25..], &[0, 1, 0, 1]);
    }

    /// RFC 3492's own way of spelling names outside ASCII.
    #[test]
    fn names_outside_ascii_are_spelled_in_punycode() {
        assert_eq!(punycode("m\u{fc}nchen").as_deref(), Some("mnchen-3ya"));
        assert_eq!(punycode("b\u{fc}cher").as_deref(), Some("bcher-kva"));
        // No ASCII at all: no hyphen in front.
        assert_eq!(punycode("\u{4f8b}\u{3048}").as_deref(), Some("r8jz45g"));
        assert_eq!(punycode("t\u{fc}rkiye").as_deref(), Some("trkiye-3ya"));

        let query = build_query(1, "M\u{dc}NCHEN.de").unwrap();
        assert_eq!(&query[12..31], b"\x0exn--mnchen-3ya\x02de\x00");
    }

    #[test]
    fn a_name_that_is_too_long_or_holds_a_blank_is_refused() {
        let label = "a".repeat(63);
        let fits = [label.as_str(); 3].join(".") + "." + &"a".repeat(61);
        assert_eq!(fits.len(), 253);
        assert!(build_query(1, &fits).is_ok());
        assert!(build_query(1, &(fits + "a")).is_err());
        assert!(build_query(1, "exa mple.com").is_err());
        assert!(build_query(1, "example.com\n").is_err());
    }

    #[test]
    fn the_names_asked_for_are_well_known_sites() {
        assert_eq!(NAMES[0], "www.wikipedia.org");
        for name in NAMES {
            assert!(
                !name.contains("tedem") && !name.contains("discord"),
                "{name}"
            );
            assert!(build_query(1, name).is_ok());
        }
    }

    #[test]
    fn reads_the_resolvers_windows_reports() {
        let two: Vec<IpAddr> = vec!["192.168.1.1".parse().unwrap(), "1.1.1.1".parse().unwrap()];
        assert_eq!(
            parse_windows_resolvers("[\"192.168.1.1\",\"1.1.1.1\"]\r\n"),
            two
        );
        assert_eq!(parse_windows_resolvers("\"192.168.1.1\""), two[..1]);
        assert!(parse_windows_resolvers("[]").is_empty());
        assert!(parse_windows_resolvers("").is_empty());
        assert!(parse_windows_resolvers("null").is_empty());
        assert!(WINDOWS_RESOLVERS.contains("$r.InterfaceIndex"));
    }

    #[test]
    fn an_empty_label_is_refused() {
        assert!(build_query(1, "discord..com").is_err());
    }

    #[test]
    fn a_response_gives_its_addresses() {
        let (rcode, addresses) = parse_response(&response(7)).unwrap();
        assert_eq!(rcode, 0);
        assert_eq!(addresses, ["162.159.128.1", "162.159.128.2"]);
    }

    #[test]
    fn a_cut_off_response_is_malformed() {
        let full = response(7);
        assert!(parse_response(&full[..full.len() - 3]).is_err());
    }

    #[test]
    fn asks_a_resolver_and_times_it() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let mut buffer = [0u8; 512];
            let (_, from) = server.recv_from(&mut buffer).unwrap();
            let id = u16::from_be_bytes([buffer[0], buffer[1]]);
            server.send_to(&response(id), from).unwrap();
        });
        let answer = ask(address, "discord.com", Duration::from_secs(1));
        worker.join().unwrap();
        assert!(answer.ms.is_some(), "{answer:?}");
        assert_eq!(answer.addresses.len(), 2);
    }

    #[test]
    fn a_silent_resolver_times_out() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let answer = ask(
            server.local_addr().unwrap(),
            "discord.com",
            Duration::from_millis(100),
        );
        assert_eq!(answer.ms, None);
        assert_eq!(answer.error.as_deref(), Some("No answer in time"));
    }

    #[test]
    fn the_general_resolver_is_picked_over_scoped_ones() {
        let scutil = "DNS configuration\n\nresolver #1\n  domain   : test\n  nameserver[0] : 127.0.0.1\n\nresolver #2\n  nameserver[0] : 192.168.1.1\n  nameserver[1] : 1.0.0.1\n";
        let found = general_resolver(scutil);
        assert_eq!(
            found,
            [
                "192.168.1.1".parse::<IpAddr>().unwrap(),
                "1.0.0.1".parse().unwrap()
            ]
        );
    }

    #[test]
    fn median_of_even_and_odd_counts() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[1.0, 5.0, 9.0]), Some(5.0));
        assert_eq!(median(&[2.0, 4.0]), Some(3.0));
    }
}
