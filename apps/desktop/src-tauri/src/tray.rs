//! Netwend's icon in the menu bar on macOS and in the notification area on
//! Windows. Closing the window hides it there instead of quitting, so a
//! running profile keeps working; the icon's menu opens the window again or
//! quits, which stops the profile as before. Between the two, the menu has
//! what the window puts there, such as connecting, and tells the window what
//! was chosen.

use std::sync::Mutex;

use tauri::image::Image;
use tauri::menu::{
    CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

use crate::app_menu;
use crate::settings::Language;

const MAIN: &str = "main";

/// Where the window's items start: after the status and a line.
pub const FIRST: usize = 2;
/// What the identifiers of the window's items start with.
pub const OF_WINDOW: &str = "window:";
/// The side of an app's icon in the menu, in pixels; it is drawn at half that.
const APP_ICON: u32 = 36;

/// A line the window puts in the menu.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    Action {
        id: String,
        label: String,
        enabled: bool,
        /// An app's icon, `APP_ICON` pixels wide and high, as RGBA.
        icon: Option<Vec<u8>>,
    },
    Choice {
        id: String,
        label: String,
        enabled: bool,
        checked: bool,
    },
    Menu {
        label: String,
        enabled: bool,
        items: Vec<Item>,
    },
    Line,
}

impl Item {
    fn build<R: Runtime>(&self, app: &AppHandle<R>) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
        let named = |id: &str| format!("{OF_WINDOW}{id}");
        Ok(match self {
            Item::Action {
                id,
                label,
                enabled,
                icon,
            } => match icon.as_ref().and_then(|pixels| app_icon(pixels)) {
                Some(icon) => Box::new(IconMenuItem::with_id(
                    app,
                    named(id),
                    label,
                    *enabled,
                    Some(icon),
                    None::<&str>,
                )?),
                None => Box::new(MenuItem::with_id(
                    app,
                    named(id),
                    label,
                    *enabled,
                    None::<&str>,
                )?),
            },
            Item::Choice {
                id,
                label,
                enabled,
                checked,
            } => Box::new(CheckMenuItem::with_id(
                app,
                named(id),
                label,
                *enabled,
                *checked,
                None::<&str>,
            )?),
            Item::Menu {
                label,
                enabled,
                items,
            } => {
                let menu = Submenu::new(app, label, *enabled)?;
                for item in items {
                    menu.append(item.build(app)?.as_ref())?;
                }
                Box::new(menu)
            }
            Item::Line => Box::new(PredefinedMenuItem::separator(app)?),
        })
    }
}

/// The picture in `pixels`; `None` when they aren't as many as they should be.
fn app_icon(pixels: &[u8]) -> Option<Image<'static>> {
    (pixels.len() == (APP_ICON * APP_ICON * 4) as usize)
        .then(|| Image::new_owned(pixels.to_vec(), APP_ICON, APP_ICON))
}

/// A menu the window's items can go in.
pub trait Holder<R: Runtime> {
    fn put(&self, item: &dyn IsMenuItem<R>, at: usize) -> tauri::Result<()>;
    fn take(&self, at: usize) -> tauri::Result<()>;
}

impl<R: Runtime> Holder<R> for Menu<R> {
    fn put(&self, item: &dyn IsMenuItem<R>, at: usize) -> tauri::Result<()> {
        self.insert(item, at)
    }
    fn take(&self, at: usize) -> tauri::Result<()> {
        self.remove_at(at).map(drop)
    }
}

impl<R: Runtime> Holder<R> for Submenu<R> {
    fn put(&self, item: &dyn IsMenuItem<R>, at: usize) -> tauri::Result<()> {
        self.insert(item, at)
    }
    fn take(&self, at: usize) -> tauri::Result<()> {
        self.remove_at(at).map(drop)
    }
}

/// Puts `items` in `menu`, in place of the `before` ones the window had there.
pub fn fill<R: Runtime>(
    app: &AppHandle<R>,
    menu: &impl Holder<R>,
    before: usize,
    items: &[Item],
) -> tauri::Result<()> {
    // Made first: If one can't be, the menu stays as it was.
    let made = items
        .iter()
        .map(|item| item.build(app))
        .collect::<tauri::Result<Vec<_>>>()?;
    for _ in 0..before {
        menu.take(FIRST)?;
    }
    for (at, item) in made.iter().enumerate() {
        menu.put(item.as_ref(), FIRST + at)?;
    }
    Ok(())
}

