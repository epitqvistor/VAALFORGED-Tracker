//! What the windows draw. `ui/src/api.ts` has the same shapes.

use crate::engine::EngineError;
use crate::events::Rarity;
use crate::gamedata::GameData;
use crate::rules::{SILENCE, SessionId};
use crate::store::{PickupRow, RunRow, SessionRow, Store};
use serde::Serialize;

/// Before this much time in maps, one good drop would give an absurd hourly value.
const PER_HOUR_FROM: i64 = 600;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: SessionId,
    /// `None`: the window writes the date.
    pub name: Option<String>,
    pub started: i64,
    pub running: bool,
    /// `None`: there is loot, and none of it has a price. The same in the other views.
    pub chaos: Option<f64>,
    /// A Divine Orb in Chaos Orbs.
    pub divine: Option<f64>,
    pub seconds: i64,
    /// Chaos per hour in maps.
    pub per_hour: Option<f64>,
    pub best: Option<Drop>,
    pub asks_about: Option<Question>,
    pub maps: Vec<MapView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub hours_ago: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapView {
    pub id: i64,
    pub name: String,
    pub rune: Option<String>,
    pub seconds: i64,
    /// The player is inside and the clock runs.
    pub live: bool,
    pub completed: bool,
    pub chaos: Option<f64>,
    pub drops: Vec<Drop>,
    pub unpriced: Unpriced,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drop {
    pub t: i64,
    /// Seconds into the map, without the time spent outside.
    pub at: i64,
    pub base: String,
    pub name: String,
    pub icon: Option<String>,
    pub count: u32,
    /// For all of them.
    pub chaos: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Unpriced {
    pub uniques: u32,
    pub rares: u32,
    pub other: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: SessionId,
    pub name: Option<String>,
    pub started: i64,
    pub maps: usize,
    pub seconds: i64,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    pub per_hour: Option<f64>,
    pub best: Option<Drop>,
    /// Each map's value in Chaos Orbs.
    pub bars: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayView {
    /// The numbers are the open map's, else the session's.
    pub in_map: bool,
    pub map_name: Option<String>,
    pub rune: Option<String>,
    pub seconds: i64,
    pub ticking: bool,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    pub maps: usize,
    /// The last three pickups, newest first.
    pub recent: Vec<Drop>,
}

/// `divine_now` is used until the session has a priced pickup of its own.
pub fn session(
    store: &Store,
    data: &GameData,
    id: SessionId,
    now: i64,
    divine_now: Option<f64>,
) -> Result<Option<SessionView>, EngineError> {
    store.session(id)?.map(|row| view(store, data, row, now, divine_now)).transpose()
}

/// The running session, if there is one.
pub fn running(store: &Store, data: &GameData, now: i64, divine_now: Option<f64>) -> Result<Option<SessionView>, EngineError> {
    store.running()?.map(|row| view(store, data, row, now, divine_now)).transpose()
}

/// Saved sessions, newest first.
pub fn history(store: &Store, data: &GameData, divine_now: Option<f64>) -> Result<Vec<HistoryRow>, EngineError> {
    store.saved()?.into_iter().map(|row| history_row(store, data, row, divine_now)).collect()
}

/// The first row of the history.
pub fn last_saved(store: &Store, data: &GameData, divine_now: Option<f64>) -> Result<Option<HistoryRow>, EngineError> {
    store.saved()?.into_iter().next().map(|row| history_row(store, data, row, divine_now)).transpose()
}

fn history_row(store: &Store, data: &GameData, row: SessionRow, divine_now: Option<f64>) -> Result<HistoryRow, EngineError> {
    let ended = row.ended.unwrap_or(row.started);
    let s = view(store, data, row, ended, divine_now)?;
    Ok(HistoryRow {
        id: s.id,
        name: s.name,
        started: s.started,
        maps: s.maps.len(),
        seconds: s.seconds,
        chaos: s.chaos,
        divine: s.divine,
        per_hour: s.per_hour,
        best: s.best,
        bars: s.maps.iter().map(|m| m.chaos.unwrap_or(0.0)).collect(),
    })
}

/// `None` without a running session.
pub fn overlay(store: &Store, data: &GameData, now: i64, divine_now: Option<f64>) -> Result<Option<OverlayView>, EngineError> {
    Ok(running(store, data, now, divine_now)?.map(|s| overlay_of(&s)))
}

pub fn overlay_of(s: &SessionView) -> OverlayView {
    let mut recent: Vec<Drop> = s.maps.iter().rev().take(3).flat_map(|m| m.drops.iter().rev().take(3).cloned()).collect();
    recent.sort_by_key(|d| std::cmp::Reverse(d.t));
    recent.truncate(3);
    let map = s.maps.iter().find(|m| m.live);
    OverlayView {
        in_map: map.is_some(),
        map_name: map.map(|m| m.name.clone()),
        rune: map.and_then(|m| m.rune.clone()),
        seconds: map.map_or(s.seconds, |m| m.seconds),
        ticking: map.is_some(),
        chaos: map.map_or(s.chaos, |m| m.chaos),
        divine: s.divine,
        maps: s.maps.len(),
        recent,
    }
}

fn view(store: &Store, data: &GameData, row: SessionRow, now: i64, divine_now: Option<f64>) -> Result<SessionView, EngineError> {
    let heard = store.state::<Option<i64>>("last_line")?.unwrap_or(now);
    let mut maps = Vec::new();
    let mut best: Option<(f64, Drop)> = None;
    let mut divine: Option<(i64, f64)> = None;
    for run in store.runs(row.id)? {
        let pickups = store.pickups(run.id)?;
        let map = map_view(store, data, run, &pickups, now, heard)?;
        for (p, d) in pickups.iter().zip(&map.drops) {
            let Some(chaos) = p.chaos else { continue };
            if best.as_ref().is_none_or(|(b, _)| chaos > *b) {
                best = Some((chaos, Drop { count: 1, chaos: Some(chaos), ..d.clone() }));
            }
            if let Some(rate) = p.divine
                && divine.is_none_or(|(t, _)| p.t >= t)
            {
                divine = Some((p.t, rate));
            }
        }
        maps.push(map);
    }
    let chaos = worth(maps.iter().flat_map(|m| &m.drops));
    let seconds = maps.iter().map(|m| m.seconds).sum();
    let asks_about = match row.asks_about {
        Some(older) => store.session(older)?.and_then(|o| o.ended).map(|e| Question { hours_ago: (row.started - e) / 3_600_000 }),
        None => None,
    };
    Ok(SessionView {
        id: row.id,
        name: row.name,
        started: row.started,
        running: row.ended.is_none(),
        chaos,
        divine: divine.map(|(_, rate)| rate).or(divine_now),
        seconds,
        per_hour: chaos.filter(|_| seconds >= PER_HOUR_FROM).map(|c| c / seconds as f64 * 3600.0),
        best: best.map(|(_, d)| d),
        asks_about,
        maps,
    })
}

/// Of all the loot together; `None` when there is some and none of it has a price.
fn worth<'a>(drops: impl IntoIterator<Item = &'a Drop>) -> Option<f64> {
    let (mut sum, mut priced, mut empty) = (0.0, false, true);
    for drop in drops {
        empty = false;
        if let Some(chaos) = drop.chaos {
            (sum, priced) = (sum + chaos, true);
        }
    }
    (priced || empty).then_some(sum)
}

fn map_view(
    store: &Store,
    data: &GameData,
    run: RunRow,
    pickups: &[PickupRow],
    now: i64,
    heard: i64,
) -> Result<MapView, EngineError> {
    // (entered, left) in milliseconds; an open visit goes on until now, unless the mod has gone silent.
    let silent_from = heard + SILENCE;
    let mut live = false;
    let visits: Vec<(i64, i64)> = store
        .visits(run.id)?
        .iter()
        .map(|v| {
            let end = v.left.unwrap_or_else(|| {
                live = now <= silent_from;
                now.min(silent_from)
            });
            (v.entered, end.max(v.entered))
        })
        .collect();
    let inside_until = |t: i64| visits.iter().map(|&(from, to)| (t.min(to) - from).max(0)).sum::<i64>() / 1000;

    let mut unpriced = Unpriced::default();
    let drops: Vec<Drop> = pickups
        .iter()
        .map(|p| {
            if p.chaos.is_none() {
                match p.rarity {
                    Rarity::Unique => unpriced.uniques += p.count,
                    Rarity::Rare => unpriced.rares += p.count,
                    Rarity::Normal | Rarity::Magic => unpriced.other += p.count,
                }
            }
            Drop {
                t: p.t,
                at: inside_until(p.t),
                base: p.base.clone(),
                name: p.name.clone(),
                icon: data.icon(&p.base).map(Into::into),
                count: p.count,
                chaos: p.chaos.map(|c| c * f64::from(p.count)),
            }
        })
        .collect();
    Ok(MapView {
        id: run.id,
        name: run.name,
        rune: run.rune,
        seconds: visits.iter().map(|(from, to)| to - from).sum::<i64>() / 1000,
        live,
        completed: run.completed,
        chaos: worth(&drops),
        drops,
        unpriced,
    })
}

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;
