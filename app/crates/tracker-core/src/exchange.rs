//! Prices of the Currency Exchange, from what GGG publishes for every hour: who traded what for how much. Here are the reading
//! of those answers, the folder they are kept in and the prices made of them; the program around this does the asking.

use crate::prices::{DIVINE_ORB, Rate, RatesFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

const SITE: &str = "https://web.poecdn.com/api/currency-exchange";
const CHAOS_ORB: &str = "Metadata/Items/Currency/CurrencyRerollRare";
const STANDARD: &str = "Standard";
const HOUR: i64 = 3600;
/// A week: what is seldom traded, above all in Standard, has a price only over many hours.
const KEPT: i64 = 168;
/// The first prices are made from this many hours, before the rest of the week is there.
const DAY: i64 = 24;
/// Below this many Chaos Orbs traded there is no price, only somebody's try.
const THIN: f64 = 5.0;
/// This share of the week's trade in one day makes that day's price the market's; less is a stray trade.
const LIVELY: f64 = 0.05;
/// An hour that is refused is asked for again until it is this old.
const PATIENCE: i64 = 6;

/// One hour's trade of an item for Chaos or Divine Orbs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Trade {
    item: String,
    in_divines: bool,
    count: f64,
    paid: f64,
}

/// By league.
type Trades = HashMap<String, Vec<Trade>>;

/// Brings the folder up to the last week, newest hour first, and writes the prices to `out`. `get` brings the answer to an
/// address, `None` when the site has none. True once the newest hour is there; what came before a failure is kept and used.
pub fn renew(
    dir: &Path,
    out: &Path,
    now_ms: i64,
    mut get: impl FnMut(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<bool, String> {
    let disk = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(dir).map_err(disk)?;
    let newest = (now_ms / 1000 / HOUR - 1) * HOUR;
    let oldest = newest - (KEPT - 1) * HOUR;
    let (mut new, mut refused) = (0, Vec::new());
    let mut asking = || -> Result<(), String> {
        for hour in (0..KEPT).map(|n| newest - n * HOUR) {
            let file = file_of(dir, hour);
            if file.is_file() {
                continue;
            }
            let trades = match get(&format!("{SITE}/{hour}"))? {
                Some(answer) => match read(&answer, hour)? {
                    Some(trades) => trades,
                    None => continue, // not published yet
                },
                None => {
                    refused.push(hour);
                    if new == 0 && refused.len() as i64 > PATIENCE {
                        return Err("the site has no answers at the moment".into());
                    }
                    continue;
                }
            };
            write(&file, &trades).map_err(disk)?;
            new += 1;
            if new == DAY {
                write(out, &prices(&held(dir, oldest))).map_err(disk)?;
            }
        }
        Ok(())
    };
    let asked = asking();
    if new > 0 {
        // The site answers, so what it refuses of the older hours is gone for good.
        for hour in refused.into_iter().filter(|h| *h < newest - PATIENCE * HOUR) {
            write(&file_of(dir, hour), &Trades::new()).map_err(disk)?;
        }
    }
    if new > 0 || !out.exists() {
        let hours = held(dir, oldest);
        if hours.values().any(|t| !t.is_empty()) {
            write(out, &prices(&hours)).map_err(disk)?;
        }
    }
    asked?;
    Ok(file_of(dir, newest).is_file())
}

fn file_of(dir: &Path, hour: i64) -> PathBuf {
    dir.join(format!("{hour}.json"))
}

/// Whole or not at all.
fn write(file: &Path, what: &impl Serialize) -> std::io::Result<()> {
    let draft = file.with_extension("tmp");
    std::fs::write(&draft, serde_json::to_vec(what)?)?;
    std::fs::rename(draft, file)
}

/// The hours in the folder; older ones are removed from it.
fn held(dir: &Path, oldest: i64) -> BTreeMap<i64, Trades> {
    let mut hours = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let named = path.extension().is_some_and(|e| e == "json").then(|| path.file_stem()?.to_str()?.parse::<i64>().ok());
        let Some(hour) = named.flatten() else { continue };
        if hour < oldest {
            let _ = std::fs::remove_file(&path);
        } else if let Some(trades) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
            hours.insert(hour, trades);
        }
    }
    hours
}

