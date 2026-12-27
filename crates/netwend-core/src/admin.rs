//! Asking macOS for an administrator: its own password dialog, through
//! `osascript`, runs one shell line with administrator rights. Netwend
//! never sees the password.

use std::path::Path;

/// Why a line didn't run as an administrator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AdminError {
    /// The person closed the dialog.
    Canceled,
    /// The dialog couldn't be shown, or the line failed; with the reason.
    Failed(String),
}

/// Quotes `text` as one word of a shell line.
pub(crate) fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Escapes `text` for the inside of an AppleScript string.
pub(crate) fn applescript_escape(text: &str) -> String {
    text.replace('\\', r"\\").replace('"', "\\\"")
}

/// One shell line running every command in order; a failure stops the line.
pub(crate) fn shell_line<S: AsRef<str>>(commands: &[Vec<S>]) -> String {
    commands
        .iter()
        .map(|command| {
            command
                .iter()
                .map(|word| shell_quote(word.as_ref()))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" && ")
}

/// Runs `line` in a shell with administrator rights, after macOS has asked
/// for a password under `prompt`. Waits for the person as long as it takes.
pub(crate) fn run_as_admin(osascript: &Path, line: &str, prompt: &str) -> Result<(), AdminError> {
    let script = format!(
        "do shell script \"{}\" with prompt \"{}\" with administrator privileges",
        applescript_escape(line),
        applescript_escape(prompt)
    );
    let output =
        crate::process::run_unhurried(crate::process::command(osascript).args(["-e", &script]))
            .map_err(|error| AdminError::Failed(format!("can't ask for permission: {error}")))?;
    if output.status.success() {
        return Ok(());
    }
    let message = output.stderr_text();
    // AppleScript's number for "the user canceled".
    Err(if message.contains("-128") {
        AdminError::Canceled
    } else {
        AdminError::Failed(message.trim().to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_survives_odd_names() {
        assert_eq!(shell_quote("Joe's Wi-Fi"), r"'Joe'\''s Wi-Fi'");
        assert_eq!(applescript_escape(r#"a "b" \c"#), r#"a \"b\" \\c"#);
        assert_eq!(
            shell_line(&[vec!["a", "b c"], vec!["d"]]),
            "'a' 'b c' && 'd'"
        );
    }
}
