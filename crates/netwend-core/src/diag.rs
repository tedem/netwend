//! Network measurements. Each one says exactly what it measures, because a
//! number without its method isn't a diagnosis.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencyStats {
    pub min_ms: f64,
    pub avg_ms: f64,
    pub max_ms: f64,
    /// Mean difference between consecutive samples.
    pub jitter_ms: f64,
}

impl LatencyStats {
    pub fn from_samples(samples: &[f64]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let count = samples.len() as f64;
        let jitter_ms = if samples.len() < 2 {
            0.0
        } else {
            let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            steps.sum::<f64>() / (count - 1.0)
        };
        Some(LatencyStats {
            min_ms: samples.iter().copied().fold(f64::INFINITY, f64::min),
            avg_ms: samples.iter().sum::<f64>() / count,
            max_ms: samples.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            jitter_ms,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LatencyOptions {
    pub port: u16,
    pub count: u32,
    pub timeout: Duration,
    /// Pause between attempts.
    pub interval: Duration,
}

impl Default for LatencyOptions {
    fn default() -> Self {
        LatencyOptions {
            port: 443,
            count: 5,
            timeout: Duration::from_secs(2),
            interval: Duration::from_millis(200),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencyReport {
    pub host: String,
    pub port: u16,
    /// The address the host resolved to, if it resolved.
    pub address: Option<String>,
    /// One entry per attempt, in order; `None` is a failed attempt.
    pub samples_ms: Vec<Option<f64>>,
    pub sent: usize,
    pub connected: usize,
    pub stats: Option<LatencyStats>,
    /// Why the test couldn't run, or why the last failed attempt failed.
    pub error: Option<String>,
}

/// Measures how long a TCP connection to `host` takes to open.
///
/// This is the time for one round trip plus connection setup on both ends. It
/// isn't ICMP ping: It needs no special privileges, and it only works against
/// a port that accepts connections. The name is resolved once, up front, so
/// DNS time isn't part of any sample.
pub fn tcp_latency(host: &str, options: &LatencyOptions) -> LatencyReport {
    let mut report = LatencyReport {
        host: host.to_owned(),
        port: options.port,
        address: None,
        samples_ms: Vec::new(),
        sent: 0,
        connected: 0,
        stats: None,
        error: None,
    };
    let address = match resolve(host, options.port) {
        Ok(address) => address,
        Err(error) => {
            report.error = Some(error);
            return report;
        }
    };
    report.address = Some(address.ip().to_string());

    for attempt in 0..options.count {
        if attempt > 0 {
            thread::sleep(options.interval);
        }
        let started = Instant::now();
        match TcpStream::connect_timeout(&address, options.timeout) {
            Ok(_) => report.samples_ms.push(Some(millis(started.elapsed()))),
            Err(error) => {
                report.samples_ms.push(None);
                report.error = Some(error.to_string());
            }
        }
    }

    let connected: Vec<f64> = report.samples_ms.iter().flatten().copied().collect();
    report.sent = report.samples_ms.len();
    report.connected = connected.len();
    report.stats = LatencyStats::from_samples(&connected);
    report
}

/// One timed connection, for watching a host over time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub host: String,
    pub address: Option<String>,
    /// Connection setup time; `None` when the attempt failed.
    pub ms: Option<f64>,
    pub error: Option<String>,
    /// Whether the attempt ran out of time rather than being refused.
    pub timed_out: bool,
}

/// Opens one TCP connection to `host` and times it, as [`tcp_latency`] does
/// for each of its attempts. Name resolution happens first and isn't timed.
pub fn probe(host: &str, port: u16, timeout: Duration) -> Probe {
    let mut probe = Probe {
        host: host.to_owned(),
        address: None,
        ms: None,
        error: None,
        timed_out: false,
    };
    let address = match resolve(host, port) {
        Ok(address) => address,
        Err(error) => {
            probe.error = Some(error);
            return probe;
        }
    };
    probe.address = Some(address.ip().to_string());
    let started = Instant::now();
    match TcpStream::connect_timeout(&address, timeout) {
        Ok(_) => probe.ms = Some(millis(started.elapsed())),
        Err(error) => {
            probe.timed_out = error.kind() == std::io::ErrorKind::TimedOut;
            probe.error = Some(error.to_string());
        }
    }
    probe
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsReport {
    pub host: String,
    pub elapsed_ms: f64,
    pub addresses: Vec<String>,
    pub error: Option<String>,
}

/// Looks `host` up with the system resolver and times it.
///
/// The system may answer from its cache, so a fast result says the name is
/// resolvable, not that the DNS server is fast.
pub fn dns_lookup(host: &str) -> DnsReport {
    let started = Instant::now();
    let result = (host, 0).to_socket_addrs();
    let elapsed_ms = millis(started.elapsed());
    let (addresses, error) = match result {
        Ok(found) => {
            let mut addresses: Vec<String> =
                found.map(|address| address.ip().to_string()).collect();
            addresses.dedup();
            (addresses, None)
        }
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    DnsReport {
        host: host.to_owned(),
        elapsed_ms,
        addresses,
        error,
    }
}

fn resolve(host: &str, port: u16) -> Result<SocketAddr, String> {
    (host, port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or_else(|| format!("`{host}` has no addresses"))
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn quick(port: u16, count: u32) -> LatencyOptions {
        LatencyOptions {
            port,
            count,
            timeout: Duration::from_secs(1),
            interval: Duration::ZERO,
        }
    }

    #[test]
    fn stats_of_no_samples_is_none() {
        assert_eq!(LatencyStats::from_samples(&[]), None);
    }

    #[test]
    fn stats_of_one_sample_has_no_jitter() {
        let stats = LatencyStats::from_samples(&[12.0]).unwrap();
        assert_eq!(
            (stats.min_ms, stats.avg_ms, stats.max_ms),
            (12.0, 12.0, 12.0)
        );
        assert_eq!(stats.jitter_ms, 0.0);
    }

    #[test]
    fn stats_summarize_samples() {
        let stats = LatencyStats::from_samples(&[10.0, 14.0, 12.0]).unwrap();
        assert_eq!(
            (stats.min_ms, stats.avg_ms, stats.max_ms),
            (10.0, 12.0, 14.0)
        );
        // |14 - 10| and |12 - 14|, averaged.
        assert_eq!(stats.jitter_ms, 3.0);
    }

    #[test]
    fn measures_a_listening_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let report = tcp_latency("127.0.0.1", &quick(port, 3));
        assert_eq!((report.sent, report.connected), (3, 3));
        assert_eq!(report.address.as_deref(), Some("127.0.0.1"));
        assert!(report.stats.is_some());
        assert_eq!(report.error, None);
    }

    #[test]
    fn a_closed_port_counts_as_failed_attempts() {
        // Port 1 has no listener, and tests only ever bind ports the system
        // hands out, so no other test can take it in the meantime.
        let report = tcp_latency("127.0.0.1", &quick(1, 2));
        assert_eq!((report.sent, report.connected), (2, 0));
        assert_eq!(report.stats, None);
        assert!(report.error.is_some());
    }

    #[test]
    fn an_unresolvable_host_reports_why() {
        let report = tcp_latency("host.invalid", &quick(443, 2));
        assert_eq!(report.sent, 0);
        assert!(report.address.is_none());
        assert!(report.error.is_some());
    }

    #[test]
    fn a_probe_times_one_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let probe = probe("127.0.0.1", port, Duration::from_secs(1));
        assert!(probe.ms.is_some(), "{probe:?}");
        assert_eq!(probe.error, None);
        assert!(!probe.timed_out);
    }

    #[test]
    fn a_refused_probe_is_not_a_timeout() {
        // Port 1: no listener, and out of reach of the ports tests bind.
        // Windows asks a closed port again and says so after two seconds.
        let probe = probe("127.0.0.1", 1, Duration::from_secs(10));
        assert_eq!(probe.ms, None);
        assert!(probe.error.is_some());
        assert!(!probe.timed_out);
    }

    #[test]
    fn dns_lookup_finds_localhost() {
        let report = dns_lookup("localhost");
        assert!(!report.addresses.is_empty(), "{report:?}");
        assert_eq!(report.error, None);
    }

    #[test]
    fn dns_lookup_reports_failure() {
        let report = dns_lookup("host.invalid");
        assert!(report.addresses.is_empty());
        assert!(report.error.is_some());
    }
}
