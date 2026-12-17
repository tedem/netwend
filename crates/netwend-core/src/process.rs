//! Starting other programs out of sight.
//!
//! Netwend runs command-line tools such as `ping`, `tracert`, `warp-cli` and
//! PowerShell to measure and change things. On Windows each would open a
//! console window of its own unless told not to.

use std::ffi::OsStr;
use std::process::Command;

/// Asks Windows to start a console program without a window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
