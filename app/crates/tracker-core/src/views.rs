//! What the windows draw. `ui/src/api.ts` has the same shapes.

use crate::engine::EngineError;
use crate::events::{Opened, Rarity, Tally};
use crate::gamedata::{Category, GameData};
use crate::prices::{Priced, Prices, What};
use crate::rules::{Rules, RunId, SILENCE, SessionId};
use crate::store::{CostRow, PickupRow, RunRow, SessionRow, Store};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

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
    /// Running, but nothing counts until the player goes on.
    pub paused: bool,
    /// `None`: there is loot, and none of it has a price. The same in the other views.
    pub chaos: Option<f64>,
    /// A Divine Orb in Chaos Orbs.
    pub divine: Option<f64>,
    pub seconds: i64,
    /// Chaos per hour in maps.
    pub per_hour: Option<f64>,
    /// What went into the maps; `None` when that is not known of any.
    pub cost: Option<f64>,
    /// `None` when nobody counted. The same in the other views.
    pub tally: Option<Tally>,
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
    pub started: i64,
    /// When the player left it last; `None` while inside.
    pub ended: Option<i64>,
    pub seconds: i64,
    /// The player is inside and the clock runs.
    pub live: bool,
    pub completed: bool,
    pub chaos: Option<f64>,
    /// `None`: nobody saw the map being opened. What has no price is left out.
    pub cost: Option<f64>,
    pub costs: Vec<Cost>,
    pub opened: Option<OpenedView>,
    pub tally: Option<Tally>,
    pub drops: Vec<Drop>,
    pub unpriced: Unpriced,
}

/// Some of what went into a map.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    pub base: String,
    pub name: String,
    pub icon: Option<String>,
    pub category: Category,
    pub count: u32,
    /// For all of them.
    pub chaos: Option<f64>,
    pub worth: Worth,
    /// Used on the map, not put into the map device.
    pub rolling: bool,
}

/// What a map was like.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedView {
    pub quantity: i64,
    pub item_rarity: i64,
    pub pack_size: i64,
    pub map: Option<MapItemView>,
    /// As the game words them.
    pub mods: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapItemView {
    pub name: String,
    pub rarity: Rarity,
    pub quality: i64,
    /// What a chisel's quality raises instead of the quantity: "Pack Size".
    pub quality_of: Option<String>,
    pub corrupted: bool,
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
    pub category: Category,
    pub rarity: Rarity,
    pub count: u32,
    /// For all of them.
    pub chaos: Option<f64>,
    pub worth: Worth,
}

/// What is known about an item's price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Worth {
    /// The price of that time.
    Market,
    /// The price of another time, or a rough one: an estimate.
    Older,
    /// The exchange trades it, but had no price.
    Unpriced,
    /// Nobody tells its price: rares, gems and the like.
    Untraded,
}

