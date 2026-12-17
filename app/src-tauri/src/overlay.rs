//! The band over the game: where it stands, when it shows, and moving it.

use crate::Shared;
use crate::settings::{Currency, OverlayMode, OverlayParts, Rect, Settings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracker_art::Theme;
use tracker_core::views::OverlayView;

/// The page at 100 %, in its own pixels: the band and the pickups under it. With its panel open it is taller, see `set_height`.
const SIZE: (f64, f64) = (600.0, 204.0);
const TALLEST: f64 = 900.0;
/// Between the game's upper edge and the band.
const TOP: i32 = 14;

/// `pos` is where the middle of the overlay without its panel is, from 0 to 1 of the game's window: opening the panel
/// must not move the band. `height` is what the page takes now.
fn place(game: Rect, pos: Option<(f32, f32)>, size: (u32, u32), height: u32, monitors: &[Rect]) -> Rect {
    let (w, h) = (size.0 as i32, size.1 as i32);
    let along = |from: i32, length: i32, part: f32, own: i32| {
        (f64::from(from) + f64::from(length) * f64::from(part) - f64::from(own) / 2.0).round() as i32
    };
    let wanted = match pos {
        Some((x, y)) => Rect { x: along(game.x, game.w, x, w), y: along(game.y, game.h, y, h), w, h },
        None => Rect { x: along(game.x, game.w, 0.5, w), y: game.y + TOP, w, h },
    };
    let inside = Rect { h: height as i32, ..wanted }.moved_into(game);
    let shared = |m: &&Rect| {
        let (w, h) = m.overlap(game);
        i64::from(w.max(0)) * i64::from(h.max(0))
    };
    // Of equals the first monitor, which is the main one.
    match monitors.iter().rev().max_by_key(shared) {
        Some(monitor) => inside.moved_into(*monitor),
        None => inside,
    }
}

/// Where the top goes when it grows by hand near the bottom of a screen: its buttons, at its foot, stay on it.
fn within_reach(at: Rect, monitors: &[Rect]) -> i32 {
    match monitors.iter().find(|m| m.contains((at.x + at.w / 2, at.y))) {
        Some(m) => at.y.min(m.y + m.h - at.h).max(m.y),
        None => at.y,
    }
}

/// Where the left edge goes when the band is made larger or smaller by hand: its middle stays.
fn grown(left: i32, was: i32, width: i32) -> i32 {
    left + (was - width) / 2
}

/// The other way round, after the player dragged it.
fn pos_of(overlay: Rect, game: Rect) -> (f32, f32) {
    let part = |at: i32, own: i32, from: i32, length: i32| {
        ((f64::from(at - from) + f64::from(own) / 2.0) / f64::from(length.max(1))).clamp(0.0, 1.0) as f32
    };
    (part(overlay.x, overlay.w, game.x, game.w), part(overlay.y, overlay.h, game.y, game.h))
}

#[derive(Default)]
pub struct Overlay {
    pub moving: bool,
    shown: bool,
    at: Option<Rect>,
    zoom: f32,
    /// What the page takes, in its own pixels.
    height: Option<f64>,
    /// Where the game was last seen.
    game: Option<Rect>,
    sent: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page<'a> {
    view: Option<&'a OverlayView>,
    moving: bool,
    theme: Theme,
    animations: bool,
    mode: OverlayMode,
    opacity: f32,
    scale: f32,
    parts: OverlayParts,
    valuable_only: bool,
    valuable_from: f64,
    currency: Currency,
}

pub fn open(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Vaalforged Tracker overlay")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false)
        .inner_size(SIZE.0, SIZE.1)
        .build()?;
    crate::frameless::strip(&window);
    window.set_ignore_cursor_events(true)
}

/// Brings the overlay in line with the game and the session; called a few times a second.
pub fn follow(app: &AppHandle, settings: &Settings, game: Option<Rect>, view: Option<&OverlayView>) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("overlay") else { return Ok(()) };
    let shared = app.state::<Shared>();
    let mut own = shared.overlay();
    own.game = game.or(own.game);
    let wanted = own.moving || (settings.overlay && game.is_some() && view.is_some());
    if !wanted {
        if own.shown {
            own.shown = false;
            window.hide()?;
        }
        return Ok(());
    }

    let page = Page {
        view,
        moving: own.moving,
        theme: settings.theme,
        animations: settings.animations,
        mode: settings.overlay_mode,
        opacity: settings.overlay_opacity,
        scale: settings.overlay_scale,
        parts: settings.overlay_parts,
        valuable_only: settings.overlay_valuable_only,
        valuable_from: settings.valuable_from,
        currency: settings.currency,
    };
    let text = serde_json::to_string(&page)?;
    if text != own.sent {
        window.emit_to("overlay", "overlay", &page)?;
        own.sent = text;
    }
    if own.zoom != settings.overlay_scale {
        window.set_zoom(f64::from(settings.overlay_scale))?;
        own.zoom = settings.overlay_scale;
    }
    let monitors = window.available_monitors()?;
    let areas: Vec<Rect> = monitors.iter().map(area).collect();
    let over = own.game.or(stand_in(&window)).unwrap_or(Rect { x: 0, y: 0, w: 1920, h: 1080 });
    let middle = (over.x + over.w / 2, over.y + over.h / 2);
    let scale = areas.iter().position(|a| a.contains(middle)).map_or(1.0, |i| monitors[i].scale_factor());
    let px = |css: f64| (css * scale * f64::from(settings.overlay_scale)).round() as u32;
    let (size, height) = ((px(SIZE.0), px(SIZE.1)), px(own.height.unwrap_or(SIZE.1)));
    let mut at = place(over, settings.overlay_pos, size, height, &areas);
    // Once it is being dragged it stays where the player puts it.
    if let Some(now) = own.at.filter(|_| own.moving && own.shown) {
        (at.x, at.y) = (now.x, now.y);
        if (now.w, now.h) != (at.w, at.h) {
            let on_screen = window.outer_position()?;
            at.x = grown(on_screen.x, now.w, at.w);
            at.y = within_reach(Rect { y: on_screen.y, ..at }, &areas);
        }
    }
    if own.at != Some(at) {
        if own.at.is_none_or(|now| (now.x, now.y) != (at.x, at.y)) {
            window.set_position(PhysicalPosition::new(at.x, at.y))?;
        }
        window.set_size(PhysicalSize::new(at.w as u32, at.h as u32))?;
        own.at = Some(at);
    }
    if !own.shown {
        own.shown = true;
        window.show()?;
    }
    Ok(())
}