/// What was traded for Chaos and Divine Orbs in the leagues prices can come from. `None`: that hour is not over for the site yet.
fn read(answer: &[u8], hour: i64) -> Result<Option<Trades>, String> {
    #[derive(Deserialize)]
    struct Hour {
        next_change_id: i64,
        markets: Vec<Market>,
    }
    #[derive(Deserialize)]
    struct Market {
        league: String,
        market_pair: (String, String),
        volume_traded: HashMap<String, f64>,
    }
    let page: Hour = serde_json::from_slice(answer).map_err(|_| "its answer was not understood".to_string())?;
    if page.next_change_id != hour + HOUR {
        return Ok(None);
    }
    let mut out = Trades::new();
    for m in page.markets {
        // Private leagues carry their number: "Name (PL123)".
        if ["(PL", "Hardcore", "HC ", "Ruthless"].iter().any(|kind| m.league.contains(kind)) {
            continue;
        }
        let (a, b) = (m.market_pair.0, m.market_pair.1);
        let traded = |item: &str| m.volume_traded.get(item).copied().filter(|n| *n > 0.0);
        let (Some(of_a), Some(of_b)) = (traded(&a), traded(&b)) else { continue };
        let league = out.entry(m.league).or_default();
        for (item, count, hub, paid) in [(&a, of_a, &b, of_b), (&b, of_b, &a, of_a)] {
            if item != CHAOS_ORB && (hub == CHAOS_ORB || hub == DIVINE_ORB) {
                league.push(Trade { item: item.clone(), in_divines: hub == DIVINE_ORB, count, paid });
            }
        }
    }
    Ok(Some(out))
}

/// The file of prices: Standard and every league something is traded in now, with the busiest as the current one.
fn prices(hours: &BTreeMap<i64, Trades>) -> RatesFile {
    let newest = hours.keys().next_back().copied().unwrap_or(0);
    let current = busiest(hours, newest - DAY * HOUR).or_else(|| busiest(hours, i64::MIN)).unwrap_or_else(|| STANDARD.into());
    let mut names = BTreeSet::from([STANDARD, current.as_str()]);
    names.extend(hours.range(newest - DAY * HOUR + 1..).flat_map(|(_, t)| t.keys().map(String::as_str)));
    let leagues = names.into_iter().map(|l| (l.to_string(), league(hours, l, newest)));
    let leagues = leagues.filter(|(name, prices)| name == STANDARD || !prices.is_empty()).collect();
    RatesFile { source_hour: newest, current, leagues }
}

fn busiest(hours: &BTreeMap<i64, Trades>, after: i64) -> Option<String> {
    let mut trades: HashMap<&str, usize> = HashMap::new();
    for (name, of) in hours.iter().filter(|(h, _)| **h > after).flat_map(|(_, t)| t).filter(|(name, _)| *name != STANDARD) {
        *trades.entry(name).or_default() += of.len();
    }
    trades.into_iter().max_by_key(|&(name, n)| (n, name)).map(|(name, _)| name.into())
}

