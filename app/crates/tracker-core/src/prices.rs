//! What items are worth: the Currency Exchange's prices, from the file `exchange` makes or else the one a price mod (Live
//! Economy, LE.trade) keeps in LocalExile, and for what the exchange does not trade the offers in `market`.

use crate::events::PriceTable;
use crate::market::{Listing, Market, Quote};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const CHAOS_ORB: &str = "Metadata/Items/Currency/CurrencyRerollRare";
pub const DIVINE_ORB: &str = "Metadata/Items/Currency/CurrencyModValues";
const STANDARD: &str = "Standard";
const HOUR: i64 = 3_600_000;
/// The file is renewed every hour; prices that were not are no longer the market's.
const STALE: i64 = 3 * HOUR;
/// The program's own prices come first, until they are this much older than a price mod's.
const OUTDATED: i64 = 24 * HOUR;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RatesFile {
    /// The hour `chaos` is from, in unix seconds.
    pub source_hour: i64,
    /// The name of the current league's table.
    pub current: String,
    pub leagues: HashMap<String, HashMap<String, Rate>>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Rate {
    pub chaos: f64,
    /// Too little was traded of late: this is the price of a longer time.
    #[serde(default)]
    pub rough: bool,
    /// (unix hour, price), oldest first. 0 is a price mod's word for none.
    #[serde(default)]
    pub history: Vec<(i64, f64)>,
}

/// Whose prices the player wants.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Whose {
    /// Those of the league the character plays in.
    #[default]
    Auto,
    /// Those of the league that runs now, whatever its name.
    Current,
    /// Those of the league with this name, and once it is over those of the current one.
    League(String),
}

impl From<String> for Whose {
    fn from(name: String) -> Self {
        match name.as_str() {
            "auto" | "" => Self::Auto,
            "current" => Self::Current,
            _ => Self::League(name),
        }
    }
}

impl From<Whose> for String {
    fn from(whose: Whose) -> Self {
        match whose {
            Whose::Auto => "auto".into(),
            Whose::Current => "current".into(),
            Whose::League(name) => name,
        }
    }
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
    /// The price mod's.
    theirs: Source,
    /// The program's own.
    own: Option<Source>,
    whose: Whose,
    /// The prices of the league last played in.
    played: PriceTable,
    market_file: Option<PathBuf>,
    market_read_at: Option<SystemTime>,
    market: Market,
    /// Somebody plays in a league whose prices are those of Standard.
    standard: Cell<bool>,
}

struct Source {
    file: PathBuf,
    read_at: Option<SystemTime>,
    rates: Option<RatesFile>,
}

impl Source {
    fn new(file: PathBuf) -> Self {
        Self { file, read_at: None, rates: None }
    }

    fn refresh(&mut self) -> bool {
        let Some(written) = changed(&self.file, self.read_at) else { return false };
        let Some(rates) = std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok()) else { return false };
        (self.rates, self.read_at) = (Some(rates), Some(written));
        true
    }
}

fn changed(file: &Path, read_at: Option<SystemTime>) -> Option<SystemTime> {
    let written = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    (read_at != Some(written)).then_some(written)
}

