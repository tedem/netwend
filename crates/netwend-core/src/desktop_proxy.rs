//! The proxy settings of a Linux desktop.
//!
//! Linux has no one place for them. GNOME keeps its own in GSettings, where
//! Cinnamon, Budgie, and others look too, and so do browsers outside KDE.
//! KDE Plasma keeps its own in `kioslaverc`. Netwend changes each that this
//! computer has: On Plasma, some apps follow the one and some the other.
//!
//! The settings belong to the user, so no administrator is needed, and they
//! hold for every network. An app that follows neither, as most programs in
//! a terminal don't, stays outside.

use std::ffi::OsStr;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::process::{self, TOOL_TIMEOUT};

const GNOME: &str = "org.gnome.system.proxy";
const GNOME_WEB: &str = "org.gnome.system.proxy.http";
const GNOME_SECURE: &str = "org.gnome.system.proxy.https";

const KDE_FILE: &str = "kioslaverc";
const KDE_GROUP: &str = "Proxy Settings";
/// What `kreadconfig` is told to print for a setting that isn't there.
const KDE_UNSET: &str = "netwend-unset";

/// KDE's `ProxyType`: none, by hand, from a file, and looked for on the
/// network.
const KDE_NONE: &str = "0";
const KDE_MANUAL: &str = "1";
const KDE_AUTOMATIC: [&str; 2] = ["2", "3"];

/// One setting, by where it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "store", rename_all = "lowercase")]
pub(crate) enum Setting {
    Gnome { schema: String, key: String },
    Kde { key: String },
}

/// A setting and its value, as the desktop's own tool prints it. `None` is a
/// KDE setting that wasn't there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Saved {
    #[serde(flatten)]
    pub(crate) setting: Setting,
    pub(crate) value: Option<String>,
}

fn gnome(schema: &str, key: &str, value: &str) -> Saved {
    Saved {
        setting: Setting::Gnome {
            schema: schema.to_owned(),
            key: key.to_owned(),
        },
        value: Some(value.to_owned()),
    }
}

fn kde(key: &str, value: &str) -> Saved {
    Saved {
        setting: Setting::Kde {
            key: key.to_owned(),
        },
        value: Some(value.to_owned()),
    }
}

/// KDE's tools: one reads a setting, the other writes it.
#[derive(Debug, Clone)]
struct KdeTools {
    read: PathBuf,
    write: PathBuf,
}

/// The tools that read and change the settings of this computer's desktops.
#[derive(Debug, Clone)]
pub(crate) struct DesktopProxy {
    gsettings: Option<PathBuf>,
    kde: Option<KdeTools>,
    /// Whether this session is KDE Plasma's.
    plasma: bool,
    /// Tells KDE's running apps that the settings changed.
    dbus_send: Option<PathBuf>,
}

