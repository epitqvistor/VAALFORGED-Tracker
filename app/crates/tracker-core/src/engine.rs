//! Event files in, history out.

use crate::events::{EventKind, Pickup};
use crate::gamedata::GameData;
use crate::prices::Prices;
use crate::reader::{Cursor, EventReader};
use crate::rules::{Change, Rules, RunId, SessionId};
use crate::store::{Store, Writer};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("the history cannot be used: {0}")]
    Store(#[from] rusqlite::Error),
    #[error("the event files cannot be read: {0}")]
    Events(#[from] std::io::Error),
    #[error("the history was written by a newer version of Vaalforged Tracker")]
    Newer,
    #[error("the running session cannot be deleted")]
    Running,
}

pub enum Update {
    /// `t` tells loot of this moment from loot caught up on; `chaos` is for one item.
    Looted {
        run: RunId,
        t: i64,
        pickup: Pickup,
        chaos: Option<f64>,
    },
    Changed,
}

pub struct Engine {
    store: Store,
    events_dir: PathBuf,
    reader: EventReader,
    cursor: Cursor,
    cursor_key: String,
    /// Events up to here were counted from another LocalExile folder.
    counted: Option<i64>,
    rules: Rules,
    last_line: Option<i64>,
    prices: Prices,
    data: GameData,
}

impl Engine {
    pub fn open(history_db: &Path, events_dir: &Path, prices: Prices, data: GameData) -> Result<Engine, EngineError> {
        let store = Store::open(history_db)?;
        let cursor_key = format!("cursor {}", events_dir.display()).to_lowercase();
        let known: Option<Cursor> = store.state(&cursor_key)?;
        let rules = store.state("rules")?;
        let last_line = store.state("last_line")?;
        let counted = if known.is_none() { last_line } else { None };
        let cursor = known.unwrap_or_default();
        Ok(Engine {
            reader: EventReader::new(events_dir.into(), cursor.clone()),
            events_dir: events_dir.into(),
            store,
            cursor,
            cursor_key,
            counted,
            rules,
            last_line,
            prices,
            data,
        })
    }

    /// Takes in what the mod wrote since the last call. All of it is stored, or none of it and the next call tries again.
    pub fn poll(&mut self) -> Result<Vec<Update>, EngineError> {
        self.take_in().inspect_err(|_| self.reader = EventReader::new(self.events_dir.clone(), self.cursor.clone()))
    }

    fn take_in(&mut self) -> Result<Vec<Update>, EngineError> {
        let lines = self.reader.poll()?;
        let Some((_, end)) = lines.last() else { return Ok(Vec::new()) };
        let end = end.clone();
        if lines.iter().any(|(e, _)| matches!(e, Some(e) if matches!(e.kind, EventKind::Pickup(_) | EventKind::Enter { .. }))) {
            self.prices.refresh();
        }
        let mut rules = self.rules.clone();
        let mut last_line = self.last_line;
        let mut updates = Vec::new();
        let tx = self.store.write()?;
        for event in lines.iter().filter_map(|(e, _)| e.as_ref()).filter(|e| self.counted.is_none_or(|t| e.t > t)) {
            last_line = Some(event.t);
            let changes = rules.apply(event, &self.data);
            save(&tx, changes, &self.prices, &self.data, &mut updates)?;
        }
        tx.set_state(&self.cursor_key, &end)?;
        tx.set_state("rules", &rules)?;
        tx.set_state("last_line", &last_line)?;
        tx.commit()?;
        (self.cursor, self.rules, self.last_line) = (end, rules, last_line);
        Ok(updates)
    }

    pub fn start_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.start_session(now))
    }

    pub fn end_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.end_session(now))
    }

    pub fn answer(&mut self, keep_going: bool) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.answer(keep_going))
    }

    /// What already happened in the game comes before a click.
    fn by_hand(&mut self, act: impl FnOnce(&mut Rules) -> Vec<Change>) -> Result<(), EngineError> {
        self.poll()?;
        let mut rules = self.rules.clone();
        let changes = act(&mut rules);
        let tx = self.store.write()?;
        save(&tx, changes, &self.prices, &self.data, &mut Vec::new())?;
        tx.set_state("rules", &rules)?;
        tx.commit()?;
        self.rules = rules;
        Ok(())
    }

    /// A blank name goes back to the date.
    pub fn rename(&mut self, id: SessionId, name: &str) -> Result<(), EngineError> {
        let name = name.trim();
        Ok(self.store.rename(id, (!name.is_empty()).then_some(name))?)
    }

    pub fn delete(&mut self, id: SessionId) -> Result<(), EngineError> {
        if self.rules.running() == Some(id) {
            return Err(EngineError::Running);
        }
        if self.rules.asks_about() == Some(id) {
            self.answer(false)?;
        }
        Ok(self.store.delete(id)?)
    }

    /// With `by_hand` a map starts no session by itself.
    pub fn start_by_hand(&mut self, by_hand: bool) {
        self.rules.manual = by_hand;
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    /// Reads new prices if there are any.
    pub fn prices(&mut self) -> &Prices {
        self.prices.refresh();
        &self.prices
    }

    /// The prices as they were read last.
    pub fn known_prices(&self) -> &Prices {
        &self.prices
    }

    /// When the last event was written.
    pub fn last_line(&self) -> Option<i64> {
        self.last_line
    }
}

fn save(
    tx: &Writer,
    changes: Vec<Change>,
    prices: &Prices,
    data: &GameData,
    updates: &mut Vec<Update>,
) -> Result<(), EngineError> {
    for change in changes {
        match change {
            Change::SessionStarted { id, t, asks_about } => tx.session_started(id, t, asks_about)?,
            Change::SessionEnded { id, t } => tx.session_ended(id, t)?,
            Change::SessionDropped { id } => tx.session_deleted(id)?,
            Change::SessionsJoined { from, into } => tx.sessions_joined(from, into)?,
            Change::QuestionClosed { id } => tx.question_closed(id)?,
            Change::RunStarted { id, session, area, seed, t } => {
                tx.run_started(id, session, &area, seed, data.area_name(&area).unwrap_or(&area), data.rune(&area), t)?;
            }
            Change::VisitOpened { run, area, seed, t } => tx.visit_opened(run, &area, seed, t)?,
            Change::VisitClosed { run, t } => tx.visit_closed(run, t)?,
            Change::RunCompleted { run } => tx.run_completed(run)?,
            Change::Opened { run, stats, spent } => {
                tx.run_opened(run, &stats)?;
                for s in &spent {
                    tx.spent(run, s, prices.price(&s.base, s.prices, s.t))?;
                }
            }
            Change::Looted { run, t, mut pickup } => {
                if let Some(name) = pickup.word.and_then(|w| data.word(w)) {
                    pickup.name = name.into();
                }
                let price = prices.price(&pickup.base, pickup.prices, t);
                let chaos = price.map(|p| p.chaos);
                tx.looted(run, t, &pickup, price, prices.divine(pickup.prices, t))?;
                updates.push(Update::Looted { run, t, pickup, chaos });
            }
        }
        updates.push(Update::Changed);
    }
    Ok(())
}

#[cfg(test)]
#[path = "engine_tests.rs"]
pub(crate) mod tests;
