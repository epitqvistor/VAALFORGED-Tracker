//! The history file: sessions, their maps, the time in them and what was picked up.

use crate::engine::EngineError;
use crate::events::{Opened, Pickup, Rarity, Tally};
use crate::prices::{Price, Priced};
use crate::rules::{RunId, SessionId, Spent};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const VERSION: i64 = 5;

const TABLES: &str = "
create table sessions(id integer primary key, name text, started integer not null, ended integer, asks_about integer);
create table runs(id integer primary key, session integer not null references sessions on delete cascade, area text not null,
  seed integer not null, name text not null, rune text, started integer not null, completed integer not null default 0,
  opened text, kills_normal integer, kills_magic integer, kills_rare integer, kills_unique integer, gold integer);
create table visits(id integer primary key, run integer not null references runs on delete cascade, area text not null,
  seed integer not null, entered integer not null, left integer);
create table pickups(id integer primary key, run integer not null references runs on delete cascade, t integer not null,
  base text not null, name text not null, count integer not null, rarity text not null, item_level integer not null,
  identified integer not null, chaos real, divine real, priced text, taken integer not null default 0);
create table costs(id integer primary key, run integer not null references runs on delete cascade, t integer not null,
  base text not null, name text not null, count integer not null, rolling integer not null, chaos real, priced text);
create table state(key text primary key, value text not null);
create index runs_of_session on runs(session);
create index visits_of_run on visits(run);
create index pickups_of_run on pickups(run);
create index costs_of_run on costs(run);
pragma user_version = 5;";

/// `priced`: "market" or "older"; null for what version 1 stored.
const FROM_1: &str = "alter table pickups add column priced text;";

/// `opened`: the map's modifiers and the like as JSON; null for a map whose opening was not seen.
const FROM_2: &str = "alter table runs add column opened text;
create table costs(id integer primary key, run integer not null references runs on delete cascade, t integer not null,
  base text not null, name text not null, count integer not null, rolling integer not null, chaos real, priced text);
create index costs_of_run on costs(run);";

/// Null for a map that nobody counted in.
const FROM_3: &str = "alter table runs add column kills_normal integer;
alter table runs add column kills_magic integer;
alter table runs add column kills_rare integer;
alter table runs add column kills_unique integer;
alter table runs add column gold integer;";

/// `taken`: 1 for what another mod picked up for the player.
const FROM_4: &str = "alter table pickups add column taken integer not null default 0;
pragma user_version = 5;";

pub struct Store(Connection);

pub struct SessionRow {
    pub id: SessionId,
    pub name: Option<String>,
    pub started: i64,
    pub ended: Option<i64>,
    pub asks_about: Option<SessionId>,
}

pub struct RunRow {
    pub id: RunId,
    pub name: String,
    pub rune: Option<String>,
    pub completed: bool,
    pub opened: Option<Opened>,
    /// `None` when nobody counted.
    pub tally: Option<Tally>,
}

pub struct CostRow {
    pub base: String,
    pub name: String,
    pub count: u32,
    pub rolling: bool,
    /// For one item.
    pub chaos: Option<f64>,
    pub priced: Option<Priced>,
}

pub struct VisitRow {
    pub entered: i64,
    pub left: Option<i64>,
}

pub struct PickupRow {
    pub t: i64,
    pub base: String,
    pub name: String,
    pub count: u32,
    pub rarity: Rarity,
    /// For one item.
    pub chaos: Option<f64>,
    /// A Divine Orb's price at that time.
    pub divine: Option<f64>,
    /// `None` without a price, and for what was stored before this was noted.
    pub priced: Option<Priced>,
    /// Another mod picked it up for the player.
    pub taken: bool,
}

/// Something found or spent that had no price.
pub struct Priceless {
    id: i64,
    cost: bool,
    pub t: i64,
    pub base: String,
    pub name: String,
    pub unique: bool,
}

const SESSION: &str = "select id, name, started, ended, asks_about from sessions";

fn session_row(r: &rusqlite::Row) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow { id: r.get(0)?, name: r.get(1)?, started: r.get(2)?, ended: r.get(3)?, asks_about: r.get(4)? })
}

fn priced(text: Option<&str>) -> Option<Priced> {
    match text? {
        "market" => Some(Priced::Market),
        "older" => Some(Priced::Older),
        _ => None,
    }
}