impl DesktopProxy {
    /// The tools of this computer. KDE's settings are changed only on Plasma:
    /// Elsewhere its tools come along with a single KDE app, and nothing
    /// follows them. They go back from any desktop, since the next session
    /// may be another one's.
    pub(crate) fn system() -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Self::find(&path, &desktop)
    }

    fn find(path: &OsStr, desktop: &str) -> Self {
        let tool = |name: &str| {
            std::env::split_paths(path)
                .filter(|folder| folder.is_absolute())
                .map(|folder| folder.join(name))
                .find(|file| file.is_file())
        };
        DesktopProxy {
            gsettings: tool("gsettings"),
            kde: ["6", "5"].into_iter().find_map(|major| {
                Some(KdeTools {
                    read: tool(&format!("kreadconfig{major}"))?,
                    write: tool(&format!("kwriteconfig{major}"))?,
                })
            }),
            plasma: desktop
                .split(':')
                .any(|name| name.eq_ignore_ascii_case("kde")),
            dbus_send: tool("dbus-send"),
        }
    }

    /// What the settings have to be for `proxy` to carry the web, for each
    /// desktop this computer has. The one that turns the proxy on comes last,
    /// so nothing follows an address that is only half there.
    pub(crate) fn wanted(&self, proxy: SocketAddr) -> Result<Vec<Saved>, String> {
        let host = format!("'{}'", proxy.ip());
        let port = proxy.port().to_string();
        let mut wanted = Vec::new();
        if let Some(mode) = self.gnome_mode() {
            if mode == "'auto'" {
                return Err(automatic());
            }
            wanted.extend([
                gnome(GNOME_WEB, "host", &host),
                gnome(GNOME_WEB, "port", &port),
                // A name and password meant for the user's own proxy.
                gnome(GNOME_WEB, "use-authentication", "false"),
                gnome(GNOME_SECURE, "host", &host),
                gnome(GNOME_SECURE, "port", &port),
                gnome(GNOME, "mode", "'manual'"),
            ]);
        }
        if self.plasma && self.kde.is_some() {
            let kind = self.read(&kde("ProxyType", "").setting)?;
            if kind.is_some_and(|kind| KDE_AUTOMATIC.contains(&kind.as_str())) {
                return Err(automatic());
            }
            let server = format!("http://{} {port}", proxy.ip());
            wanted.extend([
                kde("httpProxy", &server),
                kde("httpsProxy", &server),
                kde("ProxyType", KDE_MANUAL),
            ]);
        }
        if wanted.is_empty() {
            return Err("Netwend can't change the proxy settings of this desktop: It knows those of GNOME, KDE Plasma, and desktops that share GNOME's".into());
        }
        Ok(wanted)
    }

    /// Whether this computer still has the tool that keeps `setting`. One
    /// that is gone, with its desktop, has nothing to put back.
    pub(crate) fn has(&self, setting: &Setting) -> bool {
        match setting {
            Setting::Gnome { .. } => self.gnome_mode().is_some(),
            Setting::Kde { .. } => self.kde.is_some(),
        }
    }

    /// Writes each setting, tells the desktop, and reads each back.
    pub(crate) fn write(&self, settings: &[Saved]) -> Result<(), String> {
        let mut failure = None;
        for saved in settings {
            if let Err(error) = self.write_one(saved) {
                failure.get_or_insert(error);
            }
        }
        if settings
            .iter()
            .any(|saved| matches!(saved.setting, Setting::Kde { .. }))
        {
            self.tell_kde();
        }
        // What counts is what is there now: `gsettings` says nothing when it
        // couldn't keep a change.
        if settings.iter().all(|saved| self.holds(saved)) {
            return Ok(());
        }
        Err(failure.unwrap_or_else(|| "this computer's proxy settings didn't change".into()))
    }

    /// Whether the setting has the value `saved` names.
    pub(crate) fn holds(&self, saved: &Saved) -> bool {
        self.read(&saved.setting)
            .is_ok_and(|found| found == saved.value)
    }

    pub(crate) fn read(&self, setting: &Setting) -> Result<Option<String>, String> {
        let output = match setting {
            Setting::Gnome { schema, key } => {
                let mut command = process::command(self.gsettings()?);
                command.args(["get", schema, key]);
                succeed(&mut command)?
            }
            Setting::Kde { key } => {
                let mut command = process::command(&self.kde()?.read);
                command
                    .args(["--file", KDE_FILE, "--group", KDE_GROUP, "--key", key])
                    .args(["--default", KDE_UNSET]);
                succeed(&mut command)?
            }
        };
        let value = output.trim_end_matches(['\r', '\n']);
        Ok((value != KDE_UNSET).then(|| value.to_owned()))
    }

    fn write_one(&self, saved: &Saved) -> Result<(), String> {
        let mut command = match &saved.setting {
            Setting::Gnome { schema, key } => {
                let mut command = process::command(self.gsettings()?);
                let value = saved.value.as_deref().unwrap_or_default();
                command.args(["set", schema, key, value]);
                command
            }
            Setting::Kde { key } => {
                let mut command = process::command(&self.kde()?.write);
                command.args(["--file", KDE_FILE, "--group", KDE_GROUP, "--key", key]);
                match &saved.value {
                    Some(value) => command.arg(value),
                    // Older versions want a value even here.
                    None => command.args(["--delete", ""]),
                };
                command
            }
        };
        succeed(&mut command).map(drop)
    }

    /// What turns off a proxy at `host` that is on, for each desktop: for a
    /// record of what was there before that can't be read.
    pub(crate) fn turned_off(&self, host: &str) -> Vec<Saved> {
        let mut off = Vec::new();
        if self.gnome_mode().as_deref() == Some("'manual'")
            && self.holds(&gnome(GNOME_WEB, "host", &format!("'{host}'")))
        {
            off.push(gnome(GNOME, "mode", "'none'"));
        }
        if self.kde.is_some()
            && self.holds(&kde("ProxyType", KDE_MANUAL))
            && self
                .read(&kde("httpProxy", "").setting)
                .is_ok_and(|server| {
                    server.is_some_and(|server| server.starts_with(&format!("http://{host} ")))
                })
        {
            off.push(kde("ProxyType", KDE_NONE));
        }
        off
    }

    /// GNOME's proxy mode, or `None` where its settings aren't installed.
    fn gnome_mode(&self) -> Option<String> {
        self.gsettings.as_ref()?;
        self.read(&gnome(GNOME, "mode", "").setting).ok().flatten()
    }

    /// Running KDE apps read the settings again when told. One that doesn't
    /// hear it follows them from its next start.
    fn tell_kde(&self) {
        if let Some(dbus_send) = &self.dbus_send {
            let mut command = process::command(dbus_send);
            command.args([
                "--type=signal",
                "/KIO/Scheduler",
                "org.kde.KIO.Scheduler.reparseSlaveConfiguration",
                "string:",
            ]);
            let _ = process::run(&mut command, TOOL_TIMEOUT);
        }
    }

    fn gsettings(&self) -> Result<&Path, String> {
        self.gsettings
            .as_deref()
            .ok_or_else(|| "this computer has no `gsettings`".to_owned())
    }

    fn kde(&self) -> Result<&KdeTools, String> {
        self.kde
            .as_ref()
            .ok_or_else(|| "KDE's settings can't be changed here".to_owned())
    }
}

