//! The outage log: when the internet stopped answering, for how long, and
//! where the trouble was. Off until someone turns it on. While it's on, a
//! small connection is opened every 15 seconds, and what came of it is kept
//! on this computer for 30 days.
//!
//! Only what was seen counts. While the computer sleeps, isn't on a network,
//! or is hidden behind Tor, nothing is known, and that time is left out
//! instead of being called an outage.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use netwend_core::diag;
use netwend_core::netinfo::{self, NetworkInfo};
use serde::{Deserialize, Serialize};

/// Time between two looks.
const EVERY: Duration = Duration::from_secs(15);
/// Written at least this often, so a crash loses little.
const SAVE_EVERY: Duration = Duration::from_secs(300);
/// How often a router that works is asked whether it answers at all.
const LEARN_EVERY: Duration = Duration::from_secs(300);
/// Two looks further apart than this had a sleep between them.
const GAP_MS: u64 = 60_000;
/// After a gap, a connection gets this long to come back by itself.
const SETTLE_MS: u64 = 60_000;
/// Outages closer together than this are one that came and went.
const JOIN_MS: u64 = 60_000;
const KEEP_MS: u64 = 30 * 24 * 60 * 60 * 1000;

/// Two companies' servers, so trouble at one of them isn't an outage.
const HOSTS: [&str; 2] = ["1.1.1.1", "8.8.8.8"];

/// Where the trouble was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    /// The router answered, and nothing after it did.
    Line,
    /// The router, reached over Wi-Fi, didn't answer.
    Wifi,
    /// The router, reached over a cable, didn't answer.
    Network,
    #[serde(other)]
    Unknown,
}

/// A stretch of time, in milliseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub from: u64,
    pub to: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outage {
    pub from: u64,
    pub to: u64,
    pub cause: Cause,
}

/// What `outages.json` holds, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Log {
    /// When Netwend was looking, outages included.
    pub watched: Vec<Span>,
    pub outages: Vec<Outage>,
}

/// What the last look came to, so that the window can show it's working.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Look {
    pub at: u64,
    pub found: Found,
    /// How long the answer took.
    pub ms: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Found {
    Answer,
    Silence,
    /// Not online, so there was nothing to tell.
    Nothing,
    /// Tor is on, and Netwend didn't look.
    Hidden,
}

/// The log as the window gets it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    #[serde(flatten)]
    log: Log,
    /// The last outage goes on.
    ongoing: bool,
    look: Option<Look>,
}

/// What one look saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    Up,
    Down(Cause),
    /// Nothing that says anything about the connection.
    Nothing,
}

/// The log and where in it the present is.
#[derive(Default)]
struct Watcher {
    log: Log,
    /// The last look that said something.
    last: Option<u64>,
    /// The last stretch in the log goes on.
    open: bool,
    /// The last outage goes on.
    ongoing: bool,
    /// Since when nothing has answered after a gap.
    settling: Option<u64>,
    look: Option<Look>,
}

impl Watcher {
    /// Adds what was seen at `now`. True when an outage began or ended.
    fn record(&mut self, now: u64, seen: Seen) -> bool {
        let before = self.ongoing;
        if self
            .last
            .is_none_or(|last| now < last || now - last > GAP_MS)
        {
            self.pause();
        }
        match seen {
            Seen::Nothing => {
                self.pause();
                return before != self.ongoing;
            }
            Seen::Up => {
                self.settling = None;
                self.watch(now, now);
                if self.ongoing {
                    self.end(now);
                    self.ongoing = false;
                }
            }
            Seen::Down(cause) => self.down(now, cause),
        }
        self.last = Some(now);
        self.forget_old(now);
        before != self.ongoing
    }

    fn down(&mut self, now: u64, cause: Cause) {
        if self.ongoing {
            self.watch(now, now);
            self.end(now);
            if let Some(outage) = self.log.outages.last_mut()
                && outage.cause == Cause::Unknown
            {
                outage.cause = cause;
            }
            return;
        }
        // A computer that wakes up needs a moment to connect. What is still
        // down after that was down from the start.
        let mut from = now;
        if !self.open {
            from = *self.settling.get_or_insert(now);
            if now - from < SETTLE_MS {
                return;
            }
        }
        self.settling = None;
        self.watch(from, now);
        self.ongoing = true;
        match self.log.outages.last_mut() {
            Some(last) if from >= last.to && from - last.to < JOIN_MS => last.to = now,
            _ => self.log.outages.push(Outage {
                from,
                to: now,
                cause,
            }),
        }
    }

