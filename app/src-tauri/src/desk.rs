//! The tracker behind the windows: settings, the engine, and the state the main window draws.

use crate::settings::{FolderCheck, Settings, check_folder};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tracker_core::engine::{Engine, EngineError, Update};
use tracker_core::events::PriceTable;
use tracker_core::gamedata::GameData;
use tracker_core::prices::Prices;
use tracker_core::reader::event_files;
use tracker_core::views::{self, HistoryRow, SessionView};

/// With the game in front, the mod writes far more often than this.
const QUIET: i64 = 180_000;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub setup: Setup,
    pub session: Option<SessionView>,
    pub last_saved: Option<HistoryRow>,
    pub notice: Option<Notice>,
    /// Goes up when another folder is chosen: its pictures differ.
    pub art: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Setup {
    NeedsFolder,
    Ready,
    Failed { text: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Notice {
    ModNotRunning,
    NoPrices,
    Problem { text: String },
}

pub struct Desk {
    pub settings: Settings,
    dir: PathBuf,
    engine: Option<Engine>,
    setup: Setup,
    events: PathBuf,
    /// What went wrong in the last reading, until one goes well.
    problem: Option<String>,
    game_in_front_since: Option<i64>,
    pub art: u32,
}

impl Desk {
    /// `dir` is the program's own folder, made here if needed.
    pub fn open(dir: &Path) -> Desk {
        let _ = std::fs::create_dir_all(dir);
        let mut desk = Desk {
            settings: Settings::load(&dir.join("settings.json")),
            dir: dir.into(),
            engine: None,
            setup: Setup::NeedsFolder,
            events: PathBuf::new(),
            problem: None,
            game_in_front_since: None,
            art: 0,
        };
        desk.open_folder();
        desk
    }

    fn open_folder(&mut self) {
        self.engine = None; // before the history is opened again
        self.art += 1;
        let Some(folder) = self.settings.folder.clone().filter(|f| check_folder(f) == FolderCheck::Ok) else {
            self.setup = Setup::NeedsFolder;
            return;
        };
        self.events = dev_path("TRACKER_EVENTS_DIR").unwrap_or_else(|| folder.join("data/mods/vaalforged-tracker"));
        let engine = GameData::open(&folder.join("data/client.db")).map_err(|e| e.to_string()).and_then(|data| {
            let prices = Prices::new(folder.join("data/currency-exchange-rates.json"));
            Engine::open(&self.dir.join("history.db"), &self.events, prices, data).map_err(|e| e.to_string())
        });
        self.setup = match engine {
            Ok(engine) => {
                self.engine = Some(engine);
                Setup::Ready
            }
            Err(text) => Setup::Failed { text },
        };
    }

    pub fn choose_folder(&mut self, folder: &Path) -> FolderCheck {
        let check = check_folder(folder);
        if check == FolderCheck::Ok {
            self.settings.folder = Some(folder.into());
            self.save_settings();
            self.open_folder();
        }
        check
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.dir.join("settings.json")) {
            self.problem = Some(format!("The settings could not be saved: {e}"));
        }
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.dir.join("art")
    }

    /// The LocalExile folder, once it works.
    pub fn folder(&self) -> Option<&Path> {
        self.engine.as_ref().and(self.settings.folder.as_deref())
    }

    /// Takes in new events; called a few times a second.
    pub fn tick(&mut self, now: i64, game_in_front: bool) -> Vec<Update> {
        self.game_in_front_since = if game_in_front { self.game_in_front_since.or(Some(now)) } else { None };
        let Some(engine) = &mut self.engine else { return Vec::new() };
        match engine.poll() {
            Ok(updates) => {
                if self.problem.take().is_some() && updates.is_empty() {
                    return vec![Update::Changed];
                }
                updates
            }
            Err(e) => {
                let text = e.to_string();
                if self.problem.as_ref() == Some(&text) {
                    return Vec::new();
                }
                self.problem = Some(text);
                vec![Update::Changed]
            }
        }
    }

    pub fn state(&mut self, now: i64) -> AppState {
        let mut state = AppState { setup: self.setup.clone(), session: None, last_saved: None, notice: None, art: self.art };
        let Some(engine) = &mut self.engine else { return state };
        let prices = engine.prices();
        let (priced, divine) = (prices.available(), prices.divine(PriceTable::Current, now));
        let drawn = views::running(engine.store(), engine.data(), now, divine).and_then(|session| {
            state.last_saved = match session {
                None => views::last_saved(engine.store(), engine.data(), divine)?,
                Some(_) => None,
            };
            state.session = session;
            Ok(())
        });
        if let Err(e) = drawn {
            self.problem = Some(e.to_string());
        }
        let written = event_files(&self.events).is_ok_and(|f| !f.is_empty());
        state.notice = if let Some(text) = &self.problem {
            Some(Notice::Problem { text: text.clone() })
        } else if mod_is_silent(written, engine.last_line(), self.game_in_front_since, now) {
            Some(Notice::ModNotRunning)
        } else if !priced {
            Some(Notice::NoPrices)
        } else {
            None
        };
        state
    }

    pub fn engine(&mut self) -> Result<&mut Engine, String> {
        self.engine.as_mut().ok_or_else(|| "Choose the LocalExile folder first.".into())
    }

    /// What a Divine Orb is worth now, for loot from before there were prices.
    pub fn divine(&mut self, now: i64) -> Option<f64> {
        self.engine.as_mut()?.prices().divine(PriceTable::Current, now)
    }

    /// Runs one of the engine's actions for a click.
    pub fn act<T>(&mut self, act: impl FnOnce(&mut Engine) -> Result<T, EngineError>) -> Result<T, String> {
        act(self.engine()?).map_err(|e| e.to_string())
    }
}

fn mod_is_silent(written: bool, last_line: Option<i64>, game_in_front_since: Option<i64>, now: i64) -> bool {
    !written || game_in_front_since.is_some_and(|since| now - since.max(last_line.unwrap_or(since)) > QUIET)
}

/// A folder given to a debug build in place of the real one.
pub fn dev_path(name: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os(name).map(PathBuf::from) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_not_running() {
        let now = 10_000_000;
        assert!(mod_is_silent(false, None, None, now), "it never wrote anything");
        assert!(!mod_is_silent(true, Some(0), None, now), "the game is closed or behind");
        assert!(!mod_is_silent(true, Some(now - 30_000), Some(0), now));
        assert!(mod_is_silent(true, Some(now - 200_000), Some(0), now));
        assert!(!mod_is_silent(true, Some(0), Some(now - 60_000), now), "the game has only just come to the front");
        assert!(mod_is_silent(true, None, Some(now - 200_000), now));
    }

    #[test]
    fn without_a_folder_it_asks_for_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Desk::open(&dir.path().join("new"));
        assert_eq!(desk.state(0).setup, Setup::NeedsFolder);
        assert!(desk.tick(0, false).is_empty());
        assert!(desk.act(|e| e.start_session(0)).is_err());
        assert_eq!(desk.choose_folder(dir.path()), FolderCheck::MissingClient);
        assert_eq!(desk.settings.folder, None, "a wrong folder is not remembered");
    }

    #[test]
    fn a_broken_client_db_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("LocalExile");
        std::fs::create_dir_all(game.join("Client/Bundles2")).unwrap();
        std::fs::create_dir_all(game.join("data")).unwrap();
        std::fs::write(game.join("Client/Bundles2/_.index.bin"), "").unwrap();
        std::fs::write(game.join("data/client.db"), "this is not a database, only text").unwrap();
        let mut desk = Desk::open(&dir.path().join("own"));
        desk.choose_folder(&game);
        assert!(matches!(desk.state(0).setup, Setup::Failed { .. }));
    }
}
