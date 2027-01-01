use super::*;
use crate::gamedata::fixture;
use rusqlite::{Connection, types::Value};
use std::fs;
use std::io::Write;

/// Makes a history look like one of version 1.
const TO_1: &str =
    "alter table pickups drop column priced; drop table costs; alter table runs drop column opened; pragma user_version = 1";
/// Comes before the others: what version 5 added.
const TO_4: &str = "alter table pickups drop column taken; pragma user_version = 4;";
/// What version 4 and 5 added.
const TO_3: &str = "alter table pickups drop column taken; alter table runs drop column kills_normal; alter table runs drop column kills_magic;
  alter table runs drop column kills_rare; alter table runs drop column kills_unique; alter table runs drop column gold; pragma user_version = 3;";
const EVENING: &str = include_str!("../../../../fixtures/events/evening.jsonl");
const RATES: &str = include_str!("../../../../fixtures/rates.json");
pub(crate) const DAY1: &str = "events-2026-12-17.jsonl";
const DAY2: &str = "events-2026-12-18.jsonl";
pub(crate) const START: i64 = 1_797_469_200_000;
const END: i64 = START + 40 * 60_000;

/// A tracker with folders of its own.
pub(crate) struct Desk(tempfile::TempDir);

impl Desk {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("events")).unwrap();
        fs::write(dir.path().join("rates.json"), RATES).unwrap();
        fixture::write(&dir.path().join("client.db"));
        Self(dir)
    }

    pub fn engine(&self) -> Engine {
        let dir = self.0.path();
        let data = GameData::open(&dir.join("client.db")).unwrap();
        let prices = Prices::new(dir.join("rates.json")).with_market(dir.join("market.json"));
        Engine::open(&dir.join("history.db"), &dir.join("events"), prices, data).unwrap()
    }

    fn db(&self) -> Connection {
        Connection::open(self.0.path().join("history.db")).unwrap()
    }

    pub fn write(&self, file: &str, text: &str) {
        let path = self.0.path().join("events").join(file);
        fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    fn rows(&self, sql: &str) -> Vec<Vec<Value>> {
        let db = self.db();
        let mut q = db.prepare(sql).unwrap();
        let n = q.column_count();
        q.query_map([], |r| (0..n).map(|i| r.get(i)).collect()).unwrap().collect::<Result<_, _>>().unwrap()
    }

    /// Everything that was found out, without the read position.
    fn dump(&self) -> String {
        ["sessions", "runs", "visits", "pickups", "costs"]
            .map(|t| format!("{t}\n{:#?}", self.rows(&format!("select * from {t} order by id"))))
            .join("\n")
    }

    fn count(&self, table: &str) -> i64 {
        self.db().query_row(&format!("select count(*) from {table}"), [], |r| r.get(0)).unwrap()
    }
}

pub(crate) fn played_live() -> Desk {
    let desk = Desk::new();
    let mut e = desk.engine();
    for line in EVENING.split_inclusive('\n') {
        desk.write(DAY1, line);
        e.poll().unwrap();
    }
    drop(e);
    desk
}

#[test]
fn an_evening_is_stored() {
    let desk = played_live();
    assert_eq!((desk.count("sessions"), desk.count("runs"), desk.count("pickups")), (1, 6, 9));
    assert_eq!(desk.count("visits"), 9, "two maps were interrupted, one of them by an arena");
    assert_eq!(desk.rows("select * from visits where left is null or left < entered").len(), 0);
}

#[test]
fn late_start_equals_live() {
    let desk = Desk::new();
    desk.write(DAY1, EVENING);
    desk.engine().poll().unwrap();
    assert_eq!(desk.dump(), played_live().dump());
}

#[test]
fn midnight() {
    let expected = played_live().dump();
    for at in [5, 20] {
        let desk = Desk::new();
        let lines: Vec<&str> = EVENING.split_inclusive('\n').collect();
        desk.write(DAY1, &lines[..at].concat());
        let mut e = desk.engine();
        e.poll().unwrap();
        desk.write(DAY2, &lines[at..].concat());
        e.poll().unwrap();
        assert_eq!(desk.dump(), expected, "midnight after line {at}");
    }
}

