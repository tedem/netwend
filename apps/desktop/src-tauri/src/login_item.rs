//! A login item that puts the proxy settings back after a shutdown.
//!
//! macOS counts an app as gone once it agrees to quit, and goes on shutting
//! down. Netwend puts the proxy settings back only after that, so a shutdown
//! can cut it off halfway: The settings then still point at Netwend's proxy
//! or Netwend Tunnel when the computer starts again, and nothing that follows
//! them connects until Netwend opens. This login item opens Netwend with
//! `--restore` at each login, which puts back what is left, without a window,
//! and does nothing when nothing is.
//!
//! Windows ends Netwend at a shutdown without letting it put anything back.
//! There the same is done with a `RunOnce` entry of the current user, which
//! Windows runs at the next login and then drops, so each start of a
//! route that uses the proxy settings adds it again.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Asks Netwend to put back what a stop left behind, and to quit.
pub const RESTORE: &str = "--restore";

/// Asks Netwend to put back everything, even what still runs, and to quit.
/// The Windows uninstaller passes it (`windows/hooks.nsh`).
pub const UNDO: &str = "--undo";

/// The login item's name for launchd.
const LABEL: &str = "com.netwend.desktop.restore";

/// Where Windows keeps what runs once at the current user's next login, and
/// the name of Netwend's entry there.
const RUN_ONCE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
const RUN_ONCE_NAME: &str = "NetwendRestore";

enum Place {
    /// The launchd agent, in `~/Library/LaunchAgents`.
    Agent(PathBuf),
    /// The `RunOnce` entry, written with this `reg.exe`.
    RunOnce(PathBuf),
}

pub struct LoginItem {
    place: Place,
    /// The Netwend that runs at login.
    program: PathBuf,
}

impl LoginItem {
    /// The login item of this copy of Netwend, on macOS and Windows.
    pub fn for_this_app() -> Option<Self> {
        if cfg!(windows) {
            let system = std::env::var_os("SystemRoot")?;
            return Some(LoginItem::run_once(
                Path::new(&system).join("System32").join("reg.exe"),
                std::env::current_exe().ok()?,
            ));
        }
        if !cfg!(target_os = "macos") {
            return None;
        }
        let home = directories::BaseDirs::new()?.home_dir().to_owned();
        let program = std::env::current_exe().ok()?;
        // A login item for a path that is gone at the next login would
        // restore nothing, and say nothing.
        if translocated(&program) {
            return None;
        }
        Some(LoginItem::at(&home.join("Library/LaunchAgents"), program))
    }

    pub fn at(agents: &Path, program: PathBuf) -> Self {
        LoginItem {
            place: Place::Agent(agents.join(format!("{LABEL}.plist"))),
            program,
        }
    }

    fn run_once(reg: PathBuf, program: PathBuf) -> Self {
        LoginItem {
            place: Place::RunOnce(reg),
            program,
        }
    }

    /// Whether the system drops the item after one login, so that each
    /// start of a route that uses the proxy settings adds it again and a clean
    /// stop can take it away. The macOS agent stays instead: macOS tells the user about a new
    /// login item each time one is added.
    pub fn runs_once(&self) -> bool {
        matches!(self.place, Place::RunOnce(_))
    }

    /// Where the login item is, for messages.
    pub fn place(&self) -> String {
        match &self.place {
            Place::Agent(file) => file.display().to_string(),
            Place::RunOnce(_) => format!(r"{RUN_ONCE}\{RUN_ONCE_NAME}"),
        }
    }

    /// Writes the login item, or points it at this copy of Netwend when the
    /// app has moved. One that is right already is left as it is, so macOS
    /// tells about a new login item only once.
    pub fn install(&self) -> io::Result<()> {
        let file = match &self.place {
            Place::Agent(file) => file,
            Place::RunOnce(reg) => {
                let command = format!("\"{}\" {RESTORE}", self.program.display());
                let entry = ["add", RUN_ONCE, "/v", RUN_ONCE_NAME];
                let value = ["/t", "REG_SZ", "/d", &command, "/f"];
                return if run(reg, &[&entry[..], &value[..]].concat())? {
                    Ok(())
                } else {
                    Err(io::Error::other("Windows refused the login item"))
                };
            }
        };
        let text = self.contents()?;
        if fs::read(file).is_ok_and(|found| found == text) {
            return Ok(());
        }
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, text)
    }

    /// Takes the login item away; none there is no error.
    pub fn remove(&self) -> io::Result<()> {
        match &self.place {
            Place::Agent(file) => match fs::remove_file(file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            },
            // `reg` fails alike for no entry and for one it can't delete, so
            // what counts is whether the entry is still there.
            Place::RunOnce(reg) => {
                run(reg, &["delete", RUN_ONCE, "/v", RUN_ONCE_NAME, "/f"])?;
                if run(reg, &["query", RUN_ONCE, "/v", RUN_ONCE_NAME])? {
                    return Err(io::Error::other("Windows kept the login item"));
                }
                Ok(())
            }
        }
    }

    fn contents(&self) -> io::Result<Vec<u8>> {
        let mut agent = plist::Dictionary::new();
        agent.insert("Label".into(), LABEL.into());
        agent.insert(
            "ProgramArguments".into(),
            plist::Value::Array(vec![
                self.program.display().to_string().into(),
                RESTORE.into(),
            ]),
        );
        agent.insert("RunAtLoad".into(), true.into());
        // Once at login; a Netwend that ends isn't opened again.
        agent.insert("KeepAlive".into(), false.into());
        agent.insert("ProcessType".into(), "Background".into());
        let mut text = Vec::new();
        plist::Value::Dictionary(agent)
            .to_writer_xml(&mut text)
            .map_err(io::Error::other)?;
        Ok(text)
    }
}

