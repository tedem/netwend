//! Netwend's icon in the menu bar on macOS and in the notification area on
//! Windows. Closing the window hides it there instead of quitting, so a
//! running profile keeps working; the icon's menu opens the window again or
//! quits, which stops the profile as before.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::settings::Language;

const MAIN: &str = "main";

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
    let app_quit = replace_app_quit(app, words.quit)?;
    app.manage(Items {
        status,
        open,
        quit,
        app_quit,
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
            _ => {}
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
    // suit a light or dark menu bar. Windows shows the app's own icon.
    let builder = if cfg!(target_os = "macos") {
        builder.icon_templated(template(false))
    } else if let Some(icon) = app.default_window_icon() {
        builder.icon(icon.clone())
    } else {
        builder
    };
    builder.build(app)?;
    Ok(())
}

/// Puts Netwend's own Quit in the app menu on macOS, in place of the one
/// Tauri adds. That one ends the app without asking first about the apps open
/// through the route; this one goes the way of the icon's Quit, whose
/// identifier it shares, so the same handler takes both.
fn replace_app_quit<R: Runtime>(
    app: &AppHandle<R>,
    text: &str,
) -> tauri::Result<Option<MenuItem<R>>> {
    if !cfg!(target_os = "macos") {
        return Ok(None);
    }
    let menu = Menu::default(app)?;
    let items = menu.items()?;
    let Some(app_menu) = items.first().and_then(|item| item.as_submenu()) else {
        return Ok(None);
    };
    // Quit is the app menu's last item.
    if let Some(last) = app_menu.items()?.len().checked_sub(1) {
        app_menu.remove_at(last)?;
    }
    let quit = MenuItem::with_id(app, "quit", text, true, Some("Cmd+Q"))?;
    app_menu.append(&quit)?;
    app.set_menu(menu)?;
    Ok(Some(quit))
}

/// The menu's items, kept so their words can change.
struct Items<R: Runtime> {
    status: MenuItem<R>,
    open: MenuItem<R>,
    quit: MenuItem<R>,
    /// Quit in the app menu; macOS only.
    app_quit: Option<MenuItem<R>>,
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
        if let Some(quit) = &items.app_quit {
            let _ = quit.set_text(words.quit);
        }
    }
}

fn template(connected: bool) -> Image<'static> {
    Image::new_owned(mark(TEMPLATE_SIZE, connected), TEMPLATE_SIZE, TEMPLATE_SIZE)
}

/// Shows whether a connection is up: on macOS the icon is drawn solid with a
/// halo round its destination while connected, and dimmed otherwise;
/// elsewhere the app's icon gets a green dot while connected. The tooltip
/// and the menu's first line say what Netwend is doing.
pub fn set_state<R: Runtime>(app: &AppHandle<R>, connected: bool, status: &str) {
    if let Some(tray) = app.tray_by_id("netwend") {
        if cfg!(target_os = "macos") {
            let _ = tray.set_icon_templated(Some(template(connected)));
        } else if let Some(icon) = app.default_window_icon() {
            let shown = if connected {
                let (width, height) = (icon.width(), icon.height());
                Image::new_owned(with_dot(icon.rgba(), width, height), width, height)
            } else {
                icon.clone()
            };
            let _ = tray.set_icon(Some(shown));
        }
        let _ = tray.set_tooltip(Some(format!("Netwend: {status}")));
    }
    if let Some(items) = app.try_state::<Items<R>>() {
        let _ = items.status.set_text(status);
    }
}

/// The dot that marks a connection: the green the system uses for "on".
const DOT: [u8; 3] = [0x30, 0xD1, 0x58];

/// The RGBA image `icon`, `width` by `height` pixels, with a dot in its
/// lower right corner. A clear gap sets it apart from the mark on a light and
/// a dark taskbar alike, and it is small enough to leave the N readable at 16
/// pixels. Drawn here, from the icon the app already has, so there is no
/// second icon file to keep in step with the first.
fn with_dot(icon: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut pixels = icon.to_vec();
    let size = width.min(height) as f64;
    let radius = size * 0.19;
    let gap = radius + size * 0.06;
    let center = (width as f64 - gap, height as f64 - gap);
    for y in 0..height {
        for x in 0..width {
            let from_center = distance((x as f64 + 0.5, y as f64 + 0.5), center);
            let color = if from_center <= radius {
                [DOT[0], DOT[1], DOT[2], 255]
            } else if from_center <= gap {
                [0; 4]
            } else {
                continue;
            };
            let at = ((y * width + x) * 4) as usize;
            if let Some(pixel) = pixels.get_mut(at..at + 4) {
                pixel.copy_from_slice(&color);
            }
        }
    }
    pixels
}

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
/// pixel a point, and macOS fits it into the menu bar's 22 points, so 44
/// pixels give a sharp 2x image on a 22-point canvas.
pub const TEMPLATE_SIZE: u32 = 44;

