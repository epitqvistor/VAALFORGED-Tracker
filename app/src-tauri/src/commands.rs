//! What the main window may ask for.

use crate::Shared;
use crate::desk::AppState;
use crate::overlay;
use crate::settings::{FolderCheck, Settings};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tracker_core::views::{self, HistoryRow, SessionView};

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

/// From the overlay: its page is loaded.
#[tauri::command(async)]
pub fn overlay_ready(app: AppHandle) {
    overlay::redraw(&app);
}

/// From the overlay: the player is done dragging it.
#[tauri::command(async)]
pub fn finish_moving(app: AppHandle, shared: State<Shared>) -> Answer<()> {
    if let Some(pos) = overlay::finish_moving(&app).map_err(|e| e.to_string())? {
        let mut desk = shared.desk();
        desk.settings.overlay_pos = Some(pos);
        desk.save_settings();
    }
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
        if let Some(window) = app.get_webview_window("overlay") {
            let _ = window.reload();
        }
        crate::reshape(&app);
        crate::publish(&app);
    }
    Ok(Some(check))
}
