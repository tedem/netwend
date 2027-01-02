//! Entries that Windows runs once, at the current user's next login, and then
//! drops (the `RunOnce` registry key). Netwend leaves one while this
//! computer's proxy settings point at it: Windows ends programs at a shutdown
//! without letting them put anything back.

use std::io;
use std::path::{Path, PathBuf};

use crate::process;

const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";

pub struct RunOnce {
    /// `reg.exe`, which writes the entry.
    reg: PathBuf,
    name: String,
    command: String,
}

impl RunOnce {
    /// The entry `name` that runs this program with `args`, on Windows.
    pub fn for_this_program(name: &str, args: &[&str]) -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let system = std::env::var_os("SystemRoot")?;
        let reg = Path::new(&system).join("System32").join("reg.exe");
        let program = std::env::current_exe().ok()?;
        Some(RunOnce::with(reg, name, &program, args))
    }

    /// With another program in place of `reg.exe`, for tests.
    pub fn with(reg: PathBuf, name: &str, program: &Path, args: &[&str]) -> Self {
        let mut command = quoted(&program.display().to_string());
        for arg in args {
            command.push(' ');
            if arg.contains(' ') {
                command.push_str(&quoted(arg));
            } else {
                command.push_str(arg);
            }
        }
        RunOnce {
            reg,
            name: name.to_owned(),
            command,
        }
    }

    /// Where the entry is, for messages.
    pub fn place(&self) -> String {
        format!(r"{KEY}\{}", self.name)
    }

    pub fn install(&self) -> io::Result<()> {
        let entry = ["add", KEY, "/v", &self.name];
        let value = ["/t", "REG_SZ", "/d", &self.command, "/f"];
        if self.run(&[&entry[..], &value[..]].concat())? {
            Ok(())
        } else {
            Err(io::Error::other("Windows refused the login item"))
        }
    }

    /// Takes the entry away; none there is no error.
    pub fn remove(&self) -> io::Result<()> {
        // `reg` fails alike for no entry and for one it can't delete, so
        // what counts is whether the entry is still there.
        self.run(&["delete", KEY, "/v", &self.name, "/f"])?;
        if self.run(&["query", KEY, "/v", &self.name])? {
            return Err(io::Error::other("Windows kept the login item"));
        }
        Ok(())
    }

    /// Runs `reg` out of sight, and returns whether it succeeded.
    fn run(&self, args: &[&str]) -> io::Result<bool> {
        let output = process::command(&self.reg).args(args).output()?;
        Ok(output.status.success())
    }
}

/// `text` as one word of a Windows command line. A path can't hold a quote,
/// and one that ends in a backslash would take the closing quote with it.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.trim_end_matches('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_a_space_stays_one_word() {
        let entry = RunOnce::with(
            "reg".into(),
            "Name",
            Path::new(r"C:\Program Files\netwend.exe"),
            &["--data-dir", r"D:\My data\", "put-back"],
        );
        assert_eq!(
            entry.command,
            r#""C:\Program Files\netwend.exe" --data-dir "D:\My data" put-back"#
        );
    }
}