/// Whether macOS runs the app at `program` from a copy it made for this
/// launch only: an app opened straight from its disk image or the Downloads
/// folder, before it was moved to Applications. The copy's path changes with
/// every launch.
fn translocated(program: &Path) -> bool {
    program
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
}

/// Runs `reg` out of sight, and returns whether it succeeded.
fn run(reg: &Path, args: &[&str]) -> io::Result<bool> {
    let output = netwend_core::process::command(reg).args(args).output()?;
    Ok(output.status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for `reg.exe` that keeps the entry's arguments, one a
    /// line, in a file.
    #[cfg(unix)]
    #[test]
    fn on_windows_the_next_login_restores_once() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let entry = dir.path().join("entry");
        let reg = dir.path().join("reg");
        fs::write(
            &reg,
            format!(
                "#!/bin/sh\ne='{}'\ncase \"$1\" in\n add) printf '%s\\n' \"$@\" > \"$e\" ;;\n delete) rm \"$e\" ;;\n query) [ -e \"$e\" ] ;;\nesac\n",
                entry.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&reg, fs::Permissions::from_mode(0o755)).unwrap();

        let item = LoginItem::run_once(reg, r"C:\Program Files\Netwend\netwend.exe".into());
        assert!(item.runs_once());
        item.remove().unwrap();
        item.install().unwrap();
        let written = fs::read_to_string(&entry).unwrap();
        assert!(
            written.contains("\n\"C:\\Program Files\\Netwend\\netwend.exe\" --restore\n"),
            "{written}"
        );
        assert!(written.contains("RunOnce\n/v\nNetwendRestore\n"));
        item.remove().unwrap();
        assert!(!entry.exists());
    }

    #[test]
    fn a_copy_macos_made_for_one_launch_gets_no_login_item() {
        assert!(translocated(Path::new(
            "/private/var/folders/ab/T/AppTranslocation/1F2E/d/Netwend.app/Contents/MacOS/netwend-desktop"
        )));
        assert!(!translocated(Path::new(
            "/Applications/Netwend.app/Contents/MacOS/netwend-desktop"
        )));
    }

    #[test]
    fn the_item_opens_this_netwend_to_restore_at_login() {
        let dir = tempfile::tempdir().unwrap();
        let agents = dir.path().join("LaunchAgents");
        let item = LoginItem::at(
            &agents,
            "/Applications/Netwend.app/Contents/MacOS/netwend-desktop".into(),
        );
        item.install().unwrap();

        let agent = plist::Value::from_file(item.place()).unwrap();
        let agent = agent.as_dictionary().unwrap();
        assert_eq!(agent["Label"].as_string(), Some(LABEL));
        let arguments: Vec<_> = agent["ProgramArguments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|argument| argument.as_string().unwrap())
            .collect();
        assert_eq!(
            arguments,
            [
                "/Applications/Netwend.app/Contents/MacOS/netwend-desktop",
                RESTORE
            ]
        );
        assert_eq!(agent["RunAtLoad"].as_boolean(), Some(true));
    }

    #[test]
    fn an_item_that_is_right_is_not_written_again() {
        let dir = tempfile::tempdir().unwrap();
        let item = LoginItem::at(dir.path(), "/Applications/Netwend.app/netwend".into());
        item.install().unwrap();
        let written = fs::metadata(item.place()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        item.install().unwrap();
        assert_eq!(
            fs::metadata(item.place()).unwrap().modified().unwrap(),
            written
        );

        // The app moved: The item follows it.
        let moved = LoginItem::at(
            dir.path(),
            "/Users/me/Applications/Netwend.app/netwend".into(),
        );
        moved.install().unwrap();
        assert!(
            fs::read_to_string(moved.place())
                .unwrap()
                .contains("/Users/me/Applications")
        );
    }

    #[test]
    fn removing_an_item_that_is_not_there_is_no_error() {
        let dir = tempfile::tempdir().unwrap();
        let item = LoginItem::at(dir.path(), "/netwend".into());
        item.remove().unwrap();
        item.install().unwrap();
        item.remove().unwrap();
        assert!(!Path::new(&item.place()).exists());
    }
}
