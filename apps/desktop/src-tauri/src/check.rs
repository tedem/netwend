//! Whether the connection actually works: real HTTPS requests, sent the way
//! the running profile carries traffic, plus WARP's own word on its state.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use netwend_core::warp::{Warp, WarpStatus};
use serde::Serialize;

/// Long enough for a slow handshake, short enough that a stalled one is
/// reported as a failure while the user is still looking.
const TIMEOUT: Duration = Duration::from_secs(8);

/// What each check fetches. Any HTTP answer counts: it proves the TLS
/// connection to that host got through.
const TARGETS: [(&str, &str); 2] = [
    ("Discord", "https://discord.com/api/v9/gateway"),
    ("Internet", "https://www.cloudflare.com/cdn-cgi/trace"),
];

/// How the checks were sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Path {
    /// Straight from this computer: Netwend is off, or WARP carries
    /// everything.
    Direct,
    /// Through Netwend's proxy.
    Proxy,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetCheck {
    pub name: &'static str,
    pub host: String,
    pub ok: bool,
    /// Time to the first answer, when there was one.
    pub ms: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCheck {
    pub path: Path,
    pub targets: Vec<TargetCheck>,
    /// `None` when WARP is not installed or its client did not answer.
    pub warp: Option<WarpStatus>,
    /// Milliseconds since the Unix epoch.
    pub checked_at: u64,
}

/// Runs every check at once. `proxy` is the running proxy's URL, if any.
pub fn run(proxy: Option<&str>, warp: &Warp) -> ConnectionCheck {
    let path = if proxy.is_some() {
        Path::Proxy
    } else {
        Path::Direct
    };
    let targets = std::thread::scope(|scope| {
        let handles: Vec<_> = TARGETS
            .iter()
            .map(|(name, url)| scope.spawn(move || fetch(name, url, proxy)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a check panicked"))
            .collect()
    });
    let warp = warp.status().ok().filter(|status| status.installed);
    ConnectionCheck {
        path,
        targets,
        warp,
        checked_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64),
    }
}

fn fetch(name: &'static str, url: &str, proxy: Option<&str>) -> TargetCheck {
    let host = url
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_owned();
    let started = Instant::now();
    let result = agent(proxy).and_then(|agent| agent.get(url).call());
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Ok(_) => TargetCheck {
            name,
            host,
            ok: true,
            ms: Some(elapsed),
            error: None,
        },
        Err(error) => TargetCheck {
            name,
            host,
            ok: false,
            ms: None,
            error: Some(explain(&error)),
        },
    }
}

fn agent(proxy: Option<&str>) -> Result<ureq::Agent, ureq::Error> {
    let proxy = proxy.map(ureq::Proxy::new).transpose()?;
    Ok(ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .proxy(proxy)
        .build()
        .into())
}

/// A short reason a person can act on.
fn explain(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "No answer in time".into(),
        ureq::Error::HostNotFound => "Name not found".into(),
        ureq::Error::ConnectionFailed => "Could not connect".into(),
        ureq::Error::Io(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {
            "Connection was cut".into()
        }
        // The certificate is trusted, but for another name: the answer came
        // from some other server, usually because DNS sent the name there.
        other if other.to_string().contains("not valid for name") => {
            "The server that answered isn't this site; DNS may send its name elsewhere".into()
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A proxy that refuses every request, as Netwend's does when the
    /// target cannot be reached.
    fn refusing_proxy() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut buffer = [0; 1024];
                let _ = stream.read(&mut buffer);
                let _ = stream.write_all(
                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        address
    }

    #[test]
    fn a_failure_through_the_proxy_is_reported_per_target() {
        let proxy = refusing_proxy();
        let dir = tempfile::tempdir().unwrap();
        let check = run(Some(&format!("http://{proxy}")), &Warp::new(dir.path()));
        assert_eq!(check.path, Path::Proxy);
        assert_eq!(check.targets.len(), TARGETS.len());
        assert_eq!(check.targets[0].host, "discord.com");
        for target in &check.targets {
            assert!(!target.ok);
            assert!(target.ms.is_none());
            assert!(target.error.is_some());
        }
        assert!(check.checked_at > 0);
    }

    #[test]
    fn a_certificate_for_another_name_is_explained() {
        let error = ureq::Error::Io(std::io::Error::other(
            "invalid peer certificate: certificate not valid for name \"discord.com\"",
        ));
        assert_eq!(
            explain(&error),
            "The server that answered isn't this site; DNS may send its name elsewhere"
        );
    }
}

/// Real requests over this computer's network; run by hand with
/// `cargo test -p netwend-desktop live -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "needs the network"]
    fn live() {
        let dir = tempfile::tempdir().unwrap();
        let warp = netwend_core::warp::Warp::new(dir.path());
        let proxy = std::env::var("NETWEND_CHECK_PROXY").ok();
        let check = super::run(proxy.as_deref(), &warp);
        println!("{}", serde_json::to_string_pretty(&check).unwrap());
    }
}
