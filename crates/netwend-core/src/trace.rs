//! Route analysis: which routers a connection passes on its way to a host.
//!
//! This runs the system's own tool (`traceroute` on macOS and Linux, `tracert`
//! on Windows), which needs no special privileges, and reads its output hop by
//! hop. Routers often refuse to answer these probes or answer them slowly
//! while forwarding traffic quickly, so a silent or slow hop in the middle is
//! not by itself a problem; only what continues to the end matters.

use std::io::{BufRead, BufReader};
use std::net::{IpAddr, ToSocketAddrs};
use std::process::{Command, Stdio};

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hop {
    pub ttl: u32,
    /// The router that answered; `None` when none did.
    pub address: Option<String>,
    /// One entry per probe; `None` is a probe with no answer.
    pub samples_ms: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceReport {
    pub host: String,
    pub address: Option<String>,
    pub hops: Vec<Hop>,
    /// The last hop is the host itself.
    pub reached: bool,
    /// The trace was cut short after this many silent hops in a row.
    pub gave_up_after_silence: Option<u32>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct TraceOptions {
    pub max_hops: u32,
    pub probes: u32,
    /// Seconds to wait for each probe.
    pub wait: u32,
    /// Stop after this many hops in a row with no answer at all; 0 never stops.
    pub silent_limit: u32,
}

impl Default for TraceOptions {
    fn default() -> Self {
        TraceOptions {
            max_hops: 24,
            probes: 3,
            wait: 1,
            silent_limit: 6,
        }
    }
}

/// Traces the route to `host`, calling `on_hop` as each hop comes in.
pub fn trace(host: &str, options: &TraceOptions, mut on_hop: impl FnMut(&Hop)) -> TraceReport {
    let mut report = TraceReport {
        host: host.to_owned(),
        address: None,
        hops: Vec::new(),
        reached: false,
        gave_up_after_silence: None,
        error: None,
    };
    // Resolved here, once, so the trace and the report agree on the address.
    let address = match (host, 0)
        .to_socket_addrs()
        .map_err(|error| error.to_string())
        .and_then(|mut found| {
            found
                .find(|address| address.is_ipv4())
                .ok_or_else(|| format!("`{host}` has no IPv4 address"))
        }) {
        Ok(address) => address.ip(),
        Err(error) => {
            report.error = Some(error);
            return report;
        }
    };
    report.address = Some(address.to_string());

    let mut command = tool(address, options);
    let mut child = match command.stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(child) => child,
        Err(error) => {
            report.error = Some(format!("Cannot run the system's traceroute: {error}"));
            return report;
        }
    };
    let mut silent = 0;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(hop) = parse_hop(&line) {
                silent = if hop.address.is_none() { silent + 1 } else { 0 };
                on_hop(&hop);
                report.hops.push(hop);
                if options.silent_limit > 0 && silent >= options.silent_limit {
                    report.gave_up_after_silence = Some(silent);
                    let _ = child.kill();
                    break;
                }
            }
        }
    }
    let _ = child.wait();
    let target = address.to_string();
    report.reached = report
        .hops
        .last()
        .is_some_and(|hop| hop.address.as_deref() == Some(target.as_str()));
    if report.hops.is_empty() && report.error.is_none() {
        report.error = Some("The system's traceroute printed no hops".to_owned());
    }
    report
}

fn tool(address: IpAddr, options: &TraceOptions) -> Command {
    if cfg!(windows) {
        let mut command = crate::process::command("tracert");
        command.args([
            "-d".to_owned(),
            "-h".to_owned(),
            options.max_hops.to_string(),
            "-w".to_owned(),
            (options.wait * 1000).to_string(),
            address.to_string(),
        ]);
        command
    } else {
        let program = if cfg!(target_os = "macos") {
            "/usr/sbin/traceroute"
        } else {
            "traceroute"
        };
        let mut command = crate::process::command(program);
        // ICMP echo, as Windows' tracert sends: the default UDP probes go
        // unanswered through tunnels such as WARP and through many
        // firewalls, which made every hop look silent. macOS's traceroute
        // sends ICMP without administrator rights.
        if cfg!(target_os = "macos") {
            command.arg("-I");
        }
        command.args([
            "-n".to_owned(),
            "-q".to_owned(),
            options.probes.to_string(),
            "-w".to_owned(),
            options.wait.to_string(),
            "-m".to_owned(),
            options.max_hops.to_string(),
            address.to_string(),
        ]);
        command
    }
}