#[test]
fn restart_anywhere_makes_no_duplicates() {
    let expected = played_live().dump();
    let lines: Vec<&str> = EVENING.split_inclusive('\n').collect();
    for at in 1..lines.len() {
        let desk = Desk::new();
        desk.write(DAY1, &lines[..at].concat());
        desk.engine().poll().unwrap();
        desk.write(DAY1, &lines[at..].concat());
        let mut e = desk.engine();
        e.poll().unwrap();
        assert!(e.poll().unwrap().is_empty());
        assert_eq!(desk.dump(), expected, "stopped after line {at}");
    }
}

#[test]
fn a_failed_batch_leaves_cursor_and_rows_together() {
    let desk = Desk::new();
    let mut e = desk.engine();
    let lines: Vec<&str> = EVENING.split_inclusive('\n').collect();
    desk.write(DAY1, &lines[..8].concat());
    e.poll().unwrap();
    let before = desk.dump();
    desk.db()
        .execute_batch("create trigger full before insert on pickups when new.name = 'Exalted Orb' begin select raise(abort, 'disk full'); end")
        .unwrap();
    desk.write(DAY1, &lines[8..].concat());
    assert!(e.poll().is_err());
    assert_eq!(desk.dump(), before);
    desk.db().execute_batch("drop trigger full").unwrap();
    e.poll().unwrap();
    assert_eq!(desk.dump(), played_live().dump());
}

#[test]
fn price_stays_after_the_file_changes() {
    let desk = played_live();
    let before = desk.dump();
    fs::write(desk.0.path().join("rates.json"), RATES.replace("368.4", "900.5")).unwrap();
    desk.engine().poll().unwrap();
    assert_eq!(desk.dump(), before);
    assert_eq!(
        desk.rows("select chaos, divine from pickups where name = 'Divine Orb'"),
        [[Value::Real(368.4), Value::Real(368.4)]]
    );
}

#[test]
fn names_of_items() {
    let desk = played_live();
    let name = |base: &str| desk.rows(&format!("select name, chaos from pickups where base = '{base}'")).remove(0);
    assert_eq!(name("Metadata/Items/Belts/Belt3"), [Value::Text("Headhunter".into()), Value::Null]);
    assert_eq!(name("Metadata/Items/Currency/Mods/some-mod/Orb"), [Value::Text("Vaalforged Orb".into()), Value::Null]);
}

#[test]
fn loot_is_announced_with_its_price() {
    let desk = Desk::new();
    let mut e = desk.engine();
    desk.write(DAY1, EVENING);
    let looted: Vec<(String, Option<f64>)> = e
        .poll()
        .unwrap()
        .into_iter()
        .filter_map(|u| match u {
            Update::Looted { pickup, chaos, .. } => Some((pickup.name, chaos)),
            Update::Changed => None,
        })
        .collect();
    assert_eq!(looted[1], ("Chaos Orb".into(), Some(1.0)));
    assert_eq!(looted[2], ("Divine Orb".into(), Some(368.4)));
    assert_eq!(
        e.last_line(),
        Some(
            START + serde_json::from_str::<serde_json::Value>(EVENING.lines().last().unwrap()).unwrap()["t"].as_i64().unwrap()
                - START
        )
    );
    drop(e);
    assert!(desk.engine().last_line().is_some(), "known after a restart");
}

#[test]
fn join_moves_maps_into_the_older_session() {
    let desk = Desk::new();
    let mut e = desk.engine();
    desk.write(DAY1, EVENING);
    e.poll().unwrap();
    let t = END + 9 * 3_600_000;
    desk.write(DAY2, &format!("{{\"v\":1,\"e\":\"enter\",\"t\":{t},\"character\":\"Ash\",\"league\":\"Standard\",\"area\":\"MapWorldsDunes\",\"seed\":200}}\n"));
    e.poll().unwrap();
    assert_eq!(desk.rows("select asks_about from sessions where id = 2"), [[Value::Integer(1)]]);
    e.answer(true).unwrap();
    assert_eq!(desk.rows("select id, ended, asks_about from sessions"), [[Value::Integer(1), Value::Null, Value::Null]]);
    assert_eq!(desk.rows("select distinct session from runs"), [[Value::Integer(1)]]);
    e.end_session(t + 60_000).unwrap();
    assert_eq!(desk.rows("select ended from sessions"), [[Value::Integer(t + 60_000)]]);
}