impl Prices {
    pub fn new(file: PathBuf) -> Self {
        Self {
            theirs: Source::new(file),
            own: None,
            whose: Whose::Auto,
            played: PriceTable::Current,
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

    /// Takes prices from this file of the program's own before a price mod's.
    pub fn with_own(self, file: PathBuf) -> Self {
        Self { own: Some(Source::new(file)), ..self }
    }

    pub fn choose(&mut self, whose: Whose) {
        self.whose = whose;
    }

    pub fn played(&mut self, table: PriceTable) {
        self.played = table;
    }

    /// Whose prices count where no character says it: in totals and lists.
    pub fn today(&self) -> PriceTable {
        self.played
    }

    fn rates(&self) -> Option<&RatesFile> {
        let theirs = self.theirs.rates.as_ref();
        let own = self.own.as_ref().and_then(|s| s.rates.as_ref());
        own.filter(|own| theirs.is_none_or(|t| (t.source_hour - own.source_hour) * 1000 < OUTDATED)).or(theirs)
    }

    /// The league whose prices count for a character, as the player wants it.
    fn league(&self, table: PriceTable) -> Option<&str> {
        let file = self.rates()?;
        Some(match &self.whose {
            Whose::Auto if table == PriceTable::Standard => STANDARD,
            Whose::League(name) if file.leagues.contains_key(name) => name,
            _ => &file.current,
        })
    }

    /// The leagues the player can choose from: the current one, then the others by name.
    pub fn choices(&self) -> Vec<String> {
        let Some(file) = self.rates() else { return Vec::new() };
        let mut out: Vec<String> = file.leagues.keys().cloned().collect();
        out.sort_by_key(|l| (*l != file.current, l.clone()));
        out
    }

    /// The leagues whose offers are needed.
    pub fn leagues(&self) -> Vec<String> {
        let mut out: Vec<String> = self.league(PriceTable::Current).map(Into::into).into_iter().collect();
        let standard = self.played == PriceTable::Standard || self.standard.get();
        if let Some(league) = self.league(PriceTable::Standard).filter(|l| standard && !out.iter().any(|o| o == l)) {
            out.push(league.into());
        }
        out
    }

    /// Reads the file again when it was written since; true when there are new prices. A missing or half-written file
    /// leaves the last good prices in place.
    pub fn refresh(&mut self) -> bool {
        let market = self.refresh_market();
        let theirs = self.theirs.refresh();
        self.own.as_mut().is_some_and(Source::refresh) || theirs || market
    }

    fn refresh_market(&mut self) -> bool {
        let Some(file) = &self.market_file else { return false };
        let Some(written) = changed(file, self.market_read_at) else { return false };
        let Some(market) = Market::read(file) else { return false };
        (self.market, self.market_read_at) = (market, Some(written));
        true
    }

    pub fn available(&self) -> bool {
        self.rates().is_some()
    }

    /// One item's price at `t` (UTC milliseconds). `None`: there is none, and none is made up.
    pub fn price(&self, what: What, table: PriceTable, t: i64) -> Option<Price> {
        if table == PriceTable::Standard {
            self.standard.set(true);
        }
        let league = self.league(table)?;
        // The exchange trades no uniques, though some share a base with what it does trade.
        let traded = if what.unique { None } else { self.exchange(what.base, league, t) };
        traded.or_else(|| self.offer(what, league, t))
    }

    fn offer(&self, what: What, league: &str, t: i64) -> Option<Price> {
        let current = self.rates()?.current.as_str();
        let found = |l: &Listing| l.find(what.name, what.unique);
        // Dear things are paid in Divine Orbs, which cost another number of Chaos Orbs at another time.
        let chaos = |q: Quote| match self.divine_of(league, t) {
            Some(divine) if q.divine >= 1.0 => q.divine * divine,
            _ => q.chaos,
        };
        if let Some((l, q)) = self.market.leagues.get(league).and_then(|l| Some((l, found(l)?))) {
            let near = (t - l.t).abs() <= STALE && !q.rough;
            return Some(Price { chaos: chaos(q), priced: if near { Priced::Market } else { Priced::Older } });
        }
        if league != current
            && !what.unique
            && let Some(there) = self.exchange(what.base, current, t)
        {
            // Seldom traded there: what it costs in the current league, dear things by their worth in Divine Orbs.
            let divine = self.divine_of(current, t).map_or(0.0, |d| there.chaos / d);
            return Some(Price { chaos: chaos(Quote { chaos: there.chaos, divine, rough: true }), priced: Priced::Older });
        }
        found(&self.market.last).map(|q| Price { chaos: chaos(q), priced: Priced::Older })
    }

    /// When the offers of today's league were asked for, if there are any.
    pub fn offers_from(&self) -> Option<i64> {
        let l = self.market.leagues.get(self.league(self.today())?)?;
        (!l.uniques.is_empty()).then_some(l.t)
    }

    fn exchange(&self, base: &str, league: &str, t: i64) -> Option<Price> {
        let file = self.rates()?;
        let rates = file.leagues.get(league)?;
        if base == CHAOS_ORB {
            return Some(Price { chaos: 1.0, priced: Priced::Market });
        }
        let rate = rates.get(base)?;
        let written = file.source_hour * 1000;
        if t >= written {
            let priced = if t - written <= STALE && !rate.rough { Priced::Market } else { Priced::Older };
            return Some(Price { chaos: rate.chaos, priced });
        }
        let hour = t / HOUR;
        let known = {
            let mut known = rate.history.iter().filter(|(_, chaos)| *chaos > 0.0);
            let first = known.clone().next();
            known.rfind(|(h, _)| *h <= hour).or(first)
        };
        Some(match known {
            Some(&(h, chaos)) if h == hour => Price { chaos, priced: Priced::Market },
            Some(&(_, chaos)) => Price { chaos, priced: Priced::Older },
            None => Price { chaos: rate.chaos, priced: Priced::Older },
        })
    }

    /// One item's exchange price in Chaos Orbs.
    pub fn chaos(&self, base: &str, table: PriceTable, t: i64) -> Option<f64> {
        self.exchange(base, self.league(table)?, t).map(|p| p.chaos)
    }

    /// Today's league and the hour (UTC milliseconds) its prices are from.
    pub fn source(&self) -> Option<(&str, i64)> {
        Some((self.league(self.today())?, self.rates()?.source_hour * 1000))
    }

    /// An item's known prices in today's league, (UTC milliseconds, chaos), oldest first.
    pub fn trend(&self, base: &str) -> Vec<(i64, f64)> {
        let (Some(file), Some(league)) = (self.rates(), self.league(self.today())) else { return Vec::new() };
        let Some(rate) = file.leagues.get(league).and_then(|l| l.get(base)) else { return Vec::new() };
        let now = file.source_hour * 1000;
        let before = rate.history.iter().map(|&(h, chaos)| (h * HOUR, chaos)).filter(|&(t, chaos)| t < now && chaos > 0.0);
        before.chain([(now, rate.chaos)]).collect()
    }

    /// A Divine Orb's price in Chaos Orbs.
    pub fn divine(&self, table: PriceTable, t: i64) -> Option<f64> {
        self.divine_of(self.league(table)?, t)
    }

    fn divine_of(&self, league: &str, t: i64) -> Option<f64> {
        self.exchange(DIVINE_ORB, league, t).map(|p| p.chaos).filter(|&d| d > 0.0)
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
        let priced = |t| p.exchange(DIVINE_ORB, "Allflame", t).unwrap().priced;
        assert_eq!(priced(NOW + HOUR), Priced::Market);
        assert_eq!(priced(NOW - 1), Priced::Market);
        assert_eq!(priced(NOW - 2 * HOUR), Priced::Older, "a gap takes the hour before");
        assert_eq!(priced(NOW - 99 * HOUR), Priced::Older);
        assert_eq!(priced(NOW + 9 * HOUR), Priced::Older, "the file was not renewed for hours");
        assert_eq!(p.exchange(ROLL, "Allflame", NOW + 9 * HOUR), Some(Price { chaos: 1.0, priced: Priced::Market }));
        assert_eq!(p.exchange(EXALT, "Allflame", NOW - 5 * HOUR).unwrap().priced, Priced::Older, "no history at all");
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

    fn file(dir: &Path, name: &str, hour: i64, league: &str, divine: f64) -> PathBuf {
        let orb = |chaos: f64| serde_json::json!({ DIVINE_ORB: { "chaos": chaos } });
        let mut current = orb(divine);
        current[EXALT] = serde_json::json!({ "chaos": 12.0 });
        current["mirror"] =
            serde_json::json!({ "chaos": divine * 100.0, "history": [[hour / HOUR - 2, 7.0], [hour / HOUR - 1, 0.0]] });
        let rates = serde_json::json!({ "sourceHour": hour / 1000, "current": league, "leagues": { league: current, "Standard": orb(800.0) } });
        let file = dir.join(name);
        std::fs::write(&file, rates.to_string()).unwrap();
        file
    }

    #[test]
    fn its_own_prices_come_before_a_mods_until_they_are_a_day_older() {
        let dir = tempfile::tempdir().unwrap();
        let both = |own_hour| {
            let theirs = file(dir.path(), "theirs.json", NOW, "Allflame", 368.0);
            let mut p = Prices::new(theirs).with_own(file(dir.path(), "own.json", own_hour, "Covens", 240.0));
            assert!(p.refresh());
            p
        };
        assert_eq!(both(NOW - 5 * HOUR).source(), Some(("Covens", NOW - 5 * HOUR)));
        assert_eq!(both(NOW - 30 * HOUR).source(), Some(("Allflame", NOW)));
        let mut alone = Prices::new("Z:/nowhere".into()).with_own(dir.path().join("own.json"));
        assert!(alone.refresh() && alone.available(), "no price mod is needed");
        let mut without = Prices::new(dir.path().join("theirs.json")).with_own("Z:/nowhere".into());
        assert!(without.refresh());
        assert_eq!(without.divine(Current, NOW), Some(368.0), "and one still helps where GGG cannot be reached");
    }

    #[test]
    fn the_player_chooses_whose_prices_count() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Prices::new(file(dir.path(), "r.json", NOW, "Covens", 240.0));
        p.refresh();
        assert_eq!((p.divine(Current, NOW), p.divine(Standard, NOW), p.today()), (Some(240.0), Some(800.0), Current));
        p.played(Standard);
        assert_eq!((p.today(), p.source().unwrap().0), (Standard, "Standard"), "the league last played in");
        p.choose(Whose::Current);
        assert_eq!((p.divine(Standard, NOW), p.leagues()), (Some(240.0), vec!["Covens".to_string()]));
        p.choose(Whose::League("Standard".into()));
        assert_eq!((p.divine(Current, NOW), p.leagues()), (Some(800.0), vec!["Standard".to_string()]));
    }

    #[test]
    fn a_league_is_chosen_by_name_until_it_is_over() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Prices::new(file(dir.path(), "r.json", NOW, "Next", 100.0));
        p.refresh();
        assert_eq!(p.choices(), ["Next", "Standard"]);
        p.choose(Whose::League("Covens".into()));
        assert_eq!((p.source().unwrap().0, p.divine(Standard, NOW)), ("Next", Some(100.0)));
        for whose in [Whose::Auto, Whose::Current, Whose::League("Covens".into())] {
            let text = serde_json::to_string(&whose).unwrap();
            assert_eq!(serde_json::from_str::<Whose>(&text).unwrap(), whose, "{text}");
        }
    }

    #[test]
    fn what_standard_does_not_trade_is_estimated_from_the_league() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Prices::new(file(dir.path(), "r.json", NOW, "Covens", 240.0));
        p.refresh();
        let price = |base| p.price(What { base, name: "x", unique: false }, Standard, NOW);
        assert_eq!(price(EXALT), Some(Price { chaos: 12.0, priced: Priced::Older }));
        assert_eq!(price("mirror"), Some(Price { chaos: 80_000.0, priced: Priced::Older }), "a hundred Divine Orbs there, too");
        assert_eq!(p.price(What { base: EXALT, name: "x", unique: true }, Standard, NOW), None);
    }

    #[test]
    fn an_hour_without_a_price_takes_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Prices::new(file(dir.path(), "r.json", NOW, "Covens", 240.0));
        p.refresh();
        assert_eq!(p.exchange("mirror", "Covens", NOW - 1), Some(Price { chaos: 7.0, priced: Priced::Older }));
    }
}
