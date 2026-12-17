//! Latency under load, the measure of bufferbloat: how much slower the
//! connection answers while it is busy. Netwend times small connections to
//! 1.1.1.1 while idle, then while downloading from and uploading to
//! Cloudflare's speed test servers as fast as the line allows. A connection
//! whose router queues too much shows a large rise; one that manages its queue
//! (SQM) barely moves.
//!
//! The load comes from the system's curl, several transfers at once, so the
//! line fills even when one transfer alone would not.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::diag;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    Download,
    Upload,
}

/// One latency sample, sent as the test runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub phase: Phase,
    /// Milliseconds since the test started.
    pub at_ms: f64,
    /// Connection time; `None` when it got no answer within a second.
    pub ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseResult {
    pub phase: Phase,
    pub median_ms: Option<f64>,
    pub p90_ms: Option<f64>,
    pub lost: u32,
    pub samples: u32,
    /// What the load moved, in megabits a second; `None` while idle.
    pub mbps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    pub idle: PhaseResult,
    pub download: PhaseResult,
    pub upload: PhaseResult,
    /// The larger rise over idle, download or upload, in milliseconds.
    pub added_ms: Option<f64>,
    /// A to F, the way bufferbloat tests commonly grade the rise.
    pub grade: Option<String>,
    /// Round trips a minute while loaded, as the IETF responsiveness draft
    /// counts them.
    pub rpm: Option<u32>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LoadOptions {
    pub idle: Duration,
    pub loaded: Duration,
    /// Transfers at once.
    pub streams: usize,
    /// Time between latency samples.
    pub interval: Duration,
    /// Samples in the first part of a loaded phase, while the transfers
    /// speed up, are left out of its figures.
    pub ramp_up: Duration,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            idle: Duration::from_secs(4),
            loaded: Duration::from_secs(9),
            streams: 4,
            interval: Duration::from_millis(250),
            ramp_up: Duration::from_millis(2500),
        }
    }
}

const PROBE_HOST: &str = "1.1.1.1";
const DOWNLOAD_URL: &str = "https://speed.cloudflare.com/__down?bytes=25000000";
const UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";

/// Runs the test. `on_sample` hears each latency sample as it comes.
pub fn run(options: &LoadOptions, mut on_sample: impl FnMut(Sample)) -> LoadReport {
    let started = Instant::now();
    let mut measure = |phase: Phase, length: Duration, skip: Duration| {
        let phase_start = Instant::now();
        let mut kept = Vec::new();
        let mut lost = 0;
        while phase_start.elapsed() < length {
            let tick = Instant::now();
            let probe = diag::probe(PROBE_HOST, 443, Duration::from_secs(1));
            let sample = Sample {
                phase,
                at_ms: started.elapsed().as_secs_f64() * 1000.0,
                ms: probe.ms,
            };
            on_sample(sample);
            if phase_start.elapsed() >= skip {
                match probe.ms {
                    Some(ms) => kept.push(ms),
                    None => lost += 1,
                }
            }
            if let Some(rest) = options.interval.checked_sub(tick.elapsed()) {
                thread::sleep(rest);
            }
        }
        (kept, lost)
    };

    let (idle_samples, idle_lost) = measure(Phase::Idle, options.idle, Duration::ZERO);
    let idle = summarise(Phase::Idle, idle_samples, idle_lost, None);
    if idle.median_ms.is_none() {
        return LoadReport {
            idle: idle.clone(),
            download: empty(Phase::Download),
            upload: empty(Phase::Upload),
            added_ms: None,
            grade: None,
            rpm: None,
            error: Some("1.1.1.1 didn't answer, so there is nothing to compare against".into()),
        };
    }

    let mut phases = Vec::new();
    for (phase, direction) in [
        (Phase::Download, Direction::Down),
        (Phase::Upload, Direction::Up),
    ] {
        let load = Load::start(direction, options.streams, options.loaded);
        let (samples, lost) = measure(phase, options.loaded, options.ramp_up);
        let bytes = load.finish();
        let mbps = (bytes > 0).then(|| bytes as f64 * 8.0 / options.loaded.as_secs_f64() / 1e6);
        phases.push(summarise(phase, samples, lost, mbps));
    }
    let upload = phases.pop().expect("two phases");
    let download = phases.pop().expect("two phases");
    report(idle, download, upload)
}

fn empty(phase: Phase) -> PhaseResult {
    summarise(phase, Vec::new(), 0, None)
}

pub fn summarise(phase: Phase, mut samples: Vec<f64>, lost: u32, mbps: Option<f64>) -> PhaseResult {
    samples.sort_by(f64::total_cmp);
    let at = |share: f64| {
        (!samples.is_empty())
            .then(|| samples[((samples.len() - 1) as f64 * share).round() as usize])
    };
    PhaseResult {
        phase,
        median_ms: at(0.5),
        p90_ms: at(0.9),
        lost,
        samples: samples.len() as u32 + lost,
        mbps,
    }
}

pub fn report(idle: PhaseResult, download: PhaseResult, upload: PhaseResult) -> LoadReport {
    let base = idle.median_ms;
    let rise = |phase: &PhaseResult| Some((phase.median_ms? - base?).max(0.0));
    let added_ms = [rise(&download), rise(&upload)]
        .into_iter()
        .flatten()
        .reduce(f64::max);
    let worst_loaded = [download.median_ms, upload.median_ms]
        .into_iter()
        .flatten()
        .reduce(f64::max);
    let error = (download.median_ms.is_none() && upload.median_ms.is_none())
        .then(|| "Nothing answered while the line was busy".to_owned());
    LoadReport {
        added_ms,
        grade: added_ms.map(|added| grade(added).to_owned()),
        rpm: worst_loaded.map(|ms| (60_000.0 / ms.max(1.0)).round() as u32),
        idle,
        download,
        upload,
        error,
    }
}

