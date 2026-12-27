//! Where config and engine state live on disk. The CLI and the desktop app
//! both go through this module, so they always see the same files.

use std::fs;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use directories::ProjectDirs;

use crate::config::write_atomic;
use crate::engine::EngineState;
use crate::error::{Error, Result};
use crate::files::Lock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub state: PathBuf,
}

/// The app's name as people see it, and the name of its folders.
pub const APP_NAME: &str = "Netwend";

/// Netwend's per-user folders. Folders an earlier version made as `netwend`
/// are renamed to `Netwend` first, keeping what is in them.
pub fn project_dirs() -> Option<ProjectDirs> {
    let dirs = ProjectDirs::from("", "", APP_NAME)?;
    for dir in [dirs.config_dir(), dirs.data_local_dir()] {
        fix_case(dir);
    }
    Some(dirs)
}

/// Renames a folder whose name differs from `dir`'s only in case, such as
/// `netwend` for `Netwend`. On macOS and Windows, which ignore case, both
/// names reach the same folder and the rename only changes how it is shown;
/// elsewhere it moves the old folder to the new name. Nothing happens when
/// the folder already has the right name, or when both exist.
fn fix_case(dir: &Path) {
    let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
        return;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let names: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
    if names.iter().any(|found| found == name) {
        return;
    }
    let wanted = name.to_string_lossy();
    let Some(old) = names
        .iter()
        .find(|found| found.to_string_lossy().eq_ignore_ascii_case(&wanted))
    else {
        return;
    };
    // Through a third name, since a system that ignores case may refuse a
    // rename that changes only the case.
    let step = parent.join(format!(".{wanted}-renaming"));
    if fs::rename(parent.join(old), &step).is_ok() {
        let _ = fs::rename(&step, dir).or_else(|_| fs::rename(&step, parent.join(old)));
    }
}

impl Paths {
    /// Resolves the config file and state file. `config` and `data_dir`
    /// override the per-user default locations.
    pub fn resolve(config: Option<&Path>, data_dir: Option<&Path>) -> Result<Self> {
        let dirs = project_dirs();
        let dirs = || {
            dirs.as_ref().ok_or_else(|| {
                Error::InvalidConfig(
                    "can't find the home directory; set the config file and data directory explicitly"
                        .into(),
                )
            })
        };
        let config = match config {
            Some(file) => file.to_owned(),
            None => dirs()?.config_dir().join("config.toml"),
        };
        let data_dir = match data_dir {
            Some(dir) => dir.to_owned(),
            None => dirs()?.data_local_dir().to_owned(),
        };
        Ok(Paths {
            config,
            state: data_dir.join("state.json"),
        })
    }
}

