/// Each window may call only the commands its file in `capabilities/` lists.
const COMMANDS: &[&str] = &[
    "ready",
    "get_state",
    "get_session",
    "get_history",
    "start_session",
    "end_session",
    "answer_question",
    "rename_session",
    "delete_session",
    "get_settings",
    "save_settings",
    "pick_folder",
    "move_overlay",
    "overlay_ready",
    "finish_moving",
];

fn main() {
    let commands = tauri_build::AppManifest::new().commands(COMMANDS);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)) {
        panic!("{e:#}");
    }
}