const fn word(priced: Priced) -> &'static str {
    match priced {
        Priced::Market => "market",
        Priced::Older => "older",
    }
}

/// Gives every copy its own name while it is written.
static COPIES: AtomicU32 = AtomicU32::new(0);

/// The whole history in another file, which has its name only once it is whole.
fn copy(db: &Connection, to: &Path) -> Result<(), EngineError> {
    let draft = to.with_extension(format!("{}-{}.tmp", std::process::id(), COPIES.fetch_add(1, Relaxed)));
    let _ = std::fs::remove_file(&draft);
    db.execute("vacuum into ?1", [draft.to_string_lossy()])?;
    Ok(std::fs::rename(&draft, to)?)
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, EngineError> {
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version = |db: &Connection| db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
        let old = version(&db)?;
        if (1..VERSION).contains(&old) {
            // The old history stays beside it, for going back to the older program.
            copy(&db, &path.with_file_name(format!("history-v{old}.db")))?;
        }
        // Another start of the program may be at it, too: the first one does it.
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        match version(&tx)? {
            0 => tx.execute_batch(TABLES)?,
            old @ 1..VERSION => {
                for step in &[FROM_1, FROM_2, FROM_3, FROM_4][old as usize - 1..] {
                    tx.execute_batch(step)?;
                }
            }
            VERSION => {}
            _ => return Err(EngineError::Newer),
        }
        tx.commit()?;
        Ok(Store(db))
    }

    /// A saved value, or its default before the first save.
    pub fn state<T: DeserializeOwned + Default>(&self, key: &str) -> Result<T, EngineError> {
        let text: Option<String> = self.0.query_row("select value from state where key = ?1", [key], |r| r.get(0)).optional()?;
        match text {
            None => Ok(T::default()),
            Some(text) => serde_json::from_str(&text)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)).into()),
        }
    }

    pub fn write(&mut self) -> rusqlite::Result<Writer<'_>> {
        self.0.transaction().map(Writer)
    }

    pub fn rename(&self, id: SessionId, name: Option<&str>) -> rusqlite::Result<()> {
        self.0.execute("update sessions set name = ?2 where id = ?1", params![id, name]).map(drop)
    }

    pub fn delete(&self, id: SessionId) -> rusqlite::Result<()> {
        self.0.execute("delete from sessions where id = ?1", [id]).map(drop)
    }

    pub fn is_empty(&self) -> rusqlite::Result<bool> {
        self.0.query_row("select not exists (select 1 from sessions)", [], |r| r.get(0))
    }

    /// Copies the history into the same folder.
    pub fn copy_beside(&self, name: &str) -> Result<(), EngineError> {
        copy(&self.0, &Path::new(self.0.path().unwrap_or_default()).with_file_name(name))
    }

    pub fn session(&self, id: SessionId) -> rusqlite::Result<Option<SessionRow>> {
        self.0.prepare_cached(&format!("{SESSION} where id = ?1"))?.query_row([id], session_row).optional()
    }

    pub fn running(&self) -> rusqlite::Result<Option<SessionRow>> {
        self.0
            .prepare_cached(&format!("{SESSION} where ended is null order by id desc limit 1"))?
            .query_row([], session_row)
            .optional()
    }

    /// Ended sessions, newest first.
    pub fn saved(&self) -> rusqlite::Result<Vec<SessionRow>> {
        self.0
            .prepare_cached(&format!("{SESSION} where ended is not null order by started desc, id desc"))?
            .query_map([], session_row)?
            .collect()
    }

    /// How many sessions, maps and pickups there are.
    pub fn counts(&self) -> rusqlite::Result<[i64; 3]> {
        self.0.query_row(
            "select (select count(*) from sessions), (select count(*) from runs), (select count(*) from pickups)",
            [],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]),
        )
    }

    /// A session's maps in the order they were opened.
    pub fn runs(&self, session: SessionId) -> rusqlite::Result<Vec<RunRow>> {
        self.0
            .prepare_cached(
                "select id, name, rune, completed, opened, gold, kills_normal, kills_magic, kills_rare, kills_unique
                 from runs where session = ?1 order by started, id",
            )?
            .query_map([session], |r| {
                let opened: Option<String> = r.get(4)?;
                let gold: Option<i64> = r.get(5)?;
                let tally = match gold {
                    Some(gold) => Some(Tally { gold, kills: [r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?] }),
                    None => None,
                };
                Ok(RunRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    rune: r.get(2)?,
                    completed: r.get(3)?,
                    opened: opened.and_then(|text| serde_json::from_str(&text).ok()),
                    tally,
                })
            })?
            .collect()
    }

    /// The session of a map, and how many maps it has.
    pub fn session_of(&self, run: RunId) -> rusqlite::Result<Option<(SessionId, i64)>> {
        self.0
            .query_row(
                "select session, (select count(*) from runs o where o.session = r.session) from runs r where id = ?1",
                [run],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }

    /// What went into a map, in the order it was written down.
    pub fn costs(&self, run: RunId) -> rusqlite::Result<Vec<CostRow>> {
        self.0
            .prepare_cached("select base, name, count, rolling, chaos, priced from costs where run = ?1 order by id")?
            .query_map([run], |r| {
                Ok(CostRow {
                    base: r.get(0)?,
                    name: r.get(1)?,
                    count: r.get(2)?,
                    rolling: r.get(3)?,
                    chaos: r.get(4)?,
                    priced: priced(r.get_ref(5)?.as_str_or_null()?),
                })
            })?
            .collect()
    }

    pub fn priceless(&self) -> rusqlite::Result<Vec<Priceless>> {
        self.0
            .prepare_cached(
                "select id, 0, t, base, name, rarity = 'unique' from pickups where chaos is null
                 union all select id, 1, t, base, name, 0 from costs where chaos is null",
            )?
            .query_map([], |r| {
                Ok(Priceless {
                    id: r.get(0)?,
                    cost: r.get(1)?,
                    t: r.get(2)?,
                    base: r.get(3)?,
                    name: r.get(4)?,
                    unique: r.get(5)?,
                })
            })?
            .collect()
    }

    pub fn visits(&self, run: RunId) -> rusqlite::Result<Vec<VisitRow>> {
        self.0
            .prepare_cached("select entered, left from visits where run = ?1 order by entered, id")?
            .query_map([run], |r| Ok(VisitRow { entered: r.get(0)?, left: r.get(1)? }))?
            .collect()
    }

    pub fn pickups(&self, run: RunId) -> rusqlite::Result<Vec<PickupRow>> {
        self.0
            .prepare_cached(
                "select t, base, name, count, rarity, chaos, divine, priced, taken from pickups where run = ?1 order by t, id",
            )?
            .query_map([run], |r| {
                Ok(PickupRow {
                    t: r.get(0)?,
                    base: r.get(1)?,
                    name: r.get(2)?,
                    count: r.get(3)?,
                    rarity: match r.get_ref(4)?.as_str()? {
                        "unique" => Rarity::Unique,
                        "rare" => Rarity::Rare,
                        "magic" => Rarity::Magic,
                        _ => Rarity::Normal,
                    },
                    chaos: r.get(5)?,
                    divine: r.get(6)?,
                    priced: priced(r.get_ref(7)?.as_str_or_null()?),
                    taken: r.get(8)?,
                })
            })?
            .collect()
    }
}

