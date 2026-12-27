//! Netwend's built-in WARP client, for when Cloudflare's WARP app isn't
//! installed. It runs usque (github.com/Diniboy1123/usque, MIT), an open
//! source client for WARP's MASQUE protocol, as a separate process that serves
//! an HTTP proxy on 127.0.0.1. Apps of a profile are pointed at it, as they are
//! at WARP's own proxy. HTTP rather than SOCKS5, because app updaters (Discord's
//! among them) read the proxy from `HTTPS_PROXY` and speak only HTTP to it. It
//! carries TCP only, so it serves chosen apps, never the whole computer.
//!
//! It needs a WARP registration of its own, which accepts Cloudflare's terms.
//! Netwend only makes one when the user asks for it, and keeps it in its data
//! folder. A record of the running process is kept there too, so a restart or
//! the CLI can still stop it.

use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::files;
use crate::process;

/// What the client's process is called, to tell it from another program
/// that got its process id.
const PROCESS_NAME: &str = "usque";

/// Points Netwend at a usque executable, for development.
pub const EXE_ENV: &str = "NETWEND_USQUE";
/// Cloudflare's terms, which a registration accepts.
pub const TERMS_URL: &str = "https://www.cloudflare.com/application/terms/";

const REGISTER_TIMEOUT: Duration = Duration::from_secs(30);
const LISTEN_WAIT: Duration = Duration::from_secs(10);
const CONNECT_WAIT: Duration = Duration::from_secs(20);
/// Where a test connection goes to see that the tunnel works.
const PROBE: &str = "www.cloudflare.com:443";

#[derive(Debug)]
pub struct Builtin {
    exe: Option<PathBuf>,
    /// usque's registration: keys and the access token.
    account: PathBuf,
    /// The running process, while there is one.
    run_file: PathBuf,
    log: PathBuf,
    /// The client, while this process is the one that started it: Stopping
    /// it then also waits for it, so nothing of it is left behind.
    child: Mutex<Option<Child>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Run {
    pid: u32,
    port: u16,
    /// The proxy speaks HTTP. Records without it are from a build that ran
    /// a SOCKS5 proxy, which is stopped and started again.
    #[serde(default)]
    http: bool,
}

impl Builtin {
    pub fn new(data_dir: &Path) -> Self {
        Self::with_exe(find_exe(), data_dir)
    }

    pub(crate) fn with_exe(exe: Option<PathBuf>, data_dir: &Path) -> Self {
        Builtin {
            exe,
            account: data_dir.join("warp-account.json"),
            run_file: data_dir.join("warp-builtin.json"),
            log: data_dir.join("warp-builtin.log"),
            child: Mutex::new(None),
        }
    }

    /// Whether this build carries the client.
    pub fn available(&self) -> bool {
        self.exe.is_some()
    }

    /// Whether the user has registered it with Cloudflare.
    pub fn registered(&self) -> bool {
        self.account.is_file()
    }

    /// Whether Netwend has started the client and not stopped it yet. True
    /// even if the process has since died, so a stop still cleans up.
    pub fn holds(&self) -> bool {
        self.run_file.exists()
    }

    /// Registers a new, anonymous WARP device with Cloudflare, accepting
    /// Cloudflare's terms. Only call this once the user has agreed to them.
    pub fn register(&self) -> Result<(), String> {
        let exe = self.exe.as_ref().ok_or(NOT_AVAILABLE)?;
        if self.registered() {
            return Ok(());
        }
        if let Some(dir) = self.account.parent() {
            fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let account = self.account.display().to_string();
        let result = run(
            exe,
            &["-c", &account, "register", "--accept-tos", "-n", "Netwend"],
            REGISTER_TIMEOUT,
        );
        if result.is_err() || !self.registered() {
            let _ = fs::remove_file(&self.account);
        }
        result?;
        // A client that says it registered and wrote no account didn't.
        if !self.registered() {
            return Err("The WARP registration failed: Netwend Tunnel wrote no account".into());
        }
        // The account holds the device's private key: for this user only.
        files::make_private(&self.account)
            .map_err(|error| format!("can't protect {}: {error}", self.account.display()))
    }

    fn held_child(&self) -> std::sync::MutexGuard<'_, Option<Child>> {
        self.child
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Where its proxy listens, if it is running.
    pub fn running(&self) -> Option<SocketAddr> {
        let run = self.read_run()?;
        // A client of this process's that has ended is let go of here, so
        // its process id is free to be told from a new program's.
        {
            let mut held = self.held_child();
            if let Some(child) = held.as_mut()
                && !matches!(child.try_wait(), Ok(None))
            {
                *held = None;
            }
        }
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, run.port));
        (run.http
            && process::is_running_as(run.pid, PROCESS_NAME)
            && TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok())
        .then_some(address)
    }

