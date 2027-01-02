//! Whether the connection actually works: real HTTPS requests, sent the way
//! the running profile carries traffic, plus WARP's own word on its state.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use netwend_core::warp::{Warp, WarpStatus};
use serde::Serialize;

/// Long enough for a slow handshake, short enough that a stalled one is
/// reported as a failure while the user is still looking.
const TIMEOUT: Duration = Duration::from_secs(8);

/// For Tor, whose path through three servers is often slower than that.
const TOR_TIMEOUT: Duration = Duration::from_secs(20);

/// The wider internet, always checked, under the name the window knows.
const INTERNET: &str = "Internet";
pub const INTERNET_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";

/// The most sites that are checked beside it.
const MOST_SITES: usize = 8;

/// The host names in `wanted` that can be checked, each once. Only names and
/// addresses pass, so nothing in a list can reach further into a URL.
pub fn sites(wanted: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for site in wanted {
        let site = site.trim().to_ascii_lowercase();
        let plain = !site.is_empty()
            && site.len() <= 253
            && !site.starts_with(['.', '-'])
            && site
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
        if plain && !kept.contains(&site) && kept.len() < MOST_SITES {
            kept.push(site);
        }
    }
    kept
}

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
    /// "Internet", or the site's host name.
    pub name: String,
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
    /// `None` when WARP isn't installed or its client didn't answer.
    pub warp: Option<WarpStatus>,
    /// Milliseconds since the Unix epoch.
    pub checked_at: u64,
}

/// How long a site has to answer.
fn patience(tor: bool) -> Duration {
    if tor { TOR_TIMEOUT } else { TIMEOUT }
}

/// Checks the wider internet and `wanted`, the sites the user added, all at
/// once. Nothing else is asked. `proxy` is the running proxy's URL, if any;
/// `tor` says that it leads to Tor.
pub fn run(proxy: Option<&str>, tor: bool, warp: &Warp, wanted: &[String]) -> ConnectionCheck {
    let path = if proxy.is_some() {
        Path::Proxy
    } else {
        Path::Direct
    };
    let timeout = patience(tor);
    let targets = std::thread::scope(|scope| {
        let internet = (INTERNET.to_owned(), INTERNET_URL.to_owned());
        let sites = sites(wanted)
            .into_iter()
            .map(|site| (site.clone(), format!("https://{site}/")));
        let handles: Vec<_> = std::iter::once(internet)
            .chain(sites)
            .map(|(name, url)| scope.spawn(move || fetch(name, url, proxy, timeout)))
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

/// Fetches `url`. Any HTTP answer counts: It proves the TLS connection to
/// that host got through.
fn fetch(name: String, url: String, proxy: Option<&str>, timeout: Duration) -> TargetCheck {
    let host = url
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or(&url)
        .to_owned();
    let started = Instant::now();
    let result = agent(proxy, timeout).and_then(|agent| agent.get(&url).call());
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

pub fn agent(proxy: Option<&str>, timeout: Duration) -> Result<ureq::Agent, ureq::Error> {
    let proxy = proxy.map(ureq::Proxy::new).transpose()?;
    Ok(ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        // A redirect is an answer too, and leads to hosts nobody named.
        .max_redirects(0)
        .proxy(proxy)
        .build()
        .into())
}

/// A short reason a person can act on.
fn explain(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "No answer in time".into(),
        ureq::Error::HostNotFound => "Name not found".into(),
        ureq::Error::ConnectionFailed => "Couldn't connect".into(),
        ureq::Error::Io(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {
            "Connection was cut".into()
        }
        // The certificate is trusted, but for another name: The answer came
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
    /// target can't be reached.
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
        let check = run(
            Some(&format!("http://{proxy}")),
            false,
            &Warp::new(dir.path()),
            &["example.com".into()],
        );
        assert_eq!(check.path, Path::Proxy);
        assert_eq!(check.targets.len(), 2);
        assert_eq!(check.targets[0].host, "www.cloudflare.com");
        assert_eq!(check.targets[1].host, "example.com");
        assert_eq!(check.targets[1].name, "example.com");
        for target in &check.targets {
            assert!(!target.ok);
            assert!(target.ms.is_none());
            assert!(target.error.is_some());
        }
        assert!(check.checked_at > 0);
    }

    #[test]
    fn a_site_has_longer_to_answer_through_tor() {
        assert!(patience(true) >= 2 * patience(false));
    }

    #[test]
    fn only_the_wider_internet_is_asked_without_sites() {
        let proxy = refusing_proxy();
        let dir = tempfile::tempdir().unwrap();
        let check = run(
            Some(&format!("http://{proxy}")),
            false,
            &Warp::new(dir.path()),
            &[],
        );
        let hosts: Vec<_> = check.targets.iter().map(|target| &target.host).collect();
        assert_eq!(hosts, ["www.cloudflare.com"]);
    }

    #[test]
    fn a_site_is_a_host_name_and_nothing_more() {
        let wanted = [
            " Example.com ",
            "example.com",
            "example.com/path",
            "user@example.com",
            "example.com:8443",
            "-example.com",
            "",
            "1.1.1.1",
        ]
        .map(String::from);
        assert_eq!(sites(&wanted), ["example.com", "1.1.1.1"]);
        let many: Vec<_> = (0..20).map(|n| format!("site{n}.example")).collect();
        assert_eq!(sites(&many).len(), MOST_SITES);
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
        let sites = ["discord.com".into(), "www.wikipedia.org".into()];
        let check = super::run(proxy.as_deref(), false, &warp, &sites);
        println!("{}", serde_json::to_string_pretty(&check).unwrap());
    }
}