/// Puts `items` in the icon's menu, in place of the ones from before.
pub fn set_items<R: Runtime>(app: &AppHandle<R>, items: &[Item]) -> tauri::Result<()> {
    let Some(kept) = app.try_state::<Items<R>>() else {
        return Ok(());
    };
    let mut count = kept
        .from_window
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    fill(app, &kept.menu, *count, items)?;
    *count = items.len();
    Ok(())
}

/// Puts the icon in the menu bar or notification area.
pub fn install<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    let words = Words::of(language);
    // The first line of the menu says what Netwend is doing; it isn't a command.
    let status = MenuItem::with_id(app, "status", words.off, false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", words.open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", words.quit, true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    app_menu::install(app, language, words.off)?;
    app.manage(Items {
        menu: menu.clone(),
        from_window: Mutex::new(0),
        status,
        open,
        quit,
    });

    let builder = TrayIconBuilder::with_id("netwend")
        .tooltip("Netwend")
        .menu(&menu)
        // macOS shows a menu bar icon's menu on a click; on Windows a click
        // opens the window and the menu is on the right button.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            id => {
                if let Some(chosen) = id.strip_prefix(OF_WINDOW) {
                    let _ = app.emit_to(MAIN, "tray-action", chosen);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && !cfg!(target_os = "macos")
            {
                show(tray.app_handle());
            }
        });

    // A template image on macOS: drawn in black and tinted by the system to
    // suit a light or dark menu bar. Windows shows the mark in color.
    let builder = if cfg!(target_os = "macos") {
        builder.icon_templated(template())
    } else {
        builder.icon(taskbar(app, false))
    };
    let tray = builder.build(app)?;
    appear_off(&tray, true);
    Ok(())
}

/// The menu's items, kept so their words can change.
struct Items<R: Runtime> {
    menu: Menu<R>,
    /// How many of its items the window put there.
    from_window: Mutex<usize>,
    status: MenuItem<R>,
    open: MenuItem<R>,
    quit: MenuItem<R>,
}

/// The menu's own words. The status line comes from the window, already in
/// the app's language, once it has loaded.
struct Words {
    off: &'static str,
    open: &'static str,
    quit: &'static str,
}

impl Words {
    fn of(language: Language) -> Self {
        match language {
            Language::Tr => Words {
                off: "Netwend kapalı",
                open: "Netwend'i aç",
                quit: "Netwend'den çık",
            },
            _ => Words {
                off: "Netwend is off",
                open: "Open Netwend",
                quit: "Quit Netwend",
            },
        }
    }
}

/// Puts the menu's commands in `language`.
pub fn set_language<R: Runtime>(app: &AppHandle<R>, language: Language) {
    let words = Words::of(language);
    if let Some(items) = app.try_state::<Items<R>>() {
        let _ = items.open.set_text(words.open);
        let _ = items.quit.set_text(words.quit);
    }
    let _ = app_menu::set_language(app, language);
}

/// Shows whether a connection is up: on macOS the icon has the system's "off"
/// look until then; elsewhere it gets a green dot while connected. The tooltip and
/// the menu's first line say what Netwend is doing.
pub fn set_state<R: Runtime>(app: &AppHandle<R>, connected: bool, status: &str) {
    if let Some(tray) = app.tray_by_id("netwend") {
        if cfg!(target_os = "macos") {
            appear_off(&tray, !connected);
        } else {
            let _ = tray.set_icon(Some(taskbar(app, connected)));
        }
        let _ = tray.set_tooltip(Some(format!("Netwend: {status}")));
    }
    if let Some(items) = app.try_state::<Items<R>>() {
        let _ = items.status.set_text(status);
    }
    let _ = app_menu::set_status(app, status);
}

/// Gives the menu bar icon the system's look for something that is off but
/// still works. The system draws it, so it matches the icons next to it.
#[cfg(target_os = "macos")]
fn appear_off<R: Runtime>(tray: &TrayIcon<R>, off: bool) {
    let _ = tray.with_inner_tray_icon(move |tray| {
        if let Some(main_thread) = objc2::MainThreadMarker::new()
            && let Some(item) = tray.ns_status_item()
            && let Some(button) = item.button(main_thread)
        {
            button.setAppearsDisabled(off);
        }
    });
}

/// Windows has no such look, and asks that these icons never seem disabled.
#[cfg(not(target_os = "macos"))]
fn appear_off<R: Runtime>(_: &TrayIcon<R>, _: bool) {}

