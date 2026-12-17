//! What lies in the player's stash and what it is worth now. The mod writes one `stash-*.json` per account and league;
//! `fixtures/stash.json` is the agreed format.

use crate::events::{PriceTable, Rarity};
use crate::gamedata::{Category, GameData};
use crate::prices::{Prices, What};
use crate::views::Worth;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Deserialize)]
struct File {
    v: u32,
    /// When it was read in the game, UTC milliseconds.
    t: i64,
    league: String,
    prices: PriceTable,
    tabs: Vec<Tab>,
}

#[derive(Deserialize)]
struct Tab {
    index: u32,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    folder: Option<String>,
    colour: String,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    base: String,
    name: String,
    word: Option<u32>,
    count: u64,
    rarity: Rarity,
    #[serde(default)]
    foulborn: bool,
}

/// One account's stash in one league.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StashView {
    pub id: String,
    pub league: String,
    pub t: i64,
    pub divine: Option<f64>,
    pub tabs: Vec<StashTab>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StashTab {
    pub index: u32,
    pub name: String,
    pub kind: String,
    pub folder: Option<String>,
    /// RRGGBB
    pub colour: String,
    pub rows: Vec<StashRow>,
}

/// One kind of item in a tab.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StashRow {
    pub base: String,
    pub name: String,
    pub icon: Option<String>,
    pub category: Category,
    pub rarity: Rarity,
    pub count: u64,
    /// For one of them.
    pub unit: Option<f64>,
    /// For all of them.
    pub chaos: Option<f64>,
    pub worth: Worth,
}

fn files(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("stash-") && n.ends_with(".json")))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect()
}

/// Tells one look into the stash from the next; `None` while there was none.
pub fn written(dir: &Path) -> Option<i64> {
    let newest = files(dir).into_iter().map(|(_, at)| at).max()?;
    newest.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_millis() as i64)
}

/// Every stash, the last one looked into first. A file this version does not understand is left out.
pub fn stashes(dir: &Path, data: &GameData, prices: &Prices, now: i64) -> Vec<StashView> {
    let mut out: Vec<StashView> = files(dir).into_iter().filter_map(|(path, _)| read(&path, data, prices, now)).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.t));
    out
}

fn read(path: &Path, data: &GameData, prices: &Prices, now: i64) -> Option<StashView> {
    let file: File = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if file.v != 1 {
        return None;
    }
    let row = |i: Item| {
        let name = data.item_name(i.word, i.foulborn).unwrap_or(i.name);
        let what = What { base: &i.base, name: &name, unique: i.rarity == Rarity::Unique };
        let price = prices.price(what, file.prices, now);
        StashRow {
            icon: data.icon(&i.base, &name, i.rarity).map(Into::into),
            category: data.category(&i.base, i.rarity),
            worth: Worth::of(price.map(|p| p.priced), data.traded(&i.base)),
            unit: price.map(|p| p.chaos),
            chaos: price.map(|p| p.chaos * i.count as f64),
            name,
            base: i.base,
            rarity: i.rarity,
            count: i.count,
        }
    };
    let tab = |t: Tab| {
        let mut rows: Vec<StashRow> = t.items.into_iter().map(row).collect();
        rows.sort_by(|a, b| b.chaos.unwrap_or(-1.0).total_cmp(&a.chaos.unwrap_or(-1.0)).then(a.name.cmp(&b.name)));
        StashTab { index: t.index, name: t.name, kind: t.kind, folder: t.folder, colour: t.colour, rows }
    };
    Some(StashView {
        id: path.file_stem()?.to_str()?.trim_start_matches("stash-").into(),
        league: file.league,
        t: file.t,
        divine: prices.divine(file.prices, now),
        tabs: file.tabs.into_iter().map(tab).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTRACT: &str = include_str!("../../../../fixtures/stash.json");
    const NOW: i64 = 1_797_469_200_000;

    fn look(files: &[(&str, &str)]) -> Vec<StashView> {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let db = dir.path().join("client.db");
        crate::gamedata::fixture::write(&db);
        let mut prices = Prices::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/rates.json").into());
        prices.refresh();
        stashes(dir.path(), &GameData::open(&db).unwrap(), &prices, NOW)
    }

    #[test]
    fn prices_every_tab_of_the_contract_file() {
        let all = look(&[("stash-1234abcd.json", CONTRACT)]);
        let s = &all[0];
        assert_eq!((s.id.as_str(), s.league.as_str(), s.t, s.tabs.len()), ("1234abcd", "Standard", NOW, 3));
        let divine = &s.tabs[0].rows[0];
        assert_eq!((divine.name.as_str(), divine.count, divine.worth), ("Divine Orb", 7, Worth::Market));
        assert_eq!(divine.unit, s.divine);
        assert_eq!(divine.chaos, divine.unit.map(|c| c * 7.0));
        assert!(s.tabs[2].rows.is_empty(), "an empty tab is still a tab");
        assert_eq!(s.tabs[1].folder.as_deref(), Some("Sell"));
    }

    #[test]
    fn what_has_no_price_says_so_and_a_unique_has_its_own_name() {
        let all = look(&[("stash-a.json", CONTRACT)]);
        let belt = all[0].tabs[1].rows.iter().find(|r| r.rarity == Rarity::Unique).unwrap();
        assert_eq!((belt.name.as_str(), belt.chaos, belt.unit, belt.worth), ("Headhunter", None, None, Worth::Untraded));
        assert!(all[0].tabs[1].rows.iter().all(|r| r.chaos.is_some() == matches!(r.worth, Worth::Market | Worth::Older)));
    }

    #[test]
    fn the_last_one_looked_into_comes_first_and_broken_files_are_left_out() {
        let older = CONTRACT.replace("1797469200000", "1797469100000").replace("\"Standard\"", "\"Keepers\"");
        let newer = CONTRACT.replace("{\"v\":1", "{\"v\":2");
        let all = look(&[
            ("stash-a.json", &older),
            ("stash-b.json", CONTRACT),
            ("stash-c.json", "{\"v\":1,"),
            ("stash-d.json", &newer),
            ("stash-b.json.tmp", CONTRACT),
        ]);
        assert_eq!(all.iter().map(|s| s.league.as_str()).collect::<Vec<_>>(), ["Standard", "Keepers"]);
    }

    #[test]
    fn nothing_written_yet() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(written(dir.path()), None);
        assert_eq!(written(&dir.path().join("missing")), None);
        std::fs::write(dir.path().join("stash-a.json"), CONTRACT).unwrap();
        assert!(written(dir.path()).is_some());
    }
}
