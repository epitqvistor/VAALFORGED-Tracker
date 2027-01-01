//! Which map a line belongs to, and which session a map belongs to. No clock, files or database here.

use crate::events::{Craft, Event, EventKind, Open, Opened, Pickup, PriceTable, Tally};
use serde::{Deserialize, Serialize};

/// After a longer break than this, the next map asks whether the old session goes on.
const LONG_BREAK: i64 = 8 * 3600 * 1000;
/// The mod writes a line at least every 30 s, so after this much silence the player is gone.
pub const SILENCE: i64 = 90_000;
/// Maps that were rolled and never opened are forgotten when there are more than this.
const ROLLED: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaKind {
    /// A town or a hideout.
    Haven,
    Map,
    Other,
}

pub trait Areas {
    fn kind(&self, area: &str) -> AreaKind;
}

pub type RunId = i64;
pub type SessionId = i64;

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    SessionStarted {
        id: SessionId,
        t: i64,
        asks_about: Option<SessionId>,
    },
    SessionEnded {
        id: SessionId,
        t: i64,
    },
    /// It had no map, so it is not kept.
    SessionDropped {
        id: SessionId,
    },
    /// `from` went on as part of `into`, which runs again.
    SessionsJoined {
        from: SessionId,
        into: SessionId,
    },
    /// The session no longer asks about the one before.
    QuestionClosed {
        id: SessionId,
    },
    RunStarted {
        id: RunId,
        session: SessionId,
        area: String,
        seed: u32,
        t: i64,
    },
    VisitOpened {
        run: RunId,
        area: String,
        seed: u32,
        t: i64,
    },
    VisitClosed {
        run: RunId,
        t: i64,
    },
    RunCompleted {
        run: RunId,
    },
    /// The player does not want it in the session.
    RunRemoved {
        run: RunId,
    },
    Looted {
        run: RunId,
        t: i64,
        pickup: Pickup,
    },
    Tallied {
        run: RunId,
        tally: Tally,
    },
    /// What the map of this run is like and what it cost. Comes right after the run started.
    Opened {
        run: RunId,
        stats: Opened,
        spent: Vec<Spent>,
    },
}

/// An item that went into a map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spent {
    pub t: i64,
    pub base: String,
    pub name: String,
    pub count: u32,
    pub prices: PriceTable,
    /// Used on the map, not put into the map device.
    pub rolling: bool,
}

/// What was used on a map that still waits to be opened.
#[derive(Clone, Serialize, Deserialize)]
struct Rolled {
    key: String,
    spent: Vec<Spent>,
}