#[test]
fn deleting_the_session_asked_about_closes_the_question() {
    let desk = Desk::new();
    let mut e = desk.engine();
    desk.write(DAY1, EVENING);
    let t = END + 9 * 3_600_000;
    desk.write(DAY2, &format!("{{\"v\":1,\"e\":\"enter\",\"t\":{t},\"character\":\"Ash\",\"league\":\"Standard\",\"area\":\"MapWorldsDunes\",\"seed\":200}}\n"));
    e.poll().unwrap();
    e.delete(1).unwrap();
    e.answer(true).unwrap();
    assert_eq!(desk.rows("select id, asks_about from sessions"), [[Value::Integer(2), Value::Null]]);
    assert_eq!(desk.rows("select distinct session from runs"), [[Value::Integer(2)]]);
}

#[test]
fn delete_removes_everything_below() {
    let desk = played_live();
    let mut e = desk.engine();
    assert!(matches!(e.delete(1), Err(EngineError::Running)), "the running session cannot be deleted");
    assert_eq!(desk.count("runs"), 6);
    e.end_session(END).unwrap();
    e.delete(1).unwrap();
    assert_eq!(["sessions", "runs", "visits", "pickups", "costs"].map(|t| desk.count(t)), [0; 5]);
}

#[test]
fn reset_starts_from_nothing_and_keeps_a_copy() {
    let desk = played_live();
    let mut e = desk.engine();
    let before = desk.dump();
    e.reset(END).unwrap();
    assert_eq!(["runs", "visits", "pickups", "costs"].map(|t| desk.count(t)), [0; 4]);
    assert_eq!(desk.rows("select id, started, ended from sessions"), [[Value::Integer(2), Value::Integer(END), Value::Null]]);
    let copy = desk.0.path().join(format!("history-before-reset-{END}.db"));
    fs::rename(copy, desk.0.path().join("history.db.copy")).unwrap();
    let kept = Connection::open(desk.0.path().join("history.db.copy")).unwrap();
    assert_eq!(kept.query_row("select count(*) from runs", [], |r| r.get::<_, i64>(0)).unwrap(), 6);
    assert!(before.contains("Headhunter"));

    // What was read before stays read, also after another start of the program, and new loot counts.
    drop(e);
    let mut e = desk.engine();
    e.poll().unwrap();
    assert_eq!(desk.count("runs"), 0);
    e.end_session(END + 1).unwrap();
    assert_eq!(desk.count("sessions"), 0, "nothing happened in it");
    e.reset(END + 2).unwrap();
    assert!(!desk.0.path().join(format!("history-before-reset-{}.db", END + 2)).exists(), "there was nothing to copy");
}

#[test]
fn reset_inside_a_map_goes_on_with_that_map() {
    let desk = Desk::new();
    let mut e = desk.engine();
    let enter = format!(
        "{{\"v\":1,\"e\":\"enter\",\"t\":{START},\"character\":\"Ash\",\"league\":\"Standard\",\"area\":\"MapWorldsDunes\",\"seed\":200}}\n"
    );
    desk.write(DAY1, &enter);
    e.poll().unwrap();
    e.reset(START + 5_000).unwrap();
    assert_eq!(desk.rows("select name, started from runs"), [[Value::Text("Dunes".into()), Value::Integer(START + 5_000)]]);
}

#[test]
fn rename_trims_and_blank_goes_back_to_the_date() {
    let desk = played_live();
    let mut e = desk.engine();
    e.rename(1, "  Strand farming ").unwrap();
    assert_eq!(desk.rows("select name from sessions"), [[Value::Text("Strand farming".into())]]);
    e.rename(1, "   ").unwrap();
    assert_eq!(desk.rows("select name from sessions"), [[Value::Null]]);
}

#[test]
fn start_and_end_by_hand() {
    let desk = Desk::new();
    let mut e = desk.engine();
    e.start_session(START).unwrap();
    assert_eq!(desk.count("sessions"), 1);
    e.end_session(START + 1000).unwrap();
    assert_eq!(desk.count("sessions"), 0, "a session without maps is not kept");
}

#[test]
fn loot_already_written_is_counted_before_the_session_ends() {
    let desk = Desk::new();
    let mut e = desk.engine();
    desk.write(DAY1, EVENING);
    e.end_session(END).unwrap();
    assert_eq!(desk.count("pickups"), 9);
    assert_eq!(desk.rows("select ended from sessions"), [[Value::Integer(END)]]);
}

