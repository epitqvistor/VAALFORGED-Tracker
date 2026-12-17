//! The Currency Exchange's prices, from the file the Live Economy mod keeps up to date.

use crate::events::PriceTable;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

const CHAOS_ORB: &str = "Metadata/Items/Currency/CurrencyRerollRare";
pub const DIVINE_ORB: &str = "Metadata/Items/Currency/CurrencyModValues";
const HOUR: i64 = 3_600_000;
/// The file is renewed every hour; prices that were not are no longer the market's.
const STALE: i64 = 3 * HOUR;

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

/// How sure a price is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Priced {
    /// The price of that very hour.
    Market,
    /// The nearest hour with a known price.
    Older,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    /// For one item.
    pub chaos: f64,
    pub priced: Priced,
}

/// Where every price comes from. Another source would be asked in `price`, after or before the exchange.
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

    /// One item's price at `t` (UTC milliseconds). `None`: there is none, and none is made up.
    pub fn price(&self, base: &str, table: PriceTable, t: i64) -> Option<Price> {
        let file = self.rates.as_ref()?;
        let league = match table {
            PriceTable::Standard => "Standard",
            PriceTable::Current => &file.current,
        };
        let rates = file.leagues.get(league)?;
        if base == CHAOS_ORB {
            return Some(Price { chaos: 1.0, priced: Priced::Market });
        }
        let rate = rates.get(base)?;
        let written = file.source_hour * 1000;
        if t >= written {
            let priced = if t - written <= STALE { Priced::Market } else { Priced::Older };
            return Some(Price { chaos: rate.chaos, priced });
        }
        let hour = t / HOUR;
        let known = rate.history.iter().rev().find(|(h, _)| *h <= hour).or(rate.history.first());
        Some(match known {
            Some(&(h, chaos)) if h == hour => Price { chaos, priced: Priced::Market },
            Some(&(_, chaos)) => Price { chaos, priced: Priced::Older },
            None => Price { chaos: rate.chaos, priced: Priced::Older },
        })
    }

    /// One item's price in Chaos Orbs.
    pub fn chaos(&self, base: &str, table: PriceTable, t: i64) -> Option<f64> {
        self.price(base, table, t).map(|p| p.chaos)
    }

    /// The current league and the hour (UTC milliseconds) its prices are from.
    pub fn source(&self) -> Option<(&str, i64)> {
        self.rates.as_ref().map(|f| (f.current.as_str(), f.source_hour * 1000))
    }

    /// An item's known prices in the current league, (UTC milliseconds, chaos), oldest first.
    pub fn trend(&self, base: &str) -> Vec<(i64, f64)> {
        let Some(file) = &self.rates else { return Vec::new() };
        let Some(rate) = file.leagues.get(&file.current).and_then(|l| l.get(base)) else { return Vec::new() };
        let now = file.source_hour * 1000;
        let before = rate.history.iter().map(|&(h, chaos)| (h * HOUR, chaos)).filter(|&(t, _)| t < now);
        before.chain([(now, rate.chaos)]).collect()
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
    fn a_price_tells_whether_it_is_of_that_hour() {
        let p = fixture();
        let priced = |t| p.price(DIVINE_ORB, Current, t).unwrap().priced;
        assert_eq!(priced(NOW + HOUR), Priced::Market);
        assert_eq!(priced(NOW - 1), Priced::Market);
        assert_eq!(priced(NOW - 2 * HOUR), Priced::Older, "a gap takes the hour before");
        assert_eq!(priced(NOW - 99 * HOUR), Priced::Older);
        assert_eq!(priced(NOW + 9 * HOUR), Priced::Older, "the file was not renewed for hours");
        assert_eq!(p.price(ROLL, Current, NOW + 9 * HOUR), Some(Price { chaos: 1.0, priced: Priced::Market }));
        assert_eq!(p.price(EXALT, Current, NOW - 5 * HOUR).unwrap().priced, Priced::Older, "no history at all");
    }

    #[test]
    fn the_last_hours_of_a_price() {
        let p = fixture();
        assert_eq!(p.source(), Some(("Allflame", NOW)));
        let trend = p.trend(DIVINE_ORB);
        assert_eq!(trend.last(), Some(&(NOW, 368.4)), "now");
        assert!(trend.len() > 1 && trend.is_sorted_by_key(|(t, _)| *t));
        assert!(p.trend("nothing").is_empty());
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
        // Both writes can fall into one tick of the disk's clock, which the hours between real ones never do.
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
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