/// Reads the engine state left by the last start or stop.
///
/// A missing or unreadable file means stopped. What a start changed outside
/// the process, such as WARP's mode or this computer's proxy settings, has
/// records of its own, so it can still be put back.
pub fn load_state(path: &Path) -> EngineState {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Like [`load_state`], but checks that a proxy the file claims is running
/// really answers. A process that was killed leaves a stale file behind; this
/// is how the next reader notices.
pub fn live_state(path: &Path) -> EngineState {
    let state = load_state(path);
    if let EngineState::Running {
        proxy: Some(address),
        ..
    } = &state
    {
        let answers = address.parse().is_ok_and(|address| {
            TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
        });
        if !answers {
            return EngineState::Stopped;
        }
    }
    state
}

pub fn save_state(path: &Path, state: &EngineState) -> Result<()> {
    let text = serde_json::to_string_pretty(state).expect("engine state serializes");
    write_atomic(path, text.as_bytes())
}

/// The file whose lock says that a start is in progress.
const STARTING_FILE: &str = "starting.lock";

/// Says that this process is starting a profile, until the guard is let go
/// of. Hold it from before the start until the state is saved: In between,
/// what the start has changed isn't in the state file yet, and a Netwend
/// that looked would take it for what a crash left behind and undo it.
/// [`try_begin_start`] is how it looks first.
///
/// Another process that is starting is waited for. The system lets go of
/// the mark when this process ends, however it ends.
pub fn begin_start(data_dir: &Path) -> Result<Lock> {
    let path = data_dir.join(STARTING_FILE);
    Lock::take(&path).map_err(|source| Error::Io { path, source })
}

/// [`begin_start`] that never waits: `None` while another thread or process
/// is in the middle of a start. Whoever cleans up after a crash holds the
/// guard meanwhile, so no start begins in between.
pub fn try_begin_start(data_dir: &Path) -> Result<Option<Lock>> {
    let path = data_dir.join(STARTING_FILE);
    Lock::try_take(&path).map_err(|source| Error::Io { path, source })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Mode;

    fn in_progress(data_dir: &Path) -> bool {
        Lock::is_taken(&data_dir.join(STARTING_FILE))
    }

    #[test]
    fn a_start_in_progress_shows_until_it_is_done() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!in_progress(dir.path()));
        let starting = begin_start(dir.path()).unwrap();
        assert!(in_progress(dir.path()));
        // Another thread sees it too, and doesn't wait to.
        let seen = std::thread::spawn({
            let dir = dir.path().to_owned();
            move || in_progress(&dir)
        });
        assert!(seen.join().unwrap());
        drop(starting);
        assert!(!in_progress(dir.path()));
    }

    /// The mark is another process's, which dies in the middle of its
    /// start: The system lets go of it.
    #[cfg(unix)]
    #[test]
    fn a_start_that_died_is_no_longer_in_progress() {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(STARTING_FILE);
        let Ok(mut other) = crate::process::command("python3")
            .args([
                "-c",
                "import fcntl, sys, time\nf = open(sys.argv[1], 'a')\nfcntl.flock(f, fcntl.LOCK_EX)\nprint('held', flush=True)\ntime.sleep(60)",
            ])
            .arg(&path)
            .stdout(Stdio::piped())
            .spawn()
        else {
            return; // needs python3
        };
        let mut line = String::new();
        BufReader::new(other.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line.trim(), "held");
        assert!(in_progress(dir.path()));
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(!in_progress(dir.path()));
    }

    #[test]
    fn a_lowercase_folder_is_renamed_and_keeps_its_files() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("netwend");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("state.json"), "kept").unwrap();

        let dir = root.path().join("Netwend");
        fix_case(&dir);

        let names: Vec<_> = fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["Netwend"]);
        assert_eq!(fs::read_to_string(dir.join("state.json")).unwrap(), "kept");

        // Already right: Nothing changes.
        fix_case(&dir);
        assert!(dir.join("state.json").exists());
    }

    #[test]
    fn state_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::resolve(Some(&dir.path().join("c.toml")), Some(dir.path())).unwrap();
        assert_eq!(load_state(&paths.state), EngineState::Stopped);

        let running = EngineState::Running {
            profile: "chat".into(),
            mode: Mode::Application,
            proxy: None,
        };
        save_state(&paths.state, &running).unwrap();
        assert_eq!(load_state(&paths.state), running);
    }

    #[test]
    fn a_proxy_that_does_not_answer_reads_as_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let running = EngineState::Running {
            profile: "everything".into(),
            mode: Mode::Global,
            proxy: Some(listener.local_addr().unwrap().to_string()),
        };
        save_state(&path, &running).unwrap();
        assert_eq!(live_state(&path), running);

        // Port 0 never accepts a connection. A freed port wouldn't do: tests
        // run in parallel, and another one may bind it straight away.
        let dead = EngineState::Running {
            profile: "everything".into(),
            mode: Mode::Global,
            proxy: Some("127.0.0.1:0".into()),
        };
        save_state(&path, &dead).unwrap();
        assert_eq!(live_state(&path), EngineState::Stopped);
    }

    #[test]
    fn corrupt_state_reads_as_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        fs::write(&path, "not json").unwrap();
        assert_eq!(load_state(&path), EngineState::Stopped);
    }
}
