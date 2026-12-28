//! Netwend's menus at the left of the menu bar on macOS, there while the app
//! is in front. "Connection" has what the icon's menu has; "View" goes
//! to each screen. Windows has no such bar.

use std::sync::Mutex;

use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, Menu, MenuItem, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Manager, Runtime};

use crate::settings::Language;
use crate::tray::{Item, OF_WINDOW, fill};

/// What is in the bar now, kept so it can change.
struct Bar<R: Runtime> {
    language: Language,
    /// What Netwend is doing, the first line of "Connection".
    status: MenuItem<R>,
    connection: Submenu<R>,
    /// What the window put in "Connection" last.
    items: Vec<Item>,
}

struct Kept<R: Runtime>(Mutex<Bar<R>>);

/// Puts the menus in the bar. `status` is what Netwend is doing.
pub fn install<R: Runtime>(
    app: &AppHandle<R>,
    language: Language,
    status: &str,
) -> tauri::Result<()> {
    if cfg!(target_os = "macos") {
        let bar = build(app, language, status, Vec::new())?;
        app.manage(Kept(Mutex::new(bar)));
    }
    Ok(())
}

/// Puts the menus in `language`, where they aren't yet.
pub fn set_language<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    with_bar(app, |bar| {
        if bar.language != language {
            let status = bar.status.text()?;
            *bar = build(app, language, &status, std::mem::take(&mut bar.items))?;
        }
        Ok(())
    })
}

/// Says in "Connection" what Netwend is doing.
pub fn set_status<R: Runtime>(app: &AppHandle<R>, status: &str) -> tauri::Result<()> {
    with_bar(app, |bar| bar.status.set_text(status))
}

/// Puts `items` in "Connection", in place of the ones from before.
pub fn set_items<R: Runtime>(app: &AppHandle<R>, items: &[Item]) -> tauri::Result<()> {
    with_bar(app, |bar| {
        fill(app, &bar.connection, bar.items.len(), items)?;
        bar.items = items.to_vec();
        Ok(())
    })
}

fn with_bar<R: Runtime>(
    app: &AppHandle<R>,
    change: impl FnOnce(&mut Bar<R>) -> tauri::Result<()>,
) -> tauri::Result<()> {
    let Some(kept) = app.try_state::<Kept<R>>() else {
        return Ok(());
    };
    let mut bar = kept
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    change(&mut bar)
}