/// Has the page drawn again, after it loaded.
pub fn redraw(app: &AppHandle) {
    app.state::<Shared>().overlay().sent.clear();
}

/// From the page: how tall what it shows is.
pub fn set_height(app: &AppHandle, height: f64) {
    if height.is_finite() {
        app.state::<Shared>().overlay().height = Some(height.clamp(SIZE.1 / 2.0, TALLEST).ceil());
    }
}

pub fn start_moving(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("overlay") {
        app.state::<Shared>().overlay().moving = true;
        window.set_ignore_cursor_events(false)?;
    }
    Ok(())
}

/// Gives back the new place, relative to the game, or to the screen when the game was not seen yet.
pub fn finish_moving(app: &AppHandle) -> tauri::Result<Option<(f32, f32)>> {
    let Some(window) = app.get_webview_window("overlay") else { return Ok(None) };
    window.set_ignore_cursor_events(true)?;
    let (at, size) = (window.outer_position()?, window.outer_size()?);
    let over = stand_in(&window);
    let shared = app.state::<Shared>();
    let mut own = shared.overlay();
    own.moving = false;
    own.at = None;
    let band = f64::from(size.width) * SIZE.1 / SIZE.0;
    let now = Rect { x: at.x, y: at.y, w: size.width as i32, h: band.round() as i32 };
    Ok(own.game.or(over).map(|game| pos_of(now, game)))
}

fn area(m: &tauri::Monitor) -> Rect {
    Rect { x: m.position().x, y: m.position().y, w: m.size().width as i32, h: m.size().height as i32 }
}

