//! Route analysis: which routers a connection passes on its way to a host.
//!
//! This runs the system's own tool (`traceroute` on macOS and Linux, `tracert`
//! on Windows), which needs no special privileges, and reads its output hop by
//! hop. Routers often refuse to answer these probes or answer them slowly
//! while forwarding traffic quickly, so a silent or slow hop in the middle isn't
//! by itself a problem; only what continues to the end matters.

use std::io::{BufRead, BufReader};
use std::net::{IpAddr, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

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

/// What [`TraceReport::error`] says when the trace was canceled.
pub const CANCELED: &str = "Canceled";

/// Traces the route to `host`, calling `on_hop` as each hop comes in.
pub fn trace(host: &str, options: &TraceOptions, on_hop: impl FnMut(&Hop)) -> TraceReport {
    trace_with_cancel(host, options, &AtomicBool::new(false), on_hop)
}

/// [`trace`] that stops soon after `cancel` is set: The system's tool is
/// ended, and the report holds the hops so far, with [`CANCELED`] as its
/// error.
pub fn trace_with_cancel(
    host: &str,
    options: &TraceOptions,
    cancel: &AtomicBool,
    mut on_hop: impl FnMut(&Hop),
) -> TraceReport {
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
    if cancel.load(Ordering::SeqCst) {
        report.error = Some(CANCELED.to_owned());
        return report;
    }

    follow(
        &mut tool(address, options),
        options,
        cancel,
        &mut on_hop,
        &mut report,
    );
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

/// Runs the system's tool and reads its hops into `report` as they come.
fn follow(
    command: &mut Command,
    options: &TraceOptions,
    cancel: &AtomicBool,
    on_hop: &mut impl FnMut(&Hop),
    report: &mut TraceReport,
) {
    let mut child = match command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            report.error = Some(format!("Cannot run the system's traceroute: {error}"));
            return;
        }
    };
    // The lines are read on a thread of their own, so a hop that takes its
    // time never keeps a cancel waiting.
    let (lines, incoming) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            let mut line = Vec::new();
            while matches!(stdout.read_until(b'\n', &mut line), Ok(read) if read > 0) {
                // Windows writes in the console's code page, so a line in
                // the system's language may not be UTF-8. The hops are
                // digits and addresses, which read the same either way.
                if lines
                    .send(String::from_utf8_lossy(&line).into_owned())
                    .is_err()
                {
                    break;
                }
                line.clear();
            }
        });
    }
    let mut silent = 0;
    loop {
        if cancel.load(Ordering::SeqCst) {
            report.error = Some(CANCELED.to_owned());
            let _ = child.kill();
            break;
        }
        let line = match incoming.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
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
    let _ = child.wait();
}