/// Reads one hop line from `traceroute -n` or `tracert -d`. Other lines,
/// such as headers, give `None`.
pub fn parse_hop(line: &str) -> Option<Hop> {
    let mut tokens = line.split_whitespace().peekable();
    let ttl: u32 = tokens.next()?.parse().ok()?;
    let mut hop = Hop {
        ttl,
        address: None,
        samples_ms: Vec::new(),
    };
    while let Some(token) = tokens.next() {
        if token == "*" {
            hop.samples_ms.push(None);
        } else if let Ok(address) = token.parse::<IpAddr>() {
            // When probes reach different routers, the first one is kept.
            hop.address.get_or_insert_with(|| address.to_string());
        } else if let Some(value) = parse_ms(token)
            && tokens.peek() == Some(&"ms")
        {
            tokens.next();
            hop.samples_ms.push(Some(value));
        }
    }
    if hop.samples_ms.is_empty() && hop.address.is_none() {
        return None;
    }
    Some(hop)
}

/// "12.345", or tracert's "<1" for under a millisecond.
fn parse_ms(token: &str) -> Option<f64> {
    if token == "<1" {
        return Some(0.5);
    }
    token
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_traceroute_hop() {
        let hop = parse_hop(" 1  192.168.1.1  2.123 ms  1.902 ms  1.877 ms").unwrap();
        assert_eq!(hop.ttl, 1);
        assert_eq!(hop.address.as_deref(), Some("192.168.1.1"));
        assert_eq!(hop.samples_ms, [Some(2.123), Some(1.902), Some(1.877)]);
    }

    #[test]
    fn a_silent_hop_has_no_address() {
        let hop = parse_hop(" 4  * * *").unwrap();
        assert_eq!(hop.address, None);
        assert_eq!(hop.samples_ms, [None, None, None]);
    }

    #[test]
    fn a_hop_with_two_routers_keeps_the_first() {
        let hop = parse_hop(" 7  10.0.0.1  5.1 ms *  10.0.0.2  6.2 ms").unwrap();
        assert_eq!(hop.address.as_deref(), Some("10.0.0.1"));
        assert_eq!(hop.samples_ms, [Some(5.1), None, Some(6.2)]);
    }

    #[test]
    fn reads_a_tracert_hop() {
        let hop = parse_hop("  1    <1 ms    <1 ms     1 ms  192.168.1.1").unwrap();
        assert_eq!(hop.address.as_deref(), Some("192.168.1.1"));
        assert_eq!(hop.samples_ms, [Some(0.5), Some(0.5), Some(1.0)]);
        let silent = parse_hop("  2     *        *        *     Request timed out.").unwrap();
        assert_eq!(silent.samples_ms, [None, None, None]);
    }

    #[test]
    fn headers_are_not_hops() {
        assert_eq!(
            parse_hop("traceroute to 1.1.1.1 (1.1.1.1), 24 hops max"),
            None
        );
        assert_eq!(
            parse_hop("Tracing route to 1.1.1.1 over a maximum of 24 hops"),
            None
        );
        assert_eq!(parse_hop(""), None);
    }

    #[test]
    fn an_unresolvable_host_reports_why() {
        let report = trace("host.invalid", &TraceOptions::default(), |_| {});
        assert!(report.hops.is_empty());
        assert!(report.error.is_some());
    }

    #[test]
    #[ignore = "sends real probes; run with --ignored"]
    fn traces_loopback() {
        let report = trace(
            "127.0.0.1",
            &TraceOptions {
                max_hops: 2,
                probes: 1,
                wait: 1,
                silent_limit: 0,
            },
            |_| {},
        );
        assert!(report.reached, "{report:?}");
    }
}
