//! Asks whether a newer release of Netwend is out, the way the update itself
//! does: Tauri's updater reads the `latest.json` of the latest release on
//! GitHub (`tauri.conf.json` has the address). So what is announced is what
//! can be installed, and no second request goes anywhere. The request carries
//! Netwend's version and system, nothing about the user.
//!
//! Nothing here asks on its own: The window does, when the settings say to
//! look for new versions or when the user presses the button.

use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

/// Where Netwend is published.
pub const REPOSITORY: &str = "tedem/netwend";
/// The installed version, from the build.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// How long the question may take.
const TIMEOUT: Duration = Duration::from_secs(8);

/// What is known about releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    /// The installed version, such as `0.1.0`.
    pub current: String,
    /// The newest published version, if the updater could tell.
    pub latest: Option<String>,
    /// Whether `latest` is newer than `current`.
    pub newer: bool,
    /// The release's page.
    pub url: Option<String>,
}

/// Asks the updater. Any failure (no network, no release yet, no build for
/// this system) leaves the latest version unknown.
pub async fn check(app: &AppHandle) -> ReleaseInfo {
    let Ok(updater) = app.updater_builder().timeout(TIMEOUT).build() else {
        return info(None);
    };
    match updater.check().await {
        Ok(update) => info(Some(update.map(|update| update.version))),
        Err(_) => info(None),
    }
}

/// `answer` is the updater's: `None` when it couldn't tell, `Some(None)`
/// when this version is the latest, and the newer version otherwise.
fn info(answer: Option<Option<String>>) -> ReleaseInfo {
    let newer = matches!(answer, Some(Some(_)));
    let latest = answer.map(|newer| {
        let version = newer.unwrap_or_else(|| CURRENT.to_owned());
        version.trim_start_matches('v').to_owned()
    });
    ReleaseInfo {
        current: CURRENT.to_owned(),
        url: latest
            .as_ref()
            .map(|version| format!("https://github.com/{REPOSITORY}/releases/tag/v{version}")),
        latest,
        newer,
    }
}

/// Whether `url` is a release page of Netwend's repository, the only kind
/// the app opens for a release.
pub fn is_release_page(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPOSITORY}/releases/"))
        && !url.contains([' ', '"', '\'', '\n'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_the_updater_offers_is_newer() {
        let found = info(Some(Some("99.0.0".into())));
        assert!(found.newer);
        assert_eq!(found.latest.as_deref(), Some("99.0.0"));
        // The page the window opens is one `open_release` accepts.
        assert!(is_release_page(found.url.as_deref().unwrap()));
        assert!(found.url.unwrap().ends_with("/releases/tag/v99.0.0"));
    }

    #[test]
    fn no_offer_means_this_version_is_the_latest() {
        let found = info(Some(None));
        assert!(!found.newer);
        assert_eq!(found.latest.as_deref(), Some(CURRENT));
    }

    #[test]
    fn a_failed_question_leaves_the_latest_unknown() {
        let unknown = info(None);
        assert_eq!(
            (unknown.latest, unknown.newer, unknown.url),
            (None, false, None)
        );
        assert_eq!(unknown.current, CURRENT);
    }

    #[test]
    fn only_netwend_release_pages_open() {
        assert!(is_release_page(
            "https://github.com/tedem/netwend/releases/tag/v0.2.0"
        ));
        assert!(!is_release_page(
            "https://github.com/other/netwend/releases/tag/v1"
        ));
        assert!(!is_release_page("https://example.com/"));
    }
}
