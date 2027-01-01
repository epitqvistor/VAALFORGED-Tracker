//! What the main window may ask for.

use crate::Shared;
use crate::desk::{AppState, Storage};
use crate::overlay;
use crate::settings::{FolderCheck, OverlayMode, Settings};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tracker_core::events::Rarity;
use tracker_core::stash::StashView;
use tracker_core::views::{self, Find, HistoryRow, LootView, PricesView, RunView, Scope, SessionView};

type Answer<T> = Result<T, String>;

/// The first call of the window: it is drawn now and can be shown.
#[tauri::command(async)]
pub fn ready(window: WebviewWindow) {
    crate::show(&window);
}

#[tauri::command(async)]
pub fn get_state(shared: State<Shared>) -> AppState {
    shared.desk().state(crate::now())
}

#[tauri::command(async)]
pub fn get_session(shared: State<Shared>, id: i64) -> Answer<SessionView> {
    let mut desk = shared.desk();
    let divine = desk.divine(crate::now());
    desk.act(|e| views::session(e.store(), e.data(), id, crate::now(), divine))?.ok_or_else(|| "That session is gone.".into())
}

#[tauri::command(async)]
pub fn get_history(shared: State<Shared>) -> Answer<Vec<HistoryRow>> {
    let mut desk = shared.desk();
    let divine = desk.divine(crate::now());
    desk.act(|e| views::history(e.store(), e.data(), divine))
}

/// Every map of every session, oldest first.
#[tauri::command(async)]
pub fn get_runs(shared: State<Shared>) -> Answer<Vec<RunView>> {
    let mut desk = shared.desk();
    let divine = desk.divine(crate::now());
    desk.act(|e| views::runs(e.store(), e.data(), crate::now(), divine))
}

/// Loot by kind of item, of one session or map or of everything.
#[tauri::command(async)]
pub fn get_loot(shared: State<Shared>, session: Option<i64>, map: Option<String>) -> Answer<LootView> {
    shared.desk().act(|e| {
        e.prices();
        views::loot(e.store(), e.data(), e.known_prices(), crate::now(), &Scope { session, map })
    })
}

#[tauri::command(async)]
pub fn get_finds(shared: State<Shared>, base: String, name: String, rarity: Rarity, session: Option<i64>) -> Answer<Vec<Find>> {
    let mut desk = shared.desk();
    let divine = desk.divine(crate::now());
    desk.act(|e| views::finds(e.store(), e.data(), crate::now(), divine, &base, &name, rarity, session))
}

#[tauri::command(async)]
pub fn get_prices(shared: State<Shared>) -> Answer<Option<PricesView>> {
    shared.desk().act(|e| Ok(views::prices(e.prices())))
}

#[tauri::command(async)]
pub fn get_stash(shared: State<Shared>) -> Answer<Vec<StashView>> {
    shared.desk().stashes(crate::now())
}

#[tauri::command(async)]
pub fn get_storage(shared: State<Shared>) -> Answer<Storage> {
    shared.desk().storage()
}

