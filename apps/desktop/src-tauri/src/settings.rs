//! The app's own preferences: how it looks and what closing the window does.
//! Kept in `settings.json` beside Netwend's state; a missing or unreadable
//! file means the defaults, so a bad file never stops the app.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Follows the system's light or dark appearance.
    #[default]
    System,
    Light,
    Dark,
}

/// The app's language: the system's when it is Turkish, otherwise English,
/// unless one is chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    En,
    Tr,
}

impl Language {
    /// English or Turkish, deciding "system" by the system's language.
    pub fn resolve(self) -> Language {
        match self {
            Language::System => from_locale(sys_locale::get_locale().as_deref()),
            chosen => chosen,
        }
    }
}

/// Turkish for a Turkish locale such as `tr-TR`, English for anything else.
pub fn from_locale(locale: Option<&str>) -> Language {
    match locale {
        Some(locale) if locale.to_ascii_lowercase().starts_with("tr") => Language::Tr,
        _ => Language::En,
    }
}

/// What the window's close button does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OnClose {
    /// Ask, and offer to remember the answer.
    #[default]
    Ask,
    /// Keep running in the menu bar or notification area.
    Tray,
    Quit,
}

/// Whether connecting a single chosen app opens it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenApp {
    /// Ask before the next connection, and remember the answer.
    #[default]
    Ask,
    Open,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub on_close: OnClose,
    pub open_app: OpenApp,
    /// Whether the window still has to ask if the DNS servers should change.
    /// It asks once, when Netwend opens for the first time.
    pub ask_dns: bool,
    /// Whether to ask GitHub now and then if a newer release is out.
    pub check_updates: bool,
    /// Whether to look at the connection all the time and keep a log of its
    /// outages.
    pub outage_log: bool,
    /// The sites the window checks beside the wider internet, by host name.
    pub sites: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::default(),
            theme: Theme::default(),
            on_close: OnClose::default(),
            open_app: OpenApp::default(),
            ask_dns: false,
            check_updates: true,
            outage_log: false,
            sites: Vec::new(),
        }
    }
}

/// What `settings.json` holds: the preferences, and beside them what
/// Netwend itself has to remember. The window only ever sees and sends the
/// preferences, so saving them leaves the rest as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Stored {
    #[serde(flatten)]
    settings: Settings,
    /// Discord moved from the profile it once had to the chosen apps. It
    /// isn't moved again: Whoever took it off the list meant to.
    discord_gathered: bool,
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Stored>,
}

impl SettingsStore {
    pub fn open(data_dir: &Path) -> Self {
        let path = data_dir.join("settings.json");
        let mut current: Stored = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        // Netwend writes the file the first time it opens, so without one it
        // is new here.
        if matches!(path.try_exists(), Ok(false)) {
            current.settings.ask_dns = true;
        }
        SettingsStore {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.stored().settings
    }

    fn stored(&self) -> Stored {
        self.current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Whether Discord was moved to the chosen apps before.
    pub fn discord_gathered(&self) -> bool {
        self.stored().discord_gathered
    }

    /// Remembers that Discord was moved. Best effort: If it can't be
    /// written, the next start looks again.
    pub fn set_discord_gathered(&self) {
        let _ = self.save(|stored| stored.discord_gathered = true);
    }

    /// Turns the outage log off without writing it: Netwend's files were just
    /// removed, and the log would begin new ones.
    pub fn stop_outage_log(&self) {
        self.current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .settings
            .outage_log = false;
    }

    /// Saves `settings`; they take effect even if writing the file fails.
    pub fn set(&self, mut settings: Settings) -> Result<Settings, String> {
        settings.sites = crate::check::sites(&settings.sites);
        self.save(|stored| stored.settings = settings.clone())?;
        Ok(settings)
    }

    /// Changes what is kept, and writes it.
    fn save(&self, change: impl FnOnce(&mut Stored)) -> Result<(), String> {
        let stored = {
            let mut current = self
                .current
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            change(&mut current);
            current.clone()
        };
        let text = serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?;
        // Whole or not at all, so a crash never leaves half a file.
        netwend_core::files::write_private(&self.path, text.as_bytes())
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_system_and_ask_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path());
        assert_eq!(
            store.get(),
            Settings {
                language: Language::System,
                theme: Theme::System,
                on_close: OnClose::Ask,
                open_app: OpenApp::Ask,
                ask_dns: true,
                check_updates: true,
                outage_log: false,
                sites: Vec::new(),
            }
        );
    }

    #[test]
    fn settings_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = Settings {
            language: Language::Tr,
            theme: Theme::Light,
            on_close: OnClose::Quit,
            open_app: OpenApp::Never,
            ask_dns: false,
            check_updates: false,
            outage_log: true,
            sites: vec!["example.com".into()],
        };
        SettingsStore::open(dir.path()).set(chosen.clone()).unwrap();
        assert_eq!(SettingsStore::open(dir.path()).get(), chosen);
        let text = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(text.contains("\"onClose\": \"quit\""));
        assert!(text.contains("\"openApp\": \"never\""));
    }

