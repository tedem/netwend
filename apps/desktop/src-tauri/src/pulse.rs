//! The connection's pulse: how long one small request takes there and back,
//! once a second, on connections that stay open. One goes directly from this
//! computer, the other the way the running profile carries traffic, so the two
//! can be seen side by side.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::check;

/// An answer that takes longer counts as none.
const TIMEOUT: Duration = Duration::from_secs(2);
/// The same through Tor, which goes a long way round.
const HIDDEN_TIMEOUT: Duration = Duration::from_secs(10);

/// One measurement; `ms` is `None` when no answer came.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Beat {
    pub ms: Option<f64>,
}

/// What was measured at one moment; `None` for a way that isn't there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Beats {
    /// Directly from this computer. While the WARP app carries everything,
    /// nothing goes directly, and while Tor hides this computer's address,
    /// nothing is sent that would show it.
    pub own: Option<Beat>,
    /// The way the running profile carries traffic.
    pub netwend: Option<Beat>,
}

/// How the running profile carries traffic.
pub enum Way {
    /// Nothing runs.
    Off,
    /// Through the proxy at this URL.
    Proxy(String),
    /// Through the proxy at this URL, which hides this computer's address. A
    /// direct request each second beside it would give the address to the
    /// same server at the same moment.
    Hidden(String),
    /// Everything on this computer goes through it.
    Whole,
}

#[derive(Default)]
pub struct Pulse {
    own: Line,
    netwend: Line,
}

impl Pulse {
    pub fn beats(&self, way: Way, url: &str) -> Beats {
        let own = || Beat {
            ms: self.own.beat(None, url, TIMEOUT),
        };
        let netwend = |proxy, timeout| Beat {
            ms: self.netwend.beat(proxy, url, timeout),
        };
        match way {
            Way::Off => Beats {
                own: Some(own()),
                netwend: None,
            },
            Way::Whole => Beats {
                own: None,
                netwend: Some(netwend(None, TIMEOUT)),
            },
            Way::Hidden(proxy) => Beats {
                own: None,
                netwend: Some(netwend(Some(proxy), HIDDEN_TIMEOUT)),
            },
            Way::Proxy(proxy) => std::thread::scope(|scope| {
                let own = scope.spawn(own);
                let netwend = netwend(Some(proxy), TIMEOUT);
                Beats {
                    own: own.join().ok(),
                    netwend: Some(netwend),
                }
            }),
        }
    }
}

/// An open connection, and the proxy it goes through.
#[derive(Default)]
struct Line(Mutex<Option<(Option<String>, ureq::Agent)>>);

impl Line {
    /// The milliseconds one request to `url` through `proxy` takes; `None`
    /// when no answer came. Opening the connection isn't part of the time.
    fn beat(&self, proxy: Option<String>, url: &str, timeout: Duration) -> Option<f64> {
        let mut kept = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some((through, agent)) = kept.as_ref()
            && *through == proxy
        {
            match timed(agent, url) {
                Ok(ms) => return Some(ms),
                Err(ureq::Error::Timeout(_)) => {
                    *kept = None;
                    return None;
                }
                // The other end may only have closed the connection: Try on a new one.
                Err(_) => {}
            }
        }
        *kept = None;
        let agent = check::agent(proxy.as_deref(), timeout).ok()?;
        timed(&agent, url).ok()?;
        let ms = timed(&agent, url).ok()?;
        *kept = Some((proxy, agent));
        Some(ms)
    }
}

fn timed(agent: &ureq::Agent, url: &str) -> Result<f64, ureq::Error> {
    let started = Instant::now();
    let mut answer = agent.get(url).call()?;
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    // Read to its end, or the connection can't be used again.
    answer.body_mut().read_to_vec()?;
    Ok(ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A server that answers `answers` requests on each connection, then
    /// closes it, and counts the connections.
    fn server(answers: usize) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let opened = Arc::new(AtomicUsize::new(0));
        let count = opened.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                count.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    for _ in 0..answers {
                        if !matches!(stream.read(&mut [0; 1024]), Ok(length) if length > 0) {
                            break;
                        }
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                    }
                });
            }
        });
        (url, opened)
    }

    #[test]
    fn every_beat_uses_the_same_connection() {
        let (url, opened) = server(100);
        let line = Line::default();
        for _ in 0..5 {
            assert!(line.beat(None, &url, TIMEOUT).is_some());
        }
        assert_eq!(opened.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_connection_that_was_closed_is_opened_again() {
        let (url, opened) = server(2);
        let line = Line::default();
        for _ in 0..3 {
            assert!(line.beat(None, &url, TIMEOUT).is_some());
        }
        assert!(opened.load(Ordering::SeqCst) > 1);
    }

    #[test]
    fn each_way_is_measured_only_where_it_is() {
        let (url, _) = server(100);
        let pulse = Pulse::default();
        let off = pulse.beats(Way::Off, &url);
        assert!(off.own.unwrap().ms.is_some());
        assert_eq!(off.netwend, None);

        let whole = pulse.beats(Way::Whole, &url);
        assert_eq!(whole.own, None);
        assert!(whole.netwend.unwrap().ms.is_some());

        // A proxy that isn't there is a line without an answer, and the
        // computer's own still has one.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let gone = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let proxy = pulse.beats(Way::Proxy(gone), &url);
        assert!(proxy.own.unwrap().ms.is_some());
        assert_eq!(proxy.netwend.unwrap().ms, None);

        // Nothing goes directly beside a route that hides the address.
        let (direct, asked) = server(100);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let gone = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let hidden = Pulse::default().beats(Way::Hidden(gone), &direct);
        assert_eq!(hidden.own, None);
        assert_eq!(hidden.netwend.unwrap().ms, None);
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn nothing_that_answers_is_no_beat() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(Line::default().beat(None, &url, TIMEOUT), None);
    }
}
