//! Which strategies open a site that this network cuts off: Each is tried a
//! few times with a real HTTPS request, sent through a proxy of its own on
//! this computer. No setting of the system is read or changed.

use std::net::SocketAddr;
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::adapter::{NetworkAdapter, Policy};
use crate::error::Result;
use crate::mode::Mode;
use crate::process;
use crate::proxy::ProxyAdapter;
use crate::strategy::Strategy;
use crate::tunnel::Exit;

/// After this many failures in a row, and no success, a way is given up.
const GIVE_UP_AFTER: u32 = 2;

#[derive(Debug, Clone)]
pub struct Options {
    /// Requests for each strategy.
    pub tries: u32,
    pub timeout: Duration,
    /// Offer TLS 1.2 at most, as some app updaters do.
    pub tls12: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            tries: 3,
            timeout: Duration::from_secs(6),
            tls12: false,
        }
    }
}

/// How one way of connecting did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The strategy; `None` for a direct connection, with nothing changed.
    pub strategy: Option<Strategy>,
    pub tried: u32,
    pub opened: u32,
    /// The median time until the secure connection was up.
    pub median_ms: Option<f64>,
    /// Why the last failure failed.
    pub error: Option<String>,
}

impl Outcome {
    /// Opened every time.
    pub fn reliable(&self) -> bool {
        self.tried > 0 && self.opened == self.tried
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub host: String,
    pub direct: Outcome,
    pub strategies: Vec<Outcome>,
    /// The fastest strategy that opened the site every time.
    pub best: Option<Strategy>,
}

/// Tries `host` directly and then with each strategy, one after another, so
/// none disturbs the next. `on_outcome` hears each result as it comes.
pub fn run(host: &str, options: &Options, mut on_outcome: impl FnMut(&Outcome)) -> Result<Report> {
    let host = process::host_argument(host).map_err(crate::Error::InvalidConfig)?;
    let url = format!("https://{host}/");
    let direct = try_way(None, options, || request(&url, None, options));
    on_outcome(&direct);
    let mut strategies = Vec::new();
    for strategy in Strategy::ALL {
        let mut adapter = ProxyAdapter::new();
        adapter.apply(&Policy {
            mode: Mode::Global,
            apps: Vec::new(),
            strategy,
            proxy_listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            warp: false,
            tunnel: false,
            system: false,
            exit: Exit::Warp,
        })?;
        let proxy = adapter.listening();
        let outcome = try_way(Some(strategy), options, || request(&url, proxy, options));
        on_outcome(&outcome);
        strategies.push(outcome);
    }
    Ok(Report {
        host: host.to_owned(),
        best: best(&strategies),
        direct,
        strategies,
    })
}

fn best(strategies: &[Outcome]) -> Option<Strategy> {
    strategies
        .iter()
        .filter(|outcome| outcome.reliable())
        .min_by(|a, b| {
            let ms = |outcome: &Outcome| outcome.median_ms.unwrap_or(f64::MAX);
            ms(a).total_cmp(&ms(b))
        })
        .and_then(|outcome| outcome.strategy)
}

fn try_way(
    strategy: Option<Strategy>,
    options: &Options,
    request: impl Fn() -> std::result::Result<f64, String>,
) -> Outcome {
    let mut times = Vec::new();
    let mut tried = 0;
    let mut error = None;
    while tried < options.tries && !(times.is_empty() && tried >= GIVE_UP_AFTER) {
        tried += 1;
        match request() {
            Ok(ms) => times.push(ms),
            Err(why) => error = Some(why),
        }
    }
    times.sort_by(f64::total_cmp);
    Outcome {
        strategy,
        tried,
        opened: times.len() as u32,
        median_ms: times.get(times.len() / 2).copied(),
        error,
    }
}

/// Opens `url` once and returns the milliseconds until the secure
/// connection was up. The certificate is checked as always, so an answer
/// from anyone but the site is a failure.
fn request(
    url: &str,
    proxy: Option<SocketAddr>,
    options: &Options,
) -> std::result::Result<f64, String> {
    let output = process::run(
        &mut command(url, proxy, options),
        options.timeout + Duration::from_secs(2),
    )
    .map_err(|error| format!("can't run curl: {error}"))?;
    if !output.status.success() {
        return Err(explain(output.status.code(), output.stderr_text().trim()));
    }
    let said = output.stdout_text();
    said.trim()
        .replace(',', ".")
        .parse::<f64>()
        .map(|seconds| seconds * 1000.0)
        .map_err(|_| format!("curl gave an answer Netwend can't read: {said}"))
}

fn command(url: &str, proxy: Option<SocketAddr>, options: &Options) -> Command {
    let mut command = process::curl();
    // `-q` first: The user's own curl settings don't count here.
    command.args(["-q", "-sS", "-o"]);
    command.arg(if cfg!(windows) { "NUL" } else { "/dev/null" });
    command.args(["-w", "%{time_appconnect}", "--max-time"]);
    command.arg(options.timeout.as_secs().max(1).to_string());
    if options.tls12 {
        command.args(["--tls-max", "1.2"]);
    }
    match proxy {
        // An empty list, so nothing in the environment goes around it.
        Some(proxy) => command.args(["--noproxy", "", "-x", &format!("http://{proxy}")]),
        None => command.args(["--noproxy", "*"]),
    };
    command.arg(url);
    command
}

/// What curl's exit code means here.
fn explain(code: Option<i32>, said: &str) -> String {
    match code {
        Some(6) => "Name not found".into(),
        Some(7) => "Couldn't connect".into(),
        Some(28) => "No answer in time".into(),
        Some(35 | 52 | 56) => "Connection was cut".into(),
        Some(60) => {
            "The server that answered isn't this site; DNS may send its name elsewhere".into()
        }
        _ if said.is_empty() => "The request failed".into(),
        _ => said.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(strategy: Strategy, tried: u32, opened: u32, ms: Option<f64>) -> Outcome {
        Outcome {
            strategy: Some(strategy),
            tried,
            opened,
            median_ms: ms,
            error: None,
        }
    }

    #[test]
    fn the_best_is_the_fastest_that_never_failed() {
        let outcomes = [
            outcome(Strategy::TlsRecordSplit, 3, 3, Some(90.0)),
            outcome(Strategy::SplitSni, 3, 2, Some(10.0)),
            outcome(Strategy::SplitDisorder, 3, 3, Some(40.0)),
        ];
        assert_eq!(best(&outcomes), Some(Strategy::SplitDisorder));
        assert_eq!(best(&outcomes[1..2]), None);
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn a_way_that_never_works_is_given_up_early() {
        let options = Options {
            tries: 5,
            ..Options::default()
        };
        let failed = try_way(None, &options, || Err("Connection was cut".into()));
        assert_eq!((failed.tried, failed.opened), (GIVE_UP_AFTER, 0));
        assert_eq!(failed.error.as_deref(), Some("Connection was cut"));
        assert!(!failed.reliable());

        let worked = try_way(None, &options, || Ok(12.0));
        assert_eq!((worked.tried, worked.opened), (5, 5));
        assert_eq!(worked.median_ms, Some(12.0));
        assert!(worked.reliable());
    }

    #[test]
    fn a_request_goes_through_the_given_proxy_only() {
        let args = |proxy| {
            let command = command("https://example.com/", proxy, &Options::default());
            let args = command.get_args().map(|arg| arg.to_string_lossy());
            args.collect::<Vec<_>>().join(" ")
        };
        assert!(args(None).contains("--noproxy *"));
        let through = args(Some("127.0.0.1:9".parse().unwrap()));
        assert!(through.starts_with("-q "), "{through}");
        assert!(through.contains("-x http://127.0.0.1:9"), "{through}");
    }

    #[test]
    fn a_host_that_is_an_option_is_refused() {
        assert!(run("--output", &Options::default(), |_| {}).is_err());
    }
}