    /// Starts the client, or finds it running, and waits until a connection
    /// goes through. Returns where its HTTP proxy listens.
    pub fn start(&self) -> Result<SocketAddr, String> {
        let exe = self.exe.as_ref().ok_or(NOT_AVAILABLE)?;
        if !self.registered() {
            return Err(NOT_REGISTERED.into());
        }
        if let Some(address) = self.running() {
            return Ok(address);
        }
        self.stop()?;

        let port = free_port()?;
        // The log names the servers the client talks to: for this user only.
        let log = files::create_log(&self.log).map_err(|error| error.to_string())?;
        let log_err = log.try_clone().map_err(|error| error.to_string())?;
        let mut command = crate::process::command(exe);
        command
            .args(["-c", &self.account.display().to_string()])
            // HTTP/2 over TCP: networks that drop QUIC still let it through.
            .args([
                "http-proxy",
                "--http2",
                "-b",
                "127.0.0.1",
                "-p",
                &port.to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err);
        let mut child = command
            .spawn()
            .map_err(|error| format!("can't run Netwend Tunnel: {error}"))?;
        let run = Run {
            pid: child.id(),
            port,
            http: true,
        };
        let text = serde_json::to_vec(&run).map_err(|error| error.to_string())?;
        if let Err(error) = files::write_private(&self.run_file, &text) {
            // Without the record nothing could stop the client later.
            process::stop_child(&mut child);
            return Err(format!("can't write {}: {error}", self.run_file.display()));
        }

        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let started = wait_until_listening(address, &mut child).and_then(|()| probe(address));
        *self.held_child() = Some(child);
        if let Err(error) = started {
            let said = self.log_tail();
            let _ = self.stop();
            return Err(if said.is_empty() {
                error
            } else {
                format!("{error}. It said: {said}")
            });
        }
        Ok(address)
    }

    /// Stops the client if Netwend started it.
    pub fn stop(&self) -> Result<(), String> {
        let run = self.read_run();
        // The one this process started is waited for too. One that another
        // process started, such as the CLI's while the app stops it, is
        // found by the record.
        if let Some(mut child) = self.held_child().take() {
            let same = run.is_none_or(|run| run.pid == child.id());
            process::stop_child(&mut child);
            if same {
                return self.forget_run();
            }
        }
        if let Some(run) = run {
            process::stop_pid(run.pid, PROCESS_NAME)
                .map_err(|_| "Netwend Tunnel didn't stop".to_owned())?;
        }
        self.forget_run()
    }

    fn forget_run(&self) -> Result<(), String> {
        match fs::remove_file(&self.run_file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }

    fn read_run(&self) -> Option<Run> {
        serde_json::from_slice(&fs::read(&self.run_file).ok()?).ok()
    }

    /// The last line the client wrote, without its timestamp.
    fn log_tail(&self) -> String {
        without_timestamp(&files::last_line(&self.log)).to_owned()
    }
}

/// A line of usque's without what it starts with:
/// `2026/12/17 15:08:28 +03 message`.
fn without_timestamp(line: &str) -> &str {
    line.splitn(4, ' ').nth(3).unwrap_or(line).trim()
}

pub(crate) const NOT_AVAILABLE: &str = "This build of Netwend has no Netwend Tunnel";
pub(crate) const NOT_REGISTERED: &str = "Netwend Tunnel needs a WARP registration first. \
     Registering accepts Cloudflare's terms (https://www.cloudflare.com/application/terms/): \
     use Register in the app, or `netwend warp register --accept-terms`";

/// The usque next to Netwend's own executable, where the app bundle puts it,
/// or the one `NETWEND_USQUE` names. An empty file is a stand-in left by a
/// build without it, and doesn't count.
fn find_exe() -> Option<PathBuf> {
    let name = if cfg!(windows) { "usque.exe" } else { "usque" };
    let candidates = std::env::var_os(EXE_ENV)
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(name))),
        );
    candidates
        .into_iter()
        .find(|path| fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
}

pub(crate) fn free_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| error.to_string())?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|error| error.to_string())
}

