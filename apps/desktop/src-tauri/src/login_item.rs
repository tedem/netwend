//! A login item that puts the proxy settings back after a shutdown.
//!
//! macOS counts an app as gone once it agrees to quit, and goes on shutting
//! down. Netwend puts the proxy settings back only after that, so a shutdown
//! can cut it off halfway: the Proxy route's settings then still point at
//! Netwend Tunnel when the computer starts again, and nothing that follows
//! them connects until Netwend opens. This login item opens Netwend with
//! `--restore` at each login, which puts back what is left, without a window,
//! and does nothing when nothing is.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Asks Netwend to put back what a stop left behind, and to quit.
pub const RESTORE: &str = "--restore";

/// The login item's name for launchd.
const LABEL: &str = "com.netwend.desktop.restore";

pub struct LoginItem {
    /// The launchd agent, in `~/Library/LaunchAgents`.
    file: PathBuf,
    /// The Netwend that runs at login.
    program: PathBuf,
}

impl LoginItem {
    /// The login item of this copy of Netwend. Only macOS has one.
    pub fn for_this_app() -> Option<Self> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let home = directories::BaseDirs::new()?.home_dir().to_owned();
        Some(LoginItem::at(
            &home.join("Library/LaunchAgents"),
            std::env::current_exe().ok()?,
        ))
    }

    pub fn at(agents: &Path, program: PathBuf) -> Self {
        LoginItem {
            file: agents.join(format!("{LABEL}.plist")),
            program,
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Writes the login item, or points it at this copy of Netwend when the
    /// app has moved. One that is right already is left as it is, so macOS
    /// tells about a new login item only once.
    pub fn install(&self) -> io::Result<()> {
        let text = self.contents()?;
        if fs::read(&self.file).is_ok_and(|found| found == text) {
            return Ok(());
        }
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.file, text)
    }

    /// Takes the login item away; none there is no error.
    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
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
        // Once at login; a Netwend that ends is not opened again.
        agent.insert("KeepAlive".into(), false.into());
        agent.insert("ProcessType".into(), "Background".into());
        let mut text = Vec::new();
        plist::Value::Dictionary(agent)
            .to_writer_xml(&mut text)
            .map_err(io::Error::other)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_opens_this_netwend_to_restore_at_login() {
        let dir = tempfile::tempdir().unwrap();
        let agents = dir.path().join("LaunchAgents");
        let item = LoginItem::at(
            &agents,
            "/Applications/Netwend.app/Contents/MacOS/netwend-desktop".into(),
        );
        item.install().unwrap();

        let agent = plist::Value::from_file(item.file()).unwrap();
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
        let written = fs::metadata(item.file()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        item.install().unwrap();
        assert_eq!(
            fs::metadata(item.file()).unwrap().modified().unwrap(),
            written
        );

        // The app moved: the item follows it.
        let moved = LoginItem::at(
            dir.path(),
            "/Users/me/Applications/Netwend.app/netwend".into(),
        );
        moved.install().unwrap();
        assert!(
            fs::read_to_string(moved.file())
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
        assert!(!item.file().exists());
    }
}
