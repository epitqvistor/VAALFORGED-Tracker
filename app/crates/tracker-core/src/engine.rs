//! Event files in, history out.

use crate::events::{EventKind, Pickup, PriceTable, Rarity};
use crate::gamedata::GameData;
use crate::prices::{Price, Priced, Prices, What, Whose};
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
    #[error("a saved session keeps at least one map: delete the session instead")]
    OnlyMap,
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
    /// There are new prices for what had none.
    reprice: bool,
    data: GameData,
}

impl Engine {
    pub fn open(history_db: &Path, events_dir: &Path, mut prices: Prices, data: GameData) -> Result<Engine, EngineError> {
        let store = Store::open(history_db)?;
        let cursor_key = format!("cursor {}", events_dir.display()).to_lowercase();
        let known: Option<Cursor> = store.state(&cursor_key)?;
        let rules = store.state("rules")?;
        let last_line = store.state("last_line")?;
        if let Some(table) = store.state::<Option<PriceTable>>("played")? {
            prices.played(table);
        }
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
            reprice: false,
            data,
        })
    }

    /// Takes in what the mod wrote since the last call. All of it is stored, or none of it and the next call tries again.
    pub fn poll(&mut self) -> Result<Vec<Update>, EngineError> {
        let mut updates =
            self.take_in().inspect_err(|_| self.reader = EventReader::new(self.events_dir.clone(), self.cursor.clone()))?;
        if self.reprice && self.price_the_rest()? {
            updates.push(Update::Changed);
        }
        self.reprice = false;
        Ok(updates)
    }

    /// What had no price when it was found gets one as an estimate, once there is one; true when any did.
    fn price_the_rest(&mut self) -> Result<bool, EngineError> {
        let mut found = Vec::new();
        for r in self.store.priceless()? {
            // Which league's prices these were is not kept; nearly always it is the one played in now.
            let price = self.prices.price(What { base: &r.base, name: &r.name, unique: r.unique }, self.prices.today(), r.t);
            found.extend(price.map(|p| (r, Price { priced: Priced::Older, ..p })));
        }
        if found.is_empty() {
            return Ok(false);
        }
        let tx = self.store.write()?;
        for (row, price) in &found {
            tx.priced_later(row, *price, self.prices.divine(self.prices.today(), row.t))?;
        }
        tx.commit()?;
        Ok(true)
    }

    fn refresh(&mut self) {
        self.reprice |= self.prices.refresh();
    }

    fn take_in(&mut self) -> Result<Vec<Update>, EngineError> {
        let lines = self.reader.poll()?;
        let Some((_, end)) = lines.last() else { return Ok(Vec::new()) };
        let end = end.clone();
        if lines.iter().any(|(e, _)| matches!(e, Some(e) if matches!(e.kind, EventKind::Pickup(_) | EventKind::Enter { .. }))) {
            self.refresh();
        }
        let mut rules = self.rules.clone();
        let mut last_line = self.last_line;
        let mut played = None;
        let mut updates = Vec::new();
        let tx = self.store.write()?;
        for event in lines.iter().filter_map(|(e, _)| e.as_ref()).filter(|e| self.counted.is_none_or(|t| e.t > t)) {
            last_line = Some(event.t);
            if let EventKind::Pickup(p) = &event.kind {
                played = Some(p.prices);
            }
            let changes = rules.apply(event, &self.data);
            save(&tx, changes, &self.prices, &self.data, &mut updates)?;
        }
        tx.set_state(&self.cursor_key, &end)?;
        tx.set_state("rules", &rules)?;
        tx.set_state("last_line", &last_line)?;
        if played.is_some() {
            tx.set_state("played", &played)?;
        }
        tx.commit()?;
        if let Some(table) = played {
            self.prices.played(table);
        }
        (self.cursor, self.rules, self.last_line) = (end, rules, last_line);
        Ok(updates)
    }

    pub fn start_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.start_session(now))
    }

    pub fn end_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.end_session(now))
    }

    pub fn pause_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.pause_session(now))
    }

    pub fn resume_session(&mut self, now: i64) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.resume_session(now))
    }

    pub fn answer(&mut self, keep_going: bool) -> Result<(), EngineError> {
        self.by_hand(|rules| rules.answer(keep_going))
    }

    /// What already happened in the game comes before a click.
    fn by_hand(&mut self, act: impl FnOnce(&mut Rules) -> Vec<Change>) -> Result<(), EngineError> {
        self.poll()?;
        self.change(act)
    }

    fn change(&mut self, act: impl FnOnce(&mut Rules) -> Vec<Change>) -> Result<(), EngineError> {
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

    /// Takes a map out of its session, with its time, loot and cost. Nothing when it is gone already.
    pub fn remove_map(&mut self, run: RunId) -> Result<(), EngineError> {
        self.poll()?;
        let Some((session, maps)) = self.store.session_of(run)? else { return Ok(()) };
        let only = maps == 1;
        let running = self.rules.running() == Some(session);
        if only && !running {
            return Err(EngineError::OnlyMap);
        }
        self.change(|rules| rules.remove_run(run, only))
    }

    /// Forgets every session. A copy of the history stays beside it, and a running session starts over.
    pub fn reset(&mut self, now: i64) -> Result<(), EngineError> {
        self.poll()?;
        if self.store.is_empty()? {
            return Ok(());
        }
        self.store.copy_beside(&format!("history-before-reset-{now}.db"))?;
        let mut rules = self.rules.clone();
        let ran = rules.running().is_some();
        rules.end_session(now);
        let begun = if ran { rules.start_session(now) } else { Vec::new() };
        let tx = self.store.write()?;
        tx.all_deleted()?;
        save(&tx, begun, &self.prices, &self.data, &mut Vec::new())?;
        tx.set_state("rules", &rules)?;
        tx.commit()?;
        self.rules = rules;
        Ok(())
    }

    /// With `by_hand` a map starts no session by itself.
    pub fn start_by_hand(&mut self, by_hand: bool) {
        self.rules.manual = by_hand;
    }

    /// Leaves these items out of every view, the history's too, until they are shown again.
    pub fn hide(&mut self, hidden: crate::gamedata::Hidden) {
        self.data.hide(hidden);
    }

    /// Counts what other mods pick up for the player, or leaves it out of every view, the history's too.
    pub fn count_taken(&mut self, on: bool) {
        self.data.count_taken(on);
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    /// Whose prices count from now on. What was counted already keeps its price.
    pub fn choose_prices(&mut self, whose: Whose) {
        self.prices.choose(whose);
    }

    /// Reads new prices if there are any.
    pub fn prices(&mut self) -> &Prices {
        self.refresh();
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
            Change::RunRemoved { run } => tx.run_removed(run)?,
            Change::Tallied { run, tally } => tx.tallied(run, tally)?,
            Change::Opened { run, stats, spent } => {
                tx.run_opened(run, &stats)?;
                for s in &spent {
                    tx.spent(run, s, prices.price(What { base: &s.base, name: &s.name, unique: false }, s.prices, s.t))?;
                }
            }
            Change::Looted { run, t, mut pickup } => {
                if let Some(name) = data.item_name(pickup.word, pickup.foulborn) {
                    pickup.name = name;
                }
                let what = What { base: &pickup.base, name: &pickup.name, unique: pickup.rarity == Rarity::Unique };
                let price = prices.price(what, pickup.prices, t);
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
