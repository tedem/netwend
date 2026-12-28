//! Netwend's own files: written whole or not at all, readable by the user
//! only, and guarded against two Netwend processes changing them at once.
//!
//! The config holds a proxy password, the records say what to put back, and
//! the logs sit next to a WARP registration and a WireGuard key, so every
//! file Netwend writes is private from the moment it exists. On Windows the
//! user's own folders already keep other users out.

use std::fs::{self, File};
use std::io::{self, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};

/// The file that guards every change to the records in a data folder.
const LOCK_FILE: &str = "netwend.lock";

/// Makes each temporary file's name its own within this process.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// A name next to `path` that no other write uses: Two processes, or two
/// threads, writing the same file never share a temporary one.
fn temporary(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    ));
    path.with_file_name(name)
}

/// Creates `path` for writing, readable by the user only. Fails when it is
/// there already.
fn create_private(path: &Path) -> io::Result<File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Writes `bytes` to `path` whole or not at all, readable by the user only:
/// through a temporary file next to it, then renamed over it. A file that
/// was there with wider permissions is replaced by the private one.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let tmp = temporary(path);
    let written = (|| {
        let mut file = create_private(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Makes the folder `path`, for this user only.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Makes a file that is there readable by the user only. Nothing to do on
/// Windows.
pub fn make_private(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Starts a log at `path` afresh, readable by the user only.
pub fn create_log(path: &Path) -> io::Result<File> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    // An old log may have been readable by others: It goes first, so the
    // new one is private from its first line.
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    create_private(path)
}

/// Moves a record that can't be read out of the way, as
/// `<name>.unreadable`, so what it held isn't destroyed. Returns the new
/// path; when it can't be moved, it is removed and `None` comes back.
pub fn set_aside(path: &Path) -> io::Result<Option<PathBuf>> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".unreadable");
    let aside = path.with_file_name(name);
    if fs::rename(path, &aside).is_ok() {
        return Ok(Some(aside));
    }
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(None),
    }
}

/// The last line of the text file at `path` that isn't blank, trimmed; empty
/// when there is none. For the reason a tool gave in its log.
pub(crate) fn last_line(path: &Path) -> String {
    let text = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// A lock this process holds, by path.
struct Held {
    path: PathBuf,
    owner: ThreadId,
    /// How many guards the owner holds.
    depth: usize,
    /// Keeps the system's lock.
    file: File,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
static LET_GO: Condvar = Condvar::new();

/// A lock on a file, shared by every Netwend process: One holds it at a
/// time. The system frees it when the process ends, however it ends, so a
/// crash never leaves it locked.
///
/// The thread that holds it may take it again, so an operation can call
/// another that locks too; other threads of the process wait.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
    /// A guard is let go by the thread that took it.
    _on_its_thread: PhantomData<*const ()>,
}

impl Lock {
    /// Takes the lock at `path`, waiting for whoever holds it.
    pub fn take(path: &Path) -> io::Result<Lock> {
        let me = thread::current().id();
        let mut held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            match held.iter_mut().find(|held| held.path == path) {
                Some(mine) if mine.owner == me => {
                    mine.depth += 1;
                    return Ok(Lock::guard(path));
                }
                Some(_) => {
                    held = LET_GO
                        .wait(held)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
                None => break,
            }
        }
        // No thread here holds it; another process may. The list is let
        // go of while waiting for that one, so other locks, and looking at
        // this one, never wait with it.
        drop(held);
        let file = open_lock(path)?;
        file.lock()?;
        let mut held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        held.push(Held {
            path: path.to_owned(),
            owner: me,
            depth: 1,
            file,
        });
        Ok(Lock::guard(path))
    }

    /// Takes the lock at `path` unless another thread or process holds it:
    /// `None` then, at once. For work that runs again soon anyway.
    pub fn try_take(path: &Path) -> io::Result<Option<Lock>> {
        let me = thread::current().id();
        let mut held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match held.iter_mut().find(|held| held.path == path) {
            Some(mine) if mine.owner == me => {
                mine.depth += 1;
                return Ok(Some(Lock::guard(path)));
            }
            Some(_) => return Ok(None),
            None => {}
        }
        let file = open_lock(path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(error)) => return Err(error),
        }
        held.push(Held {
            path: path.to_owned(),
            owner: me,
            depth: 1,
            file,
        });
        Ok(Some(Lock::guard(path)))
    }

    /// Whether some process holds the lock at `path` right now, this one
    /// included. Never waits.
    #[cfg(test)]
    pub(crate) fn is_taken(path: &Path) -> bool {
        let held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if held.iter().any(|held| held.path == path) {
            return true;
        }
        // A lock that can't be looked at counts as free: Nothing is known
        // to hold it.
        let Ok(file) = open_lock(path) else {
            return false;
        };
        match file.try_lock() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(fs::TryLockError::WouldBlock) => true,
            Err(fs::TryLockError::Error(_)) => false,
        }
    }

    fn guard(path: &Path) -> Lock {
        Lock {
            path: path.to_owned(),
            _on_its_thread: PhantomData,
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let mut held = HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(at) = held.iter().position(|held| held.path == self.path) {
            held[at].depth -= 1;
            if held[at].depth == 0 {
                // Let go of by name, not only by closing the file: A
                // program this process is starting at this moment holds a
                // copy of the open file until it has started, and closing
                // alone would leave the lock taken that long.
                let _ = held.swap_remove(at).file.unlock();
                LET_GO.notify_all();
            }
        }
    }
}