fn tool(address: IpAddr, options: &TraceOptions) -> Command {
    if cfg!(windows) {
        let mut command = crate::process::command(crate::process::system_tool("tracert.exe"));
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
        // ICMP echo, as Windows's tracert sends: The default UDP probes go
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

    #[cfg(unix)]
    fn empty_report() -> TraceReport {
        TraceReport {
            host: "1.1.1.1".into(),
            address: Some("1.1.1.1".into()),
            hops: Vec::new(),
            reached: false,
            gave_up_after_silence: None,
            error: None,
        }
    }

    /// A stand-in for the system's tool that prints `bytes` as they are,
    /// then does `then`.
    #[cfg(unix)]
    fn printing(dir: &std::path::Path, bytes: &[u8], then: &str) -> Command {
        std::fs::write(dir.join("output"), bytes).unwrap();
        let mut command = crate::process::command("/bin/sh");
        command
            .arg("-c")
            .arg(format!("cat '{}'; {then}", dir.join("output").display()));
        command
    }

    /// tracert on a German Windows, in the console's code page 850: "ü" is
    /// the byte 0x81, which isn't UTF-8. Every hop is still read.
    #[cfg(unix)]
    #[test]
    fn a_german_tracert_is_read_to_the_end() {
        let output = b"\r\nRoutenverfolgung zu 1.1.1.1 \x81ber maximal 24 Hops\r\n\r\n  1    <1 ms    <1 ms    <1 ms  192.168.1.1 \r\n  2     *        *        *     Zeit\x81berschreitung der Anforderung.\r\n  3    12 ms    11 ms    13 ms  1.1.1.1 \r\n\r\nAblaufverfolgung beendet.\r\n";
        let dir = tempfile::tempdir().unwrap();
        let mut report = empty_report();
        let mut seen = 0;
        follow(
            &mut printing(dir.path(), output, "true"),
            &TraceOptions::default(),
            &AtomicBool::new(false),
            &mut |_| seen += 1,
            &mut report,
        );
        assert_eq!(seen, 3);
        assert_eq!(report.hops.len(), 3, "{report:?}");
        assert_eq!(report.hops[0].samples_ms, [Some(0.5), Some(0.5), Some(0.5)]);
        assert_eq!(report.hops[1].address, None);
        assert_eq!(report.hops[2].address.as_deref(), Some("1.1.1.1"));
        assert_eq!(report.error, None);
    }

    /// The same on a Turkish Windows, in code page 857: "ı" is 0x8d, "ş"
    /// 0x9f, "ğ" 0xa7, "İ" 0x98.
    #[cfg(unix)]
    #[test]
    fn a_turkish_tracert_is_read_to_the_end() {
        let output = b"\r\nEn fazla 24 atlama \x81zerinden\r\n1.1.1.1 adresine giden yol izleniyor\r\n\r\n  1     1 ms    <1 ms     1 ms  192.168.1.1 \r\n  2     *        *        *     \x98stek zaman a\x9f\x8dm\x8dna u\xa7rad\x8d.\r\n  3    21 ms    20 ms    22 ms  1.1.1.1 \r\n\r\n\x98zleme tamamland\x8d.\r\n";
        let dir = tempfile::tempdir().unwrap();
        let mut report = empty_report();
        follow(
            &mut printing(dir.path(), output, "true"),
            &TraceOptions::default(),
            &AtomicBool::new(false),
            &mut |_| {},
            &mut report,
        );
        assert_eq!(report.hops.len(), 3, "{report:?}");
        assert_eq!(report.hops[0].samples_ms, [Some(1.0), Some(0.5), Some(1.0)]);
        assert_eq!(report.hops[1].samples_ms, [None, None, None]);
        assert_eq!(
            report.hops[2].samples_ms,
            [Some(21.0), Some(20.0), Some(22.0)]
        );
        // The line that names the target is no hop, though it starts with
        // its address.
        assert_eq!(parse_hop("1.1.1.1 adresine giden yol izleniyor"), None);
    }

    /// A canceled trace ends its tool at once and keeps the hops so far.
    #[cfg(unix)]
    #[test]
    fn a_canceled_trace_stops_and_keeps_its_hops() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let mut report = empty_report();
        let started = std::time::Instant::now();
        follow(
            // The tool goes on for a minute after its first hop.
            &mut printing(dir.path(), b" 1  192.168.1.1  1.2 ms\n", "exec sleep 60"),
            &TraceOptions::default(),
            &cancel,
            &mut |_| cancel.store(true, Ordering::SeqCst),
            &mut report,
        );
        assert!(started.elapsed() < Duration::from_secs(10));
        assert_eq!(report.hops.len(), 1);
        assert_eq!(report.error.as_deref(), Some(CANCELED));

        // Canceled before it began: nothing runs.
        let report = trace_with_cancel(
            "127.0.0.1",
            &TraceOptions::default(),
            &AtomicBool::new(true),
            |_| panic!("no hop is read"),
        );
        assert_eq!(report.error.as_deref(), Some(CANCELED));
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