#[test]
fn a_history_of_a_newer_version_is_refused() {
    let desk = played_live();
    desk.db().execute_batch("pragma user_version = 99").unwrap();
    let dir = desk.0.path();
    let data = GameData::open(&dir.join("client.db")).unwrap();
    let opened = Engine::open(&dir.join("history.db"), &dir.join("events"), Prices::new(dir.join("rates.json")), data);
    assert!(matches!(opened, Err(EngineError::Newer)));
}

/// What version 0.1 wrote stays readable, with every value as it was.
#[test]
fn a_history_of_version_1_is_kept() {
    let desk = played_live();
    let before = desk.rows("select id, run, t, base, name, count, rarity, chaos, divine from pickups order by id");
    desk.db().execute_batch(&[TO_3, TO_1].join("")).unwrap();
    let mut e = desk.engine();
    e.poll().unwrap();
    assert_eq!(desk.rows("select id, run, t, base, name, count, rarity, chaos, divine from pickups order by id"), before);
    assert_eq!(desk.rows("select distinct priced from pickups"), [[Value::Null]]);
    let copy = Connection::open(desk.0.path().join("history-v1.db")).unwrap();
    assert_eq!(copy.query_row("select count(*) from pickups", [], |r| r.get::<_, i64>(0)).unwrap(), 9);
    assert_eq!(copy.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), 1);
    drop(e);
    desk.engine(); // and opens again
}

#[test]
fn a_history_of_version_2_is_kept() {
    let desk = played_live();
    let before = desk.rows("select id, name, completed from runs order by id");
    desk.db()
        .execute_batch(&[TO_3, "drop table costs; alter table runs drop column opened; pragma user_version = 2"].join(""))
        .unwrap();
    desk.engine().poll().unwrap();
    assert_eq!(desk.rows("select id, name, completed from runs order by id"), before);
    assert_eq!((desk.rows("select distinct opened from runs"), desk.count("costs")), (vec![vec![Value::Null]], 0));
    assert!(desk.0.path().join("history-v2.db").exists());
}

#[test]
fn a_history_of_version_3_is_kept() {
    let desk = played_live();
    let before = desk.rows("select id, name, opened from runs order by id");
    desk.db().execute_batch(TO_3).unwrap();
    desk.engine().poll().unwrap();
    assert_eq!(desk.rows("select id, name, opened from runs order by id"), before);
    assert_eq!(desk.rows("select distinct gold, kills_rare from runs"), [[Value::Null, Value::Null]]);
    assert!(desk.0.path().join("history-v3.db").exists());
}

#[test]
fn a_history_of_version_4_is_kept() {
    let desk = played_live();
    let before = desk.rows("select id, run, t, base, name, count, chaos from pickups order by id");
    desk.db().execute_batch(TO_4).unwrap();
    desk.engine().poll().unwrap();
    assert_eq!(desk.rows("select id, run, t, base, name, count, chaos from pickups order by id"), before);
    assert_eq!(desk.rows("select distinct taken from pickups"), [[Value::Integer(0)]]);
    assert!(desk.0.path().join("history-v4.db").exists());
}

#[test]
fn what_a_map_cost_is_stored_with_its_price() {
    let desk = played_live();
    let (text, real) = (|t: &str| Value::Text(t.into()), Value::Real);
    assert_eq!(
        desk.rows("select run, name, count, rolling, chaos, priced from costs order by id"),
        [
            [Value::Integer(2), text("Map (Tier 16)"), Value::Integer(1), Value::Integer(0), Value::Null, Value::Null],
            [Value::Integer(2), text("Exalted Orb"), Value::Integer(2), Value::Integer(0), real(12.5), text("market")],
            [Value::Integer(2), text("Orb of Alchemy"), Value::Integer(1), Value::Integer(1), Value::Null, Value::Null],
            [Value::Integer(2), text("Chaos Orb"), Value::Integer(2), Value::Integer(1), real(1.0), text("market")],
        ]
    );
    assert_eq!(desk.rows("select id from runs where opened is not null"), [[Value::Integer(2)]]);
}

