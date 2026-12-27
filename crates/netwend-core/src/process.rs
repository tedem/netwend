//! Starting other programs out of sight, and never waiting for one forever.
//!
//! Netwend runs command-line tools such as `ping`, `tracert`, `warp-cli` and
//! PowerShell to measure and change things. On Windows each would open a
//! console window of its own unless told not to. A tool that hangs would
//! hold whatever waits for it, so every run has a time limit, after which
//! the tool is stopped.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

/// Asks Windows to start a console program without a window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How long one of the system's own tools gets to answer. They answer in
/// well under a second; this only ends one that hangs.
pub const TOOL_TIMEOUT: Duration = Duration::from_secs(15);

/// How long a tool's output is waited for once the tool has ended: Something
/// it started may still hold the pipe open.
const OUTPUT_WAIT: Duration = Duration::from_secs(2);

/// How long a program asked to end gets before it is stopped by force.
const END_WAIT: Duration = Duration::from_secs(3);

/// A [`Command`] for `program` that opens no window on Windows. Use it for
/// every tool Netwend runs in the background; apps the user asked to open
/// start with [`Command::new`].
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}

/// Where one of Windows's own tools is, such as `ping.exe`: in the system
/// folder, by its full path. A bare name would first be looked for next to
/// Netwend's own program, where anyone who can write there could put
/// another. On other systems the name comes back as it is.
pub fn system_tool(name: &str) -> PathBuf {
    if !cfg!(windows) {
        return PathBuf::from(name);
    }
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32");
    if name.eq_ignore_ascii_case("powershell.exe") {
        return system.join(r"WindowsPowerShell\v1.0").join(name);
    }
    system.join(name)
}

/// The system's curl: part of macOS and of Windows 10 and later.
pub fn curl() -> Command {
    if cfg!(windows) {
        return command(system_tool("curl.exe"));
    }
    let own = "/usr/bin/curl";
    command(if std::path::Path::new(own).exists() {
        own
    } else {
        "curl"
    })
}

/// Defines `Out-Ascii`, which prints an object as JSON in plain ASCII.
/// PowerShell writes in the console's code page, which isn't UTF-8 on most
/// computers, so a name such as "Kablosuz Ağ" would arrive garbled; escaped
/// as JSON allows, it arrives whole whatever the code page.
pub const POWERSHELL_JSON: &str = r"function Out-Ascii($o) { [regex]::Replace((ConvertTo-Json -InputObject $o -Compress), '[^\x00-\x7F]', { param($m) '\u{0:x4}' -f [int][char]$m.Value }) }
";

/// Windows PowerShell running `script`. The script is the only thing on
/// the command line: Values go in through the environment (`$env:NAME`),
/// never spliced into the script, so nothing in them is read as code.
pub fn powershell(script: &str) -> Command {
    let mut command = command(system_tool("powershell.exe"));
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    command
}

/// What a tool left behind.
#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    /// What the tool printed. Bytes that aren't UTF-8, as tools on Windows
    /// write in other languages, are replaced rather than refused.
    pub fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

/// A tool that runs, with its output being collected.
#[derive(Debug)]
pub struct Running {
    child: Child,
    stdout: Receiver<Vec<u8>>,
    stderr: Receiver<Vec<u8>>,
}

/// Starts `command` with its output collected, and `stdin` as its input.
pub fn start(command: &mut Command, stdin: Stdio) -> io::Result<Running> {
    command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = spawn(command)?;
    let stdout = collect(child.stdout.take());
    let stderr = collect(child.stderr.take());
    Ok(Running {
        child,
        stdout,
        stderr,
    })
}

/// Starts `command`. A program that was just written can be busy for a
/// moment, while another thread of this process starts one of its own and
/// still holds the file open; that passes, so it is tried again.
fn spawn(command: &mut Command) -> io::Result<Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                tries += 1;
                thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

/// Reads `pipe` to its end on a thread of its own, so a tool that prints
/// more than a pipe holds never waits for a reader.
fn collect(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        let reader = thread::Builder::new().spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = sender.send(bytes);
        });
        // Without a thread the output is lost, not the run.
        drop(reader);
    }
    receiver
}

impl Running {
    /// The tool's input, when it was started with a pipe for one.
    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }

    /// Waits for the tool to end. After `timeout`, or once `cancel` is set,
    /// the tool is stopped and an error comes back: of kind `TimedOut` or
    /// `Interrupted`.
    pub fn finish(
        mut self,
        timeout: Option<Duration>,
        cancel: Option<&AtomicBool>,
    ) -> io::Result<Output> {
        let started = Instant::now();
        // Short tools are back at once; long ones aren't asked too often.
        let mut pause = Duration::from_millis(1);
        let status = loop {
            if let Some(status) = self.child.try_wait()? {
                break status;
            }
            let ended = if cancel.is_some_and(|cancel| cancel.load(Ordering::SeqCst)) {
                Some(io::Error::new(io::ErrorKind::Interrupted, "canceled"))
            } else if timeout.is_some_and(|timeout| started.elapsed() >= timeout) {
                Some(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the tool didn't answer in time",
                ))
            } else {
                None
            };
            if let Some(error) = ended {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return Err(error);
            }
            thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(50));
        };
        Ok(Output {
            status,
            stdout: self.stdout.recv_timeout(OUTPUT_WAIT).unwrap_or_default(),
            stderr: self.stderr.recv_timeout(OUTPUT_WAIT).unwrap_or_default(),
        })
    }
}

