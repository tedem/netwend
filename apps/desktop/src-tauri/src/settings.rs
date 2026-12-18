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

/// Where the grain texture shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Grain {
    #[default]
    Window,
    Sidebar,
    Off,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub grain: Grain,
    /// How strong the grain is: 10 to 100, in steps of ten.
    pub grain_strength: u8,
    pub on_close: OnClose,
    /// Whether to ask GitHub now and then if a newer release is out.
    pub check_updates: bool,
}

/// The grain's strength when nothing else is chosen: light, so it is felt
/// more than seen.
pub const GRAIN_STRENGTH: u8 = 20;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::default(),
            theme: Theme::default(),
            grain: Grain::default(),
            grain_strength: GRAIN_STRENGTH,
            on_close: OnClose::default(),
            check_updates: true,
        }
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn open(data_dir: &Path) -> Self {
        let path = data_dir.join("settings.json");
        let current = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        SettingsStore {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Saves `settings`; they take effect even if writing the file fails.
    pub fn set(&self, mut settings: Settings) -> Result<Settings, String> {
        // Steps of ten from 10 to 100, as the slider offers them.
        settings.grain_strength = settings.grain_strength.clamp(10, 100).div_ceil(10) * 10;
        *self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = settings;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        let text = serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())?;
        // Written beside and renamed, so a crash never leaves half a file.
        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, text).map_err(|error| error.to_string())?;
        std::fs::rename(&temporary, &self.path).map_err(|error| error.to_string())?;
        Ok(settings)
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
                grain: Grain::Window,
                grain_strength: 20,
                on_close: OnClose::Ask,
                check_updates: true,
            }
        );
    }

    #[test]
    fn settings_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = Settings {
            language: Language::Tr,
            theme: Theme::Light,
            grain: Grain::Sidebar,
            grain_strength: 80,
            on_close: OnClose::Quit,
            check_updates: false,
        };
        SettingsStore::open(dir.path()).set(chosen).unwrap();
        assert_eq!(SettingsStore::open(dir.path()).get(), chosen);
        let text = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(text.contains("\"onClose\": \"quit\""));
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
        assert_eq!(partial.grain_strength, GRAIN_STRENGTH);
        assert!(partial.check_updates);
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
    fn strength_stays_within_a_hundred() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path());
        let saved = store
            .set(Settings {
                grain_strength: 250,
                ..Settings::default()
            })
            .unwrap();
        assert_eq!(saved.grain_strength, 100);
    }
}