/// Brings the window back from the icon.
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    let _ = app.set_dock_visibility(true);
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Hides the window to the icon; on macOS the Dock icon goes too.
pub fn hide<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.hide();
    #[cfg(target_os = "macos")]
    let _ = window.app_handle().set_dock_visibility(false);
}

/// The menu bar icon's size in pixels: Tauri hands the image to macOS at one
/// pixel a point, and macOS fits it into 22 points, so 44 pixels give a sharp
/// 2x image.
const TEMPLATE_SIZE: u32 = 44;

/// The menu bar's icon, in pixels from the image's center: a dot, with two
/// waves at each side. Its lines are as thin as those of the system's own
/// icons there, and it keeps its shape whether connected or not, as they do.
const DOT_RADIUS: f64 = 3.4;
const WAVES: [f64; 2] = [9.0, 15.4];
const WAVE_STROKE: f64 = 2.9;
/// How far a wave reaches above and below the middle, in degrees.
const WAVE_REACH: f64 = 48.0;

fn template() -> Image<'static> {
    let middle = TEMPLATE_SIZE as f64 / 2.0;
    let (sin, cos) = WAVE_REACH.to_radians().sin_cos();
    let pixels = paint(TEMPLATE_SIZE, |x, y| {
        // Both sides and both halves are alike.
        let at = ((x - middle).abs(), (y - middle).abs());
        let from_middle = distance(at, (0.0, 0.0));
        from_middle <= DOT_RADIUS
            || WAVES.iter().any(|radius| {
                let from_wave = if at.1 * cos <= at.0 * sin {
                    (from_middle - radius).abs()
                } else {
                    // Past its end, which is round.
                    distance(at, (radius * cos, radius * sin))
                };
                from_wave <= WAVE_STROKE / 2.0
            })
    });
    let pixels = pixels.into_iter().flat_map(|alpha| [0, 0, 0, alpha]);
    Image::new_owned(pixels.collect(), TEMPLATE_SIZE, TEMPLATE_SIZE)
}

/// The icon for the notification area, drawn at the very size Windows shows
/// there: 16 pixels at 100%, 20 at 125%, 24 at 150%, and so on. A size that
/// Windows has to scale would be blurred.
fn taskbar<R: Runtime>(app: &AppHandle<R>, connected: bool) -> Image<'static> {
    let monitor = app.primary_monitor().ok().flatten();
    let scale = monitor.map_or(2.0, |monitor| monitor.scale_factor());
    let size = ((16.0 * scale).round() as u32).clamp(16, 64);
    Image::new_owned(taskbar_pixels(size, connected), size, size)
}

/// The dot that marks a connection: the green the system uses for "on".
const DOT: [u8; 3] = [0x30, 0xD1, 0x58];
/// The mark's colors, from the open node to the destination, as in
/// `icons/icon-windows.svg`. Each has a contrast of 3:1 on a light and on a
/// dark taskbar.
const ROUTE: [[u8; 3]; 3] = [[0x0F, 0x9B, 0x8E], [0x2F, 0x86, 0xC8], [0x5B, 0x6C, 0xF0]];
const DESTINATION: [u8; 3] = [0x6A, 0x78, 0xF5];

fn taskbar_pixels(size: u32, connected: bool) -> Vec<u8> {
    let mark = Mark::filling(size);
    let end = mark.end();
    let side = size as f64;
    let color = |x: f64, y: f64| {
        if distance((x, y), end) <= mark.node as f64 / 2.0 {
            return DESTINATION;
        }
        // Along the diagonal, from the lower left to the upper right.
        let along = ((x + side - y) / side).clamp(0.0, 2.0);
        let (from, to, part) = if along < 1.0 {
            (ROUTE[0], ROUTE[1], along)
        } else {
            (ROUTE[1], ROUTE[2], along - 1.0)
        };
        std::array::from_fn(|i| (from[i] as f64 + (to[i] as f64 - from[i] as f64) * part) as u8)
    };
    let mut pixels = mark.draw(color);
    if connected {
        mark.add_dot(&mut pixels);
    }
    pixels
}

/// Netwend's mark, the N route from an open node to its destination, in whole
/// pixels. `stroke`, `node`, and `hole` are all odd or all even, so that the
/// edges of the upright strokes fall between two pixels and stay sharp.
struct Mark {
    /// The image's side.
    canvas: u32,
    /// The mark's own side, centered on the canvas.
    side: u32,
    stroke: u32,
    /// The diameter of a node, and of the hole in an open one.
    node: u32,
    hole: u32,
}