/// Runs `command` to its end with no input, and returns what it printed.
/// After `timeout` the tool is stopped and an error of kind `TimedOut`
/// comes back.
pub fn run(command: &mut Command, timeout: Duration) -> io::Result<Output> {
    start(command, Stdio::null())?.finish(Some(timeout), None)
}

/// [`run`] for a tool that waits for a person, such as a password dialog:
/// no time limit.
pub fn run_unhurried(command: &mut Command) -> io::Result<Output> {
    start(command, Stdio::null())?.finish(None, None)
}

/// Whether `pid` is a running program whose command line names `name`, so
/// a process id the system has given to another program is never touched.
pub fn is_running_as(pid: u32, name: &str) -> bool {
    let mut command = if cfg!(windows) {
        let mut command = command(system_tool("tasklist.exe"));
        command.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]);
        command
    } else {
        let mut command = command("ps");
        command.args(["-p", &pid.to_string(), "-o", "command="]);
        command
    };
    run(&mut command, TOOL_TIMEOUT).is_ok_and(|output| {
        output
            .stdout_text()
            .to_lowercase()
            .contains(&name.to_lowercase())
    })
}

/// Stops the program `pid` if it still is a `name`. `Ok` when it is gone,
/// or was never there.
pub fn stop_pid(pid: u32, name: &str) -> Result<(), String> {
    if !is_running_as(pid, name) {
        return Ok(());
    }
    let mut command = if cfg!(windows) {
        let mut command = command(system_tool("taskkill.exe"));
        command.args(["/PID", &pid.to_string(), "/F"]);
        command
    } else {
        let mut command = command("kill");
        command.arg(pid.to_string());
        command
    };
    let stopped = run(&mut command, TOOL_TIMEOUT).is_ok_and(|output| output.status.success());
    if !stopped && is_running_as(pid, name) {
        return Err(format!("{name} didn't stop"));
    }
    Ok(())
}

/// Stops a program this process started and waits until it is gone, so it
/// leaves nothing behind in the process table and its port is free again.
/// It is asked to end first, so it can stop what it started itself; one
/// that doesn't is stopped by force.
pub fn stop_child(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    if cfg!(unix) {
        let mut ask = command("kill");
        ask.arg(child.id().to_string());
        let _ = run(&mut ask, TOOL_TIMEOUT);
        let started = Instant::now();
        while started.elapsed() < END_WAIT {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Refuses a host that a tool would read as one of its options, or that
/// isn't one word: It is passed to `ping` and the like as an argument.
pub fn host_argument(host: &str) -> Result<&str, String> {
    let host = host.trim();
    if host.is_empty()
        || host.starts_with('-')
        || host.starts_with('/')
        || host
            .chars()
            .any(|char| char.is_whitespace() || char.is_control())
    {
        return Err(format!("`{host}` isn't a host name or address"));
    }
    Ok(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_that_reads_as_an_option_is_refused() {
        assert_eq!(host_argument(" example.com "), Ok("example.com"));
        assert_eq!(
            host_argument("2606:4700:4700::1111"),
            Ok("2606:4700:4700::1111")
        );
        for bad in ["-f", "--help", "/?", "", "a b", "a\nb"] {
            assert!(host_argument(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn tools_keep_their_names_off_windows() {
        if !cfg!(windows) {
            assert_eq!(system_tool("ping.exe"), PathBuf::from("ping.exe"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_run_returns_what_the_tool_printed() {
        let output = run(
            command("sh").args(["-c", "printf out; printf err >&2; exit 3"]),
            TOOL_TIMEOUT,
        )
        .unwrap();
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout_text(), "out");
        assert_eq!(output.stderr_text(), "err");
    }

    #[cfg(unix)]
    #[test]
    fn a_tool_that_hangs_is_stopped_after_its_time() {
        let started = Instant::now();
        let error = run(command("sleep").arg("30"), Duration::from_millis(200)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn a_canceled_tool_is_stopped_at_once() {
        let cancel = AtomicBool::new(false);
        let running = start(command("sleep").arg("30"), Stdio::null()).unwrap();
        let started = Instant::now();
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::SeqCst);
            });
            let error = running.finish(None, Some(&cancel)).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        });
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn a_stopped_child_is_gone_and_other_programs_are_left_alone() {
        let mut child = command("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        assert!(is_running_as(pid, "sleep"));
        // Not what it is taken for: never touched.
        stop_pid(pid, "usque").unwrap();
        assert!(is_running_as(pid, "sleep"));

        stop_child(&mut child);
        assert!(matches!(child.try_wait(), Ok(Some(_))));
        assert!(!is_running_as(pid, "sleep"));
        stop_pid(pid, "sleep").unwrap();
    }
}
