/// Each window may call only the commands its file in `capabilities/` lists.
const COMMANDS: &[&str] = &[
    "ready",
    "get_state",
    "get_session",
    "get_history",
    "start_session",
    "end_session",
    "pause_session",
    "resume_session",
    "answer_question",
    "rename_session",
    "delete_session",
    "remove_map",
    "get_settings",
    "save_settings",
    "pick_folder",
    "move_overlay",
    "overlay_ready",
    "finish_moving",
    "get_runs",
    "get_loot",
    "get_finds",
    "get_prices",
    "get_stash",
    "get_storage",
    "export_loot",
    "reset_overlay",
    "overlay_height",
    "change_overlay",
    "reset_statistics",
    "check_update",
    "install_update",
];

fn main() {
    let commands = tauri_build::AppManifest::new().commands(COMMANDS);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)) {
        panic!("{e:#}");
    }
}