fn league(hours: &BTreeMap<i64, Trades>, name: &str, newest: i64) -> HashMap<String, Rate> {
    let day = |upto: i64| worth(hours, name, upto - DAY * HOUR, upto);
    let week = worth(hours, name, i64::MIN, newest);
    let lively = |item: &str, volume: f64| week.get(item).is_some_and(|(_, all)| volume >= all * LIVELY);
    let today = day(newest);
    let mut out: HashMap<String, Rate> = week
        .iter()
        .map(|(item, &(chaos, _))| {
            let now = today.get(item).filter(|(_, volume)| lively(item, *volume));
            let rate = Rate { chaos: now.map_or(chaos, |(c, _)| *c), rough: now.is_none(), history: Vec::new() };
            (item.to_string(), rate)
        })
        .collect();
    for &hour in hours.keys() {
        for (item, (chaos, volume)) in day(hour) {
            if lively(item, volume)
                && let Some(rate) = out.get_mut(item)
            {
                rate.history.push((hour / HOUR, short(chaos)));
            }
        }
    }
    out
}

/// Four digits are enough and keep the file small.
fn short(chaos: f64) -> f64 {
    let scale = 10f64.powi(3 - chaos.log10().floor() as i32);
    (chaos * scale).round() / scale
}

/// (one item's price, what was paid for all of them) in Chaos Orbs, from the trades after one hour up to another.
fn worth<'a>(hours: &'a BTreeMap<i64, Trades>, league: &str, after: i64, upto: i64) -> HashMap<&'a str, (f64, f64)> {
    let mut items: HashMap<&str, Vec<&Trade>> = HashMap::new();
    for t in hours.iter().filter(|(h, _)| **h > after && **h <= upto).filter_map(|(_, t)| t.get(league)).flatten() {
        items.entry(&t.item).or_default().push(t);
    }
    let divine = items.get(DIVINE_ORB).and_then(|t| middle(t.iter().map(|t| (t.paid / t.count, t.count)).collect()));
    items
        .into_iter()
        .filter_map(|(item, trades)| {
            // Dear things are paid in Divine Orbs, and their few trades for Chaos Orbs can be far off, so both count together.
            let paid: Vec<(f64, f64)> =
                trades.iter().filter_map(|t| Some((if t.in_divines { t.paid * divine? } else { t.paid }, t.count))).collect();
            let volume = paid.iter().map(|(chaos, _)| chaos).sum::<f64>();
            let price = middle(paid.iter().map(|(chaos, count)| (chaos / count, *count)).collect())?;
            (volume >= THIN && price > 0.0).then_some((item, (price, volume)))
        })
        .collect()
}