/// Writes every pickup into a file the player names. `None` when they closed the dialog.
#[tauri::command(async)]
pub fn export_loot(app: AppHandle, window: WebviewWindow) -> Answer<Option<String>> {
    let dialog = app.dialog().file().set_parent(&window).set_title("Export all loot");
    let Some(picked) = dialog.add_filter("Table (CSV)", &["csv"]).set_file_name("vaalforged-loot.csv").blocking_save_file()
    else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    // Made in memory first, so that a slow disk does not hold up the tracking.
    let mut table = Vec::new();
    app.state::<Shared>().desk().act(|e| views::export(e.store(), e.data(), crate::now(), &mut table))?;
    std::fs::write(&path, table).map_err(|e| format!("The file could not be written: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command(async)]
pub fn start_session(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    shared.desk().act(|e| e.start_session(crate::now()))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn end_session(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    shared.desk().act(|e| e.end_session(crate::now()))?;
    crate::publish(&app);
    Ok(())
}

/// Nothing counts until `resume_session`.
#[tauri::command(async)]
pub fn pause_session(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    shared.desk().act(|e| e.pause_session(crate::now()))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn resume_session(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    shared.desk().act(|e| e.resume_session(crate::now()))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn answer_question(app: AppHandle, shared: State<Shared>, keep_going: bool) -> Answer<()> {
    shared.desk().act(|e| e.answer(keep_going))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn rename_session(app: AppHandle, shared: State<Shared>, id: i64, name: String) -> Answer<()> {
    let name: String = name.chars().take(60).collect();
    shared.desk().act(|e| e.rename(id, &name))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn delete_session(app: AppHandle, shared: State<Shared>, id: i64) -> Answer<()> {
    shared.desk().act(|e| e.delete(id))?;
    crate::publish(&app);
    Ok(())
}

/// Takes one map out of its session.
#[tauri::command(async)]
pub fn remove_map(app: AppHandle, shared: State<Shared>, id: i64) -> Answer<()> {
    shared.desk().act(|e| e.remove_map(id))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn reset_statistics(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    shared.desk().act(|e| e.reset(crate::now()))?;
    crate::publish(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn get_settings(shared: State<Shared>) -> Settings {
    shared.desk().settings.clone()
}

/// The folder and the window's place are not the page's to set; `pick_folder` and the window itself do that.
#[tauri::command(async)]
pub fn save_settings(app: AppHandle, shared: State<Shared>, settings: Settings) {
    let recoloured = {
        let mut desk = shared.desk();
        let old = desk.settings.clone();
        desk.settings = Settings {
            folder: old.folder,
            window: old.window,
            maximized: old.maximized,
            overlay_pos: old.overlay_pos,
            kills_pos: old.kills_pos,
            panel_pos: old.panel_pos,
            ..settings
        };
        desk.settings.tidy();
        desk.save_settings();
        old.theme != desk.settings.theme
    };
    if recoloured {
        crate::reshape(&app);
    }
    crate::publish(&app);
}

#[tauri::command(async)]
pub fn move_overlay(app: AppHandle) -> Answer<()> {
    overlay::start_moving(&app).map_err(|e| e.to_string())
}

/// The windows over the game go back to where they were at first.
#[tauri::command(async)]
pub fn reset_overlay(app: AppHandle, shared: State<Shared>) {
    let mut desk = shared.desk();
    (desk.settings.overlay_pos, desk.settings.kills_pos, desk.settings.panel_pos) = (None, None, None);
    desk.save_settings();
    drop(desk);
    crate::publish(&app);
}

/// From the overlay or its panel: how tall the page is.
#[tauri::command(async)]
pub fn overlay_height(app: AppHandle, window: WebviewWindow, height: f64) {
    overlay::set_height(&app, window.label(), height);
}

/// From the overlay while it is being placed: its mode and size.
#[tauri::command(async)]
pub fn change_overlay(app: AppHandle, shared: State<Shared>, mode: OverlayMode, scale: f32) {
    let settings = {
        let mut desk = shared.desk();
        (desk.settings.overlay_mode, desk.settings.overlay_scale) = (mode, scale);
        desk.settings.tidy();
        desk.save_settings();
        desk.settings.clone()
    };
    let _ = app.emit_to("main", "settings", settings);
}

/// From the overlay: its page is loaded.
#[tauri::command(async)]
pub fn overlay_ready(app: AppHandle) {
    overlay::redraw(&app);
}

/// From the overlay: the player is done dragging it.
#[tauri::command(async)]
pub fn finish_moving(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    let [band, kills, panel] = overlay::finish_moving(&app).map_err(|e| e.to_string())?;
    let mut desk = shared.desk();
    desk.settings.overlay_pos = band.or(desk.settings.overlay_pos);
    desk.settings.kills_pos = kills.or(desk.settings.kills_pos);
    desk.settings.panel_pos = panel.or(desk.settings.panel_pos);
    desk.save_settings();
    Ok(())
}

/// `None` when the player closed the dialog.
#[tauri::command(async)]
pub fn pick_folder(app: AppHandle, window: WebviewWindow) -> Answer<Option<FolderCheck>> {
    let Some(picked) = app.dialog().file().set_parent(&window).set_title("Choose the LocalExile folder").blocking_pick_folder()
    else {
        return Ok(None);
    };
    let folder = picked.into_path().map_err(|e| e.to_string())?;
    let check = app.state::<Shared>().desk().choose_folder(&folder);
    if check == FolderCheck::Ok {
        app.state::<Shared>().open_art();
        overlay::reload(&app);
        crate::reshape(&app);
        crate::publish(&app);
    }
    Ok(Some(check))
}
