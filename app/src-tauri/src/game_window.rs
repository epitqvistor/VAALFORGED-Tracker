//! Finds the game's window. Windows is asked for its place and its program file, nothing else.
#![allow(unsafe_code)]

use crate::desk::dev_path;
use crate::settings::Rect;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, MB_ICONERROR, MessageBoxW,
};
use windows::core::{HSTRING, PWSTR, w};

/// Where the game draws, when the window in front belongs to a program under `<LocalExile>\Client`.
pub fn game_in_front(localexile: &Path) -> Option<Rect> {
    // SAFETY: plain queries about a window; each gets a valid place for its answer, and a window that closes meanwhile
    // gives an error.
    unsafe {
        let window = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        if !is_game(&program_of(process)?, localexile) {
            return None;
        }
        let (mut area, mut corner) = (RECT::default(), POINT::default());
        GetClientRect(window, &mut area).ok()?;
        ClientToScreen(window, &mut corner).ok().ok()?;
        (area.right > 0 && area.bottom > 0).then_some(Rect { x: corner.x, y: corner.y, w: area.right, h: area.bottom })
    }
}

fn program_of(process: u32) -> Option<PathBuf> {
    // SAFETY: the handle is closed on every way out, and the buffer outlives the call that fills it.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        let got = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        got.ok()?;
        Some(String::from_utf16_lossy(&name[..len as usize]).into())
    }
}

/// A plain message of Windows, for when the program has no window of its own to say it in.
pub fn say(text: &str) {
    // SAFETY: both texts outlive the call, which returns once the message is closed.
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("Vaalforged Tracker"), MB_ICONERROR);
    }
}

fn is_game(program: &Path, localexile: &Path) -> bool {
    if let Some(stand_in) = dev_path("TRACKER_GAME_EXE") {
        return inside(program, &stand_in);
    }
    inside(program, &localexile.join("Client"))
}

/// Case is ignored. Links are followed when the names alone do not match.
fn inside(path: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().replace('/', "\\").to_lowercase());
    lower(path).starts_with(lower(folder))
        || match (path.canonicalize(), folder.canonicalize()) {
            (Ok(p), Ok(f)) => lower(&p).starts_with(lower(&f)),
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_programs_in_the_client_folder_are_the_game() {
        let root = Path::new("D:\\LocalExile");
        assert!(is_game(Path::new("d:\\localexile\\client\\PathOfExile.exe"), root));
        assert!(is_game(Path::new("D:\\LocalExile\\Client\\x\\y.exe"), root));
        assert!(!is_game(Path::new("D:\\LocalExile\\Client2\\PathOfExile.exe"), root));
        assert!(!is_game(Path::new("D:\\LocalExile\\Waypoint.exe"), root));
    }

    #[test]
    fn this_program_knows_its_own_file() {
        assert!(inside(&program_of(std::process::id()).unwrap(), &std::env::current_exe().unwrap()));
    }
}