/// The canvas, and the glyph's height on it, in points. Apple's guidance for
/// menu bar extras is artwork of about 16 points within the bar's 22, so it
/// carries the same weight as the system's own icons.
const CANVAS_PT: f64 = 22.0;
const GLYPH_PT: f64 = 16.0;
/// How heavy the glyph is drawn, in points.
#[derive(Clone, Copy)]
struct Weight {
    stroke: f64,
    ring_radius: f64,
    ring_stroke: f64,
    dot_radius: f64,
}

/// Matched to the system's own menu bar icons, which are SF Symbols at a
/// medium weight: solid strokes and filled shapes rather than hairlines.
const MENU_BAR: Weight = Weight {
    stroke: 2.5,
    ring_radius: 2.0,
    ring_stroke: 1.9,
    dot_radius: 2.7,
};

/// The mark laid out on a canvas of `size` pixels.
struct Glyph {
    route: Vec<(f64, f64)>,
    half_stroke: f64,
    ring: (f64, f64),
    dot: f64,
}

impl Glyph {
    fn origin(&self) -> (f64, f64) {
        self.route[0]
    }

    fn end(&self) -> (f64, f64) {
        *self.route.last().expect("the route has points")
    }
}

/// The N route of the app's 24-unit mark, scaled so that the whole glyph,
/// nodes included, is `GLYPH_PT` tall and centered on the canvas.
fn glyph(size: u32, weight: Weight) -> Glyph {
    let mut route = vec![(7.5, 16.6), (7.5, 10.3)];
    route.extend(quadratic((7.5, 10.3), (7.5, 7.6), (9.4, 9.6)));
    route.push((14.6, 15.0));
    route.extend(quadratic((14.6, 15.0), (16.5, 17.0), (16.5, 14.3)));
    route.push((16.5, 7.4));

    let ring_outer = weight.ring_radius + weight.ring_stroke / 2.0;
    // Points per grid unit: The route's 9.2 units plus the dot above and the
    // ring below make up the glyph's height.
    let unit = (GLYPH_PT - weight.dot_radius - ring_outer) / (16.6 - 7.4);
    let left = (7.5 - 12.0) * unit - ring_outer;
    let right = (16.5 - 12.0) * unit + weight.dot_radius;
    let top = (7.4 - 12.0) * unit - weight.dot_radius;
    let bottom = (16.6 - 12.0) * unit + ring_outer;
    let shift = (-(left + right) / 2.0, -(top + bottom) / 2.0);

    let pixels_per_point = size as f64 / CANVAS_PT;
    let to_pixels = |(x, y): (f64, f64)| {
        (
            ((x - 12.0) * unit + shift.0 + CANVAS_PT / 2.0) * pixels_per_point,
            ((y - 12.0) * unit + shift.1 + CANVAS_PT / 2.0) * pixels_per_point,
        )
    };
    Glyph {
        route: route.into_iter().map(to_pixels).collect(),
        half_stroke: weight.stroke / 2.0 * pixels_per_point,
        ring: (
            weight.ring_radius * pixels_per_point,
            weight.ring_stroke / 2.0 * pixels_per_point,
        ),
        dot: weight.dot_radius * pixels_per_point,
    }
}

/// How much of the ink is kept while not connected: the system's way of
/// showing a menu bar item at rest.
const DIMMED: f64 = 0.5;
/// While connected, a halo round the destination, like light leaving it.
const HALO_GAP_PT: f64 = 1.1;
const HALO_STROKE_PT: f64 = 1.2;

/// Netwend's mark as a black-on-clear RGBA image of `size` pixels: the N
/// route from an open ring to a filled dot, without the tile behind it.
/// Connected, it is solid with a halo; otherwise it is dimmed.
pub fn mark(size: u32, connected: bool) -> Vec<u8> {
    draw(size, MENU_BAR, connected)
}