    /// Nobody is looking from here on.
    fn pause(&mut self) {
        self.last = None;
        self.open = false;
        self.ongoing = false;
        self.settling = None;
    }

    /// Goes on with the open stretch, or begins one at `from`.
    fn watch(&mut self, from: u64, now: u64) {
        match self.log.watched.last_mut() {
            Some(span) if self.open => span.to = now,
            _ => self.log.watched.push(Span { from, to: now }),
        }
        self.open = true;
    }

    fn end(&mut self, now: u64) {
        if let Some(outage) = self.log.outages.last_mut() {
            outage.to = now;
        }
    }

    fn forget_old(&mut self, now: u64) {
        let oldest = now.saturating_sub(KEEP_MS);
        self.log.watched.retain(|span| span.to >= oldest);
        self.log.outages.retain(|outage| outage.to >= oldest);
        for span in &mut self.log.watched {
            span.from = span.from.max(oldest);
        }
    }
}

/// The log on disk and in memory.
pub struct Outages {
    path: PathBuf,
    watcher: Mutex<Watcher>,
}

impl Outages {
    /// A log that can't be read begins anew.
    pub fn open(data_dir: &Path) -> Self {
        let path = data_dir.join("outages.json");
        let log = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Outages {
            path,
            watcher: Mutex::new(Watcher {
                log,
                ..Watcher::default()
            }),
        }
    }

    fn watcher(&self) -> MutexGuard<'_, Watcher> {
        self.watcher
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn view(&self) -> View {
        let watcher = self.watcher();
        View {
            log: watcher.log.clone(),
            ongoing: watcher.ongoing,
            look: watcher.look,
        }
    }