impl Worth {
    pub fn of(priced: Option<Priced>, traded: bool) -> Worth {
        match priced {
            Some(Priced::Market) => Worth::Market,
            Some(Priced::Older) => Worth::Older,
            None if traded => Worth::Unpriced,
            None => Worth::Untraded,
        }
    }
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
    pub ended: i64,
    pub maps: usize,
    pub completed: usize,
    /// Pickups; a stack counts once.
    pub items: usize,
    pub seconds: i64,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    pub per_hour: Option<f64>,
    pub cost: Option<f64>,
    /// Of how many maps the cost is known.
    pub costed: usize,
    pub best: Option<Drop>,
    /// Each map's value in Chaos Orbs.
    pub bars: Vec<f64>,
    /// Chaos by category, in the order of `Category::ALL`.
    pub split: [f64; 8],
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
    pub paused: bool,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    /// Of the open map, else of the session.
    pub cost: Option<f64>,
    /// Of the open map, else of the session.
    pub tally: Option<Tally>,
    pub maps: usize,
    /// The last three pickups, newest first.
    pub recent: Vec<Drop>,
    /// Pickups in the open map, else in the session.
    pub items: usize,
    /// The dearest categories of the open map, else of the session.
    pub split: Vec<Part>,
    /// The last three pickups worth telling, newest first.
    pub valuable: Vec<Drop>,
    pub session: OverlaySession,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub category: Category,
    pub chaos: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySession {
    pub seconds: i64,
    pub chaos: Option<f64>,
    pub per_hour: Option<f64>,
    pub cost: Option<f64>,
    pub tally: Option<Tally>,
    /// Of the maps left behind; `None` while there is none.
    pub average: Option<Average>,
    pub items: usize,
    pub completed: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Average {
    /// `None` when nothing in those maps has a price.
    pub chaos: Option<f64>,
    pub seconds: i64,
}

/// One map of any session, without its loot.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    pub id: RunId,
    pub session: SessionId,
    pub session_name: Option<String>,
    pub session_started: i64,
    pub name: String,
    pub rune: Option<String>,
    pub started: i64,
    pub seconds: i64,
    pub live: bool,
    pub completed: bool,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    pub cost: Option<f64>,
    pub costs: Vec<Cost>,
    pub opened: Option<OpenedView>,
    pub items: usize,
    pub best: Option<Drop>,
}

/// All the loot of some maps, one row per kind of item.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LootView {
    pub rows: Vec<LootRow>,
    /// What the values are counted in: a Divine Orb now.
    pub divine: Option<f64>,
    /// Value by how sure it is.
    pub market: f64,
    pub older: f64,
    /// Pickups without a value.
    pub unpriced: usize,
    pub untraded: usize,
    pub seconds: i64,
    pub maps: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LootRow {
    pub base: String,
    pub name: String,
    pub icon: Option<String>,
    pub category: Category,
    pub rarity: Rarity,
    pub count: u64,
    pub picks: usize,
    /// In how many maps it was found.
    pub maps: usize,
    /// Sum of what each was worth when picked up.
    pub chaos: Option<f64>,
    /// One item's price at the last priced pickup.
    pub unit: Option<f64>,
    pub worth: Worth,
    /// One item's price in the current league now.
    pub now: Option<f64>,
    /// The last hours of that price.
    pub trend: Vec<f64>,
    pub last: i64,
}

/// One pickup of an item, wherever it was.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Find {
    pub session: SessionId,
    pub session_name: Option<String>,
    pub session_started: i64,
    pub map: String,
    pub t: i64,
    pub count: u32,
    pub chaos: Option<f64>,
    pub divine: Option<f64>,
    pub worth: Worth,
}

/// The price source, as the Economy page tells it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricesView {
    pub league: String,
    /// The hour the prices are from.
    pub hour: i64,
    /// When poe.ninja was asked for the rest; `None` before the first time.
    pub offers: Option<i64>,
    /// (UTC milliseconds, chaos)
    pub divine: Vec<(i64, f64)>,
    /// The leagues there are prices of, the current one first.
    pub leagues: Vec<String>,
}

/// Which maps to look at.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub session: Option<SessionId>,
    pub map: Option<String>,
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
        ended,
        maps: s.maps.len(),
        completed: s.maps.iter().filter(|m| m.completed).count(),
        items: items(&s.maps),
        seconds: s.seconds,
        chaos: s.chaos,
        divine: s.divine,
        per_hour: s.per_hour,
        cost: s.cost,
        costed: s.maps.iter().filter(|m| m.cost.is_some()).count(),
        best: s.best,
        bars: s.maps.iter().map(|m| m.chaos.unwrap_or(0.0)).collect(),
        split: split(&s.maps),
    })
}

/// `None` without a running session.
pub fn overlay(
    store: &Store,
    data: &GameData,
    now: i64,
    divine_now: Option<f64>,
    telling: f64,
) -> Result<Option<OverlayView>, EngineError> {
    Ok(running(store, data, now, divine_now)?.map(|s| overlay_of(&s, telling)))
}

fn items<'a>(maps: impl IntoIterator<Item = &'a MapView>) -> usize {
    maps.into_iter().map(|m| m.drops.len()).sum()
}

/// Chaos by category, in the order of `Category::ALL`.
fn split<'a>(maps: impl IntoIterator<Item = &'a MapView>) -> [f64; 8] {
    let mut sums = [0.0; 8];
    for drop in maps.into_iter().flat_map(|m| &m.drops) {
        sums[drop.category as usize] += drop.chaos.unwrap_or(0.0);
    }
    sums
}

/// The newest three of these pickups, newest first.
fn newest<'a>(s: &'a SessionView, tell: impl Fn(&Drop) -> bool + 'a) -> Vec<Drop> {
    let mut found: Vec<&Drop> = Vec::new();
    for m in s.maps.iter().rev() {
        found.extend(m.drops.iter().rev().filter(|d| tell(d)).take(3));
        // Arenas aside, an older map has no newer loot.
        if found.len() >= 6 {
            break;
        }
    }
    found.sort_by_key(|d| std::cmp::Reverse(d.t));
    found.into_iter().take(3).cloned().collect()
}