/// An area the map device opened.
#[derive(Clone, Serialize, Deserialize)]
struct Portal {
    area: String,
    stats: Opened,
    spent: Vec<Spent>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Place {
    area: String,
    seed: u32,
}

/// The map the player opened last, known even while no session runs.
#[derive(Clone, Serialize, Deserialize)]
struct Map {
    /// The map itself, then every area entered from inside it.
    places: Vec<Place>,
    /// Its run in the running session.
    run: Option<RunId>,
    /// `None` for a map that another player opened.
    #[serde(default)]
    portal: Option<Portal>,
    /// The player took it out of the session: it counts only in one they start by hand.
    #[serde(default)]
    removed: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    id: SessionId,
    /// The last line from inside one of its maps; `None` before the first map.
    last_map: Option<i64>,
    asks_about: Option<SessionId>,
    /// Since when nothing counts, at the player's word.
    #[serde(default)]
    paused: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Visit {
    run: RunId,
    since: i64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Rules {
    sessions: SessionId,
    runs: RunId,
    session: Option<Session>,
    map: Option<Map>,
    visit: Option<Visit>,
    /// The character being followed: the one that entered an area last.
    character: Option<String>,
    here: Option<Place>,
    /// Whether `here` is part of `map`.
    inside: bool,
    /// `here` is part of a map whose entry was already judged: it started a session, or the player ended that one.
    #[serde(default)]
    judged: bool,
    /// No `leave` was seen since the last line.
    present: bool,
    last: i64,
    /// Oldest first.
    #[serde(default)]
    rolled: Vec<Rolled>,
    /// Opened, but not entered yet.
    #[serde(default)]
    portal: Option<Portal>,
    /// Only the player starts sessions. A setting, so not part of the saved state.
    #[serde(skip)]
    pub manual: bool,
}

impl Rules {
    pub fn apply(&mut self, e: &Event, areas: &dyn Areas) -> Vec<Change> {
        let mut out = Vec::new();
        // Work at the stash and the map device says nothing about where the player is.
        match &e.kind {
            EventKind::Craft(craft) => {
                self.crafted(craft, e.t);
                return out;
            }
            EventKind::Open(open) => {
                let spent = self.paid(open, e.t);
                if self.character.as_ref().is_none_or(|c| *c == e.character) {
                    self.portal = Some(Portal { area: open.opens.clone(), stats: open.stats.clone(), spent });
                }
                return out;
            }
            _ => {}
        }
        let entered = matches!(e.kind, EventKind::Enter { .. });
        if self.character.as_ref() != Some(&e.character) {
            if self.character.is_some() && !entered {
                return out;
            }
            self.close_visit(self.last, &mut out);
            self.character = Some(e.character.clone());
            self.gone();
        }
        let place = Place { area: e.area.clone(), seed: e.seed };
        if entered || self.here.as_ref() != Some(&place) {
            self.close_visit(self.last, &mut out); // no `leave` was written: a crash
            self.move_to(place, areas);
            self.judged &= self.inside;
        }
        let new_here = !self.judged;
        if entered {
            self.judged = self.inside;
        }
        self.present = true;

        // A pause that nobody ended for so long is forgotten: `open_visit` asks about the session then.
        if entered
            && self.inside
            && let Some(s) = &mut self.session
        {
            s.paused = s.paused.filter(|since| e.t - since <= LONG_BREAK);
        }
        let tracked = self.inside
            && !self.paused()
            && !self.removed()
            && match e.kind {
                EventKind::Enter { .. } => self.session.is_some() || (new_here && !self.manual),
                EventKind::Pickup(_) => self.session.is_some() || !self.manual,
                EventKind::Completed | EventKind::Alive | EventKind::Tally(_) => self.session.is_some(),
                _ => false,
            };
        if tracked && self.visit.is_none() {
            self.open_visit(e.t, &mut out);
        }
        if let Some(Visit { run, .. }) = self.visit {
            match &e.kind {
                EventKind::Pickup(p) => out.push(Change::Looted { run, t: e.t, pickup: p.clone() }),
                EventKind::Completed => out.push(Change::RunCompleted { run }),
                EventKind::Tally(tally) => out.push(Change::Tallied { run, tally: *tally }),
                _ => {}
            }
            if let Some(s) = &mut self.session {
                s.last_map = Some(e.t);
            }
        }
        self.last = e.t;
        if let EventKind::Leave { why } = &e.kind {
            self.close_visit(e.t, &mut out);
            self.present = false;
            if why == "disconnected" {
                self.gone();
            }
        }
        out
    }

    /// Nothing when one is running. Started inside a map, it tracks that map at once.
    pub fn start_session(&mut self, t: i64) -> Vec<Change> {
        let mut out = Vec::new();
        if self.session.is_none() {
            self.new_session(t, None, &mut out);
            if let Some(m) = &mut self.map {
                m.removed = false;
            }
            if self.inside && self.present && t - self.last <= SILENCE {
                self.open_visit(t, &mut out);
            }
        }
        out
    }

    pub fn end_session(&mut self, t: i64) -> Vec<Change> {
        let mut out = Vec::new();
        self.close_visit(t.min(self.last + SILENCE), &mut out);
        if let Some(s) = self.session.take() {
            if s.asks_about.is_some() {
                out.insert(0, Change::QuestionClosed { id: s.id });
            }
            out.push(match s.last_map {
                Some(_) => Change::SessionEnded { id: s.id, t },
                None => Change::SessionDropped { id: s.id },
            });
        }
        if let Some(m) = &mut self.map {
            m.run = None;
        }
        self.judged = self.inside;
        out
    }

    /// From now on nothing counts, until the player goes on. Where the player is stays known.
    pub fn pause_session(&mut self, t: i64) -> Vec<Change> {
        let mut out = Vec::new();
        if let Some(s) = self.session.as_mut().filter(|s| s.paused.is_none()) {
            s.paused = Some(t);
            self.close_visit(t.min(self.last + SILENCE), &mut out);
        }
        out
    }

    /// Ends a pause. Inside a map, that map goes on at once.
    pub fn resume_session(&mut self, t: i64) -> Vec<Change> {
        let mut out = Vec::new();
        if let Some(s) = self.session.as_mut().filter(|s| s.paused.is_some()) {
            s.paused = None;
            // The player wants this session, so however long the pause was, nothing is asked.
            s.last_map = s.last_map.map(|last| last.max(t));
            if self.inside && self.present && !self.removed() && t - self.last <= SILENCE {
                self.open_visit(t, &mut out);
            }
        }
        out
    }

    /// Takes a map out of its session. The one the player opened last does not count any more, also when they go back to it.
    /// `only`: the running session has no other map.
    pub fn remove_run(&mut self, run: RunId, only: bool) -> Vec<Change> {
        self.visit.take_if(|v| v.run == run);
        if let Some(m) = self.map.as_mut().filter(|m| m.run == Some(run)) {
            (m.run, m.removed) = (None, true);
        }
        if let Some(s) = self.session.as_mut().filter(|_| only) {
            s.last_map = None;
        }
        vec![Change::RunRemoved { run }]
    }

    fn removed(&self) -> bool {
        self.map.as_ref().is_some_and(|m| m.removed)
    }

    pub fn paused(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.paused.is_some())
    }

    /// The answer to "Continue that session?". Nothing when no question is open.
    pub fn answer(&mut self, keep_going: bool) -> Vec<Change> {
        let Some(s) = &mut self.session else { return Vec::new() };
        let Some(older) = s.asks_about.take() else { return Vec::new() };
        if !keep_going {
            return vec![Change::QuestionClosed { id: s.id }];
        }
        // The older one has maps, also when those of this one were all removed.
        s.last_map.get_or_insert(self.last);
        let from = std::mem::replace(&mut s.id, older);
        vec![Change::SessionsJoined { from, into: older }]
    }

    pub fn running(&self) -> Option<SessionId> {
        self.session.as_ref().map(|s| s.id)
    }

    /// The older session the running one asks about.
    pub fn asks_about(&self) -> Option<SessionId> {
        self.session.as_ref().and_then(|s| s.asks_about)
    }

    /// The oldest map of that key, with what was used on it. Maps of one key are alike, so it does not matter which one it is.
    fn rolled(&mut self, key: &str) -> Vec<Spent> {
        match self.rolled.iter().position(|r| r.key == key) {
            Some(i) => self.rolled.remove(i).spent,
            None => Vec::new(),
        }
    }

    fn crafted(&mut self, craft: &Craft, t: i64) {
        let mut spent = self.rolled(&craft.from);
        match spent.iter_mut().find(|s| s.base == craft.base && s.prices == craft.prices) {
            Some(same) => (same.count, same.t) = (same.count + 1, t),
            None => spent.push(Spent {
                t,
                base: craft.base.clone(),
                name: craft.name.clone(),
                count: 1,
                prices: craft.prices,
                rolling: true,
            }),
        }
        self.rolled.push(Rolled { key: craft.to.clone(), spent });
        let over = self.rolled.len().saturating_sub(ROLLED);
        self.rolled.drain(..over);
    }

    /// What the device took, then what was used on the map before.
    fn paid(&mut self, open: &Open, t: i64) -> Vec<Spent> {
        let taken = open.spent.iter().map(|s| Spent {
            t,
            base: s.base.clone(),
            name: s.name.clone(),
            count: s.count,
            prices: open.prices,
            rolling: false,
        });
        let mut spent: Vec<Spent> = taken.collect();
        if let Some(map) = &open.stats.map {
            spent.extend(self.rolled(&map.key));
        }
        spent
    }

    fn gone(&mut self) {
        (self.here, self.inside, self.judged, self.present) = (None, false, false, false);
    }

    fn move_to(&mut self, place: Place, areas: &dyn Areas) {
        let kind = areas.kind(&place.area);
        self.inside = match &mut self.map {
            _ if kind == AreaKind::Haven => false,
            Some(m) if m.places.contains(&place) => true,
            Some(m) if self.inside => {
                m.places.push(place.clone());
                true
            }
            map if kind == AreaKind::Map => {
                let portal = self.portal.take_if(|p| p.area == place.area);
                *map = Some(Map { places: vec![place.clone()], run: None, portal, removed: false });
                true
            }
            _ => false,
        };
        self.here = Some(place);
    }

    fn new_session(&mut self, t: i64, asks_about: Option<SessionId>, out: &mut Vec<Change>) {
        self.sessions += 1;
        self.session = Some(Session { id: self.sessions, last_map: None, asks_about, paused: None });
        out.push(Change::SessionStarted { id: self.sessions, t, asks_about });
    }

    fn open_visit(&mut self, t: i64, out: &mut Vec<Change>) {
        match &self.session {
            None => self.new_session(t, None, out),
            Some(Session { id, last_map: Some(last), asks_about, .. }) if t - last > LONG_BREAK => {
                let (id, last) = (*id, *last);
                if asks_about.is_some() {
                    out.push(Change::QuestionClosed { id });
                }
                out.push(Change::SessionEnded { id, t: last });
                self.new_session(t, Some(id), out);
                if let Some(m) = &mut self.map {
                    m.run = None;
                }
            }
            Some(_) => {}
        }
        let (Some(session), Some(map), Some(here)) = (&mut self.session, &mut self.map, &self.here) else { return };
        session.last_map = Some(t);
        let run = match map.run {
            Some(run) => run,
            None => {
                self.runs += 1;
                map.run = Some(self.runs);
                let Place { area, seed } = map.places[0].clone();
                out.push(Change::RunStarted { id: self.runs, session: session.id, area, seed, t });
                if let Some(p) = &mut map.portal {
                    // Paid once, also when the map goes on in another session.
                    let spent = std::mem::take(&mut p.spent);
                    out.push(Change::Opened { run: self.runs, stats: p.stats.clone(), spent });
                }
                self.runs
            }
        };
        out.push(Change::VisitOpened { run, area: here.area.clone(), seed: here.seed, t });
        self.visit = Some(Visit { run, since: t });
    }

    fn close_visit(&mut self, t: i64, out: &mut Vec<Change>) {
        if let Some(v) = self.visit.take() {
            out.push(Change::VisitClosed { run: v.run, t: t.max(v.since) });
        }
    }
}
