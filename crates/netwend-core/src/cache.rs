//! Clearing the operating system's network caches, so names and local
//! addresses are looked up afresh: after a DNS change, or when a site keeps
//! going to an old address.
//!
//! Nothing here needs undoing; the caches fill again on their own. On macOS
//! clearing needs an administrator, so macOS's own password dialog asks once
//! for everything chosen.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::admin::{self, AdminError, shell_quote};
use crate::process::{self, TOOL_TIMEOUT};
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cache {
    /// Names already looked up, and their addresses.
    Dns,
    /// The addresses of devices on the local network, such as the router (ARP).
    Neighbors,
}

impl Cache {
    pub const ALL: [Cache; 2] = [Cache::Dns, Cache::Neighbors];

    pub fn name(self) -> &'static str {
        match self {
            Cache::Dns => "DNS cache",
            Cache::Neighbors => "Local network (ARP) cache",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
}

impl Platform {
    pub fn current() -> Option<Platform> {
        if cfg!(target_os = "macos") {
            Some(Platform::MacOs)
        } else if cfg!(windows) {
            Some(Platform::Windows)
        } else {
            None
        }
    }
}

/// The programs that clear `caches`, in order.
pub fn commands(platform: Platform, caches: &[Cache]) -> Vec<Vec<&'static str>> {
    let mut list = Vec::new();
    for cache in Cache::ALL.iter().filter(|cache| caches.contains(cache)) {
        match (platform, cache) {
            (Platform::MacOs, Cache::Dns) => {
                list.push(vec!["/usr/bin/dscacheutil", "-flushcache"]);
                list.push(vec!["/usr/bin/killall", "-HUP", "mDNSResponder"]);
            }
            (Platform::MacOs, Cache::Neighbors) => list.push(vec!["/usr/sbin/arp", "-a", "-d"]),
            (Platform::Windows, Cache::Dns) => list.push(vec!["ipconfig", "/flushdns"]),
            (Platform::Windows, Cache::Neighbors) => {
                list.push(vec!["netsh", "interface", "ip", "delete", "arpcache"])
            }
        }
    }
    list
}

/// One shell line running every command, each output discarded; a failure
/// stops the line.
pub fn shell_line(commands: &[Vec<&str>]) -> String {
    commands
        .iter()
        .map(|command| {
            let words: Vec<String> = command.iter().map(|word| shell_quote(word)).collect();
            format!("{} >/dev/null", words.join(" "))
        })
        .collect::<Vec<_>>()
        .join(" && ")
}

pub struct Flusher {
    platform: Option<Platform>,
    /// macOS's way to ask for an administrator.
    osascript: PathBuf,
}

impl Default for Flusher {
    fn default() -> Self {
        Flusher {
            platform: Platform::current(),
            osascript: PathBuf::from("/usr/bin/osascript"),
        }
    }
}

impl Flusher {
    /// Uses another program in place of `osascript`, for tests.
    pub fn with_osascript(osascript: PathBuf) -> Self {
        Flusher {
            platform: Some(Platform::MacOs),
            osascript,
        }
    }

    /// Clears `caches`; returns the ones cleared.
    pub fn flush(&self, caches: &[Cache]) -> Result<Vec<Cache>> {
        let cleared: Vec<Cache> = Cache::ALL
            .into_iter()
            .filter(|cache| caches.contains(cache))
            .collect();
        if cleared.is_empty() {
            return Err(Error::InvalidConfig(
                "choose at least one cache to clear".into(),
            ));
        }
        let Some(platform) = self.platform else {
            return Err(Error::Unsupported(
                "clearing network caches is supported on macOS and Windows".into(),
            ));
        };
        let commands = commands(platform, &cleared);
        match platform {
            Platform::MacOs => self.flush_as_admin(&commands)?,
            Platform::Windows => {
                for command in &commands {
                    // Windows's own tools, by their full path.
                    let tool = process::system_tool(&format!("{}.exe", command[0]));
                    let output =
                        process::run(process::command(tool).args(&command[1..]), TOOL_TIMEOUT)
                            .map_err(|error| {
                                Error::Adapter(format!("can't run {}: {error}", command[0]))
                            })?;
                    if !output.status.success() {
                        return Err(Error::Adapter(windows_failure(command)));
                    }
                }
            }
        }
        Ok(cleared)
    }

