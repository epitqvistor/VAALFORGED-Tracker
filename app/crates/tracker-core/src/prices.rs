//! What items are worth: the Currency Exchange's prices, from the file the Live Economy mod or LE.trade keeps up to date, and for what
//! the exchange does not trade the offers in `market`.

use crate::events::PriceTable;
use crate::market::{Listing, Market, Quote};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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

/// What tells an item from others of another price.
#[derive(Clone, Copy, Debug)]
pub struct What<'a> {
    pub base: &'a str,
    /// A unique's own name, else the base's.
    pub name: &'a str,
    pub unique: bool,
}

/// Where every price comes from.
pub struct Prices {
    file: PathBuf,
    read_at: Option<SystemTime>,
    rates: Option<RatesFile>,
    market_file: Option<PathBuf>,
    market_read_at: Option<SystemTime>,
    market: Market,
    /// Somebody plays in a league whose prices are those of Standard.
    standard: Cell<bool>,
}

fn changed(file: &Path, read_at: Option<SystemTime>) -> Option<SystemTime> {
    let written = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    (read_at != Some(written)).then_some(written)
}

impl Prices {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            read_at: None,
            rates: None,
            market_file: None,
            market_read_at: None,
            market: Market::default(),
            standard: Cell::new(false),
        }
    }

    /// Looks into this file for what the exchange does not trade.
    pub fn with_market(self, file: PathBuf) -> Self {
        Self { market_file: Some(file), ..self }
    }

    /// The leagues whose offers are needed.
    pub fn leagues(&self) -> Vec<String> {
        let current = self.rates.as_ref().map(|r| r.current.clone());
        let standard = self.standard.get().then(|| "Standard".to_string());
        current.into_iter().chain(standard).collect()
    }

    /// Reads the file again when it was written since; true when there are new prices. A missing or half-written file
    /// leaves the last good prices in place.
    pub fn refresh(&mut self) -> bool {
        let market = self.refresh_market();
        self.refresh_rates() || market
    }

    fn refresh_market(&mut self) -> bool {
        let Some(file) = &self.market_file else { return false };
        let Some(written) = changed(file, self.market_read_at) else { return false };
        let Some(market) = Market::read(file) else { return false };
        (self.market, self.market_read_at) = (market, Some(written));
        true
    }

    fn refresh_rates(&mut self) -> bool {
        let Some(written) = changed(&self.file, self.read_at) else { return false };
        let Some(rates) = std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()) else { return false };
        (self.rates, self.read_at) = (Some(rates), Some(written));
        true
    }

    pub fn available(&self) -> bool {
        self.rates.is_some()
    }

    /// One item's price at `t` (UTC milliseconds). `None`: there is none, and none is made up.
    pub fn price(&self, what: What, table: PriceTable, t: i64) -> Option<Price> {
        if table == PriceTable::Standard {
            self.standard.set(true);
        }
        // The exchange trades no uniques, though some share a base with what it does trade.
        let traded = if what.unique { None } else { self.exchange(what.base, table, t) };
        traded.or_else(|| self.offer(what, table, t))
    }

    fn offer(&self, what: What, table: PriceTable, t: i64) -> Option<Price> {
        let file = self.rates.as_ref()?;
        let league = match table {
            PriceTable::Standard => "Standard",
            PriceTable::Current => &file.current,
        };
        let found = |l: &Listing| l.find(what.name, what.unique);
        // Dear things are paid in Divine Orbs, which cost another number of Chaos Orbs at another time.
        let chaos = |q: Quote| match self.divine(table, t) {
            Some(divine) if q.divine >= 1.0 => q.divine * divine,
            _ => q.chaos,
        };
        if let Some((l, q)) = self.market.leagues.get(league).and_then(|l| Some((l, found(l)?))) {
            let near = (t - l.t).abs() <= STALE && !q.rough;
            return Some(Price { chaos: chaos(q), priced: if near { Priced::Market } else { Priced::Older } });
        }
        found(&self.market.last).map(|q| Price { chaos: chaos(q), priced: Priced::Older })
    }

    /// When the offers of the current league were asked for, if there are any.
    pub fn offers_from(&self) -> Option<i64> {
        let l = self.market.leagues.get(&self.rates.as_ref()?.current)?;
        (!l.uniques.is_empty()).then_some(l.t)
    }

    fn exchange(&self, base: &str, table: PriceTable, t: i64) -> Option<Price> {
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

    /// One item's exchange price in Chaos Orbs.
    pub fn chaos(&self, base: &str, table: PriceTable, t: i64) -> Option<f64> {
        self.exchange(base, table, t).map(|p| p.chaos)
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
        let priced = |t| p.exchange(DIVINE_ORB, Current, t).unwrap().priced;
        assert_eq!(priced(NOW + HOUR), Priced::Market);
        assert_eq!(priced(NOW - 1), Priced::Market);
        assert_eq!(priced(NOW - 2 * HOUR), Priced::Older, "a gap takes the hour before");
        assert_eq!(priced(NOW - 99 * HOUR), Priced::Older);
        assert_eq!(priced(NOW + 9 * HOUR), Priced::Older, "the file was not renewed for hours");
        assert_eq!(p.exchange(ROLL, Current, NOW + 9 * HOUR), Some(Price { chaos: 1.0, priced: Priced::Market }));
        assert_eq!(p.exchange(EXALT, Current, NOW - 5 * HOUR).unwrap().priced, Priced::Older, "no history at all");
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

    const CAP: &str = "Metadata/Items/Armours/Helmets/HelmetDex1";

    fn with_offers() -> (tempfile::TempDir, Prices) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("market.json");
        let mut market = Market::default();
        market.renew(&["Allflame".into()], NOW, crate::market::tests::site(&mut Vec::new())).unwrap();
        market.write(&file).unwrap();
        let mut p = fixture().with_market(file);
        assert!(p.refresh());
        assert!(!p.refresh(), "read once");
        (dir, p)
    }

    #[test]
    fn a_unique_is_priced_by_its_name() {
        let (_dir, p) = with_offers();
        let unique = |name| p.price(What { base: CAP, name, unique: true }, Current, NOW);
        assert_eq!(unique("Goldrim"), Some(Price { chaos: 3.0, priced: Priced::Market }));
        assert_eq!(unique("Foulborn Goldrim").unwrap().chaos, 70.0);
        assert_eq!(unique("Leather Cap"), None, "not known which it is");
        assert_eq!(p.price(What { base: CAP, name: "Goldrim", unique: false }, Current, NOW), None);
        assert_eq!(p.offers_from(), Some(NOW));
    }

    #[test]
    fn a_dear_unique_costs_divine_orbs() {
        let (_dir, p) = with_offers();
        let price = p.price(What { base: CAP, name: "Mageblood", unique: true }, Current, NOW).unwrap();
        assert!((price.chaos - 1800.0 * 368.4).abs() < 0.01, "{price:?}");
        assert_eq!(price.priced, Priced::Older, "its versions differ");
    }

    #[test]
    fn an_offer_from_another_time_is_an_estimate() {
        let (_dir, p) = with_offers();
        let at = |t| p.price(What { base: CAP, name: "Goldrim", unique: true }, Current, t).unwrap().priced;
        assert_eq!((at(NOW - 2 * HOUR), at(NOW - 9 * HOUR)), (Priced::Market, Priced::Older));
    }

    #[test]
    fn what_is_gone_from_the_game_has_its_last_price() {
        let (_dir, p) = with_offers();
        let orb =
            What { base: "Metadata/Items/Currency/CurrencyAfflictionOrbBreach", name: "Obscured Delirium Orb", unique: false };
        assert_eq!(p.price(orb, Current, NOW), Some(Price { chaos: 16.67, priced: Priced::Older }));
    }

    #[test]
    fn the_exchange_comes_before_the_offers() {
        let (_dir, p) = with_offers();
        assert_eq!(p.price(What { base: EXALT, name: "Goldrim", unique: false }, Current, NOW).unwrap().chaos, 12.5);
    }

    #[test]
    fn standard_is_asked_for_once_somebody_plays_there() {
        let (_dir, p) = with_offers();
        assert_eq!(p.leagues(), ["Allflame"]);
        p.price(What { base: CAP, name: "Goldrim", unique: true }, Standard, NOW);
        assert_eq!(p.leagues(), ["Allflame", "Standard"]);
    }
}