    #[test]
    fn a_damaged_or_partial_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{not json").unwrap();
        assert_eq!(SettingsStore::open(dir.path()).get(), Settings::default());
        std::fs::write(dir.path().join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        let partial = SettingsStore::open(dir.path()).get();
        assert_eq!(
            (partial.theme, partial.on_close),
            (Theme::Dark, OnClose::Ask)
        );
        assert!(partial.check_updates);
    }

    #[test]
    fn only_a_new_install_is_asked_about_dns_and_until_it_answers() {
        let dir = tempfile::tempdir().unwrap();
        // The file the first start writes doesn't count as an answer.
        SettingsStore::open(dir.path()).set_discord_gathered();
        let store = SettingsStore::open(dir.path());
        assert!(store.get().ask_dns);
        store.set(Settings::default()).unwrap();
        assert!(!SettingsStore::open(dir.path()).get().ask_dns);

        // One from before there was a question.
        std::fs::write(dir.path().join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        assert!(!SettingsStore::open(dir.path()).get().ask_dns);
    }

    #[test]
    fn the_outage_log_stops_without_a_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path());
        store
            .set(Settings {
                outage_log: true,
                ..Settings::default()
            })
            .unwrap();
        std::fs::remove_file(dir.path().join("settings.json")).unwrap();
        store.stop_outage_log();
        assert!(!store.get().outage_log);
        assert!(!dir.path().join("settings.json").exists());
    }

    #[test]
    fn turkish_systems_get_turkish_and_others_english() {
        assert_eq!(from_locale(Some("tr-TR")), Language::Tr);
        assert_eq!(from_locale(Some("tr")), Language::Tr);
        assert_eq!(from_locale(Some("en-US")), Language::En);
        assert_eq!(from_locale(Some("de-DE")), Language::En);
        assert_eq!(from_locale(None), Language::En);
        assert_eq!(Language::Tr.resolve(), Language::Tr);
        assert_eq!(Language::En.resolve(), Language::En);
    }

    #[test]
    fn what_netwend_remembers_survives_the_window_saving_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path());
        assert!(!store.discord_gathered());
        store.set_discord_gathered();
        // The window sends only its own fields.
        let sent: Settings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        store.set(sent).unwrap();

        let again = SettingsStore::open(dir.path());
        assert!(again.discord_gathered());
        assert_eq!(again.get().theme, Theme::Dark);
        // The preferences stay at the top of the file, as they were.
        let text = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(text.contains("\"theme\": \"dark\""), "{text}");
        assert!(text.contains("\"discordGathered\": true"), "{text}");
    }

    #[test]
    fn a_file_with_settings_that_are_gone_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        // Netwend 0.6.0 and earlier had a choice of texture.
        let text = r#"{"theme":"dark","grain":"off","grainStrength":80,"onClose":"quit"}"#;
        std::fs::write(dir.path().join("settings.json"), text).unwrap();
        let settings = SettingsStore::open(dir.path()).get();
        assert_eq!(
            (settings.theme, settings.on_close),
            (Theme::Dark, OnClose::Quit)
        );
    }
}