    fn flush_as_admin(&self, commands: &[Vec<&str>]) -> Result<()> {
        admin::run_as_admin(
            &self.osascript,
            &shell_line(commands),
            "Netwend wants to clear this Mac's network caches.",
        )
        .map_err(|error| {
            Error::Adapter(match error {
                AdminError::Canceled => "Canceled; nothing was cleared".into(),
                AdminError::Failed(why) => format!("clearing caches failed: {why}"),
            })
        })
    }
}

/// Why a Windows command failed, as far as its kind tells: Only clearing
/// the local network cache needs an administrator.
fn windows_failure(command: &[&str]) -> String {
    if command.first() == Some(&"netsh") {
        format!(
            "{} failed; clearing the local network cache needs Netwend run as administrator",
            command.join(" ")
        )
    } else {
        format!("{} failed", command.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    use std::path::Path;

    // Fakes the system tool with a shell script, so it runs on Unix only.
    #[cfg(unix)]
    fn fake_osascript(dir: &Path, exit: i32, stderr: &str) -> PathBuf {
        let script = dir.join("osascript");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s' \"$2\" > \"{}/asked\"\necho '{stderr}' >&2\nexit {exit}\n",
                dir.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[test]
    fn macos_clears_dns_through_the_resolver_daemon() {
        let line = shell_line(&commands(Platform::MacOs, &[Cache::Dns]));
        assert_eq!(
            line,
            "'/usr/bin/dscacheutil' '-flushcache' >/dev/null && '/usr/bin/killall' '-HUP' 'mDNSResponder' >/dev/null"
        );
    }

    #[test]
    fn commands_follow_a_fixed_order_and_skip_repeats() {
        let list = commands(
            Platform::Windows,
            &[Cache::Neighbors, Cache::Dns, Cache::Dns],
        );
        assert_eq!(list[0], ["ipconfig", "/flushdns"]);
        assert_eq!(list[1], ["netsh", "interface", "ip", "delete", "arpcache"]);
        assert_eq!(list.len(), 2);
        // Only the one that needs an administrator says so.
        assert_eq!(windows_failure(&list[0]), "ipconfig /flushdns failed");
        assert!(windows_failure(&list[1]).contains("run as administrator"));
    }

    #[test]
    #[cfg(unix)]
    fn one_password_prompt_covers_every_cache() {
        let dir = tempfile::tempdir().unwrap();
        let flusher = Flusher::with_osascript(fake_osascript(dir.path(), 0, ""));
        let cleared = flusher.flush(&[Cache::Neighbors, Cache::Dns]).unwrap();
        assert_eq!(cleared, [Cache::Dns, Cache::Neighbors]);
        let asked = fs::read_to_string(dir.path().join("asked")).unwrap();
        assert!(asked.contains("mDNSResponder"));
        assert!(asked.contains("arp"));
        assert!(asked.ends_with("with administrator privileges"));
    }

    #[test]
    #[cfg(unix)]
    fn a_canceled_prompt_says_nothing_was_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let flusher = Flusher::with_osascript(fake_osascript(
            dir.path(),
            1,
            "execution error: User canceled. (-128)",
        ));
        let error = flusher.flush(&[Cache::Dns]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "network adapter failed: Canceled; nothing was cleared"
        );
    }

    #[test]
    #[cfg(unix)]
    fn nothing_chosen_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let flusher = Flusher::with_osascript(fake_osascript(dir.path(), 0, ""));
        assert!(flusher.flush(&[]).is_err());
        assert!(!dir.path().join("asked").exists());
    }
}