/// Waits until `child` listens at `address`. The port was free when it was
/// picked, but another program may take it before `child` does: `child`
/// then ends, and an answer from that port isn't its own. So a `child`
/// that has ended never counts as started, whoever answers.
pub(crate) fn wait_until_listening(
    address: SocketAddr,
    child: &mut std::process::Child,
) -> Result<(), String> {
    let started = Instant::now();
    loop {
        let listens = TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok();
        if !matches!(child.try_wait(), Ok(None)) || started.elapsed() >= LISTEN_WAIT {
            return Err("Netwend Tunnel didn't start".into());
        }
        if listens {
            // A client that couldn't take the port needs a moment to end.
            thread::sleep(Duration::from_millis(300));
            return match child.try_wait() {
                Ok(None) => Ok(()),
                _ => Err("Netwend Tunnel didn't start".into()),
            };
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Opens a connection through the proxy, which only succeeds once the tunnel
/// to Cloudflare is up. The client connects the tunnel when the first request
/// comes, so the first answers can be errors: tries again until it is up.
fn probe(proxy: SocketAddr) -> Result<(), String> {
    let started = Instant::now();
    loop {
        let error = match connect_through(proxy) {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };
        if started.elapsed() >= CONNECT_WAIT {
            return Err(format!("Netwend Tunnel couldn't reach Cloudflare: {error}"));
        }
        thread::sleep(Duration::from_millis(500));
    }
}

/// One `CONNECT` through the proxy; `Ok` when it answers 200.
fn connect_through(proxy: SocketAddr) -> Result<(), String> {
    let mut stream = TcpStream::connect_timeout(&proxy, CONNECT_WAIT).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(CONNECT_WAIT))
        .map_err(|e| e.to_string())?;
    write!(stream, "CONNECT {PROBE} HTTP/1.1\r\nHost: {PROBE}\r\n\r\n")
        .map_err(|e| e.to_string())?;
    let mut answer = [0; 64];
    let read = stream
        .read(&mut answer)
        .map_err(|_| "no answer in time".to_owned())?;
    let line = String::from_utf8_lossy(&answer[..read]);
    let status = line.lines().next().unwrap_or_default().trim().to_owned();
    if status.split(' ').nth(1) == Some("200") {
        Ok(())
    } else if status.is_empty() {
        Err("the proxy closed the connection".into())
    } else {
        Err(format!("the proxy answered {status}"))
    }
}

/// Runs the client to completion and returns what it printed.
fn run(exe: &Path, args: &[&str], timeout: Duration) -> Result<String, String> {
    let mut command = process::command(exe);
    command.args(args);
    let output = process::run(&mut command, timeout).map_err(|error| {
        if error.kind() == std::io::ErrorKind::TimedOut {
            "Cloudflare didn't answer the registration in time".to_owned()
        } else {
            format!("can't run Netwend Tunnel: {error}")
        }
    })?;
    let said = [output.stdout_text(), output.stderr_text()].join("\n");
    if output.status.success() {
        return Ok(said);
    }
    let last = said
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(|line| without_timestamp(line).to_owned())
        .unwrap_or_default();
    Err(format!("The WARP registration failed: {last}"))
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in for usque named `usque`, so `ps` reports it as the client.
    /// Stopping it stops the proxy it started.
    /// `register` writes an account; `http-proxy` serves a proxy that
    /// answers every request with 200.
    pub(crate) fn fake_usque(dir: &Path) -> PathBuf {
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let script = bin.join("usque");
        fs::write(
            &script,
            r#"#!/bin/sh
config="$2"
case "$3" in
  register) echo '{"id":"x"}' > "$config"; echo "2026/12/17 15:08:31 +03 Config saved" ;;
  http-proxy)
    port="$8"
    python3 -c '
import socket, sys, threading
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(sys.argv[1]))); s.listen()
def serve(c):
    try:
        c.recv(4096); c.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
    except Exception: pass
while True:
    c, _ = s.accept(); threading.Thread(target=serve, args=(c,), daemon=True).start()
' "$port" &
    child=$!
    trap 'kill $child; exit 0' TERM
    wait $child ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[test]
    fn without_the_client_nothing_is_available() {
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(None, dir.path());
        assert!(!builtin.available());
        assert_eq!(builtin.register().unwrap_err(), NOT_AVAILABLE);
        assert_eq!(builtin.start().unwrap_err(), NOT_AVAILABLE);
        builtin.stop().unwrap();
    }

    #[test]
    fn starting_needs_a_registration() {
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(Some(fake_usque(dir.path())), dir.path());
        assert!(!builtin.registered());
        assert_eq!(builtin.start().unwrap_err(), NOT_REGISTERED);
        assert!(!builtin.holds());
    }

    #[test]
    fn registers_then_starts_and_stops() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(Some(fake_usque(dir.path())), dir.path());
        builtin.register().unwrap();
        assert!(builtin.registered());

        let address = builtin.start().unwrap();
        assert!(builtin.holds());
        assert_eq!(builtin.running(), Some(address));
        // Starting again finds the running one.
        assert_eq!(builtin.start().unwrap(), address);

        builtin.stop().unwrap();
        assert!(!builtin.holds());
        assert_eq!(builtin.running(), None);
    }

    /// A client that ends well without writing an account hasn't
    /// registered, whatever it says.
    #[test]
    fn a_registration_that_wrote_nothing_fails() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("usque");
        fs::write(&exe, "#!/bin/sh\necho done\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let builtin = Builtin::with_exe(Some(exe), dir.path());
        let error = builtin.register().unwrap_err();
        assert!(error.contains("wrote no account"), "{error}");
        assert!(!builtin.registered());
    }

    /// The account holds a private key, and the log names servers: Both
    /// are for this user only, whatever the client made them.
    #[test]
    fn the_account_and_the_log_are_private() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(Some(fake_usque(dir.path())), dir.path());
        builtin.register().unwrap();
        assert_eq!(mode(&dir.path().join("warp-account.json")), 0o600);

        // An old log that anyone could read is made anew.
        fs::write(dir.path().join("warp-builtin.log"), "old").unwrap();
        fs::set_permissions(
            dir.path().join("warp-builtin.log"),
            fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        builtin.start().unwrap();
        assert_eq!(mode(&dir.path().join("warp-builtin.log")), 0o600);
        assert_eq!(mode(&dir.path().join("warp-builtin.json")), 0o600);
        builtin.stop().unwrap();
    }

    /// A client this process started leaves nothing in the process table
    /// once stopped, and one that died is seen as gone.
    #[test]
    fn a_stopped_client_is_waited_for() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(Some(fake_usque(dir.path())), dir.path());
        builtin.register().unwrap();
        builtin.start().unwrap();
        let pid = builtin.read_run().unwrap().pid;
        builtin.stop().unwrap();
        // Not even a finished process that nobody waited for is left.
        let left = crate::process::command("ps")
            .args(["-p", &pid.to_string(), "-o", "pid="])
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&left.stdout).trim().is_empty());

        // Another process, such as the CLI, finds and stops it by the record.
        builtin.start().unwrap();
        let other = Builtin::with_exe(Some(fake_usque(dir.path())), dir.path());
        assert!(other.running().is_some());
        other.stop().unwrap();
        assert_eq!(builtin.running(), None);
        builtin.stop().unwrap();
    }

    #[test]
    fn a_client_whose_record_cannot_be_written_is_stopped() {
        if crate::process::command("python3")
            .arg("-V")
            .output()
            .is_err()
        {
            return; // the fake proxy needs python3
        }
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_usque(dir.path());
        let mut builtin = Builtin::with_exe(Some(exe.clone()), dir.path());
        builtin.register().unwrap();
        // The record's folder takes no new files, so the record can't be
        // written.
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        builtin.run_file = locked.join("warp-builtin.json");

        let error = builtin.start().unwrap_err();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(error.contains("can't write"), "{error}");
        assert!(!builtin.holds());
        let processes = crate::process::command("ps")
            .args(["-axo", "command="])
            .output()
            .unwrap();
        let processes = String::from_utf8_lossy(&processes.stdout).into_owned();
        assert!(!processes.contains(&exe.display().to_string()));
    }

    #[test]
    fn a_port_someone_else_answers_is_not_the_client() {
        // Another program holds the port; the client couldn't take it and
        // has ended.
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = other.local_addr().unwrap();
        let mut child = crate::process::command("true").spawn().unwrap();
        let started = Instant::now();
        assert!(wait_until_listening(address, &mut child).is_err());
        assert!(started.elapsed() < LISTEN_WAIT);

        // One that runs and is answered for has started.
        let mut child = crate::process::command("sleep").arg("30").spawn().unwrap();
        assert!(wait_until_listening(address, &mut child).is_ok());
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn a_stale_record_is_cleared_without_touching_other_processes() {
        let dir = tempfile::tempdir().unwrap();
        let builtin = Builtin::with_exe(None, dir.path());
        // This test's own process isn't usque, so it must survive.
        let run = Run {
            pid: std::process::id(),
            port: 1,
            http: true,
        };
        fs::write(&builtin.run_file, serde_json::to_vec(&run).unwrap()).unwrap();
        assert!(builtin.holds());
        assert_eq!(builtin.running(), None);
        builtin.stop().unwrap();
        assert!(!builtin.holds());
    }
}
