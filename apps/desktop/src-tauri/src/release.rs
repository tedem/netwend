//! Asks GitHub for Netwend's latest release, to say whether a newer one is
//! out. Only the request a browser would make for the public page is sent:
//! no identifier, no data about this computer.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Where Netwend is published.
pub const REPOSITORY: &str = "tedem/netwend";
/// The installed version, from the build.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// What is known about releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    /// The installed version, such as `0.1.0`.
    pub current: String,
    /// The newest published version, if GitHub said.
    pub latest: Option<String>,
    /// Whether `latest` is newer than `current`.
    pub newer: bool,
    /// The release's page.
    pub url: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

/// Asks GitHub. Any failure (no network, no release yet, a limit reached)
/// leaves the latest version unknown.
pub fn check() -> ReleaseInfo {
    info(fetch().ok())
}

fn fetch() -> Result<Release, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    let mut response = agent
        .get(&format!(
            "https://api.github.com/repos/{REPOSITORY}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &format!("Netwend/{CURRENT}"))
        .call()
        .map_err(|error| error.to_string())?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

fn info(release: Option<Release>) -> ReleaseInfo {
    let latest = release
        .as_ref()
        .map(|release| release.tag_name.trim_start_matches('v').to_owned());
    let newer = latest
        .as_deref()
        .and_then(parse)
        .zip(parse(CURRENT))
        .is_some_and(|(latest, current)| latest > current);
    ReleaseInfo {
        current: CURRENT.to_owned(),
        latest,
        newer,
        url: release.map(|release| release.html_url),
    }
}

/// `1.2.3` as numbers; a suffix such as `-beta` is ignored.
fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    Some((
        parts.next()??,
        parts.next().flatten().unwrap_or(0),
        parts.next().flatten().unwrap_or(0),
    ))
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

    fn release(tag: &str) -> Option<Release> {
        Some(Release {
            tag_name: tag.to_owned(),
            html_url: format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
        })
    }

    #[test]
    fn a_higher_tag_is_newer_and_an_equal_or_lower_one_is_not() {
        assert!(info(release("v99.0.0")).newer);
        assert!(!info(release(&format!("v{CURRENT}"))).newer);
        assert!(!info(release("v0.0.1")).newer);
        assert_eq!(info(release("v99.0.0")).latest.as_deref(), Some("99.0.0"));
    }

    #[test]
    fn no_release_leaves_the_latest_unknown() {
        let unknown = info(None);
        assert_eq!(
            (unknown.latest, unknown.newer, unknown.url),
            (None, false, None)
        );
        assert_eq!(unknown.current, CURRENT);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("0.10.0") > parse("0.9.3"));
        assert_eq!(parse("1.2"), Some((1, 2, 0)));
        assert_eq!(parse("1.2.3-beta"), Some((1, 2, 3)));
        assert_eq!(parse("next"), None);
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