/// The price of the middle item sold. An average would follow the dearest trades, which is what a mistake or a scam looks like.
fn middle(mut trades: Vec<(f64, f64)>) -> Option<f64> {
    trades.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = trades.iter().map(|(_, count)| count).sum::<f64>() / 2.0;
    let mut passed = 0.0;
    trades.into_iter().find_map(|(price, count)| {
        passed += count;
        (passed >= half).then_some(price)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXALT: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
    const SCARAB: &str = "Metadata/Items/Scarabs/ScarabMapsNew1";
    const NOW: i64 = 500_000 * HOUR + 600;
    const NEWEST: i64 = 499_999 * HOUR;

    /// (league, item, count, hub, paid)
    type Sale = (&'static str, &'static str, f64, &'static str, f64);

    fn answer(hour: i64, sales: &[Sale]) -> Vec<u8> {
        let markets: Vec<_> = sales
            .iter()
            .map(|(league, a, n, b, m)| {
                serde_json::json!({"league": league, "market_id": format!("{a}|{b}"), "market_pair": [a, b], "volume_traded": {*a: n, *b: m}})
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({"next_change_id": hour + HOUR, "markets": markets})).unwrap()
    }

    fn asked(url: &str) -> i64 {
        url.rsplit('/').next().unwrap().parse().unwrap()
    }

    struct Folder(tempfile::TempDir);

    impl Folder {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }
        fn renew(&self, now: i64, get: impl FnMut(&str) -> Result<Option<Vec<u8>>, String>) -> Result<bool, String> {
            renew(&self.0.path().join("rates"), &self.out(), now * 1000, get)
        }
        fn out(&self) -> PathBuf {
            self.0.path().join("exchange.json")
        }
        fn rates(&self) -> RatesFile {
            serde_json::from_slice(&std::fs::read(self.out()).unwrap()).unwrap()
        }
    }

    const USUAL: [Sale; 5] = [
        ("Covens", DIVINE_ORB, 10.0, CHAOS_ORB, 2400.0),
        ("Covens", EXALT, 100.0, CHAOS_ORB, 1200.0),
        ("Covens", CHAOS_ORB, 300.0, SCARAB, 30.0),
        (STANDARD, DIVINE_ORB, 5.0, CHAOS_ORB, 4000.0),
        ("Simps (PL88615)", EXALT, 1.0, CHAOS_ORB, 9999.0),
    ];

    #[test]
    fn makes_prices_for_standard_and_the_busiest_league() {
        let f = Folder::new();
        assert!(f.renew(NOW, |url| Ok(Some(answer(asked(url), &USUAL)))).unwrap());
        let r = f.rates();
        assert_eq!((r.current.as_str(), r.source_hour, r.leagues.len()), ("Covens", NEWEST, 2));
        assert_eq!(
            (r.leagues["Covens"][EXALT].chaos, r.leagues["Covens"][SCARAB].chaos),
            (12.0, 10.0),
            "either side of the pair"
        );
        assert_eq!((r.leagues["Covens"][DIVINE_ORB].chaos, r.leagues[STANDARD][DIVINE_ORB].chaos), (240.0, 800.0));
        assert_eq!(r.leagues["Covens"][EXALT].history.last(), Some(&(NEWEST / HOUR, 12.0)));
        assert!(!r.leagues["Covens"][EXALT].rough);
        assert!(!r.leagues[STANDARD].contains_key(EXALT));
    }

    #[test]
    fn each_hour_is_asked_for_once_newest_first() {
        let f = Folder::new();
        let mut hours = Vec::new();
        f.renew(NOW, |url| {
            hours.push(asked(url));
            Ok(Some(answer(asked(url), &USUAL)))
        })
        .unwrap();
        assert_eq!((hours.len() as i64, hours[0], hours[1]), (KEPT, NEWEST, NEWEST - HOUR));
        let mut later = Vec::new();
        f.renew(NOW + HOUR, |url| {
            later.push(asked(url));
            Ok(Some(answer(asked(url), &USUAL)))
        })
        .unwrap();
        assert_eq!(later, [NEWEST + HOUR]);
        assert_eq!(std::fs::read_dir(f.0.path().join("rates")).unwrap().count() as i64, KEPT, "the oldest is gone");
    }

    #[test]
    fn what_came_before_a_failure_is_used_and_the_rest_asked_for_later() {
        let f = Folder::new();
        let mut left = 3;
        let failed = f.renew(NOW, |url| {
            left -= 1;
            if left < 0 { Err("no network".into()) } else { Ok(Some(answer(asked(url), &USUAL))) }
        });
        assert_eq!(failed, Err("no network".into()));
        assert_eq!(f.rates().leagues["Covens"][EXALT].chaos, 12.0);
        let mut again = 0;
        f.renew(NOW, |url| {
            again += 1;
            Ok(Some(answer(asked(url), &USUAL)))
        })
        .unwrap();
        assert_eq!(again, KEPT - 3);
    }

    #[test]
    fn nothing_at_all_makes_no_file() {
        let f = Folder::new();
        assert!(f.renew(NOW, |_| Err("no network".into())).is_err());
        assert!(!f.out().exists());
        let mut asked = 0;
        assert!(
            f.renew(NOW, |_| {
                asked += 1;
                Ok(None)
            })
            .is_err()
        );
        assert_eq!((asked, f.out().exists()), (PATIENCE + 1, false), "it does not go on asking");
        assert!(f.renew(NOW, |_| Ok(Some(b"<html>".to_vec()))).is_err());
    }

    #[test]
    fn an_hour_not_published_yet_is_asked_for_again() {
        let f = Folder::new();
        let early = |url: &str| {
            let hour = asked(url);
            Ok(Some(answer(if hour == NEWEST { hour - HOUR } else { hour }, &USUAL)))
        };
        assert!(!f.renew(NOW, early).unwrap(), "the newest is not there");
        assert_eq!(f.rates().source_hour, NEWEST - HOUR);
        let mut hours = Vec::new();
        assert!(
            f.renew(NOW, |url| {
                hours.push(asked(url));
                Ok(Some(answer(asked(url), &USUAL)))
            })
            .unwrap()
        );
        assert_eq!(hours, [NEWEST]);
    }

    #[test]
    fn an_old_hour_the_site_refuses_is_left_alone() {
        let f = Folder::new();
        let gone = NEWEST - 50 * HOUR;
        f.renew(NOW, |url| Ok((asked(url) != gone).then(|| answer(asked(url), &USUAL)))).unwrap();
        assert!(f.renew(NOW, |url| panic!("asked for {url}")).unwrap());
    }

    #[test]
    fn a_seldom_traded_item_has_its_price_of_the_week_as_an_estimate() {
        let f = Folder::new();
        f.renew(NOW, |url| {
            let hour = asked(url);
            let mut sales = USUAL.to_vec();
            if hour == NEWEST - 100 * HOUR {
                sales.push((STANDARD, SCARAB, 2.0, DIVINE_ORB, 1.0));
            }
            Ok(Some(answer(hour, &sales)))
        })
        .unwrap();
        let rate = &f.rates().leagues[STANDARD][SCARAB];
        assert_eq!((rate.chaos, rate.rough), (400.0, true));
    }

    #[test]
    fn today_counts_when_enough_is_traded_and_a_scam_does_not() {
        let f = Folder::new();
        f.renew(NOW, |url| {
            let hour = asked(url);
            let price = if hour > NEWEST - DAY * HOUR { 20.0 } else { 12.0 };
            let mut sales = vec![("Covens", EXALT, 100.0, CHAOS_ORB, 100.0 * price)];
            if hour == NEWEST {
                sales.push(("Covens", EXALT, 1.0, CHAOS_ORB, 90_000.0));
            }
            Ok(Some(answer(hour, &sales)))
        })
        .unwrap();
        assert_eq!(f.rates().leagues["Covens"][EXALT].chaos, 20.0);
    }

    #[test]
    fn a_new_league_is_the_current_one_on_its_first_day() {
        let f = Folder::new();
        f.renew(NOW, |url| {
            let hour = asked(url);
            let league = if hour > NEWEST - DAY * HOUR { "Next" } else { "Covens" };
            Ok(Some(answer(hour, &[(league, EXALT, 100.0, CHAOS_ORB, 1200.0), (STANDARD, EXALT, 9.0, CHAOS_ORB, 90.0)])))
        })
        .unwrap();
        let r = f.rates();
        assert_eq!((r.current.as_str(), r.leagues.contains_key("Covens")), ("Next", false), "what is over cannot be chosen");
    }

    #[test]
    fn every_league_that_runs_can_be_chosen() {
        let f = Folder::new();
        let sales = [
            &USUAL[..],
            &[
                ("Event", EXALT, 10.0, CHAOS_ORB, 70.0),
                ("Hardcore Covens", EXALT, 9.0, CHAOS_ORB, 90.0),
                ("HC Ruthless Covens", EXALT, 9.0, CHAOS_ORB, 90.0),
            ],
        ]
        .concat();
        f.renew(NOW, |url| Ok(Some(answer(asked(url), &sales)))).unwrap();
        let r = f.rates();
        let mut names: Vec<&str> = r.leagues.keys().map(String::as_str).collect();
        names.sort();
        assert_eq!((names, r.leagues["Event"][EXALT].chaos), (vec!["Covens", "Event", STANDARD], 7.0));
    }
}