/// Writes that are kept together, or not at all.
pub struct Writer<'a>(Transaction<'a>);

impl Writer<'_> {
    pub fn commit(self) -> rusqlite::Result<()> {
        self.0.commit()
    }

    pub fn set_state<T: Serialize>(&self, key: &str, value: &T) -> rusqlite::Result<()> {
        let text = serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        self.run("insert into state values (?1, ?2) on conflict(key) do update set value = ?2", params![key, text])
    }

    pub fn session_started(&self, id: SessionId, t: i64, asks_about: Option<SessionId>) -> rusqlite::Result<()> {
        self.run("insert into sessions(id, started, asks_about) values (?1, ?2, ?3)", params![id, t, asks_about])
    }

    pub fn session_ended(&self, id: SessionId, t: i64) -> rusqlite::Result<()> {
        self.run("update sessions set ended = ?2 where id = ?1", [id, t])
    }

    pub fn session_deleted(&self, id: SessionId) -> rusqlite::Result<()> {
        self.run("delete from sessions where id = ?1", [id])
    }

    pub fn all_deleted(&self) -> rusqlite::Result<()> {
        self.0.execute("delete from sessions", []).map(drop)
    }

    pub fn sessions_joined(&self, from: SessionId, into: SessionId) -> rusqlite::Result<()> {
        self.run("update runs set session = ?2 where session = ?1", [from, into])?;
        self.run("update sessions set ended = null where id = ?1", [into])?;
        self.session_deleted(from)
    }

    pub fn question_closed(&self, id: SessionId) -> rusqlite::Result<()> {
        self.run("update sessions set asks_about = null where id = ?1", [id])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run_started(
        &self,
        id: RunId,
        session: SessionId,
        area: &str,
        seed: u32,
        name: &str,
        rune: Option<&str>,
        t: i64,
    ) -> rusqlite::Result<()> {
        self.run(
            "insert into runs(id, session, area, seed, name, rune, started) values (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, session, area, seed, name, rune, t],
        )
    }

    pub fn run_completed(&self, run: RunId) -> rusqlite::Result<()> {
        self.run("update runs set completed = 1 where id = ?1", [run])
    }

    pub fn run_removed(&self, run: RunId) -> rusqlite::Result<()> {
        self.run("delete from runs where id = ?1", [run])
    }

    pub fn tallied(&self, run: RunId, Tally { kills: [normal, magic, rare, unique], gold }: Tally) -> rusqlite::Result<()> {
        self.run(
            "update runs set kills_normal = ifnull(kills_normal, 0) + ?2, kills_magic = ifnull(kills_magic, 0) + ?3,
             kills_rare = ifnull(kills_rare, 0) + ?4, kills_unique = ifnull(kills_unique, 0) + ?5, gold = ifnull(gold, 0) + ?6
             where id = ?1",
            params![run, normal, magic, rare, unique, gold],
        )
    }

    pub fn run_opened(&self, run: RunId, stats: &Opened) -> rusqlite::Result<()> {
        let text = serde_json::to_string(stats).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        self.run("update runs set opened = ?2 where id = ?1", params![run, text])
    }

    pub fn spent(&self, run: RunId, s: &Spent, price: Option<Price>) -> rusqlite::Result<()> {
        self.run(
            "insert into costs(run, t, base, name, count, rolling, chaos, priced) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![run, s.t, s.base, s.name, s.count, s.rolling, price.map(|p| p.chaos), price.map(|p| word(p.priced))],
        )
    }

    pub fn visit_opened(&self, run: RunId, area: &str, seed: u32, t: i64) -> rusqlite::Result<()> {
        self.run("insert into visits(run, area, seed, entered) values (?1, ?2, ?3, ?4)", params![run, area, seed, t])
    }

    pub fn visit_closed(&self, run: RunId, t: i64) -> rusqlite::Result<()> {
        self.run("update visits set left = ?2 where run = ?1 and left is null", [run, t])
    }

    pub fn looted(&self, run: RunId, t: i64, p: &Pickup, price: Option<Price>, divine: Option<f64>) -> rusqlite::Result<()> {
        let rarity = match p.rarity {
            Rarity::Normal => "normal",
            Rarity::Magic => "magic",
            Rarity::Rare => "rare",
            Rarity::Unique => "unique",
        };
        let priced = price.map(|p| word(p.priced));
        self.run(
            "insert into pickups(run, t, base, name, count, rarity, item_level, identified, chaos, divine, priced, taken)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                run,
                t,
                p.base,
                p.name,
                p.count,
                rarity,
                p.item_level,
                p.identified,
                price.map(|p| p.chaos),
                divine,
                priced,
                p.taken
            ],
        )
    }

    pub fn priced_later(&self, row: &Priceless, price: Price, divine: Option<f64>) -> rusqlite::Result<()> {
        let priced = word(price.priced);
        if row.cost {
            return self.run("update costs set chaos = ?2, priced = ?3 where id = ?1", params![row.id, price.chaos, priced]);
        }
        self.run(
            "update pickups set chaos = ?2, priced = ?3, divine = coalesce(divine, ?4) where id = ?1",
            params![row.id, price.chaos, priced, divine],
        )
    }

    fn run(&self, sql: &str, values: impl rusqlite::Params) -> rusqlite::Result<()> {
        self.0.prepare_cached(sql)?.execute(values).map(drop)
    }
}
