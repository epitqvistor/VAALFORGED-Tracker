//! What the player chose, kept in `settings.json`, and where the window was.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tracker_art::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }

    /// Moved just enough to lie inside; what is too large keeps to the upper left.
    pub fn moved_into(self, other: Rect) -> Rect {
        Rect {
            x: self.x.min(other.x + other.w - self.w).max(other.x),
            y: self.y.min(other.y + other.h - self.h).max(other.y),
            ..self
        }
    }

    /// Width and height of what both cover; not above zero when they are apart.
    pub fn overlap(self, other: Rect) -> (i32, i32) {
        (
            (self.x + self.w).min(other.x + other.w) - self.x.max(other.x),
            (self.y + self.h).min(other.y + other.h) - self.y.max(other.y),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The LocalExile folder, the one with `Client` and `data`.
    pub folder: Option<PathBuf>,
    pub theme: Theme,
    pub animations: bool,
    pub overlay: bool,
    pub overlay_scale: f32,
    /// Where the overlay's middle is, from 0 to 1 of the game window. `None`: top centre.
    pub overlay_pos: Option<(f32, f32)>,
    /// The main window in screen pixels.
    pub window: Option<Rect>,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: None,
            theme: Theme::Red,
            animations: true,
            overlay: true,
            overlay_scale: 1.0,
            overlay_pos: None,
            window: None,
            maximized: false,
        }
    }
}

impl Settings {
    /// A damaged file is set aside as `settings.json.bad`, and the defaults are used.
    pub fn load(file: &Path) -> Settings {
        let Ok(text) = fs::read(file) else { return Settings::default() };
        let mut settings = serde_json::from_slice(&text).unwrap_or_else(|_| {
            let _ = fs::rename(file, file.with_extension("json.bad"));
            Settings::default()
        });
        settings.tidy();
        settings
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        let new = file.with_extension("json.new");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, file)
    }

    pub fn tidy(&mut self) {
        self.overlay_scale = if self.overlay_scale.is_finite() { self.overlay_scale.clamp(0.8, 1.5) } else { 1.0 };
        self.overlay_pos = self.overlay_pos.filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderCheck {
    Ok,
    MissingClientDb,
    MissingClient,
}

pub fn check_folder(dir: &Path) -> FolderCheck {
    if !dir.join("Client/Bundles2/_.index.bin").is_file() {
        FolderCheck::MissingClient
    } else if !dir.join("data/client.db").is_file() {
        FolderCheck::MissingClientDb
    } else {
        FolderCheck::Ok
    }
}

/// Where the main window opens: where it was, or in the middle of the first screen when that place is gone.
pub fn place_window(was: Option<Rect>, size: (i32, i32), screens: &[Rect]) -> Rect {
    if let Some(was) = was {
        let seen = |s: &Rect| {
            let (w, h) = was.overlap(*s);
            w >= 200 && h >= 150
        };
        if screens.iter().any(seen) {
            return was;
        }
    }
    let screen = screens.first().copied().unwrap_or(Rect { x: 0, y: 0, w: 1920, h: 1080 });
    let (w, h) = (size.0.min(screen.w), size.1.min(screen.h));
    Rect { x: screen.x + (screen.w - w) / 2, y: screen.y + (screen.h - h) / 2, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(check_folder(root), FolderCheck::MissingClient);
        fs::create_dir_all(root.join("Client/Bundles2")).unwrap();
        fs::write(root.join("Client/Bundles2/_.index.bin"), "").unwrap();
        assert_eq!(check_folder(root), FolderCheck::MissingClientDb);
        fs::create_dir_all(root.join("data")).unwrap();
        fs::write(root.join("data/client.db"), "").unwrap();
        assert_eq!(check_folder(root), FolderCheck::Ok);
    }

    #[test]
    fn settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        assert_eq!(Settings::load(&file), Settings::default());
        let s = Settings {
            folder: Some("D:/Gry/Łódź".into()),
            theme: Theme::Stars,
            animations: false,
            overlay: false,
            overlay_scale: 1.2,
            overlay_pos: Some((0.25, 0.5)),
            window: Some(Rect { x: -1500, y: 20, w: 1292, h: 1004 }),
            maximized: true,
        };
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file), s);
    }

    #[test]
    fn broken_settings_give_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, "{\"theme\":").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        assert_eq!(fs::read_to_string(dir.path().join("settings.json.bad")).unwrap(), "{\"theme\":");
    }

    #[test]
    fn older_settings_and_odd_numbers_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, r#"{"theme":"stars","overlayScale":9,"overlayPos":[4,0.5],"later":1}"#).unwrap();
        let s = Settings::load(&file);
        assert_eq!((s.theme, s.animations, s.overlay_scale, s.overlay_pos), (Theme::Stars, true, 1.5, None));
    }

    const ONE: Rect = Rect { x: 0, y: 0, w: 2560, h: 1392 };
    const TWO: Rect = Rect { x: 2560, y: 0, w: 2560, h: 1392 };

    #[test]
    fn window_returns_to_its_place() {
        let was = Rect { x: 2700, y: 100, w: 1300, h: 1000 };
        assert_eq!(place_window(Some(was), (1292, 1004), &[ONE, TWO]), was);
    }

    #[test]
    fn window_off_every_monitor_is_centred() {
        let was = Rect { x: 2700, y: 100, w: 1300, h: 1000 };
        let middle = Rect { x: 634, y: 194, w: 1292, h: 1004 };
        assert_eq!(place_window(Some(was), (1292, 1004), &[ONE]), middle);
        let sliver = Rect { x: 2540, ..was };
        assert_eq!(place_window(Some(sliver), (1292, 1004), &[ONE]), middle, "20 pixels are not enough to find it");
        assert_eq!(place_window(None, (1292, 1004), &[ONE, TWO]), middle);
    }

    #[test]
    fn window_fits_a_small_screen() {
        let small = Rect { x: 0, y: 0, w: 1366, h: 728 };
        assert_eq!(place_window(None, (1292, 1004), &[small]), Rect { x: 37, y: 0, w: 1292, h: 728 });
    }
}
