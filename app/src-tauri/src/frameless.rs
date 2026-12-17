//! A window without any frame of Windows. The library keeps a caption on every window and only hides it; while the overlay
//! is dragged Windows drew it all the same, in the looks of Windows 7.
#![allow(unsafe_code)]

use tauri::WebviewWindow;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_NCACTIVATE, WM_NCPAINT, WM_STYLECHANGING, WS_CAPTION, WS_EX_WINDOWEDGE,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

/// On the thread that made the window.
pub fn strip(window: &WebviewWindow) {
    if let Ok(handle) = window.hwnd() {
        bare(HWND(handle.0));
    }
}

fn bare(window: HWND) {
    // SAFETY: the window is alive, and `styles` takes no data of ours. A failure leaves the window as it was.
    unsafe {
        if !SetWindowSubclass(window, Some(styles), 1, 0).as_bool() {
            return;
        }
        // Setting them again sends them through `styles`.
        for which in [GWL_STYLE, GWL_EXSTYLE] {
            SetWindowLongPtrW(window, which, GetWindowLongPtrW(window, which));
        }
        let only_the_frame = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = SetWindowPos(window, None, 0, 0, 0, 0, only_the_frame);
    }
}

/// Windows' own orders to draw a caption and a frame; they have no name in its headers.
const DRAW_CAPTION: u32 = 0xAE;
const DRAW_FRAME: u32 = 0xAF;

/// The library sets its styles anew at every change, so the frame is taken out each time. Windows draws a caption even on a
/// window that has none, so that is not left to it either.
unsafe extern "system" fn styles(window: HWND, message: u32, which: WPARAM, new: LPARAM, _id: usize, _data: usize) -> LRESULT {
    // SAFETY: with this message Windows hands over a STYLESTRUCT that may be changed.
    unsafe {
        match message {
            WM_NCPAINT | DRAW_CAPTION | DRAW_FRAME => return LRESULT(0),
            // -1: note that it is active or not, and draw nothing.
            WM_NCACTIVATE => return DefSubclassProc(window, message, which, LPARAM(-1)),
            _ => {}
        }
        if message == WM_STYLECHANGING {
            let new = &mut *(new.0 as *mut STYLESTRUCT);
            if which.0 as i32 == GWL_STYLE.0 {
                new.styleNew &= !(WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0;
                new.styleNew |= WS_POPUP.0;
            } else {
                new.styleNew &= !WS_EX_WINDOWEDGE.0;
            }
        }
        DefSubclassProc(window, message, which, new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW};
    use windows::core::w;

    #[test]
    fn the_caption_does_not_come_back() {
        // SAFETY: a hidden window of this thread, gone at the end.
        unsafe {
            let window =
                CreateWindowExW(WS_EX_TOPMOST, w!("STATIC"), w!(""), WS_OVERLAPPEDWINDOW, 0, 0, 90, 90, None, None, None, None)
                    .unwrap();
            let caption = |w| GetWindowLongPtrW(w, GWL_STYLE) as u32 & (WS_CAPTION | WS_SYSMENU).0;
            assert_ne!(caption(window), 0);
            bare(window);
            assert_eq!(caption(window), 0);
            SetWindowLongPtrW(window, GWL_STYLE, WS_OVERLAPPEDWINDOW.0 as isize);
            assert_eq!(caption(window), 0, "also when the library sets it again");
            assert_ne!(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0, 0, "the rest stays");
            DestroyWindow(window).unwrap();
        }
    }
}