fn build<R: Runtime>(
    app: &AppHandle<R>,
    language: Language,
    status: &str,
    items: Vec<Item>,
) -> tauri::Result<Bar<R>> {
    let words = Words::of(language);
    let line = || PredefinedMenuItem::separator(app);
    // Chosen here, done by the window, as in the icon's menu.
    let of_window = |action: &str, text: &str, key: Option<&str>| {
        MenuItem::with_id(app, format!("{OF_WINDOW}{action}"), text, true, key)
    };
    let screen = |name: &str, text: &str, key: &str| {
        let action = format!(r#"{{"do":"go","screen":"{name}"}}"#);
        of_window(&action, text, Some(key))
    };

    let about = AboutMetadata {
        name: Some(app.package_info().name.clone()),
        version: Some(app.package_info().version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        ..Default::default()
    };
    let netwend = Submenu::with_items(
        app,
        "Netwend",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(words.about), Some(about))?,
            &line()?,
            &screen("Settings", words.settings, "Cmd+,")?,
            &line()?,
            &PredefinedMenuItem::services(app, Some(words.services))?,
            &line()?,
            &PredefinedMenuItem::hide(app, Some(words.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(words.hide_others))?,
            &line()?,
            // Not the system's own Quit, which ends the app without asking
            // first about the apps open through the route: This one shares
            // its identifier with the icon's, so the same handler takes both.
            &MenuItem::with_id(app, "quit", words.quit, true, Some("Cmd+Q"))?,
        ],
    )?;

    let status = MenuItem::with_id(app, "app-status", status, false, None::<&str>)?;
    let connection = Submenu::with_items(app, words.connection, true, &[&status, &line()?])?;
    fill(app, &connection, 0, &items)?;

    let edit = Submenu::with_items(
        app,
        words.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(words.undo))?,
            &PredefinedMenuItem::redo(app, Some(words.redo))?,
            &line()?,
            &PredefinedMenuItem::cut(app, Some(words.cut))?,
            &PredefinedMenuItem::copy(app, Some(words.copy))?,
            &PredefinedMenuItem::paste(app, Some(words.paste))?,
            &PredefinedMenuItem::select_all(app, Some(words.select_all))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        words.view,
        true,
        &[
            &screen("Connection", words.connection, "Cmd+1")?,
            &screen("Checkup", words.checkup, "Cmd+2")?,
            &screen("Monitor", words.monitor, "Cmd+3")?,
            &screen("Tests", words.tests, "Cmd+4")?,
            &screen("DNS", "DNS", "Cmd+5")?,
            &line()?,
            // The window answers to ⌘K itself, and would open and close the
            // list if this had the key too.
            &of_window(r#"{"do":"commands"}"#, words.commands, None)?,
            &of_window(r#"{"do":"theme"}"#, words.theme, None)?,
            &line()?,
            &PredefinedMenuItem::fullscreen(app, Some(words.fullscreen))?,
        ],
    )?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        words.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(words.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(words.zoom))?,
            &line()?,
            &PredefinedMenuItem::close_window(app, Some(words.close))?,
        ],
    )?;
    let help = Submenu::with_id(app, HELP_SUBMENU_ID, words.help, true)?;

    app.set_menu(Menu::with_items(
        app,
        &[&netwend, &connection, &edit, &view, &window, &help],
    )?)?;
    Ok(Bar {
        language,
        status,
        connection,
        items,
    })
}

/// The menus' words, as macOS has them in each language.
struct Words {
    about: &'static str,
    settings: &'static str,
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    quit: &'static str,
    connection: &'static str,
    edit: &'static str,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    view: &'static str,
    checkup: &'static str,
    monitor: &'static str,
    tests: &'static str,
    commands: &'static str,
    theme: &'static str,
    fullscreen: &'static str,
    window: &'static str,
    minimize: &'static str,
    zoom: &'static str,
    close: &'static str,
    help: &'static str,
}

impl Words {
    fn of(language: Language) -> Self {
        match language {
            Language::Tr => Words {
                about: "Netwend hakkında",
                settings: "Ayarlar...",
                services: "Servisler",
                hide: "Netwend'i gizle",
                hide_others: "Diğerlerini gizle",
                quit: "Netwend'den çık",
                connection: "Bağlantı",
                edit: "Düzen",
                undo: "Geri al",
                redo: "Yinele",
                cut: "Kes",
                copy: "Kopyala",
                paste: "Yapıştır",
                select_all: "Tümünü seç",
                view: "Görüntü",
                checkup: "Teşhis",
                monitor: "İzleme",
                tests: "Testler",
                commands: "Komut ara",
                theme: "Açık veya koyu temaya geç",
                fullscreen: "Tam ekrana geç",
                window: "Pencere",
                minimize: "Küçült",
                zoom: "Büyüt",
                close: "Pencereyi kapat",
                help: "Yardım",
            },
            _ => Words {
                about: "About Netwend",
                settings: "Settings...",
                services: "Services",
                hide: "Hide Netwend",
                hide_others: "Hide others",
                quit: "Quit Netwend",
                connection: "Connection",
                edit: "Edit",
                undo: "Undo",
                redo: "Redo",
                cut: "Cut",
                copy: "Copy",
                paste: "Paste",
                select_all: "Select all",
                view: "View",
                checkup: "Checkup",
                monitor: "Monitor",
                tests: "Tests",
                commands: "Search commands",
                theme: "Switch between light and dark",
                fullscreen: "Enter full screen",
                window: "Window",
                minimize: "Minimize",
                zoom: "Zoom",
                close: "Close window",
                help: "Help",
            },
        }
    }
}
