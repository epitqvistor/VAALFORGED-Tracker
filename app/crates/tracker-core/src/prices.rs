//! The Currency Exchange's prices, from the file the Live Economy mod keeps up to date.

use crate::events::PriceTable;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

const CHAOS_ORB: &str = "Metadata/Items/Currency/CurrencyRerollRare";
const DIVINE_ORB: &str = "Metadata/Items/Currency/CurrencyModValues";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RatesFile {
    /// The hour `chaos` is from, in unix seconds.
    source_hour: i64,
    /// The name of the current league's table.
    current: String,
    leagues: HashMap<String, HashMap<String, Rate>>,
}

#[derive(Deserialize)]
struct Rate {
    chaos: f64,
    /// (unix hour, price), oldest first.
    #[serde(default)]
    history: Vec<(i64, f64)>,
}

pub struct Prices {
    file: PathBuf,
    read_at: Option<SystemTime>,
    rates: Option<RatesFile>,
}

impl Prices {
    pub fn new(file: PathBuf) -> Self {
        Self { file, read_at: None, rates: None }
    }

    /// Reads the file again when it was written since; true when there are new prices. A missing or half-written file
    /// leaves the last good prices in place.
    pub fn refresh(&mut self) -> bool {
        let Ok(written) = std::fs::metadata(&self.file).and_then(|m| m.modified()) else { return false };
        if self.read_at == Some(written) {
            return false;
        }
        let Some(rates) = std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()) else { return false };
        (self.rates, self.read_at) = (Some(rates), Some(written));
        true
    }

    pub fn available(&self) -> bool {
        self.rates.is_some()
    }

    /// One item's price in Chaos Orbs at `t` (UTC milliseconds).
    pub fn chaos(&self, base: &str, table: PriceTable, t: i64) -> Option<f64> {
        let file = self.rates.as_ref()?;
        let league = match table {
            PriceTable::Standard => "Standard",
            PriceTable::Current => &file.current,
        };
        let rates = file.leagues.get(league)?;
        if base == CHAOS_ORB {
            return Some(1.0);
        }
        let rate = rates.get(base)?;
        if t >= file.source_hour * 1000 {
            return Some(rate.chaos);
        }
        let hour = t / 3_600_000;
        let before = rate.history.iter().rev().find(|(h, _)| *h <= hour);
        Some(before.or(rate.history.first()).map_or(rate.chaos, |(_, price)| *price))
    }

    /// A Divine Orb's price in Chaos Orbs.
    pub fn divine(&self, table: PriceTable, t: i64) -> Option<f64> {
        self.chaos(DIVINE_ORB, table, t).filter(|&d| d > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PriceTable::{Current, Standard};

    const NOW: i64 = 1_797_469_200_000; // the file's sourceHour
    const HOUR: i64 = 3_600_000;
    const ROLL: &str = "Metadata/Items/Currency/CurrencyRerollRare";
    const EXALT: &str = "Metadata/Items/Currency/CurrencyAddModToRare";

    fn fixture() -> Prices {
        let mut p = Prices::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/rates.json").into());
        assert!(p.refresh());
        p
    }

    #[test]
    fn current_means_the_league_named_in_the_file() {
        assert_eq!(fixture().divine(Current, NOW), Some(368.4));
        assert_eq!(fixture().chaos(EXALT, Current, NOW), Some(12.5));
    }

    #[test]
    fn standard_means_standard() {
        assert_eq!(fixture().divine(Standard, NOW), Some(200.0));
        assert_eq!(fixture().chaos(EXALT, Standard, NOW), None);
    }

    #[test]
    fn pickup_now_uses_chaos() {
        assert_eq!(fixture().divine(Current, NOW + 5 * HOUR), Some(368.4));
    }

    #[test]
    fn older_pickup_uses_the_history_of_its_hour() {
        let p = fixture();
        assert_eq!(p.divine(Current, NOW - 1), Some(366.0));
        assert_eq!(p.divine(Current, NOW - 2 * HOUR), Some(350.0), "a gap takes the hour before");
        assert_eq!(p.divine(Current, NOW - 3 * HOUR), Some(350.0));
        assert_eq!(p.divine(Current, NOW - 99 * HOUR), Some(350.0), "older than the history");
    }

    #[test]
    fn item_without_history_uses_chaos() {
        assert_eq!(fixture().chaos(EXALT, Current, NOW - 5 * HOUR), Some(12.5));
    }

    #[test]
    fn chaos_orb_is_1_even_if_absent() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rates.json");
        std::fs::write(&file, r#"{"sourceHour":0,"current":"X","leagues":{"X":{}}}"#).unwrap();
        let mut p = Prices::new(file);
        assert!(p.refresh());
        assert_eq!(p.chaos(ROLL, Current, NOW), Some(1.0));
        assert_eq!(p.chaos(ROLL, Standard, NOW), None, "no such table at all");
    }

    #[test]
    fn unknown_item_is_none() {
        assert_eq!(fixture().chaos("Metadata/Items/Rings/Ring1", Current, NOW), None);
    }

    #[test]
    fn broken_file_keeps_the_last_good_prices() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rates.json");
        let good = include_str!("../../../../fixtures/rates.json");
        std::fs::write(&file, good).unwrap();
        let mut p = Prices::new(file.clone());
        assert!(p.refresh());
        assert!(!p.refresh(), "unchanged");

        std::fs::write(&file, &good[..good.len() / 2]).unwrap();
        assert!(!p.refresh());
        assert_eq!(p.divine(Current, NOW), Some(368.4));

        std::fs::remove_file(&file).unwrap();
        assert!(!p.refresh());
        assert!(p.available());

        std::fs::write(&file, good.replace("368.4", "400.5")).unwrap();
        assert!(p.refresh());
        assert_eq!(p.divine(Current, NOW), Some(400.5));
    }

    #[test]
    fn missing_file_is_not_available() {
        let mut p = Prices::new("Z:/nowhere/rates.json".into());
        assert!(!p.refresh());
        assert!(!p.available());
        assert_eq!(p.chaos(ROLL, Current, NOW), None);
    }
}
