//! Vaalforged Tracker: windows around `tracker-core` and `tracker-art`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art_protocol;
mod commands;
mod desk;
mod frameless;
mod game_window;
mod offers;
mod overlay;
mod settings;
mod shape;
mod updates;

use desk::Desk;
use settings::Rect;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tracker_art::ArtCache;
use tracker_core::engine::Update;
use tracker_core::views::overlay_of;

/// The window with its frame, in the pixels of the page, and the smallest one that still fits everything.
const SIZE: (f64, f64) = (1440.0, 940.0);
const MIN_SIZE: (f64, f64) = (1120.0, 680.0);

pub struct Shared {
    desk: Mutex<Desk>,
    art: Mutex<Option<Arc<ArtCache>>>,
    crests: Mutex<Option<Arc<shape::Crests>>>,
    /// The page is drawn smaller on a screen that cannot hold it.
    zoom: Mutex<f64>,
    overlay: Mutex<overlay::Overlay>,
    /// A click changed something; the next round of `follow` sends it on.
    changed: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn open() -> Shared {
        let dir = desk::dev_path("TRACKER_DATA_DIR")
            .or_else(|| std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Vaalforged Tracker")))
            .unwrap_or_else(|| "Vaalforged Tracker".into());
        let shared = Shared {
            desk: Mutex::new(Desk::open(&dir)),
            art: Mutex::default(),
            crests: Mutex::default(),
            zoom: Mutex::new(1.0),
            overlay: Mutex::default(),
            changed: AtomicBool::new(false),
        };
        shared.open_art();
        shared
    }

    pub fn desk(&self) -> MutexGuard<'_, Desk> {
        lock(&self.desk)
    }

    pub fn overlay(&self) -> MutexGuard<'_, overlay::Overlay> {
        lock(&self.overlay)
    }

    pub fn art(&self) -> Option<Arc<ArtCache>> {
        lock(&self.art).clone()
    }

    /// A copy, so that the lock is free while a window is asked about its size: that can wait for the main thread, which
    /// takes the same lock when the window is resized.
    fn crests(&self) -> Option<Arc<shape::Crests>> {
        lock(&self.crests).clone()
    }

    /// Follows the chosen folder.
    pub fn open_art(&self) {
        let desk = self.desk();
        let art = desk.folder().map(|f| Arc::new(ArtCache::new(&f.join("Client"), &desk.cache_dir())));
        drop(desk);
        *lock(&self.art) = art;
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Sends the page what it should show.
pub fn publish(app: &AppHandle) {
    let state = app.state::<Shared>().desk().state(now());
    let _ = app.emit_to("main", "state", state);
    app.state::<Shared>().changed.store(true, Ordering::Relaxed);
}

/// Cuts the window to the crests of the chosen theme.
pub fn reshape(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let theme = shared.desk().settings.theme;
    let crests = shared.art().and_then(|a| shape::Crests::load(&a, theme));
    *lock(&shared.crests) = crests.map(Arc::new);
    outline(app);
}

fn outline(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let shared = app.state::<Shared>();
        let zoom = *lock(&shared.zoom);
        shape::apply(&window, shared.crests().as_deref(), zoom);
    }
}

/// Shows the window once; later calls do nothing.
pub fn show(window: &WebviewWindow) {
    if !window.is_visible().unwrap_or(true) {
        if window.state::<Shared>().desk().settings.maximized {
            let _ = window.maximize();
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn open_window(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("main.html".into()))
        .title("Vaalforged Tracker")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .visible(false)
        .inner_size(SIZE.0, SIZE.1)
        .build()?;

    let mut screens = window.available_monitors()?;
    let first = window.primary_monitor()?.map(|m| *m.position());
    screens.sort_by_key(|m| Some(*m.position()) != first);
    let areas: Vec<Rect> = screens
        .iter()
        .map(|m| {
            let a = m.work_area();
            Rect { x: a.position.x, y: a.position.y, w: a.size.width as i32, h: a.size.height as i32 }
        })
        .collect();
    let scale = screens.first().map_or(1.0, |m| m.scale_factor());
    let shared = app.state::<Shared>();
    let was = shared.desk().settings.window;
    let place = settings::place_window(was, ((SIZE.0 * scale) as i32, (SIZE.1 * scale) as i32), &areas);

    let screen = areas.iter().find(|a| a.x <= place.x + place.w / 2 && place.x + place.w / 2 < a.x + a.w).or(areas.first());
    let zoom = screen.map_or(1.0, |a| (f64::from(a.w) / scale / MIN_SIZE.0).min(f64::from(a.h) / scale / MIN_SIZE.1).min(1.0));
    *lock(&shared.zoom) = zoom;
    if zoom < 1.0 {
        window.set_zoom(zoom)?;
    }
    window.set_min_size(Some(LogicalSize::new(MIN_SIZE.0 * zoom, MIN_SIZE.1 * zoom)))?;
    window.set_position(PhysicalPosition::new(place.x, place.y))?;
    window.set_size(PhysicalSize::new(place.w as u32, place.h as u32))?;

    let app = app.clone();
    let this = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => outline(&app),
        WindowEvent::CloseRequested { .. } => {
            remember_place(&this);
            app.exit(0);
        }
        _ => {}
    });
    Ok(())
}