/// `telling` is the value in Chaos Orbs from which a pickup counts as valuable.
pub fn overlay_of(s: &SessionView, telling: f64) -> OverlayView {
    let map = s.maps.iter().find(|m| m.live);
    let sums = map.map_or_else(|| split(&s.maps), |m| split([m]));
    let mut parts: Vec<Part> =
        Category::ALL.into_iter().zip(sums).filter(|(_, c)| *c > 0.0).map(|(category, chaos)| Part { category, chaos }).collect();
    parts.sort_by(|a, b| b.chaos.total_cmp(&a.chaos));
    parts.truncate(4);
    let past = || s.maps.iter().filter(|m| !m.live);
    let average = (past().count() > 0).then(|| Average {
        chaos: past().any(|m| m.chaos.is_some()).then(|| past().filter_map(|m| m.chaos).sum::<f64>() / past().count() as f64),
        seconds: past().map(|m| m.seconds).sum::<i64>() / past().count() as i64,
    });
    OverlayView {
        in_map: map.is_some(),
        map_name: map.map(|m| m.name.clone()),
        rune: map.and_then(|m| m.rune.clone()),
        seconds: map.map_or(s.seconds, |m| m.seconds),
        ticking: map.is_some(),
        paused: s.paused,
        chaos: map.map_or(s.chaos, |m| m.chaos),
        divine: s.divine,
        cost: map.map_or(s.cost, |m| m.cost),
        tally: map.map_or(s.tally, |m| m.tally),
        maps: s.maps.len(),
        recent: newest(s, |_| true),
        items: map.map_or_else(|| items(&s.maps), |m| m.drops.len()),
        split: parts,
        valuable: newest(s, move |d| d.chaos.is_some_and(|c| c >= telling)),
        session: OverlaySession {
            seconds: s.seconds,
            chaos: s.chaos,
            per_hour: s.per_hour,
            cost: s.cost,
            tally: s.tally,
            average,
            items: items(&s.maps),
            completed: s.maps.iter().filter(|m| m.completed).count(),
        },
    }
}

/// Every session, saved and running, oldest first, with the maps the scope asks for.
fn sessions(
    store: &Store,
    data: &GameData,
    now: i64,
    divine_now: Option<f64>,
    scope: &Scope,
) -> Result<Vec<SessionView>, EngineError> {
    let mut rows = match scope.session {
        Some(id) => store.session(id)?.into_iter().collect(),
        None => store.saved()?,
    };
    if scope.session.is_none() {
        rows.reverse();
        rows.extend(store.running()?);
    }
    rows.into_iter()
        .map(|row| {
            let until = row.ended.unwrap_or(now);
            let mut s = view(store, data, row, until, divine_now)?;
            if let Some(name) = &scope.map {
                s.maps.retain(|m| m.name == *name);
            }
            Ok(s)
        })
        .collect()
}

/// Every map there is, oldest first.
pub fn runs(store: &Store, data: &GameData, now: i64, divine_now: Option<f64>) -> Result<Vec<RunView>, EngineError> {
    let mut out = Vec::new();
    for s in sessions(store, data, now, divine_now, &Scope::default())? {
        for m in s.maps {
            let best =
                m.drops.iter().filter(|d| d.chaos.is_some()).max_by(|a, b| a.chaos.partial_cmp(&b.chaos).unwrap()).cloned();
            out.push(RunView {
                id: m.id,
                session: s.id,
                session_name: s.name.clone(),
                session_started: s.started,
                name: m.name,
                rune: m.rune,
                started: m.started,
                seconds: m.seconds,
                live: m.live,
                completed: m.completed,
                chaos: m.chaos,
                divine: s.divine,
                cost: m.cost,
                costs: m.costs,
                opened: m.opened,
                items: m.drops.len(),
                best,
            });
        }
    }
    Ok(out)
}

