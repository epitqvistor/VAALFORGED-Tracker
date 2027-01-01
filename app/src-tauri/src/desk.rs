//! The tracker behind the windows: settings, the engine, and the state the main window draws.

use crate::settings::{FolderCheck, Settings, check_folder};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tracker_core::engine::{Engine, EngineError, Update};
use tracker_core::gamedata::GameData;
use tracker_core::prices::Prices;
use tracker_core::reader::event_files;
use tracker_core::stash::{self, StashView};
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
    /// Changes with every look into the stash; `None` before the first.
    pub stash: Option<i64>,
    /// Goes up when another folder is chosen: its pictures differ.
    pub art: u32,
    /// Why the Currency Exchange's prices could not be renewed.
    pub no_new_prices: Option<String>,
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

impl AppState {
    /// Everything that can change without an event of the mod, except the time.
    pub fn outline(&self) -> String {
        let session =
            self.session.as_ref().map(|s| (s.id, s.paused, s.maps.len(), s.maps.iter().any(|m| m.live), &s.asks_about, s.divine));
        let saved = self.last_saved.as_ref().map(|s| (s.id, &s.name));
        format!("{:?} {session:?} {saved:?} {:?} {} {:?} {:?}", self.setup, self.notice, self.art, self.stash, self.no_new_prices)
    }
}

/// What is kept on this computer.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub dir: String,
    /// Bytes of the history.
    pub size: u64,
    pub sessions: i64,
    pub maps: i64,
    pub pickups: i64,
}

pub struct Desk {
    pub settings: Settings,
    dir: PathBuf,
    engine: Option<Engine>,
    setup: Setup,
    events: PathBuf,
    /// What went wrong in the last reading, until one goes well.
    problem: Option<String>,
    /// The settings could not be written, until they could.
    unsaved: Option<String>,
    game_in_front_since: Option<i64>,
    pub art: u32,
    pub no_new_prices: Option<String>,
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
            unsaved: None,
            game_in_front_since: None,
            art: 0,
            no_new_prices: None,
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
            let prices = Prices::new(folder.join("data/currency-exchange-rates.json"))
                .with_own(self.exchange_files().1)
                .with_market(self.offers_file());
            Engine::open(&self.dir.join("history.db"), &self.events, prices, data).map_err(|e| e.to_string())
        });
        self.setup = match engine {
            Ok(mut engine) => {
                self.settings.apply(&mut engine);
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
        let saved = self.settings.save(&self.dir.join("settings.json"));
        self.unsaved = saved.err().map(|e| format!("The settings could not be saved: {e}"));
        if let Some(engine) = &mut self.engine {
            self.settings.apply(engine);
        }
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.dir.join("art")
    }

    fn offers_file(&self) -> PathBuf {
        self.dir.join("market.json")
    }

    /// The folder of what GGG published for each hour, and the prices made of it.
    pub fn exchange_files(&self) -> (PathBuf, PathBuf) {
        (self.dir.join("exchange"), self.dir.join("exchange.json"))
    }

    /// Where other prices are kept, and the leagues they are needed for.
    pub fn offers_wanted(&self) -> (PathBuf, Vec<String>) {
        (self.offers_file(), self.engine.as_ref().map(|e| e.known_prices().leagues()).unwrap_or_default())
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
        let mut state = AppState {
            setup: self.setup.clone(),
            session: None,
            last_saved: None,
            notice: None,
            stash: None,
            art: self.art,
            no_new_prices: self.no_new_prices.clone(),
        };
        let Some(engine) = &mut self.engine else { return state };
        let prices = engine.prices();
        let (priced, divine) = (prices.available(), prices.divine(prices.today(), now));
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
        state.stash = stash::written(&self.events);
        let written = event_files(&self.events).is_ok_and(|f| !f.is_empty());
        state.notice = if let Some(text) = self.problem.as_ref().or(self.unsaved.as_ref()) {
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

    pub fn storage(&mut self) -> Result<Storage, String> {
        let [sessions, maps, pickups] = self.act(|e| Ok(e.store().counts()?))?;
        let size = ["history.db", "history.db-wal"].map(|f| std::fs::metadata(self.dir.join(f)).map_or(0, |m| m.len()));
        Ok(Storage { dir: self.dir.display().to_string(), size: size.iter().sum(), sessions, maps, pickups })
    }

    /// Every stash the mod wrote down, at today's prices.
    pub fn stashes(&mut self, now: i64) -> Result<Vec<StashView>, String> {
        let dir = self.events.clone();
        self.act(|e| {
            e.prices();
            Ok(stash::stashes(&dir, e.data(), e.known_prices(), now))
        })
    }

    /// What a Divine Orb is worth now, for loot from before there were prices.
    pub fn divine(&mut self, now: i64) -> Option<f64> {
        let prices = self.engine.as_mut()?.prices();
        prices.divine(prices.today(), now)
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
    fn unsaved_settings_are_told_until_they_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("own");
        let mut desk = Desk::open(&own);
        std::fs::create_dir(own.join("settings.json")).unwrap(); // a folder in the file's place
        desk.save_settings();
        desk.tick(0, false);
        assert!(desk.unsaved.is_some());
        std::fs::remove_dir(own.join("settings.json")).unwrap();
        desk.save_settings();
        assert_eq!(desk.unsaved, None);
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
