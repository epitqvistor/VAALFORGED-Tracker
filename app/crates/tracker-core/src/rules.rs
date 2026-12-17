//! Which map a line belongs to, and which session a map belongs to. No clock, files or database here.

use crate::events::{Event, EventKind, Pickup};
use serde::{Deserialize, Serialize};

/// After a longer break than this, the next map asks whether the old session goes on.
const LONG_BREAK: i64 = 8 * 3600 * 1000;
/// The mod writes a line at least every 30 s, so after this much silence the player is gone.
pub const SILENCE: i64 = 90_000;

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
    Looted {
        run: RunId,
        t: i64,
        pickup: Pickup,
    },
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
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    id: SessionId,
    /// The last line from inside one of its maps; `None` before the first map.
    last_map: Option<i64>,
    asks_about: Option<SessionId>,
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
    /// Only the player starts sessions. A setting, so not part of the saved state.
    #[serde(skip)]
    pub manual: bool,
}

impl Rules {
    pub fn apply(&mut self, e: &Event, areas: &dyn Areas) -> Vec<Change> {
        let mut out = Vec::new();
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

        let tracked = self.inside
            && match e.kind {
                EventKind::Enter { .. } => self.session.is_some() || (new_here && !self.manual),
                EventKind::Pickup(_) => self.session.is_some() || !self.manual,
                EventKind::Completed | EventKind::Alive => self.session.is_some(),
                EventKind::Leave { .. } => false,
            };
        if tracked && self.visit.is_none() {
            self.open_visit(e.t, &mut out);
        }
        if let Some(Visit { run, .. }) = self.visit {
            match &e.kind {
                EventKind::Pickup(p) => out.push(Change::Looted { run, t: e.t, pickup: p.clone() }),
                EventKind::Completed => out.push(Change::RunCompleted { run }),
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

    /// The answer to "Continue that session?". Nothing when no question is open.
    pub fn answer(&mut self, keep_going: bool) -> Vec<Change> {
        let Some(s) = &mut self.session else { return Vec::new() };
        let Some(older) = s.asks_about.take() else { return Vec::new() };
        if !keep_going {
            return vec![Change::QuestionClosed { id: s.id }];
        }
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
                *map = Some(Map { places: vec![place.clone()], run: None });
                true
            }
            _ => false,
        };
        self.here = Some(place);
    }

    fn new_session(&mut self, t: i64, asks_about: Option<SessionId>, out: &mut Vec<Change>) {
        self.sessions += 1;
        self.session = Some(Session { id: self.sessions, last_map: None, asks_about });
        out.push(Change::SessionStarted { id: self.sessions, t, asks_about });
    }

    fn open_visit(&mut self, t: i64, out: &mut Vec<Change>) {
        match &self.session {
            None => self.new_session(t, None, out),
            Some(Session { id, last_map: Some(last), asks_about }) if t - last > LONG_BREAK => {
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