/// The loot of those maps by kind of item, dearest first. A session's values are carried over to today by the worth of its
/// Divine Orb, as in the history's total.
pub fn loot(store: &Store, data: &GameData, prices: &Prices, now: i64, scope: &Scope) -> Result<LootView, EngineError> {
    let today = prices.divine(prices.today(), now);
    let mut out =
        LootView { rows: Vec::new(), divine: today, market: 0.0, older: 0.0, unpriced: 0, untraded: 0, seconds: 0, maps: 0 };
    let mut kinds: HashMap<(String, String, Rarity), (LootRow, HashSet<RunId>)> = HashMap::new();
    for s in sessions(store, data, now, today, scope)? {
        let to_today = match (s.divine, today) {
            (Some(then), Some(today)) => today / then,
            _ => 1.0,
        };
        for m in s.maps {
            out.seconds += m.seconds;
            out.maps += 1;
            for d in m.drops {
                let chaos = d.chaos.map(|c| c * to_today);
                match d.worth {
                    Worth::Market => out.market += chaos.unwrap_or(0.0),
                    Worth::Older => out.older += chaos.unwrap_or(0.0),
                    Worth::Unpriced => out.unpriced += 1,
                    Worth::Untraded => out.untraded += 1,
                }
                let (row, maps) = kinds.entry((d.base.clone(), d.name.clone(), d.rarity)).or_insert_with(|| {
                    let trend = prices.trend(&d.base);
                    let what = What { base: &d.base, name: &d.name, unique: d.rarity == Rarity::Unique };
                    let row = LootRow {
                        now: prices.price(what, prices.today(), now).map(|p| p.chaos),
                        trend: trend.into_iter().map(|(_, chaos)| chaos).collect(),
                        base: d.base,
                        name: d.name,
                        icon: d.icon,
                        category: d.category,
                        rarity: d.rarity,
                        count: 0,
                        picks: 0,
                        maps: 0,
                        chaos: None,
                        unit: None,
                        worth: d.worth,
                        last: d.t,
                    };
                    (row, HashSet::new())
                });
                maps.insert(m.id);
                row.maps = maps.len();
                row.count += u64::from(d.count);
                row.picks += 1;
                row.last = row.last.max(d.t);
                if let Some(chaos) = chaos {
                    let estimated = row.chaos.is_some() && row.worth == Worth::Older;
                    row.chaos = Some(row.chaos.unwrap_or(0.0) + chaos);
                    row.unit = d.chaos.map(|c| c / f64::from(d.count));
                    // One estimate among them makes the sum an estimate.
                    row.worth = if estimated { Worth::Older } else { d.worth };
                }
            }
        }
    }
    out.rows = kinds.into_values().map(|(row, _)| row).collect();
    out.rows.sort_by(|a, b| {
        let dear = b.chaos.unwrap_or(-1.0).total_cmp(&a.chaos.unwrap_or(-1.0));
        dear.then(b.count.cmp(&a.count)).then(a.name.cmp(&b.name))
    });
    Ok(out)
}

/// The last pickups of one kind of item, newest first, of one session or of all.
#[allow(clippy::too_many_arguments)]
pub fn finds(
    store: &Store,
    data: &GameData,
    now: i64,
    divine_now: Option<f64>,
    base: &str,
    name: &str,
    rarity: Rarity,
    session: Option<SessionId>,
) -> Result<Vec<Find>, EngineError> {
    let mut out = Vec::new();
    for s in sessions(store, data, now, divine_now, &Scope { session, map: None })? {
        for m in s.maps {
            out.extend(m.drops.into_iter().filter(|d| d.base == base && d.name == name && d.rarity == rarity).map(|d| Find {
                session: s.id,
                session_name: s.name.clone(),
                session_started: s.started,
                map: m.name.clone(),
                t: d.t,
                count: d.count,
                chaos: d.chaos,
                divine: s.divine,
                worth: d.worth,
            }));
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.t));
    out.truncate(200);
    Ok(out)
}

pub fn prices(prices: &Prices) -> Option<PricesView> {
    let (league, hour) = prices.source()?;
    Some(PricesView {
        league: league.into(),
        hour,
        offers: prices.offers_from(),
        divine: prices.trend(crate::prices::DIVINE_ORB),
        leagues: prices.choices(),
    })
}

/// Every pickup as a table other programs open (CSV).
pub fn export(store: &Store, data: &GameData, now: i64, out: &mut impl Write) -> Result<(), EngineError> {
    // A name that begins like a formula is text all the same: spreadsheets leave what follows an apostrophe alone.
    let quoted = |text: &str| {
        let mark = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
        format!("\"{mark}{}\"", text.replace('"', "\"\""))
    };
    let all = sessions(store, data, now, None, &Scope::default())?;
    let write = |out: &mut dyn Write| -> io::Result<()> {
        // By these bytes Excel knows the text is UTF-8.
        out.write_all("\u{feff}".as_bytes())?;
        writeln!(
            out,
            "session,session_name,map,map_completed,picked_up_ms,item,base,category,rarity,quantity,chaos_each,chaos_total,price"
        )?;
        for s in &all {
            for m in &s.maps {
                for d in &m.drops {
                    let word = |w: serde_json::Result<String>| w.unwrap_or_default().replace('"', "");
                    let (each, sum) = match d.chaos {
                        Some(c) => ((c / f64::from(d.count)).to_string(), c.to_string()),
                        None => Default::default(),
                    };
                    writeln!(
                        out,
                        "{},{},{},{},{},{},{},{},{},{},{each},{sum},{}",
                        s.id,
                        quoted(s.name.as_deref().unwrap_or("")),
                        quoted(&m.name),
                        m.completed,
                        d.t,
                        quoted(&d.name),
                        quoted(&d.base),
                        word(serde_json::to_string(&d.category)),
                        word(serde_json::to_string(&d.rarity)),
                        d.count,
                        word(serde_json::to_string(&d.worth)),
                    )?;
                }
            }
        }
        Ok(())
    };
    Ok(write(out)?)
}