impl Mark {
    /// The mark from edge to edge, as Microsoft's icon grid has it.
    fn filling(size: u32) -> Self {
        let stroke = (size as f64 / 6.0).round() as u32;
        let node = (size as f64 * 3.0 / 8.0).round() as u32;
        Self {
            canvas: size,
            side: size,
            stroke,
            node: node + (node + stroke) % 2,
            hole: stroke,
        }
    }

    /// The centers of the outer nodes: the least and the greatest coordinate.
    fn span(&self) -> (f64, f64) {
        let margin = (self.canvas - self.side) as f64 / 2.0;
        let near = margin + self.node as f64 / 2.0;
        (near, self.canvas as f64 - near)
    }

    fn start(&self) -> (f64, f64) {
        let (near, far) = self.span();
        (near, far)
    }

    fn end(&self) -> (f64, f64) {
        let (near, far) = self.span();
        (far, near)
    }

    /// The route in the proportions of the app icon.
    fn route(&self) -> Vec<(f64, f64)> {
        let (near, far) = self.span();
        let at = |x: f64, y: f64| (near + (far - near) * x, near + (far - near) * y);
        let mut route = vec![at(0.0, 1.0), at(0.0, 0.28)];
        route.extend(quadratic(at(0.0, 0.28), at(0.0, 0.0), at(0.2, 0.2)));
        route.push(at(0.8, 0.8));
        route.extend(quadratic(at(0.8, 0.8), at(1.0, 1.0), at(1.0, 0.72)));
        route.push(at(1.0, 0.0));
        route
    }

    /// The mark as an RGBA image on a clear background.
    fn draw(&self, color: impl Fn(f64, f64) -> [u8; 3]) -> Vec<u8> {
        let route = self.route();
        let (node, hole) = (self.node as f64 / 2.0, self.hole as f64 / 2.0);
        let half_stroke = self.stroke as f64 / 2.0;
        paint(self.canvas, |x, y| {
            let from_start = distance((x, y), self.start());
            let from_end = distance((x, y), self.end());
            if from_start < hole {
                return false;
            }
            from_start <= node
                || from_end <= node
                || route
                    .windows(2)
                    .any(|pair| to_segment((x, y), pair[0], pair[1]) <= half_stroke)
        })
        .into_iter()
        .enumerate()
        .flat_map(|(at, alpha)| {
            let (x, y) = (at as u32 % self.canvas, at as u32 / self.canvas);
            let [red, green, blue] = color(x as f64 + 0.5, y as f64 + 0.5);
            [red, green, blue, alpha]
        })
        .collect()
    }

    /// Puts the green dot over the route's last turn: the lower right corner,
    /// where Windows puts such marks. It is as large as a node, and a clear
    /// gap sets it apart from the route on a light and a dark taskbar alike.
    fn add_dot(&self, pixels: &mut [u8]) {
        let (_, far) = self.span();
        let radius = self.node as f64 / 2.0;
        let gap = radius + (self.canvas as f64 / 16.0).round();
        let dot = paint(self.canvas, |x, y| distance((x, y), (far, far)) <= radius);
        let clear = paint(self.canvas, |x, y| distance((x, y), (far, far)) <= gap);
        for ((pixel, dot), clear) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(dot).zip(clear) {
            if dot > 0 {
                *pixel = [DOT[0], DOT[1], DOT[2], dot];
            } else {
                pixel[3] = pixel[3].min(255 - clear);
            }
        }
    }
}

/// How much of each pixel `covered` covers, for a square of `size` pixels.
fn paint(size: u32, covered: impl Fn(f64, f64) -> bool) -> Vec<u8> {
    // Eight by eight samples a pixel, for smooth edges.
    const SAMPLES: u32 = 8;
    let sample = |pixel: u32, step: u32| pixel as f64 + (step as f64 + 0.5) / SAMPLES as f64;
    (0..size * size)
        .map(|at| {
            let (x, y) = (at % size, at / size);
            let hits = (0..SAMPLES * SAMPLES)
                .filter(|step| covered(sample(x, step % SAMPLES), sample(y, step / SAMPLES)))
                .count() as u32;
            (hits * 255 / (SAMPLES * SAMPLES)) as u8
        })
        .collect()
}