#[test]
fn a_broken_copy_of_version_1_is_replaced() {
    let desk = played_live();
    desk.db().execute_batch(&[TO_3, TO_1].join("")).unwrap();
    let copy = desk.0.path().join("history-v1.db");
    fs::write(&copy, "half a file").unwrap();
    desk.engine();
    let db = Connection::open(copy).unwrap();
    assert_eq!(db.query_row("select count(*) from pickups", [], |r| r.get::<_, i64>(0)).unwrap(), 9);
    assert!(!fs::read_dir(desk.0.path()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().ends_with(".tmp")));
}

#[test]
fn two_starts_at_once_bring_the_history_up_to_date_once() {
    for _ in 0..10 {
        let desk = played_live();
        desk.db().execute_batch(&[TO_3, TO_1].join("")).unwrap();
        // The second one finds the version changed between its look and its turn.
        let path = desk.0.path().join("history.db");
        let opened = std::thread::scope(|s| {
            let both =
                [s.spawn(|| crate::store::Store::open(&path).map(drop)), s.spawn(|| crate::store::Store::open(&path).map(drop))];
            both.map(|t| t.join().unwrap())
        });
        assert!(opened.iter().all(Result::is_ok), "{opened:?}");
    }
}

#[test]
fn a_price_is_stored_with_how_sure_it_is() {
    let desk = played_live();
    let priced = |name: &str| desk.rows(&format!("select distinct priced from pickups where name = '{name}'"));
    assert_eq!(priced("Divine Orb"), [[Value::Text("market".into())]]);
    assert_eq!(priced("Headhunter"), [[Value::Null]]);
}

#[test]
fn another_localexile_folder_does_not_count_old_events_twice() {
    let desk = played_live();
    let before = desk.dump();
    let other = desk.0.path().join("moved");
    fs::create_dir(&other).unwrap();
    // Another install: its file of the same day is shorter, and partly from before the last event seen.
    let lines: Vec<&str> = EVENING.split_inclusive('\n').collect();
    fs::write(other.join(DAY1), lines[..20].concat()).unwrap();
    let open = |events: &Path| {
        let dir = desk.0.path();
        let data = GameData::open(&dir.join("client.db")).unwrap();
        Engine::open(&dir.join("history.db"), events, Prices::new(dir.join("rates.json")), data).unwrap()
    };
    let mut e = open(&other);
    e.poll().unwrap();
    assert_eq!(desk.dump(), before);
    let t = END;
    let more = format!(
        "{{\"v\":1,\"e\":\"enter\",\"t\":{t},\"character\":\"Ash\",\"league\":\"Standard\",\"area\":\"MapWorldsDunes\",\"seed\":200}}\n"
    );
    fs::OpenOptions::new().append(true).open(other.join(DAY1)).unwrap().write_all(more.as_bytes()).unwrap();
    e.poll().unwrap();
    assert_eq!(desk.count("runs"), 7, "new events count");
    drop(e);
    open(&desk.0.path().join("events")).poll().unwrap();
    assert_eq!(desk.count("runs"), 7, "back in the first folder nothing is new");
}