fn open_lock(path: &Path) -> io::Result<File> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Takes the lock that guards the records in `data_dir`: what to put back,
/// and what runs. Hold it for the whole of a change that reads a record,
/// changes the system and writes the record, so no other Netwend process
/// works from a record that is about to change.
pub fn lock_records(data_dir: &Path) -> io::Result<Lock> {
    Lock::take(&data_dir.join(LOCK_FILE))
}

/// [`lock_records`] that never waits: `None` when another thread or process
/// holds the lock.
pub fn try_lock_records(data_dir: &Path) -> io::Result<Option<Lock>> {
    Lock::try_take(&data_dir.join(LOCK_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("record.json");
        write_private(&path, b"one").unwrap();
        write_private(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["record.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_others_could_read_becomes_private_on_rewrite() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        write_private(&path, b"new").unwrap();
        assert_eq!(mode(&path), 0o600);

        let log = dir.path().join("tool.log");
        fs::write(&log, "old").unwrap();
        fs::set_permissions(&log, fs::Permissions::from_mode(0o644)).unwrap();
        drop(create_log(&log).unwrap());
        assert_eq!(mode(&log), 0o600);
        assert_eq!(fs::read(&log).unwrap(), b"");

        fs::set_permissions(&log, fs::Permissions::from_mode(0o644)).unwrap();
        make_private(&log).unwrap();
        assert_eq!(mode(&log), 0o600);
    }

    #[test]
    fn writers_at_once_never_share_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let writers: Vec<_> = (0..8u8)
            .map(|writer| {
                let path = path.clone();
                thread::spawn(move || {
                    for _ in 0..50 {
                        write_private(&path, &vec![b'a' + writer; 4096]).unwrap();
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        // Whole, and one writer's: never a mix of two.
        let found = fs::read(&path).unwrap();
        assert_eq!(found.len(), 4096);
        assert!(found.iter().all(|byte| *byte == found[0]));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn an_unreadable_record_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dns-restore.json");
        fs::write(&path, "not json").unwrap();
        let aside = set_aside(&path).unwrap().unwrap();
        assert!(!path.exists());
        assert_eq!(aside, dir.path().join("dns-restore.json.unreadable"));
        assert_eq!(fs::read_to_string(aside).unwrap(), "not json");
        // Nothing there: nothing to do.
        assert_eq!(set_aside(&path).unwrap(), None);
    }

    #[test]
    fn the_holding_thread_takes_the_lock_again_and_others_wait() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOCK_FILE);
        assert!(!Lock::is_taken(&path));
        let outer = Lock::take(&path).unwrap();
        // Nested, as when one operation calls another: no deadlock.
        let inner = lock_records(dir.path()).unwrap();
        assert!(Lock::is_taken(&path));

        let got_it = Arc::new(AtomicBool::new(false));
        let other = thread::spawn({
            let (path, got_it) = (path.clone(), Arc::clone(&got_it));
            move || {
                let _lock = Lock::take(&path).unwrap();
                got_it.store(true, Ordering::SeqCst);
            }
        });
        thread::sleep(Duration::from_millis(100));
        assert!(!got_it.load(Ordering::SeqCst), "the other thread waits");
        let elsewhere = thread::spawn({
            let dir = dir.path().to_owned();
            move || try_lock_records(&dir).unwrap().is_none()
        });
        assert!(
            elsewhere.join().unwrap(),
            "and one that won't wait gets none"
        );
        assert!(try_lock_records(dir.path()).unwrap().is_some());
        drop(inner);
        thread::sleep(Duration::from_millis(100));
        assert!(!got_it.load(Ordering::SeqCst), "one guard is still held");
        drop(outer);
        other.join().unwrap();
        assert!(got_it.load(Ordering::SeqCst));
        assert!(!Lock::is_taken(&path));
    }

    /// Another process holds the lock: This one sees it, and gets it once
    /// that process is gone, however it went.
    #[cfg(unix)]
    #[test]
    fn a_lock_held_by_another_process_frees_itself_when_that_process_dies() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOCK_FILE);
        drop(open_lock(&path).unwrap());
        // Python's flock is the lock `File::lock` takes on Unix.
        let script = "import fcntl, sys, time\nf = open(sys.argv[1], 'r+')\nfcntl.flock(f, fcntl.LOCK_EX)\nprint('held', flush=True)\ntime.sleep(60)\n";
        let Ok(mut holder) = crate::process::command("python3")
            .args(["-c", script])
            .arg(&path)
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            return; // the stand-in needs python3
        };
        let mut said = [0u8; 4];
        use std::io::Read;
        if holder.stdout.take().unwrap().read_exact(&mut said).is_err() {
            let _ = holder.kill();
            let _ = holder.wait();
            return;
        }
        assert!(Lock::is_taken(&path));

        holder.kill().unwrap();
        holder.wait().unwrap();
        assert!(!Lock::is_taken(&path));
        drop(Lock::take(&path).unwrap());
    }
}