/// Apps ask a configuration file first, so Netwend's proxy would be passed
/// over. The file is the user's own setting, and theirs to turn off.
fn automatic() -> String {
    "this computer uses an automatic proxy configuration, which comes before Netwend's proxy. Turn it off in the system's proxy settings to use this route".into()
}

/// Runs `command` and returns what it printed; an error when it failed.
fn succeed(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = process::run(command, TOOL_TIMEOUT)
        .map_err(|error| format!("can't run {program}: {error}"))?;
    if output.status.success() {
        Ok(output.stdout_text())
    } else {
        Err(format!("{program}: {}", output.stderr_text().trim()))
    }
}

// The tools are shell scripts here, so these run on Unix only.
#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    /// Stand-ins for the tools of GNOME, KDE, or both. Each setting is a file
    /// in `state`; `refuse` there makes every write do nothing, as
    /// `gsettings` does without a session.
    pub(crate) fn tools(dir: &Path, has_gnome: bool, has_kde: bool) -> DesktopProxy {
        use std::os::unix::fs::PermissionsExt;
        let state = dir.join("state");
        let bin = dir.join("bin");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&bin).unwrap();
        let script = |name: &str, body: &str| {
            let file = bin.join(name);
            let text = format!("#!/bin/sh\ns='{}'\n{body}\n", state.display());
            fs::write(&file, text).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        };
        if has_gnome {
            for (key, value) in [
                ("org.gnome.system.proxy.mode", "'none'"),
                ("org.gnome.system.proxy.http.host", "''"),
                ("org.gnome.system.proxy.http.port", "0"),
                ("org.gnome.system.proxy.http.use-authentication", "false"),
                ("org.gnome.system.proxy.https.host", "''"),
                ("org.gnome.system.proxy.https.port", "0"),
            ] {
                fs::write(state.join(key), format!("{value}\n")).unwrap();
            }
            script(
                "gsettings",
                r#"f="$s/$2.$3"
[ -e "$f" ] || { echo "No such schema" >&2; exit 1; }
case "$1" in
  get) cat "$f" ;;
  set) [ -e "$s/refuse" ] || printf '%s\n' "$4" > "$f" ;;
esac"#,
            );
        }
        if has_kde {
            script(
                "kreadconfig6",
                r#"if [ -e "$s/kde.$6" ]; then cat "$s/kde.$6"; else echo "$8"; fi"#,
            );
            script(
                "kwriteconfig6",
                r#"[ -e "$s/refuse" ] && exit 0
if [ "$7" = --delete ]; then rm -f "$s/kde.$6"; else printf '%s\n' "$7" > "$s/kde.$6"; fi"#,
            );
            script("dbus-send", r#"echo "$@" >> "$s/told""#);
        }
        DesktopProxy::find(
            bin.as_os_str(),
            if has_kde { "KDE" } else { "ubuntu:GNOME" },
        )
    }

    pub(crate) fn state(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join("state").join(name))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    #[test]
    fn kde_settings_are_changed_only_on_plasma_and_go_back_from_anywhere() {
        let dir = tempfile::tempdir().unwrap();
        tools(dir.path(), true, true);
        let bin = dir.path().join("bin");
        let kde_wanted = |desktop: &str| {
            let desktop = DesktopProxy::find(bin.as_os_str(), desktop);
            assert!(desktop.has(&kde("ProxyType", "").setting));
            desktop
                .wanted("127.0.0.1:41234".parse().unwrap())
                .unwrap()
                .iter()
                .any(|saved| matches!(saved.setting, Setting::Kde { .. }))
        };
        assert!(kde_wanted("KDE"));
        assert!(kde_wanted("kde:other"));
        for other in ["ubuntu:GNOME", "X-Cinnamon", ""] {
            assert!(!kde_wanted(other), "{other}");
        }
    }

    #[test]
    fn plasma_gets_both_settings() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = tools(dir.path(), true, true);
        let wanted = desktop.wanted("127.0.0.1:41234".parse().unwrap()).unwrap();
        desktop.write(&wanted).unwrap();
        assert_eq!(state(dir.path(), "org.gnome.system.proxy.mode"), "'manual'");
        assert_eq!(
            state(dir.path(), "org.gnome.system.proxy.https.host"),
            "'127.0.0.1'"
        );
        assert_eq!(state(dir.path(), "kde.ProxyType"), "1");
        assert_eq!(
            state(dir.path(), "kde.httpsProxy"),
            "http://127.0.0.1 41234"
        );
        assert!(state(dir.path(), "told").contains("reparseSlaveConfiguration"));
    }

    #[test]
    fn a_desktop_without_either_is_told_so() {
        let dir = tempfile::tempdir().unwrap();
        let error = tools(dir.path(), false, false)
            .wanted("127.0.0.1:41234".parse().unwrap())
            .unwrap_err();
        assert!(error.contains("GNOME, KDE Plasma"), "{error}");
    }
}
