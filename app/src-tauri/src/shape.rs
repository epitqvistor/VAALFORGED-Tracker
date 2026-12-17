//! The window's outline: the frame with its two crests. Clicks beside a crest reach whatever is behind.
#![allow(unsafe_code)]

use tauri::WebviewWindow;
use tracker_art::{ArtCache, Outline, Theme};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HRGN, RGN_OR, SetWindowRgn};

// As in ui/src/base.css, in its pixels.
const ABOVE: f64 = 61.2;
const BELOW: f64 = 40.8;
const CREST: f64 = 0.8296;
const TUCK: f64 = 3.4;

/// How large the frame is drawn in a window of this height (in the page's pixels); `frameScale` in ui/src/frame.ts.
fn frame_scale(height: f64) -> f64 {
    (height / 1004.0).clamp(0.72, 1.0)
}

pub struct Crests {
    top: Outline,
    bottom: Outline,
}

impl Crests {
    pub fn load(art: &ArtCache, theme: Theme) -> Option<Crests> {
        let name = match theme {
            Theme::Red => "red",
            Theme::Stars => "stars",
        };
        let piece = |p: &str| art.outline(&format!("ui/{name}/{p}"));
        Some(Crests { top: piece("crest-top")?, bottom: piece("crest-bottom")? })
    }
}

/// The rectangles (left, top, right, bottom) that make up the window, in screen pixels.
fn parts(crests: Option<&Crests>, (w, h): (i32, i32), scale: f64) -> Vec<[i32; 4]> {
    let scale = scale * frame_scale(f64::from(h) / scale);
    let px = |css: f64| (css * scale).round() as i32;
    let mut parts = vec![[0, px(ABOVE), w, h - px(BELOW)]];
    let Some(c) = crests else { return parts };
    let mut crest = |o: &Outline, top: i32| {
        let size = CREST * scale;
        let left = f64::from(w) / 2.0 - f64::from(o.width) * size / 2.0;
        for y in 0..(o.rows.len() as f64 * size).ceil() as i32 {
            if let Some(Some((from, to))) = o.rows.get((f64::from(y) / size) as usize) {
                let x = |column: f64| left + column * size;
                parts.push([x(f64::from(*from)).floor() as i32, top + y, x(f64::from(*to) + 1.0).ceil() as i32, top + y + 1]);
            }
        }
    };
    crest(&c.top, px(ABOVE + TUCK) - (c.top.rows.len() as f64 * CREST * scale).round() as i32);
    crest(&c.bottom, h - px(BELOW + TUCK));
    parts
}

/// Cuts the window to its outline; a maximised window is a plain rectangle.
pub fn apply(window: &WebviewWindow, crests: Option<&Crests>, zoom: f64) {
    let (Ok(handle), Ok(size), Ok(scale)) = (window.hwnd(), window.outer_size(), window.scale_factor()) else { return };
    let maximized = window.is_maximized().unwrap_or(false);
    let size = (size.width as i32, size.height as i32);
    // SAFETY: the window is alive while `window` is. Windows takes over the region given to SetWindowRgn; the ones merged
    // into it are deleted here.
    unsafe {
        let mut whole: Option<HRGN> = None;
        if !maximized {
            for [l, t, r, b] in parts(crests, size, scale * zoom) {
                let part = CreateRectRgn(l, t, r, b);
                match whole {
                    None => whole = Some(part),
                    Some(w) => {
                        CombineRgn(Some(w), Some(w), Some(part), RGN_OR);
                        let _ = DeleteObject(part.into());
                    }
                }
            }
        }
        SetWindowRgn(HWND(handle.0), whole, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crest(width: u32, rows: Vec<Option<(u32, u32)>>) -> Outline {
        Outline { width, rows }
    }

    #[test]
    fn without_pictures_it_is_the_frame() {
        assert_eq!(parts(None, (1292, 1004), 1.0), [[0, 61, 1292, 963]]);
    }

    #[test]
    fn a_low_window_has_a_smaller_frame() {
        assert_eq!(parts(None, (1280, 720), 1.0), [[0, 44, 1280, 691]]);
        assert_eq!(parts(None, (2560, 1440), 2.0), [[0, 88, 2560, 1381]]);
    }

    #[test]
    fn crests_stand_in_the_middle_and_touch_the_frame() {
        let c = Crests { top: crest(100, vec![Some((40, 59)); 50]), bottom: crest(60, vec![None, Some((0, 59)), None]) };
        let p = parts(Some(&c), (2584, 2008), 2.0);
        let top: Vec<_> = p[1..].iter().filter(|r| r[1] < 1000).collect();
        assert_eq!(top.last().unwrap()[3], 129, "reaches {TUCK} px into the frame, at twice the size");
        assert!(top.iter().all(|r| (r[0] + r[2] - 2584).abs() <= 1), "{top:?}");
        let bottom: Vec<_> = p[1..].iter().filter(|r| r[1] > 1000).collect();
        assert!(bottom.iter().all(|r| r[1] >= 2008 - 89 && r[3] <= 2008));
        assert!(!bottom.is_empty());
    }
}