fn draw(size: u32, weight: Weight, connected: bool) -> Vec<u8> {
    let glyph = glyph(size, weight);
    let (origin, end) = (glyph.origin(), glyph.end());
    let pixels_per_point = size as f64 / CANVAS_PT;
    let halo_radius = glyph.dot + (HALO_GAP_PT + HALO_STROKE_PT / 2.0) * pixels_per_point;
    let halo_half = HALO_STROKE_PT / 2.0 * pixels_per_point;
    let in_halo = |x: f64, y: f64| {
        let from_end = distance((x, y), end);
        // An open arc: It leaves room where the route arrives from below.
        let facing_route = (y - end.1) / from_end.max(f64::EPSILON) > 0.45;
        (from_end - halo_radius).abs() <= halo_half && !facing_route
    };
    let covered = |x: f64, y: f64| {
        if connected && in_halo(x, y) {
            return true;
        }
        let from_origin = distance((x, y), origin);
        if from_origin < glyph.ring.0 - glyph.ring.1 {
            return false; // the open centre of the origin ring
        }
        (from_origin - glyph.ring.0).abs() <= glyph.ring.1
            || distance((x, y), end) <= glyph.dot
            || glyph
                .route
                .windows(2)
                .any(|pair| to_segment((x, y), pair[0], pair[1]) <= glyph.half_stroke)
    };

    // Four by four samples a pixel, for smooth edges.
    const SAMPLES: u32 = 4;
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = px as f64 + (sx as f64 + 0.5) / SAMPLES as f64;
                    let y = py as f64 + (sy as f64 + 0.5) / SAMPLES as f64;
                    if covered(x, y) {
                        hits += 1;
                    }
                }
            }
            let mut alpha = (hits * 255 / (SAMPLES * SAMPLES)) as f64;
            if !connected {
                alpha *= DIMMED;
            }
            let alpha = alpha.round() as u8;
            pixels[((py * size + px) * 4 + 3) as usize] = alpha;
        }
    }
    pixels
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

    fn alpha(pixels: &[u8], size: u32, x: u32, y: u32) -> u8 {
        pixels[((y * size + x) * 4 + 3) as usize]
    }

    /// The rows and columns holding ink: (left, top, right, bottom).
    fn inked_box(pixels: &[u8], size: u32) -> (u32, u32, u32, u32) {
        let mut found = (size, size, 0, 0);
        for y in 0..size {
            for x in 0..size {
                if alpha(pixels, size, x, y) > 64 {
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

    #[test]
    fn a_connection_puts_a_dot_in_the_icons_corner() {
        let (width, height) = (32, 32);
        let icon = vec![7u8; (width * height * 4) as usize];
        let marked = with_dot(&icon, width, height);
        assert_eq!(marked.len(), icon.len());
        let pixel = |x: u32, y: u32| {
            let at = ((y * width + x) * 4) as usize;
            marked[at..at + 4].to_vec()
        };
        // The dot's middle is green and solid; the far corner is untouched.
        assert_eq!(pixel(24, 24), [DOT[0], DOT[1], DOT[2], 255]);
        // A clear gap surrounds it.
        assert_eq!(pixel(16, 24), [0, 0, 0, 0]);
        assert_eq!(pixel(24, 16), [0, 0, 0, 0]);
        assert_eq!(pixel(2, 2), [7, 7, 7, 7]);
        // Most of the icon stays as it was.
        let changed = marked.iter().zip(&icon).filter(|(a, b)| a != b).count();
        assert!(changed < icon.len() / 3, "{changed} bytes changed");
        // An image shorter than its size says is left alone, not overrun.
        assert_eq!(with_dot(&[1, 2, 3], 4, 4), [1, 2, 3]);
    }

    #[test]
    fn the_mark_is_black_on_clear() {
        let pixels = mark(TEMPLATE_SIZE, true);
        assert_eq!(pixels.len(), (TEMPLATE_SIZE * TEMPLATE_SIZE * 4) as usize);
        assert!(pixels.chunks(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    }

    #[test]
    fn the_glyph_is_sixteen_points_tall_and_centred_on_twenty_two() {
        // Measured at rest: The halo is extra light round the glyph.
        let pixels = mark(TEMPLATE_SIZE, false);
        let (left, top, right, bottom) = inked_box(&pixels, TEMPLATE_SIZE);
        let points = |pixels: u32| pixels as f64 / 2.0;
        let height = points(bottom - top + 1);
        let width = points(right - left + 1);
        assert!((15.0..=16.5).contains(&height), "{height} points tall");
        assert!((14.5..=16.5).contains(&width), "{width} points wide");
        // Even margins on every side, to the pixel.
        assert!((top as i32 - (TEMPLATE_SIZE - 1 - bottom) as i32).abs() <= 1);
        assert!((left as i32 - (TEMPLATE_SIZE - 1 - right) as i32).abs() <= 1);
    }

    #[test]
    fn the_origin_ring_is_open_and_the_destination_filled() {
        let size = 440;
        let pixels = mark(size, true);
        let glyph = glyph(size, MENU_BAR);
        let at = |(x, y): (f64, f64)| alpha(&pixels, size, x as u32, y as u32);
        assert_eq!(at(glyph.origin()), 0, "the ring's centre is clear");
        assert_eq!(at(glyph.end()), 255, "the destination is a filled dot");
        assert_eq!(at(glyph.route[1]), 255, "the left stroke is drawn");
    }

    #[test]
    fn connected_is_solid_with_a_halo_and_off_is_dimmed() {
        let on = mark(TEMPLATE_SIZE, true);
        let off = mark(TEMPLATE_SIZE, false);
        let strongest = |pixels: &[u8]| pixels.chunks(4).map(|pixel| pixel[3]).max().unwrap_or(0);
        assert_eq!(strongest(&on), 255);
        assert!(strongest(&off) <= 128, "off is dimmed");
        let inked = |pixels: &[u8]| pixels.chunks(4).filter(|pixel| pixel[3] > 0).count();
        assert!(inked(&on) > inked(&off), "the halo adds ink");
        // The halo stays inside the 22-point canvas.
        let (left, top, right, bottom) = inked_box(&on, TEMPLATE_SIZE);
        assert!(left > 0 && top > 0 && right < TEMPLATE_SIZE - 1 && bottom < TEMPLATE_SIZE - 1);
    }
}
