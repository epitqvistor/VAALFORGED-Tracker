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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayMode {
    /// The band alone.
    #[default]
    Compact,
    /// The band with a panel under it.
    Expanded,
}

/// What the overlay shows besides its band.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayParts {
    pub session: bool,
    pub progress: bool,
    pub loot: bool,
    pub drops: bool,
    /// Gold and killed monsters, under the band in both modes.
    pub tally: bool,
    /// Pickups that fall in under the band.
    pub feed: bool,
}

impl Default for OverlayParts {
    fn default() -> Self {
        Self { session: true, progress: true, loot: true, drops: true, tally: true, feed: true }
    }
}

/// What values are written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Currency {
    /// Chaos Orbs, and Divine Orbs from one up.
    #[default]
    Auto,
    Chaos,
    Divine,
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
    pub overlay_mode: OverlayMode,
    pub overlay_opacity: f32,
    pub overlay_parts: OverlayParts,
    /// The window that counts monsters by rarity.
    pub kills: bool,
    /// Where its middle is. `None`: at the left edge.
    pub kills_pos: Option<(f32, f32)>,
    /// Where the middle of the expanded mode's panel is. `None`: at the right edge.
    pub panel_pos: Option<(f32, f32)>,
    /// Announce valuable pickups only.
    pub overlay_valuable_only: bool,
    /// From this many Chaos Orbs a pickup counts as valuable.
    pub valuable_from: f64,
    pub currency: Currency,
    /// The league whose prices count.
    pub prices: tracker_core::prices::Whose,
    /// The first map starts a session by itself.
    pub auto_start: bool,
    /// Ask GitHub for a newer version when the program starts.
    pub check_updates: bool,
    /// Count what other mods (auto-loot, auto-stash, a loot pet) pick up for the player.
    pub count_taken: bool,
    /// What the player leaves out of the loot and its value.
    pub hidden: tracker_core::gamedata::Hidden,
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
            overlay_mode: OverlayMode::Compact,
            overlay_opacity: 1.0,
            overlay_parts: OverlayParts::default(),
            kills: true,
            kills_pos: None,
            panel_pos: None,
            overlay_valuable_only: false,
            valuable_from: 20.0,
            currency: Currency::Auto,
            prices: Default::default(),
            auto_start: true,
            check_updates: true,
            count_taken: false,
            hidden: Default::default(),
            window: None,
            maximized: false,
        }
    }
}

impl Settings {
    /// What cannot be understood gets its default, and the file as it was is kept as `settings.json.bad`.
    pub fn load(file: &Path) -> Settings {
        let Ok(text) = fs::read(file) else { return Settings::default() };
        let mut settings = serde_json::from_slice(&text).unwrap_or_else(|_| {
            let _ = fs::copy(file, file.with_extension("json.bad"));
            let known: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&text).unwrap_or_default();
            known.into_iter().fold(Settings::default(), |good, (key, value)| {
                let Ok(serde_json::Value::Object(mut all)) = serde_json::to_value(&good) else { return good };
                all.insert(key, value);
                serde_json::from_value(all.into()).unwrap_or(good)
            })
        });
        settings.tidy();
        settings
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        let new = file.with_extension("json.new");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, file)
    }

    /// Tells the engine what of this is its business.
    pub fn apply(&self, engine: &mut tracker_core::engine::Engine) {
        engine.start_by_hand(!self.auto_start);
        engine.hide(self.hidden.clone());
        engine.count_taken(self.count_taken);
        engine.choose_prices(self.prices.clone());
    }

    pub fn tidy(&mut self) {
        self.overlay_scale = if self.overlay_scale.is_finite() { self.overlay_scale.clamp(0.8, 1.5) } else { 1.0 };
        let opacity = self.overlay_opacity;
        self.overlay_opacity = if opacity.is_finite() { opacity.clamp(0.4, 1.0) } else { 1.0 };
        self.valuable_from = if self.valuable_from.is_finite() { self.valuable_from.clamp(1.0, 1e6) } else { 20.0 };
        for pos in [&mut self.overlay_pos, &mut self.kills_pos, &mut self.panel_pos] {
            *pos = pos.filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y));
        }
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
        if let Some(screen) = screens.iter().find(|s| seen(s)) {
            // The upper edge is what the window is moved by.
            return Rect { y: was.y.max(screen.y), ..was };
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
    fn one_bad_value_does_not_cost_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, r#"{"folder":"D:/LocalExile","overlayMode":"huge","valuableFrom":null,"overlayPos":[0.2,0.3]}"#)
            .unwrap();
        let s = Settings::load(&file);
        assert_eq!((s.folder, s.overlay_pos), (Some("D:/LocalExile".into()), Some((0.2, 0.3))));
        assert_eq!((s.overlay_mode, s.valuable_from), (OverlayMode::Compact, 20.0));
        assert!(file.with_extension("json.bad").exists());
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
            overlay_mode: OverlayMode::Expanded,
            overlay_opacity: 0.7,
            overlay_parts: OverlayParts { loot: false, ..OverlayParts::default() },
            kills: false,
            kills_pos: Some((0.1, 0.6)),
            panel_pos: Some((0.8, 0.3)),
            overlay_valuable_only: true,
            valuable_from: 75.0,
            currency: Currency::Chaos,
            prices: tracker_core::prices::Whose::League("Covens".into()),
            auto_start: false,
            check_updates: false,
            count_taken: true,
            hidden: tracker_core::gamedata::Hidden {
                categories: vec![tracker_core::gamedata::Category::Map],
                items: vec![tracker_core::gamedata::HiddenItem { base: "b".into(), name: "n".into() }],
            },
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
        fs::write(&file, r#"{"theme":"stars","overlayScale":9,"overlayPos":[4,0.5],"panelPos":[0.5,-1],"later":1}"#).unwrap();
        let s = Settings::load(&file);
        assert_eq!((s.theme, s.animations, s.overlay_scale, s.overlay_pos), (Theme::Stars, true, 1.5, None));
        assert_eq!(s.panel_pos, None);
    }

    /// Settings of 0.1 keep what they say, and the new ones start as the program was before.
    #[test]
    fn settings_of_the_first_version() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(
            &file,
            r#"{"folder":"D:/LocalExile","theme":"stars","animations":false,"overlay":true,"overlayScale":1.2,"overlayPos":[0.3,0.7],
                "window":{"x":1,"y":2,"w":1300,"h":1010},"maximized":true}"#,
        )
        .unwrap();
        let s = Settings::load(&file);
        assert_eq!((s.overlay_scale, s.overlay_pos, s.maximized), (1.2, Some((0.3, 0.7)), true));
        assert_eq!(s.window, Some(Rect { x: 1, y: 2, w: 1300, h: 1010 }));
        assert_eq!((s.overlay_mode, s.overlay_opacity, s.auto_start), (OverlayMode::Compact, 1.0, true));
        assert_eq!((s.hidden, s.count_taken, s.prices), (Default::default(), false, tracker_core::prices::Whose::Auto));
        assert_eq!((s.kills, s.kills_pos, s.overlay_parts.tally, s.check_updates), (true, None, true, true));
    }

    #[test]
    fn a_window_above_the_screen_comes_down() {
        let was = Rect { x: 100, y: -400, w: 1300, h: 1000 };
        assert_eq!(place_window(Some(was), (1292, 1004), &[ONE]), Rect { y: 0, ..was });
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
