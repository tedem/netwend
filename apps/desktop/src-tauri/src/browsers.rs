//! The browsers on this Mac whose cookies people can delete, and where each
//! one does that. Netwend deletes none itself: macOS keeps other apps out of
//! the browsers' folders, and each browser has a page of its own for it.

use std::path::Path;

use serde::Serialize;

use crate::apps::InstalledApp;

/// How far Netwend can take someone toward deleting a browser's cookies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    /// Opens the browser's page for deleting browsing data.
    Page,
    /// Opens the browser only; its window says where to go from there.
    Browser,
    /// Opens nothing; Netwend says where to look.
    Guide,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Browser {
    pub name: String,
    pub path: String,
    pub way: Way,
}

/// The page for deleting browsing data. Every browser built on Chromium
/// answers to this address, whatever it calls its own pages.
const CHROMIUM_PAGE: &str = "chrome://settings/clearBrowserData";

/// The browsers Netwend knows, by the name of their bundle.
const KNOWN: [(&str, Way); 6] = [
    ("Google Chrome", Way::Page),
    ("Microsoft Edge", Way::Page),
    ("Brave Browser", Way::Page),
    ("Chromium", Way::Page),
    ("Firefox", Way::Browser),
    ("Safari", Way::Guide),
];

/// The browsers among `apps`, in their order.
pub fn among(apps: &[InstalledApp]) -> Vec<Browser> {
    apps.iter()
        .filter_map(|app| {
            let bundle = Path::new(&app.path).file_stem()?;
            let (_, way) = KNOWN.iter().find(|(name, _)| bundle == *name)?;
            Some(Browser {
                name: app.name.clone(),
                path: app.path.clone(),
                way: *way,
            })
        })
        .collect()
}

/// The address to open in a browser of this kind, if it takes one.
pub fn page(way: Way) -> Option<&'static str> {
    match way {
        Way::Page => Some(CHROMIUM_PAGE),
        Way::Browser | Way::Guide => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_browsers_are_listed_each_with_its_way() {
        let apps = [
            "/Applications/Discord.app",
            "/Applications/Firefox.app",
            "/Applications/Google Chrome.app",
            "/Applications/Safari.app",
        ]
        .map(|path| crate::apps::describe(Path::new(path)));
        let ways: Vec<(String, Way)> = among(&apps)
            .into_iter()
            .map(|browser| (browser.path, browser.way))
            .collect();
        assert_eq!(
            ways,
            [
                ("/Applications/Firefox.app".to_owned(), Way::Browser),
                ("/Applications/Google Chrome.app".to_owned(), Way::Page),
                ("/Applications/Safari.app".to_owned(), Way::Guide),
            ]
        );
    }

    #[test]
    fn only_chromium_browsers_are_given_an_address() {
        assert_eq!(page(Way::Page), Some(CHROMIUM_PAGE));
        assert_eq!(page(Way::Browser), None);
        assert_eq!(page(Way::Guide), None);
    }
}