/// The main screen, until the game is seen.
fn stand_in(window: &WebviewWindow) -> Option<Rect> {
    window.primary_monitor().ok().flatten().as_ref().map(area)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Rect = Rect { x: 0, y: 0, w: 2560, h: 1440 };
    const LEFT: Rect = Rect { x: -1920, y: 0, w: 1920, h: 1080 };

    #[test]
    fn growing_at_the_bottom_keeps_the_buttons_on_the_screen() {
        let at = |x, y| Rect { x, y, w: 600, h: 400 };
        assert_eq!(within_reach(at(100, 1300), &[ONE, LEFT]), 1040);
        assert_eq!(within_reach(at(-900, 900), &[ONE, LEFT]), 680);
        assert_eq!(within_reach(at(100, 200), &[ONE, LEFT]), 200, "there is room");
        assert_eq!(within_reach(at(100, -50), &[ONE, LEFT]), -50, "dragged over the edge by hand");
    }
    const SIZE: (u32, u32) = (600, 200);

    #[test]
    fn without_a_saved_place_it_is_top_centre() {
        assert_eq!(place(ONE, None, SIZE, 200, &[ONE]), Rect { x: 980, y: 14, w: 600, h: 200 });
    }

    #[test]
    fn keeps_its_relative_place_when_the_game_moves_or_resizes() {
        let pos = Some((0.5, 0.5));
        assert_eq!(
            place(Rect { x: 100, y: 50, w: 1600, h: 900 }, pos, SIZE, 200, &[ONE]),
            Rect { x: 600, y: 400, w: 600, h: 200 }
        );
        assert_eq!(
            place(Rect { x: 300, y: 50, w: 1200, h: 900 }, pos, SIZE, 200, &[ONE]),
            Rect { x: 600, y: 400, w: 600, h: 200 }
        );
    }

    #[test]
    fn the_band_stays_when_the_panel_opens() {
        let pos = Some((0.3, 0.4));
        let (closed, open) = (place(ONE, pos, SIZE, 200, &[ONE]), place(ONE, pos, SIZE, 420, &[ONE]));
        assert_eq!((closed.x, closed.y), (open.x, open.y));
        assert_eq!(open.h, 420);
        assert_eq!(place(ONE, Some((0.5, 1.0)), SIZE, 420, &[ONE]).y, 1440 - 420, "near the lower edge it moves up to fit");
    }

    #[test]
    fn never_leaves_the_game() {
        let game = Rect { x: 100, y: 50, w: 1600, h: 900 };
        assert_eq!(place(game, Some((0.0, 0.0)), SIZE, 200, &[ONE]), Rect { x: 100, y: 50, w: 600, h: 200 });
        assert_eq!(place(game, Some((1.0, 1.0)), SIZE, 200, &[ONE]), Rect { x: 1100, y: 750, w: 600, h: 200 });
        let tiny = Rect { x: 100, y: 50, w: 300, h: 100 };
        assert_eq!(place(tiny, None, SIZE, 200, &[ONE]), Rect { x: 100, y: 50, w: 600, h: 200 });
    }

    #[test]
    fn follows_the_game_to_a_monitor_on_the_left() {
        assert_eq!(place(LEFT, None, SIZE, 200, &[ONE, LEFT]), Rect { x: -1260, y: 14, w: 600, h: 200 });
    }

    #[test]
    fn is_always_inside_a_monitor() {
        let half_out = Rect { x: 2000, y: -300, w: 1600, h: 900 };
        assert_eq!(place(half_out, None, SIZE, 200, &[ONE]), Rect { x: 1960, y: 0, w: 600, h: 200 });
        let nowhere = Rect { x: 9000, y: 9000, w: 800, h: 600 };
        assert_eq!(place(nowhere, None, SIZE, 200, &[ONE]), Rect { x: 1960, y: 1240, w: 600, h: 200 });
        assert_eq!(place(ONE, None, SIZE, 200, &[]), Rect { x: 980, y: 14, w: 600, h: 200 });
    }

    #[test]
    fn its_middle_stays_when_it_is_resized_by_hand() {
        assert_eq!(grown(980, 600, 780), 890);
        assert_eq!(grown(890, 780, 600), 980);
    }

    #[test]
    fn a_dragged_place_is_found_again() {
        let game = Rect { x: -1800, y: 40, w: 1600, h: 900 };
        let dragged = Rect { x: -1500, y: 500, w: 600, h: 200 };
        assert_eq!(place(game, Some(pos_of(dragged, game)), SIZE, 200, &[LEFT]), dragged);
        let (x, y) = pos_of(Rect { x: 4000, ..dragged }, game);
        assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
    }
}