fn view(store: &Store, data: &GameData, row: SessionRow, now: i64, divine_now: Option<f64>) -> Result<SessionView, EngineError> {
    let heard = store.state::<Option<i64>>("last_line")?.unwrap_or(now);
    let mut maps = Vec::new();
    let mut best: Option<(f64, Drop)> = None;
    let mut divine: Option<(i64, f64)> = None;
    for run in store.runs(row.id)? {
        let mut pickups = store.pickups(run.id)?;
        pickups.retain(|p| (data.counts_taken() || !p.taken) && !data.hides(&p.base, &p.name, p.rarity));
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
    let cost = maps.iter().any(|m| m.cost.is_some()).then(|| maps.iter().filter_map(|m| m.cost).sum());
    let tally = maps.iter().any(|m| m.tally.is_some()).then(|| maps.iter().filter_map(|m| m.tally).sum());
    let asks_about = match row.asks_about {
        Some(older) => store.session(older)?.and_then(|o| o.ended).map(|e| Question { hours_ago: (row.started - e) / 3_600_000 }),
        None => None,
    };
    Ok(SessionView {
        id: row.id,
        name: row.name,
        started: row.started,
        running: row.ended.is_none(),
        paused: row.ended.is_none() && store.state::<Rules>("rules")?.paused(),
        chaos,
        divine: divine.map(|(_, rate)| rate).or(divine_now),
        seconds,
        per_hour: chaos.filter(|_| seconds >= PER_HOUR_FROM).map(|c| c / seconds as f64 * 3600.0),
        cost,
        tally,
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
                category: data.category(&p.base, p.rarity),
                rarity: p.rarity,
                // Version 1 used the nearest hour as well and did not write down when.
                worth: Worth::of(p.chaos.and(p.priced.or(Some(Priced::Older))), data.traded(&p.base)),
                base: p.base.clone(),
                name: p.name.clone(),
                icon: data.icon(&p.base, &p.name, p.rarity).map(Into::into),
                count: p.count,
                chaos: p.chaos.map(|c| c * f64::from(p.count)),
            }
        })
        .collect();
    let costs: Vec<Cost> = store.costs(run.id)?.into_iter().map(|c| cost(data, c)).collect();
    Ok(MapView {
        id: run.id,
        name: run.name,
        rune: run.rune,
        started: visits.first().map_or(0, |v| v.0),
        ended: visits.last().filter(|_| !live).map(|v| v.1),
        seconds: visits.iter().map(|(from, to)| to - from).sum::<i64>() / 1000,
        live,
        completed: run.completed,
        chaos: worth(&drops),
        cost: run.opened.as_ref().map(|_| costs.iter().filter_map(|c| c.chaos).sum()),
        costs,
        opened: run.opened.map(|o| opened(data, o)),
        tally: run.tally,
        drops,
        unpriced,
    })
}

fn cost(data: &GameData, c: CostRow) -> Cost {
    Cost {
        icon: data.icon(&c.base, "", Rarity::Normal).map(Into::into),
        category: data.category(&c.base, Rarity::Normal),
        chaos: c.chaos.map(|each| each * f64::from(c.count)),
        worth: Worth::of(c.priced, data.traded(&c.base)),
        base: c.base,
        name: c.name,
        count: c.count,
        rolling: c.rolling,
    }
}

fn opened(data: &GameData, o: Opened) -> OpenedView {
    OpenedView {
        quantity: o.quantity,
        item_rarity: o.item_rarity,
        pack_size: o.pack_size,
        mods: o.mods.iter().flat_map(|m| data.mod_lines(&m.stats)).collect(),
        map: o.map.map(|m| MapItemView {
            quality_of: m.quality_type.and_then(|kind| data.quality(kind)).map(Into::into),
            name: m.name,
            rarity: m.rarity,
            quality: m.quality,
            corrupted: m.corrupted,
        }),
    }
}

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;
