//! The windows over the game, the band, its panel and the count of kills: where they stand, when they show, and moving them.

use crate::Shared;
use crate::settings::{Currency, OverlayMode, OverlayParts, Rect, Settings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracker_art::Theme;
use tracker_core::views::OverlayView;

/// The page at 100 %, in its own pixels: the band and the pickups under it. With gold and kills it is taller, see `set_height`.
const SIZE: (f64, f64) = (600.0, 204.0);
const LEAST: f64 = 40.0;
const TALLEST: f64 = 900.0;
/// Between the game's upper edge and the band.
const TOP: i32 = 14;

/// `pos` is where the middle of the window at its usual height is, from 0 to 1 of the game's window: more rows must not
/// move its top. `height` is what the page takes now.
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

/// A window over the game.
struct Piece {
    label: &'static str,
    page: &'static str,
    title: &'static str,
    /// At 100 %, in its own pixels.
    size: (f64, f64),
    /// Where its middle is until the player moves it. `None`: top centre.
    stands: Option<(f32, f32)>,
}

const PIECES: [Piece; 3] = [
    Piece { label: "overlay", page: "overlay.html", title: "Vaalforged Tracker overlay", size: SIZE, stands: None },
    Piece {
        label: "kills",
        page: "kills.html",
        title: "Vaalforged Tracker kills",
        size: (312.0, 244.0),
        stands: Some((0.0, 0.4)),
    },
    Piece {
        label: "panel",
        page: "panel.html",
        title: "Vaalforged Tracker panel",
        size: (512.0, 240.0),
        stands: Some((1.0, 0.4)),
    },
];

/// What a window was told last.
#[derive(Default)]
struct Own {
    shown: bool,
    at: Option<Rect>,
    zoom: f32,
    /// What the page takes, in its own pixels.
    height: Option<f64>,
    sent: String,
}

#[derive(Default)]
pub struct Overlay {
    pub moving: bool,
    /// Where the game was last seen.
    game: Option<Rect>,
    pieces: [Own; 3],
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
    for piece in &PIECES {
        let window = WebviewWindowBuilder::new(app, piece.label, WebviewUrl::App(piece.page.into()))
            .title(piece.title)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focusable(false)
            .focused(false)
            .visible(false)
            .inner_size(piece.size.0, piece.size.1)
            .build()?;
        crate::frameless::strip(&window);
        window.set_ignore_cursor_events(true)?;
    }
    Ok(())
}

/// Brings the windows in line with the game and the session; called a few times a second.
pub fn follow(app: &AppHandle, settings: &Settings, game: Option<Rect>, view: Option<&OverlayView>) -> tauri::Result<()> {
    let shared = app.state::<Shared>();
    let mut overlay = shared.overlay();
    let Overlay { moving, game: seen, pieces } = &mut *overlay;
    *seen = game.or(*seen);
    let page = Page {
        view,
        moving: *moving,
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
    let over_game = |wanted: bool| wanted && game.is_some() && view.is_some();
    // Without a count there is nothing to show; an older mod does not count.
    let counted = view.is_some_and(|v| v.session.tally.is_some());
    let band = *moving || over_game(settings.overlay);
    let wanted = [band, settings.kills && (*moving || over_game(counted)), band && has_panel(settings)];
    let places = [settings.overlay_pos, settings.kills_pos, settings.panel_pos];
    for (i, piece) in PIECES.iter().enumerate() {
        if let Some(window) = app.get_webview_window(piece.label) {
            let pos = places[i].or(piece.stands);
            show(&window, piece, &mut pieces[i], wanted[i].then_some(&page), *seen, pos)?;
        }
    }
    Ok(())
}

/// Whether the expanded mode's panel has anything to say.
fn has_panel(settings: &Settings) -> bool {
    let p = settings.overlay_parts;
    settings.overlay_mode == OverlayMode::Expanded && (p.session || p.progress || p.loot || p.drops)
}

/// `page` is `None` for a window that should not be seen.
fn show(
    window: &WebviewWindow,
    piece: &Piece,
    own: &mut Own,
    page: Option<&Page>,
    game: Option<Rect>,
    pos: Option<(f32, f32)>,
) -> tauri::Result<()> {
    let Some(page) = page else {
        if own.shown {
            own.shown = false;
            window.hide()?;
        }
        return Ok(());
    };
    let text = serde_json::to_string(page)?;
    if text != own.sent {
        window.emit_to(piece.label, "overlay", page)?;
        own.sent = text;
    }
    if own.zoom != page.scale {
        window.set_zoom(f64::from(page.scale))?;
        own.zoom = page.scale;
    }
    let monitors = window.available_monitors()?;
    let areas: Vec<Rect> = monitors.iter().map(area).collect();
    let over = game.or(stand_in(window)).unwrap_or(Rect { x: 0, y: 0, w: 1920, h: 1080 });
    let middle = (over.x + over.w / 2, over.y + over.h / 2);
    let scale = areas.iter().position(|a| a.contains(middle)).map_or(1.0, |i| monitors[i].scale_factor());
    let px = |css: f64| (css * scale * f64::from(page.scale)).round() as u32;
    let (size, height) = ((px(piece.size.0), px(piece.size.1)), px(own.height.unwrap_or(piece.size.1)));
    let mut at = place(over, pos, size, height, &areas);
    // Once it is being dragged it stays where the player puts it.
    if let Some(now) = own.at.filter(|_| page.moving && own.shown) {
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

/// Has the pages drawn again, after one loaded.
pub fn redraw(app: &AppHandle) {
    for own in &mut app.state::<Shared>().overlay().pieces {
        own.sent.clear();
    }
}

/// The pages start again, with the pictures of another folder.
pub fn reload(app: &AppHandle) {
    for window in windows(app) {
        let _ = window.reload();
    }
}

fn windows(app: &AppHandle) -> impl Iterator<Item = WebviewWindow> {
    PIECES.iter().filter_map(|p| app.get_webview_window(p.label))
}

/// From a page: how tall what it shows is.
pub fn set_height(app: &AppHandle, label: &str, height: f64) {
    if let Some(i) = PIECES.iter().position(|p| p.label == label)
        && height.is_finite()
    {
        app.state::<Shared>().overlay().pieces[i].height = Some(height.clamp(LEAST, TALLEST).ceil());
    }
}

pub fn start_moving(app: &AppHandle) -> tauri::Result<()> {
    app.state::<Shared>().overlay().moving = true;
    windows(app).try_for_each(|w| w.set_ignore_cursor_events(false))
}

/// Gives back the new places, relative to the game, or to the screen when the game was not seen yet; `None` for a window
/// that was not shown.
pub fn finish_moving(app: &AppHandle) -> tauri::Result<[Option<(f32, f32)>; 3]> {
    let mut places = [None; 3];
    let mut on_screen = [None; 3];
    for (piece, at) in PIECES.iter().zip(&mut on_screen) {
        if let Some(window) = app.get_webview_window(piece.label) {
            window.set_ignore_cursor_events(true)?;
            *at = Some((window.outer_position()?, window.outer_size()?, stand_in(&window)));
        }
    }
    let shared = app.state::<Shared>();
    let mut overlay = shared.overlay();
    overlay.moving = false;
    let game = overlay.game;
    for (i, at) in on_screen.into_iter().enumerate() {
        let own = &mut overlay.pieces[i];
        if let Some((at, size, screen)) = at
            && own.shown
        {
            // At its usual height, as `place` takes it.
            let h = f64::from(size.width) * PIECES[i].size.1 / PIECES[i].size.0;
            let now = Rect { x: at.x, y: at.y, w: size.width as i32, h: h.round() as i32 };
            places[i] = game.or(screen).map(|game| pos_of(now, game));
        }
        own.at = None;
    }
    Ok(places)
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
    fn the_panel_is_there_only_when_expanded_with_something_to_say() {
        let with = |overlay_mode, overlay_parts| has_panel(&Settings { overlay_mode, overlay_parts, ..Default::default() });
        let none = OverlayParts { session: false, progress: false, loot: false, drops: false, tally: true, feed: true };
        assert!(with(OverlayMode::Expanded, OverlayParts::default()));
        assert!(with(OverlayMode::Expanded, OverlayParts { drops: true, ..none }));
        assert!(!with(OverlayMode::Expanded, none), "gold and kills belong to the band");
        assert!(!with(OverlayMode::Compact, OverlayParts::default()));
    }

    #[test]
    fn its_top_stays_when_it_grows() {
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