#[test]
fn a_unique_without_a_price_gets_one_later() {
    let desk = Desk::new();
    let head = |e: &str, t: i64| {
        format!(r#"{{"v":1,"e":"{e}","t":{},"character":"A","league":"S","area":"MapWorldsDunes","seed":1"#, START + t)
    };
    let found = |t, word: &str, name: &str, rarity: &str| {
        format!(
            r#"{},"base":"B{t}","name":"{name}","word":{word},"count":1,"rarity":"{rarity}","itemLevel":83,"identified":false,"prices":"current"}}"#,
            head("pickup", t)
        )
    };
    desk.write(
        DAY1,
        &format!(
            "{},\"level\":83}}\n{}\n{}\n{}\n",
            head("enter", 0),
            found(1, "3900067093", "Leather Belt", "unique"),
            found(2, "null", "Leather Belt", "unique"),
            found(3, "null", "Leather Belt", "rare"),
        ),
    );
    let mut engine = desk.engine();
    engine.poll().unwrap();
    let rows = || desk.rows("select name, chaos, priced from pickups order by id");
    let none = |name: &str| vec![Value::Text(name.into()), Value::Null, Value::Null];
    assert_eq!(rows(), [none("Headhunter"), none("Leather Belt"), none("Leather Belt")], "named though not identified");

    let mut market = crate::market::Market::default();
    let site = |url: &str| {
        let hit = url.ends_with("league=Allflame&type=UniqueAccessory");
        let page = if hit { r#"{"lines":[{"name":"Headhunter","chaosValue":50,"listingCount":99}]}"# } else { r#"{"lines":[]}"# };
        Ok::<_, ()>(page.into())
    };
    market.renew(&["Allflame".into()], START, site).unwrap();
    market.write(&desk.0.path().join("market.json")).unwrap();
    engine.prices();
    assert_eq!(engine.poll().unwrap().len(), 1, "the windows are told");
    let priced = vec![Value::Text("Headhunter".into()), Value::Real(50.0), Value::Text("older".into())];
    assert_eq!(rows(), [priced, none("Leather Belt"), none("Leather Belt")]);
    assert!(engine.poll().unwrap().is_empty());
}

#[test]
fn todays_prices_are_of_the_league_last_played_in() {
    let desk = played_live();
    let was = desk.engine().known_prices().today();
    let last = EVENING.lines().rfind(|l| l.contains("\"e\":\"pickup\"")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(last).unwrap();
    assert_eq!((was, line["prices"].as_str()), (PriceTable::Current, Some("current")));
    line["t"] = END.into();
    line["prices"] = "standard".into();
    desk.write(DAY1, &format!("{line}\n"));
    let mut e = desk.engine();
    e.poll().unwrap();
    assert_eq!(e.known_prices().today(), PriceTable::Standard);
    drop(e);
    let mut e = desk.engine();
    assert_eq!(e.known_prices().today(), PriceTable::Standard, "after a restart, too");
    e.choose_prices(Whose::Current);
    assert_eq!(e.prices().source().unwrap().0, "Allflame");
}

#[test]
fn a_map_is_removed_with_all_that_is_in_it() {
    let desk = played_live();
    let mut e = desk.engine();
    let of = |table: &str, run: i64| desk.rows(&format!("select id from {table} where run = {run}")).len();
    let (loot, all) = (of("pickups", 1), desk.count("pickups"));
    assert!(loot > 0);
    e.remove_map(1).unwrap();
    assert_eq!(desk.count("runs"), 5);
    assert_eq!(["visits", "pickups", "costs"].map(|t| of(t, 1)), [0; 3]);
    assert_eq!(desk.count("pickups"), all - loot as i64, "nothing of the other maps");
    e.remove_map(1).unwrap();
    assert_eq!(desk.count("runs"), 5, "a second click does nothing");
}

#[test]
fn a_map_is_removed_from_a_saved_session_but_never_its_only_one() {
    let desk = played_live();
    let mut e = desk.engine();
    e.end_session(END).unwrap();
    for run in 1..6 {
        e.remove_map(run).unwrap();
    }
    assert!(matches!(e.remove_map(6), Err(EngineError::OnlyMap)));
    assert_eq!(["sessions", "runs"].map(|t| desk.count(t)), [1, 1]);
}

#[test]
fn the_open_map_is_removed_and_stays_out_after_a_restart() {
    let desk = Desk::new();
    let line = |s: i64, what: &str, area: &str, seed: u32| {
        let t = START + s * 1000;
        desk.write(DAY1, &format!("{{\"v\":1,\"e\":\"{what}\",\"t\":{t},\"character\":\"Ash\",\"league\":\"Standard\",\"area\":\"{area}\",\"seed\":{seed}}}\n"));
    };
    line(0, "enter", "MapWorldsDunes", 200);
    let mut e = desk.engine();
    e.poll().unwrap();
    e.remove_map(1).unwrap();
    drop(e);
    let mut e = desk.engine();
    line(10, "alive", "MapWorldsDunes", 200);
    e.poll().unwrap();
    assert_eq!(["sessions", "runs", "visits"].map(|t| desk.count(t)), [1, 0, 0], "the session goes on without it");
    line(20, "enter", "MapWorldsDunes", 201);
    e.poll().unwrap();
    assert_eq!(desk.count("runs"), 0, "entered from inside, it is part of the removed one");
    e.end_session(START + 30_000).unwrap();
    assert_eq!(desk.count("sessions"), 0, "nothing is left in it");
}