fn quadratic(from: (f64, f64), control: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
    (1..=10)
        .map(|step| {
            let t = step as f64 / 10.0;
            let m = 1.0 - t;
            (
                m * m * from.0 + 2.0 * m * t * control.0 + t * t * to.0,
                m * m * from.1 + 2.0 * m * t * control.1 + t * t * to.1,
            )
        })
        .collect()
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    };
    distance(p, (a.0 + t * dx, a.1 + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_items_are_read_as_it_sends_them() {
        let items: Vec<Item> = serde_json::from_str(
            r#"[{"kind":"action","id":"a","label":"Connect","enabled":true,"icon":null},
                {"kind":"line"},
                {"kind":"menu","label":"How","enabled":true,"items":[
                    {"kind":"choice","id":"b","label":"No tunnel","enabled":true,"checked":true}]}]"#,
        )
        .unwrap();
        assert!(matches!(&items[0], Item::Action { id, icon: None, .. } if id == "a"));
        assert!(matches!(items[1], Item::Line));
        assert!(matches!(&items[2], Item::Menu { items, .. }
            if matches!(items[0], Item::Choice { checked: true, .. })));
    }

    #[test]
    fn an_app_icon_of_another_size_is_left_out() {
        assert!(app_icon(&[0; 36 * 36 * 4]).is_some());
        assert!(app_icon(&[0; 16]).is_none());
    }

    fn pixel(pixels: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * size + x) * 4) as usize;
        pixels[at..at + 4].try_into().unwrap()
    }

    /// The rows and columns holding ink: (left, top, right, bottom).
    fn inked_box(pixels: &[u8], size: u32) -> (u32, u32, u32, u32) {
        let mut found = (size, size, 0, 0);
        for y in 0..size {
            for x in 0..size {
                if pixel(pixels, size, x, y)[3] > 64 {
                    found = (
                        found.0.min(x),
                        found.1.min(y),
                        found.2.max(x),
                        found.3.max(y),
                    );
                }
            }
        }
        found
    }

    /// The sizes Windows uses in the notification area, from 100% to 400%.
    const TASKBAR: [u32; 7] = [16, 20, 24, 32, 40, 48, 64];

    #[test]
    fn the_menu_bar_icon_is_black_on_clear() {
        let image = template();
        assert_eq!(image.rgba().len(), (TEMPLATE_SIZE.pow(2) * 4) as usize);
        assert!(image.rgba().chunks(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    }

    #[test]
    fn the_menu_bar_icon_is_centered_and_as_high_as_the_systems() {
        let image = template();
        let (left, top, right, bottom) = inked_box(image.rgba(), TEMPLATE_SIZE);
        let last = TEMPLATE_SIZE - 1;
        assert_eq!((left, top), (last - right, last - bottom));
        // Two pixels to a point: The system's are 11 to 14 points high.
        assert!((22..=28).contains(&(bottom - top + 1)));
    }

    #[test]
    fn the_menu_bar_icon_is_a_dot_between_waves() {
        let image = template();
        let middle = TEMPLATE_SIZE / 2;
        let ink = |x| pixel(image.rgba(), TEMPLATE_SIZE, x, middle)[3] > 127;
        let lines = (1..TEMPLATE_SIZE).filter(|&x| ink(x) && !ink(x - 1));
        assert_eq!(lines.count(), 5);
    }

    #[test]
    fn the_taskbar_icon_is_sharp_at_every_size() {
        for size in TASKBAR {
            let mark = Mark::filling(size);
            assert_eq!(mark.stroke % 2, mark.node % 2, "{size} pixels");
            let pixels = taskbar_pixels(size, false);
            assert_eq!(inked_box(&pixels, size), (0, 0, size - 1, size - 1));
            // Halfway up the left stroke, each pixel is either full or clear.
            let left = (mark.node - mark.stroke) / 2;
            for x in 0..left + mark.stroke {
                let expected = if x < left { 0 } else { 255 };
                assert_eq!(pixel(&pixels, size, x, size / 2)[3], expected);
            }
        }
    }

    #[test]
    fn a_connection_puts_a_dot_in_the_taskbar_icons_corner() {
        for size in TASKBAR {
            let (off, on) = (taskbar_pixels(size, false), taskbar_pixels(size, true));
            let far = Mark::filling(size).span().1 as u32;
            assert_eq!(
                pixel(&on, size, far, far),
                [DOT[0], DOT[1], DOT[2], 255],
                "{size} pixels"
            );
            // The two nodes stay as they were.
            let near = size - 1 - far;
            for (x, y) in [(near, 0), (0, far), (far, near)] {
                assert_eq!(pixel(&on, size, x, y), pixel(&off, size, x, y));
            }
        }
    }
}
