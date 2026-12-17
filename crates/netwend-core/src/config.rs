use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::mode::Mode;
use crate::strategy::Strategy;
use crate::tunnel::TunnelSettings;

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_PROFILE: &str = "default";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub active_profile: String,
    #[serde(default)]
    pub proxy: ProxySettings,
    /// Where Netwend Tunnel goes out.
    #[serde(default, skip_serializing_if = "TunnelSettings::is_default")]
    pub tunnel: TunnelSettings,
    pub profiles: BTreeMap<String, Profile>,
}

/// How a global profile carries traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Route {
    /// Through Netwend's local proxy, with the profile's strategy applied.
    #[default]
    Direct,
    /// Not through Netwend at all: Cloudflare WARP carries all of this
    /// computer's traffic, UDP included, while the profile runs.
    Warp,
    /// Through Netwend Tunnel, which uses Cloudflare's WARP network without
    /// the WARP app: this computer's proxy settings point at it while the
    /// profile runs. Global mode only; TCP only.
    Tunnel,
}

impl Route {
    fn is_direct(&self) -> bool {
        *self == Route::Direct
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProxySettings {
    /// Where the local proxy listens. Must be a loopback address, so the
    /// proxy is never reachable from other machines.
    pub listen: SocketAddr,
}

impl Default for ProxySettings {
    fn default() -> Self {
        ProxySettings {
            listen: SocketAddr::from(([127, 0, 0, 1], 8480)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub strategy: Strategy,
    #[serde(default, skip_serializing_if = "Route::is_direct")]
    pub route: Route,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<AppRule>,
}

/// An application whose traffic the engine processes in application mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppRule {
    pub name: String,
    pub executable: PathBuf,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

/// The name of the built-in WARP profile.
pub const WARP_PROFILE: &str = "warp";

/// The name of the built-in profile that sends the whole internet through
/// Netwend Tunnel.
pub const TUNNEL_PROFILE: &str = "tunnel";

/// The built-in Netwend Tunnel profile.
pub fn tunnel_profile() -> Profile {
    Profile {
        mode: Mode::Global,
        route: Route::Tunnel,
        ..Profile::default()
    }
}

/// The built-in WARP profile.
pub fn warp_profile() -> Profile {
    Profile {
        mode: Mode::Global,
        route: Route::Warp,
        ..Profile::default()
    }
}

impl Default for Config {
    /// Three profiles: `default` in direct mode, which is active, so
    /// installing Netwend changes nothing until the user asks; `proxy`, the
    /// local proxy; and `warp`, which turns Cloudflare WARP on.
    fn default() -> Self {
        let proxy = Profile {
            mode: Mode::Global,
            ..Profile::default()
        };
        Config {
            schema_version: SCHEMA_VERSION,
            active_profile: DEFAULT_PROFILE.to_owned(),
            proxy: ProxySettings::default(),
            tunnel: TunnelSettings::default(),
            profiles: BTreeMap::from([
                (DEFAULT_PROFILE.to_owned(), Profile::default()),
                ("proxy".to_owned(), proxy),
                (WARP_PROFILE.to_owned(), warp_profile()),
                (TUNNEL_PROFILE.to_owned(), tunnel_profile()),
            ]),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let config: Config = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    /// Loads the config at `path`, or the default config if the file does not
    /// exist yet.
    pub fn load_or_default(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Config::parse(&text),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(source) => Err(Error::Io {
                path: path.to_owned(),
                source,
            }),
        }
    }

    /// Validates and writes the config. The file is replaced atomically, so a
    /// crash mid-write leaves the previous config in place.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let text = toml::to_string_pretty(self)?;
        write_atomic(path, text.as_bytes())
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::UnsupportedSchema {
                found: self.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        if !self.proxy.listen.ip().is_loopback() {
            return Err(Error::InvalidConfig(format!(
                "proxy.listen is {}, which other machines could reach; use a loopback address such as 127.0.0.1",
                self.proxy.listen
            )));
        }
        self.tunnel.validate().map_err(Error::InvalidConfig)?;
        if !self.profiles.contains_key(&self.active_profile) {
            return Err(Error::InvalidConfig(format!(
                "active profile `{}` is not defined",
                self.active_profile
            )));
        }
        for (name, profile) in &self.profiles {
            if name.trim().is_empty() {
                return Err(Error::InvalidConfig("a profile has an empty name".into()));
            }
            profile
                .validate()
                .map_err(|reason| Error::InvalidConfig(format!("profile `{name}`: {reason}")))?;
        }
        Ok(())
    }

    pub fn profile(&self, name: &str) -> Result<&Profile> {
        self.profiles
            .get(name)
            .ok_or_else(|| Error::UnknownProfile(name.to_owned()))
    }
}

impl Profile {
    fn validate(&self) -> std::result::Result<(), String> {
        let mut seen = BTreeSet::new();
        for app in &self.apps {
            if app.name.trim().is_empty() {
                return Err("an app has an empty name".into());
            }
            if app.executable.as_os_str().is_empty() {
                return Err(format!("app `{}` has no executable path", app.name));
            }
            if !seen.insert(app.name.as_str()) {
                return Err(format!("app `{}` is listed twice", app.name));
            }
        }
        if self.mode == Mode::Application && !self.apps.iter().any(|app| app.enabled) {
            return Err("application mode needs at least one enabled app".into());
        }
        if self.route == Route::Warp && !matches!(self.mode, Mode::Global | Mode::Application) {
            return Err("route = \"warp\" needs mode = \"global\" or \"application\"".into());
        }
        if self.route == Route::Tunnel && self.mode != Mode::Global {
            return Err(
                "route = \"tunnel\" needs mode = \"global\"; for chosen apps use route = \"warp\""
                    .into(),
            );
        }
        Ok(())
    }
}

/// Writes `bytes` to a temporary file next to `path`, then renames it over
/// `path`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let io_error = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    if let Some(dir) = dir {
        fs::create_dir_all(dir).map_err(io_error)?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);

    let written = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written.map_err(io_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISCORD: &str = r#"
schema_version = 1
active_profile = "chat"

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/Applications/Discord.app"
"#;

    #[test]
    fn default_config_is_valid_and_direct() {
        let config = Config::default();
        config.validate().unwrap();
        assert_eq!(config.profile(DEFAULT_PROFILE).unwrap().mode, Mode::Direct);
    }

    #[test]
    fn parses_an_application_profile() {
        let config = Config::parse(DISCORD).unwrap();
        let profile = config.profile("chat").unwrap();
        assert_eq!(profile.mode, Mode::Application);
        assert_eq!(profile.apps.len(), 1);
        assert!(profile.apps[0].enabled, "apps are enabled unless disabled");
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("config.toml");
        let config = Config::parse(DISCORD).unwrap();
        config.save(&path).unwrap();
        assert_eq!(Config::load_or_default(&path).unwrap(), config);
        assert!(!path.with_file_name("config.toml.tmp").exists());
    }

    #[test]
    fn missing_file_gives_default() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config::load_or_default(&dir.path().join("none.toml")).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let text = DISCORD.replace("schema_version = 1", "schema_version = 99");
        assert!(matches!(
            Config::parse(&text),
            Err(Error::UnsupportedSchema { found: 99, .. })
        ));
    }

    #[test]
    fn rejects_undefined_active_profile() {
        let text = DISCORD.replace(r#"active_profile = "chat""#, r#"active_profile = "work""#);
        assert!(matches!(Config::parse(&text), Err(Error::InvalidConfig(_))));
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = format!("surprise = true\n{DISCORD}");
        assert!(matches!(Config::parse(&text), Err(Error::Parse(_))));
    }

    #[test]
    fn rejects_application_mode_without_enabled_apps() {
        let text = format!("{DISCORD}enabled = false\n");
        assert!(matches!(Config::parse(&text), Err(Error::InvalidConfig(_))));
    }

    #[test]
    fn proxy_and_strategy_can_be_set() {
        let text = format!("{DISCORD}\n[proxy]\nlisten = \"127.0.0.1:9000\"\n").replace(
            "mode = \"application\"",
            "mode = \"application\"\nstrategy = \"tls-record-split\"",
        );
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.proxy.listen.port(), 9000);
        assert_eq!(
            config.profile("chat").unwrap().strategy,
            Strategy::TlsRecordSplit
        );
    }

    #[test]
    fn rejects_a_proxy_other_machines_could_reach() {
        let text = format!("{DISCORD}\n[proxy]\nlisten = \"0.0.0.0:8480\"\n");
        assert!(matches!(Config::parse(&text), Err(Error::InvalidConfig(_))));
    }

    #[test]
    fn a_warp_route_round_trips_and_a_direct_route_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let config = Config::default();
        config.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        // `warp` and `tunnel` write theirs; `default` and `proxy` do not.
        assert_eq!(text.matches("route").count(), 2, "{text}");
        assert!(text.contains("route = \"tunnel\""), "{text}");
        assert_eq!(Config::load_or_default(&path).unwrap(), config);
    }

    #[test]
    fn a_tunnel_route_is_for_global_mode_only() {
        let mut profile = tunnel_profile();
        assert!(profile.validate().is_ok());
        profile.mode = Mode::Application;
        assert!(profile.validate().is_err());
    }

    #[test]
    fn rejects_a_warp_route_outside_global_mode() {
        let text = format!(
            "{DISCORD}
[profiles.w]
route = \"warp\"\n"
        );
        assert!(matches!(Config::parse(&text), Err(Error::InvalidConfig(_))));
    }

    #[test]
    fn default_config_has_a_warp_profile() {
        let config = Config::default();
        assert_eq!(config.profile(WARP_PROFILE).unwrap().route, Route::Warp);
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(text.contains("route = \"warp\""), "{text}");
    }

    #[test]
    fn rejects_duplicate_apps() {
        let text = format!(
            "{DISCORD}\n[[profiles.chat.apps]]\nname = \"Discord\"\nexecutable = \"/other\"\n"
        );
        assert!(matches!(Config::parse(&text), Err(Error::InvalidConfig(_))));
    }
}