    /// Writes the log. Best effort: The next write has everything again.
    pub fn save(&self) {
        let watcher = self.watcher();
        if watcher.log == Log::default() {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(&watcher.log) {
            let _ = netwend_core::files::write_private(&self.path, &bytes);
        }
    }

    /// Forgets everything, on disk too.
    pub fn clear(&self) -> Result<(), String> {
        let mut watcher = self.watcher();
        *watcher = Watcher::default();
        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    /// Looks every 15 seconds for as long as Netwend runs. `on` says whether
    /// the log is wanted, and `hidden` whether a direct request would show
    /// an address that is meant to be hidden.
    pub fn follow(&self, on: impl Fn() -> bool, hidden: impl Fn() -> bool) {
        let mut eyes = Eyes::default();
        let mut looked: Option<Instant> = None;
        let mut saved = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if !on() {
                if looked.take().is_some() {
                    let mut watcher = self.watcher();
                    watcher.pause();
                    watcher.look = None;
                    drop(watcher);
                    self.save();
                }
                continue;
            }
            if looked.is_some_and(|at| at.elapsed() < EVERY) {
                continue;
            }
            looked = Some(Instant::now());
            // When it began, not when the last attempt had run out of time.
            let now = now();
            let hidden = hidden();
            let (seen, ms) = if hidden {
                (Seen::Nothing, None)
            } else {
                eyes.look()
            };
            // Turned off or cleared while it looked.
            if !on() {
                continue;
            }
            let mut watcher = self.watcher();
            let changed = watcher.record(now, seen);
            watcher.look = Some(Look {
                at: now,
                found: match seen {
                    _ if hidden => Found::Hidden,
                    Seen::Up => Found::Answer,
                    Seen::Down(_) => Found::Silence,
                    Seen::Nothing => Found::Nothing,
                },
                ms,
            });
            drop(watcher);
            if changed || saved.elapsed() >= SAVE_EVERY {
                self.save();
                saved = Instant::now();
            }
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}

/// Looks at the connection, and remembers how its routers behave when all
/// is well.
#[derive(Default)]
struct Eyes {
    /// The routers the internet answered behind, and whether each one
    /// answers a ping itself.
    routers: HashMap<String, bool>,
    learned: Option<Instant>,
}

impl Eyes {
    /// What there is to see, and how long the answer took.
    fn look(&mut self) -> (Seen, Option<f64>) {
        if let Some(ms) = answer() {
            if self.learned.is_none_or(|at| at.elapsed() >= LEARN_EVERY) {
                self.learned = Some(Instant::now());
                self.learn(&netinfo::network_info());
            }
            return (Seen::Up, Some(ms));
        }
        // One lost request isn't an outage.
        std::thread::sleep(Duration::from_secs(3));
        if let Some(ms) = answer() {
            return (Seen::Up, Some(ms));
        }
        // The next one that answers may be on another network.
        self.learned = None;
        let network = netinfo::network_info();
        let router = network.gateway.as_deref().map(|gateway| {
            let answered = netinfo::ping(gateway, 3).received > 0;
            (answered, self.routers.get(gateway).copied())
        });
        (judge(&network, router), None)
    }

    fn learn(&mut self, network: &NetworkInfo) {
        if let Some(gateway) = &network.gateway {
            let answered = netinfo::ping(gateway, 2).received > 0;
            let known = self.routers.entry(gateway.clone()).or_default();
            *known = *known || answered;
        }
    }
}

/// The milliseconds a connection to the first host that answers takes.
fn answer() -> Option<f64> {
    HOSTS
        .iter()
        .find_map(|host| diag::probe(host, 443, Duration::from_secs(2)).ms)
}

/// What no answer from the internet means. `router` says whether the router
/// answers now, and what is known of it: nothing, or whether it answered
/// while all was well.
fn judge(network: &NetworkInfo, router: Option<(bool, Option<bool>)>) -> Seen {
    let Some(interface) = &network.interface else {
        return Seen::Nothing;
    };
    // The internet never answered here: A network that wants a sign-in, or
    // blocks both hosts, isn't an outage.
    let Some((answers, Some(answered))) = router else {
        return Seen::Nothing;
    };
    let tunneled = network
        .tunnels
        .iter()
        .any(|tunnel| Some(&tunnel.name) == network.internet_via.as_ref());
    Seen::Down(if tunneled {
        // The tunnel may be what failed.
        Cause::Unknown
    } else if answers {
        Cause::Line
    } else if !answered {
        // It never does, or macOS keeps Netwend off the local network.
        Cause::Unknown
    } else if interface.kind == "Wi-Fi" {
        Cause::Wifi
    } else {
        Cause::Network
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1000;
    /// Some moment in 2026.
    const T: u64 = 1_790_000_000_000;

    /// Records `seen` every 15 seconds from `from` to `to`, in seconds.
    fn run(watcher: &mut Watcher, from: u64, to: u64, seen: Seen) {
        for at in (from..=to).step_by(15) {
            watcher.record(T + at * S, seen);
        }
    }

    fn outage(from: u64, to: u64, cause: Cause) -> Outage {
        Outage {
            from: T + from * S,
            to: T + to * S,
            cause,
        }
    }

    #[test]
    fn an_outage_lasts_until_the_next_answer() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 45, Seen::Up);
        assert!(watcher.record(T + 60 * S, Seen::Down(Cause::Line)));
        run(&mut watcher, 75, 165, Seen::Down(Cause::Line));
        assert!(watcher.ongoing);
        assert!(watcher.record(T + 180 * S, Seen::Up));
        assert_eq!(watcher.log.outages, [outage(60, 180, Cause::Line)]);
        // Looking went on throughout.
        assert_eq!(
            watcher.log.watched,
            [Span {
                from: T,
                to: T + 180 * S
            }]
        );
    }

    #[test]
    fn sleep_is_no_outage_and_neither_is_waking_up() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 30, Seen::Up);
        // An hour later the connection takes half a minute to come back.
        run(&mut watcher, 3600, 3630, Seen::Down(Cause::Wifi));
        run(&mut watcher, 3645, 3660, Seen::Up);
        assert!(watcher.log.outages.is_empty());
        assert_eq!(watcher.log.watched.len(), 2);
        assert_eq!(watcher.log.watched[1].from, T + 3645 * S);
    }

    #[test]
    fn what_stays_down_after_waking_up_was_down_from_the_start() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 120, Seen::Down(Cause::Line));
        assert_eq!(watcher.log.outages, [outage(0, 120, Cause::Line)]);
        assert_eq!(watcher.log.watched[0].from, T);
    }

    #[test]
    fn an_outage_the_computer_slept_through_ends_where_it_was_last_seen() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 15, Seen::Up);
        run(&mut watcher, 30, 90, Seen::Down(Cause::Line));
        run(&mut watcher, 7200, 7230, Seen::Up);
        assert_eq!(watcher.log.outages, [outage(30, 90, Cause::Line)]);
        assert!(!watcher.ongoing);
    }

    #[test]
    fn a_line_that_comes_and_goes_is_one_outage() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 15, Seen::Up);
        run(&mut watcher, 30, 60, Seen::Down(Cause::Line));
        run(&mut watcher, 75, 75, Seen::Up);
        run(&mut watcher, 90, 120, Seen::Down(Cause::Line));
        run(&mut watcher, 135, 300, Seen::Up);
        run(&mut watcher, 315, 345, Seen::Down(Cause::Wifi));
        assert_eq!(
            watcher.log.outages,
            [outage(30, 135, Cause::Line), outage(315, 345, Cause::Wifi)]
        );
    }

    #[test]
    fn a_cause_that_shows_later_is_kept() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 15, Seen::Up);
        run(&mut watcher, 30, 30, Seen::Down(Cause::Unknown));
        run(&mut watcher, 45, 45, Seen::Down(Cause::Line));
        run(&mut watcher, 60, 60, Seen::Down(Cause::Wifi));
        assert_eq!(watcher.log.outages, [outage(30, 60, Cause::Line)]);
    }

    #[test]
    fn time_without_a_network_is_left_out() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 30, Seen::Up);
        run(&mut watcher, 45, 60, Seen::Nothing);
        run(&mut watcher, 75, 90, Seen::Up);
        assert!(watcher.log.outages.is_empty());
        assert_eq!(watcher.log.watched.len(), 2);
    }

    #[test]
    fn a_clock_set_back_begins_a_new_stretch() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 600, 630, Seen::Up);
        run(&mut watcher, 0, 15, Seen::Up);
        assert_eq!(watcher.log.watched.len(), 2);
    }

    #[test]
    fn thirty_days_are_kept() {
        let mut watcher = Watcher::default();
        run(&mut watcher, 0, 15, Seen::Up);
        run(&mut watcher, 30, 60, Seen::Down(Cause::Line));
        watcher.record(T + KEEP_MS + 61 * S, Seen::Up);
        assert!(watcher.log.outages.is_empty());
        assert_eq!(watcher.log.watched.len(), 1);
    }

    #[test]
    fn the_log_survives_a_restart_until_it_is_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let outages = Outages::open(dir.path());
        outages.save();
        // Nothing to keep, no file.
        assert!(!dir.path().join("outages.json").exists());
        run(&mut outages.watcher(), 0, 120, Seen::Down(Cause::Line));
        outages.save();
        let again = Outages::open(dir.path());
        assert_eq!(again.view().log, outages.view().log);
        // The restart took time nobody looked in.
        assert!(!again.view().ongoing);
        again.clear().unwrap();
        again.clear().unwrap();
        assert!(!dir.path().join("outages.json").exists());
        assert_eq!(again.view().log, Log::default());

        std::fs::write(dir.path().join("outages.json"), "{not json").unwrap();
        assert_eq!(Outages::open(dir.path()).view().log, Log::default());
    }

    fn network(kind: Option<&str>, via: &str, tunnels: &[&str]) -> NetworkInfo {
        NetworkInfo {
            supported: true,
            interface: kind.map(|kind| netinfo::Interface {
                name: "en0".into(),
                kind: kind.into(),
                mtu: None,
                ipv4: None,
                prefix: None,
                ipv6: false,
            }),
            gateway: Some("192.168.1.1".into()),
            dhcp: None,
            dns: Vec::new(),
            internet_via: Some(via.into()),
            tunnels: tunnels
                .iter()
                .map(|name| netinfo::Tunnel {
                    name: (*name).into(),
                    address: None,
                    mtu: None,
                })
                .collect(),
            error: None,
        }
    }

    #[test]
    fn the_router_tells_where_the_trouble_is() {
        let wifi = network(Some("Wi-Fi"), "en0", &[]);
        let cable = network(Some("Ethernet"), "en0", &[]);
        let fine = Some(true);
        assert_eq!(judge(&wifi, Some((true, fine))), Seen::Down(Cause::Line));
        assert_eq!(judge(&wifi, Some((false, fine))), Seen::Down(Cause::Wifi));
        assert_eq!(
            judge(&cable, Some((false, fine))),
            Seen::Down(Cause::Network)
        );
        // One that never answers a ping says nothing by not answering.
        assert_eq!(
            judge(&wifi, Some((false, Some(false)))),
            Seen::Down(Cause::Unknown)
        );
        let vpn = network(Some("Wi-Fi"), "utun4", &["utun4"]);
        assert_eq!(judge(&vpn, Some((true, fine))), Seen::Down(Cause::Unknown));
    }

    #[test]
    fn a_network_where_nothing_ever_answered_has_no_outage() {
        let wifi = network(Some("Wi-Fi"), "en0", &[]);
        assert_eq!(judge(&wifi, Some((true, None))), Seen::Nothing);
        assert_eq!(judge(&wifi, None), Seen::Nothing);
        assert_eq!(
            judge(&network(None, "en0", &[]), Some((true, Some(true)))),
            Seen::Nothing
        );
    }
}