/// The common grading of the rise in latency under load.
pub fn grade(added_ms: f64) -> &'static str {
    match added_ms {
        rise if rise < 5.0 => "A+",
        rise if rise < 30.0 => "A",
        rise if rise < 60.0 => "B",
        rise if rise < 200.0 => "C",
        rise if rise < 400.0 => "D",
        _ => "F",
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Down,
    Up,
}

/// Transfers that keep the line busy until their time is up.
struct Load {
    workers: Vec<thread::JoinHandle<u64>>,
}

impl Load {
    fn start(direction: Direction, streams: usize, length: Duration) -> Load {
        let deadline = Instant::now() + length;
        let workers = (0..streams)
            .map(|_| thread::spawn(move || transfer(direction, deadline)))
            .collect();
        Load { workers }
    }

    /// Waits for the transfers to stop and returns the bytes they moved.
    fn finish(self) -> u64 {
        self.workers
            .into_iter()
            .map(|worker| worker.join().unwrap_or(0))
            .sum()
    }
}

fn curl() -> Command {
    crate::process::command(if cfg!(windows) {
        "curl.exe"
    } else {
        "/usr/bin/curl"
    })
}

/// One stream: transfers again and again until `deadline`.
fn transfer(direction: Direction, deadline: Instant) -> u64 {
    let mut moved = 0;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left < Duration::from_millis(300) {
            return moved;
        }
        let seconds = format!("{:.1}", left.as_secs_f64());
        let child = match direction {
            Direction::Down => curl()
                .args([
                    "-s",
                    "-o",
                    null(),
                    "-m",
                    &seconds,
                    "-w",
                    "%{size_download}",
                    DOWNLOAD_URL,
                ])
                .stdout(Stdio::piped())
                .spawn(),
            Direction::Up => curl()
                .args([
                    "-s",
                    "-o",
                    null(),
                    "-m",
                    &seconds,
                    "-X",
                    "POST",
                    "-T",
                    "-",
                    "-w",
                    "%{size_upload}",
                    UPLOAD_URL,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn(),
        };
        let Ok(mut child) = child else { return moved };
        let feeding = matches!(direction, Direction::Up).then(|| feed(&mut child));
        let output = child.wait_with_output();
        if let Some((stop, feeder)) = feeding {
            stop.store(true, Ordering::Relaxed);
            let _ = feeder.join();
        }
        let Ok(output) = output else { return moved };
        let bytes: u64 = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .unwrap_or(0);
        moved += bytes;
        if bytes == 0 {
            // The server refused or the line is down: waiting beats a busy loop.
            thread::sleep(Duration::from_millis(300));
        }
    }
}

/// Writes zeros into curl's input until it stops reading.
fn feed(child: &mut Child) -> (Arc<AtomicBool>, thread::JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let mut stdin = child.stdin.take();
    let stopped = Arc::clone(&stop);
    let feeder = thread::spawn(move || {
        let block = vec![0u8; 64 * 1024];
        if let Some(stdin) = stdin.as_mut() {
            while !stopped.load(Ordering::Relaxed) {
                if stdin.write_all(&block).is_err() {
                    break;
                }
            }
        }
    });
    (stop, feeder)
}

fn null() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_follow_the_rise() {
        assert_eq!(grade(2.0), "A+");
        assert_eq!(grade(12.0), "A");
        assert_eq!(grade(45.0), "B");
        assert_eq!(grade(150.0), "C");
        assert_eq!(grade(300.0), "D");
        assert_eq!(grade(900.0), "F");
    }

    #[test]
    fn summary_takes_the_median_and_counts_losses() {
        let phase = summarise(
            Phase::Download,
            vec![30.0, 10.0, 20.0, 40.0, 50.0],
            2,
            Some(80.0),
        );
        assert_eq!(phase.median_ms, Some(30.0));
        assert_eq!(phase.p90_ms, Some(50.0));
        assert_eq!((phase.lost, phase.samples), (2, 7));
        assert_eq!(empty(Phase::Idle).median_ms, None);
    }

    #[test]
    fn the_report_grades_the_worse_direction() {
        let idle = summarise(Phase::Idle, vec![20.0, 21.0, 19.0], 0, None);
        let download = summarise(Phase::Download, vec![60.0, 70.0, 65.0], 0, Some(90.0));
        let upload = summarise(Phase::Upload, vec![220.0, 240.0, 230.0], 0, Some(20.0));
        let report = report(idle, download, upload);
        assert_eq!(report.added_ms, Some(210.0));
        assert_eq!(report.grade.as_deref(), Some("D"));
        assert_eq!(report.rpm, Some(261));
        assert_eq!(report.error, None);
    }

    #[test]
    fn a_line_that_stays_quiet_scores_well() {
        let idle = summarise(Phase::Idle, vec![12.0, 13.0], 0, None);
        let busy = |phase| summarise(phase, vec![14.0, 15.0, 13.0], 0, Some(300.0));
        let report = report(idle, busy(Phase::Download), busy(Phase::Upload));
        assert_eq!(report.grade.as_deref(), Some("A+"));
    }
}