fn remember_place(window: &WebviewWindow) {
    let shared = window.state::<Shared>();
    let mut desk = shared.desk();
    desk.settings.maximized = window.is_maximized().unwrap_or(false);
    if !desk.settings.maximized
        && !window.is_minimized().unwrap_or(true)
        && let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size())
    {
        desk.settings.window = Some(Rect { x: at.x, y: at.y, w: size.width as i32, h: size.height as i32 });
    }
    desk.save_settings();
}

/// Reads the mod's files and tells the windows what changed.
fn follow(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let mut sent = (String::new(), 0);
    let mut moving = None;
    let mut view = None;
    let mut round = 0u32;
    loop {
        let folder = shared.desk().folder().map(PathBuf::from);
        let game = folder.as_deref().and_then(game_window::game_in_front);
        let now = now();
        let updates = shared.desk().tick(now, game.is_some());
        for update in &updates {
            // Loot caught up on after a late start makes no sparks.
            if let Update::Looted { t, chaos, pickup, .. } = update
                && now - t < 10_000
            {
                let _ = app.emit_to("main", "looted", chaos.map(|c| c * f64::from(pickup.count)));
            }
        }
        if !updates.is_empty() || round.is_multiple_of(20) || shared.changed.swap(false, Ordering::Relaxed) {
            let (state, telling) = {
                let mut desk = shared.desk();
                (desk.state(now), desk.settings.valuable_from)
            };
            // The page counts the seconds itself, so time going by is no news; once a minute it is told anyway.
            let news = state.outline();
            if !updates.is_empty() || news != sent.0 || now - sent.1 > 60_000 {
                let _ = app.emit_to("main", "state", &state);
                sent = (news, now);
            }
            view = state.session.as_ref().map(|s| overlay_of(s, telling));
        }
        let settings = shared.desk().settings.clone();
        if let Err(e) = overlay::follow(app, &settings, game, view.as_ref()) {
            eprintln!("overlay: {e}");
        }
        if let Some(window) = app.get_webview_window("main") {
            let seen = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false) && game.is_none();
            if moving != Some(seen) {
                let _ = app.emit_to("main", "motion", seen);
                moving = Some(seen);
            }
        }
        if round.is_multiple_of(240)
            && let Some(art) = shared.art()
        {
            art.rest();
        }
        round = round.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Found::default())
        .register_asynchronous_uri_scheme_protocol("art", art_protocol::answer)
        .invoke_handler(tauri::generate_handler![
            commands::ready,
            commands::get_state,
            commands::get_session,
            commands::get_history,
            commands::start_session,
            commands::end_session,
            commands::pause_session,
            commands::resume_session,
            commands::answer_question,
            commands::rename_session,
            commands::delete_session,
            commands::remove_map,
            commands::get_settings,
            commands::save_settings,
            commands::pick_folder,
            commands::move_overlay,
            commands::overlay_ready,
            commands::finish_moving,
            commands::get_runs,
            commands::get_loot,
            commands::get_finds,
            commands::get_prices,
            commands::get_stash,
            commands::get_storage,
            commands::export_loot,
            commands::reset_overlay,
            commands::overlay_height,
            commands::change_overlay,
            commands::reset_statistics,
            updates::check_update,
            updates::install_update,
        ])
        .setup(|app| {
            // Not before a second start of the program has handed over to the first and left.
            app.manage(Shared::open());
            open_window(app.handle())?;
            overlay::open(app.handle())?;
            let handle = app.handle().clone();
            std::thread::spawn(move || offers::keep(&handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || offers::keep_exchange(&handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                reshape(&handle);
                follow(&handle);
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = app {
        game_window::say(&format!("Vaalforged Tracker could not start: {e}"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crests_are_free_while_the_window_is_cut() {
        let shared = Shared {
            desk: Mutex::new(Desk::open(tempfile::tempdir().unwrap().path())),
            art: Mutex::default(),
            crests: Mutex::default(),
            zoom: Mutex::new(1.0),
            overlay: Mutex::default(),
            changed: AtomicBool::new(false),
        };
        let _used_by_apply = shared.crests().as_deref();
        assert!(shared.crests.try_lock().is_ok());
    }
}
