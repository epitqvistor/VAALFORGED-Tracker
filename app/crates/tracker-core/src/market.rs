//! Prices of what the Currency Exchange does not trade, above all uniques: what poe.ninja makes of the players' offers.
//! Here are the file they are kept in and the reading of its answers; the program around this does the asking.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const SITE: &str = "https://poe.ninja/poe1/api";
const HOUR: i64 = 3_600_000;
/// The site renews its prices about once an hour; this is often enough for loot.
const RENEW: i64 = 3 * HOUR;
/// Leagues that are over change no more.
const RENEW_LAST: i64 = 7 * 24 * HOUR;
/// Fewer offers than this say little, and so few say nothing: one player may ask any price.
const FEW: u32 = 5;
const TOO_FEW: u32 = 3;

const UNIQUES: [&str; 8] = [
    "UniqueWeapon",
    "UniqueArmour",
    "UniqueAccessory",
    "UniqueFlask",
    "UniqueJewel",
    "UniqueMap",
    "UniqueTincture",
    "UniqueRelic",
];
const GEMS: &str = "SkillGem";
const ITEMS: [&str; 7] = ["Map", "BlightedMap", "BlightRavagedMap", "Invitation", "Vial", "Wombgift", GEMS];
/// Where items that the game no longer drops had their last price, newest first.
const PAST: [&str; 3] = ["Mirage", "Keepers", "Mercenaries"];
const PAST_ITEMS: [&str; 14] = [
    "Currency",
    "Fragment",
    "DeliriumOrb",
    "DivinationCard",
    "Scarab",
    "Essence",
    "Fossil",
    "Resonator",
    "Oil",
    "Artifact",
    "Tattoo",
    "Omen",
    "Runegraft",
    "AllflameEmber",
];

/// One item's price as it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub chaos: f64,
    pub divine: f64,
    /// Few offers, or versions of it at other prices.
    #[serde(default)]
    pub rough: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    /// When it was asked, UTC milliseconds.
    pub t: i64,
    /// The league whose offers these are. Empty: kept by a version that did not say.
    #[serde(default)]
    pub from: String,
    /// By the unique's own name.
    pub uniques: HashMap<String, Quote>,
    pub items: HashMap<String, Quote>,
}

impl Listing {
    pub fn find(&self, name: &str, unique: bool) -> Option<Quote> {
        let table = if unique { &self.uniques } else { &self.items };
        table.get(key(name).as_str()).copied()
    }

    /// Takes over what it does not have.
    fn fill(&mut self, from: Listing) {
        for (name, quote) in from.uniques {
            self.uniques.entry(name).or_insert(quote);
        }
        for (name, quote) in from.items {
            self.items.entry(name).or_insert(quote);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Market {
    pub leagues: HashMap<String, Listing>,
    /// The last price known from any other league, for what has none in the player's own.
    pub last: Listing,
}

/// The game writes some names with a typographic apostrophe.
fn key(name: &str) -> String {
    name.trim().replace(['\u{2019}', '\u{2018}'], "'")
}

impl Market {
    /// Nothing for a missing file or one this version cannot read: it is asked anew then.
    pub fn read(file: &Path) -> Option<Market> {
        serde_json::from_slice(&std::fs::read(file).ok()?).ok()
    }

    /// Whole or not at all.
    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        let draft = file.with_extension("tmp");
        std::fs::write(&draft, serde_json::to_vec(self)?)?;
        std::fs::rename(draft, file)
    }

    /// Asks for what is too old; true when something new came. `get` brings the answer to an address.
    pub fn renew<E>(&mut self, leagues: &[String], now: i64, mut get: impl FnMut(&str) -> Result<Vec<u8>, E>) -> Result<bool, E> {
        // A clock set back must not keep old prices for good.
        let old = |t: i64, after: i64| !(0..after).contains(&(now - t));
        let due: Vec<&String> =
            leagues.iter().filter(|l| self.leagues.get(*l).is_none_or(|l| old(l.t, RENEW) || l.from.is_empty())).collect();
        let last_due = old(self.last.t, RENEW_LAST);
        if due.is_empty() && !last_due {
            return Ok(false);
        }
        let listed = listed(&get(&format!("{SITE}/data/index-state"))?);
        let newest = listed.first().cloned();
        for league in due {
            // A league the site no longer lists is over, and its offers froze when it ended; the newest one's count.
            let from = match &newest {
                Some(newest) if !listed.iter().any(|l| l.eq_ignore_ascii_case(league)) => newest,
                _ => league,
            };
            let listing = offers(from, now, &mut get)?;
            // A league the site does not know has empty pages; they are not asked again at once either.
            self.leagues.insert(league.clone(), listing);
        }
        if last_due {
            let mut last = Listing { t: now, ..Listing::default() };
            if let Some(newest) = &newest {
                last.fill(offers(newest, now, &mut get)?);
            }
            for league in newest.iter().map(|l| escaped(l)).chain(PAST.map(Into::into)) {
                for kind in PAST_ITEMS {
                    let url = format!("{SITE}/economy/exchange/current/overview?league={league}&type={kind}");
                    last.fill(Listing { items: exchanged(&get(&url)?), ..Listing::default() });
                }
            }
            self.last = last;
        }
        Ok(true)
    }
}

/// As a part of an address.
fn escaped(league: &str) -> String {
    league.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn offers<E>(from: &str, now: i64, get: &mut impl FnMut(&str) -> Result<Vec<u8>, E>) -> Result<Listing, E> {
    let league = escaped(from);
    let mut all = |kinds: &[&str]| {
        let mut found = HashMap::new();
        for kind in kinds {
            let url = format!("{SITE}/economy/stash/current/item/overview?league={league}&type={kind}");
            found.extend(offered(&get(&url)?, *kind == GEMS));
        }
        Ok(found)
    };
    Ok(Listing { t: now, from: from.into(), uniques: all(&UNIQUES)?, items: all(&ITEMS)? })
}

/// The leagues the site follows now, the one players are in first. Empty when the answer cannot be read.
fn listed(answer: &[u8]) -> Vec<String> {
    #[derive(Deserialize)]
    struct Index {
        #[serde(rename = "economyLeagues")]
        leagues: Vec<League>,
    }
    #[derive(Deserialize)]
    struct League {
        name: String,
    }
    serde_json::from_slice::<Index>(answer).map(|i| i.leagues.into_iter().map(|l| l.name).collect()).unwrap_or_default()
}

/// Items from players' offers. Of an item in several versions the most offered one counts: which one lies on the ground the
/// mod does not tell. Five and six links are versions nobody picks up by chance. Gems count as they drop, at level 1.
fn offered(answer: &[u8], gems: bool) -> HashMap<String, Quote> {
    #[derive(Deserialize)]
    struct Page {
        lines: Vec<Line>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Line {
        name: String,
        links: Option<u32>,
        variant: Option<String>,
        chaos_value: Option<f64>,
        divine_value: Option<f64>,
        #[serde(default)]
        listing_count: u32,
    }
    let Ok(page) = serde_json::from_slice::<Page>(answer) else { return HashMap::new() };
    let mut best: HashMap<String, (u32, Quote)> = HashMap::new();
    let common = |l: &Line| l.links.is_none_or(|n| n < 5) && (!gems || matches!(l.variant.as_deref(), Some("1" | "1c")));
    for line in page.lines.into_iter().filter(|l| l.listing_count >= TOO_FEW && common(l)) {
        let Some(chaos) = line.chaos_value.filter(|c| *c > 0.0) else { continue };
        let quote = Quote { chaos, divine: line.divine_value.unwrap_or(0.0), rough: gems || line.listing_count < FEW };
        best.entry(key(&line.name))
            .and_modify(|(offers, known)| {
                let rough = known.rough || quote.rough || (known.chaos / chaos - 1.0).abs() > 0.2;
                if line.listing_count > *offers {
                    (*offers, *known) = (line.listing_count, quote);
                }
                known.rough = rough;
            })
            .or_insert((line.listing_count, quote));
    }
    best.into_iter().map(|(name, (_, quote))| (name, quote)).collect()
}

/// Items from a league's Currency Exchange.
fn exchanged(answer: &[u8]) -> HashMap<String, Quote> {
    #[derive(Deserialize)]
    struct Page {
        core: Core,
        items: Vec<Item>,
        lines: Vec<Line>,
    }
    #[derive(Deserialize)]
    struct Core {
        rates: HashMap<String, f64>,
    }
    #[derive(Deserialize)]
    struct Item {
        id: String,
        name: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Line {
        id: String,
        primary_value: f64,
    }
    let Ok(page) = serde_json::from_slice::<Page>(answer) else { return HashMap::new() };
    let divine = page.core.rates.get("divine").copied().unwrap_or(0.0);
    let names: HashMap<String, String> = page.items.into_iter().map(|i| (i.id, i.name)).collect();
    let priced = page.lines.into_iter().filter(|l| l.primary_value > 0.0);
    priced
        .filter_map(|l| {
            Some((key(names.get(&l.id)?), Quote { chaos: l.primary_value, divine: l.primary_value * divine, rough: true }))
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const T: i64 = 1_797_469_200_000;
    pub const OFFERS: &str = r#"{"lines":[
        {"name":"Goldrim","baseType":"Leather Cap","chaosValue":3.0,"divineValue":0.01,"listingCount":2173},
        {"name":"Mageblood","variant":"4 Flasks","chaosValue":900000,"divineValue":1800,"listingCount":40},
        {"name":"Mageblood","variant":"5 Flasks","chaosValue":1300000,"divineValue":2600,"listingCount":12},
        {"name":"Foulborn Goldrim","chaosValue":70,"divineValue":0.14,"listingCount":30},
        {"name":"Starforge","links":6,"chaosValue":50470,"divineValue":101.5,"listingCount":200},
        {"name":"Starforge","chaosValue":10296,"divineValue":20.7,"listingCount":14},
        {"name":"The Winds of Fate","chaosValue":5642,"divineValue":11.3,"listingCount":3},
        {"name":"Demigod's Beacon","chaosValue":2012010,"divineValue":4000,"listingCount":1},
        {"name":"Worthless","chaosValue":null,"listingCount":9}]}"#;
    pub const PAST_ORBS: &str = r#"{"core":{"rates":{"divine":0.005}},
        "items":[{"id":"obscured-delirium-orb","name":"Obscured Delirium Orb"}],
        "lines":[{"id":"obscured-delirium-orb","primaryValue":16.67},{"id":"nameless","primaryValue":2}]}"#;

    /// Answers as the site does, and notes what was asked.
    pub fn site(asked: &mut Vec<String>) -> impl FnMut(&str) -> Result<Vec<u8>, ()> {
        |url| {
            asked.push(url.into());
            Ok(match url {
                _ if url.ends_with("index-state") => r#"{"economyLeagues":[{"name":"Covens"},{"name":"Allflame"},{"name":"Hardcore Allflame"},{"name":"Standard"}]}"#,
                _ if url.ends_with("league=Allflame&type=UniqueArmour") => OFFERS,
                _ if url.ends_with("league=Allflame&type=Map") => {
                    r#"{"lines":[{"name":"Map (Tier 16)","chaosValue":2.0,"divineValue":0.0,"listingCount":9000}]}"#
                }
                _ if url.ends_with("league=Covens&type=UniqueArmour") => {
                    r#"{"lines":[{"name":"Goldrim","chaosValue":99,"listingCount":9},{"name":"Elsewhere","chaosValue":7,"listingCount":9}]}"#
                }
                _ if url.ends_with("league=Mercenaries&type=DeliriumOrb") => PAST_ORBS,
                _ => r#"{"lines":[]}"#,
            }
            .into())
        }
    }

    #[test]
    fn a_unique_costs_what_its_common_version_is_offered_for() {
        let found = offered(OFFERS.as_bytes(), false);
        assert_eq!(found["Goldrim"], Quote { chaos: 3.0, divine: 0.01, rough: false });
        assert_eq!(found["Mageblood"], Quote { chaos: 900000.0, divine: 1800.0, rough: true }, "versions differ");
        assert_eq!(found["Starforge"].chaos, 10296.0, "not the one with six links");
        assert!(found["The Winds of Fate"].rough, "three offers");
        assert!(!found.contains_key("Demigod's Beacon"), "one offer");
        assert!(!found.contains_key("Worthless"));
    }

    #[test]
    fn a_gem_costs_what_one_of_level_1_does() {
        let gems = r#"{"lines":[{"name":"Empower Support","variant":"4c","chaosValue":7066,"divineValue":14,"listingCount":42},
            {"name":"Empower Support","variant":"1","chaosValue":45,"divineValue":0.1,"listingCount":919}]}"#;
        assert_eq!(offered(gems.as_bytes(), true)["Empower Support"], Quote { chaos: 45.0, divine: 0.1, rough: true });
    }

    #[test]
    fn asks_only_for_what_is_old() {
        let (mut market, mut asked) = (Market::default(), Vec::new());
        let leagues = ["Allflame".to_string()];
        assert_eq!(market.renew(&leagues, T + 100 * HOUR, site(&mut asked)), Ok(true));
        assert_eq!(asked.len(), 15 + 1 + 15 + 4 * 14);
        asked.clear();
        assert_eq!(market.renew(&leagues, T + 102 * HOUR, site(&mut asked)), Ok(false));
        assert!(asked.is_empty());
        assert_eq!(market.renew(&leagues, T + 103 * HOUR, site(&mut asked)), Ok(true));
        assert_eq!(asked.len(), 1 + 15, "the leagues that are over are not asked again");
        asked.clear();
        assert_eq!(market.renew(&leagues, T + HOUR, site(&mut asked)), Ok(true), "the clock was set back");
    }

    #[test]
    fn the_last_price_fills_the_gaps() {
        let (mut market, mut asked) = (Market::default(), Vec::new());
        market.renew(&["Allflame".to_string()], T + 100 * HOUR, site(&mut asked)).unwrap();
        assert_eq!(market.leagues["Allflame"].find("Map (Tier 16)", false).unwrap().chaos, 2.0);
        assert_eq!(market.last.find("Elsewhere", true).unwrap().chaos, 7.0);
        assert_eq!(
            market.last.find("Obscured Delirium Orb", false),
            Some(Quote { chaos: 16.67, divine: 16.67 * 0.005, rough: true })
        );
    }

    #[test]
    fn a_failed_asking_keeps_the_old_prices() {
        let (mut market, mut asked) = (Market::default(), Vec::new());
        market.renew(&["Allflame".to_string()], T + 100 * HOUR, site(&mut asked)).unwrap();
        let before = market.clone();
        assert_eq!(market.renew(&["Allflame".to_string()], T + 200 * HOUR, |_| Err(())), Err(()));
        assert_eq!(market, before);
    }

    #[test]
    fn is_the_same_after_writing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("market.json");
        assert_eq!(Market::read(&file), None);
        let (mut market, mut asked) = (Market::default(), Vec::new());
        market.renew(&["Hardcore Allflame".to_string()], T + 100 * HOUR, site(&mut asked)).unwrap();
        assert!(asked[1].contains("league=Hardcore%20Allflame&"), "{}", asked[1]);
        market.write(&file).unwrap();
        assert_eq!(Market::read(&file), Some(market));
    }

    /// Its offers froze when it ended: a unique could cost a hundred times what it does now.
    #[test]
    fn a_league_the_site_no_longer_lists_is_priced_by_the_newest() {
        let (mut market, mut asked) = (Market::default(), Vec::new());
        market.renew(&["Settlers".to_string(), "Standard".to_string()], T + 100 * HOUR, site(&mut asked)).unwrap();
        assert!(!asked.iter().any(|u| u.contains("league=Settlers&")), "not asked");
        assert!(asked.iter().any(|u| u.contains("league=Standard&")), "Standard is asked as itself");
        assert_eq!(market.leagues["Settlers"].find("Goldrim", true).unwrap().chaos, 99.0, "Covens' offer");
    }

    /// An older version kept a league's own offers whether the site still listed it or not.
    #[test]
    fn offers_kept_by_an_older_version_are_asked_again() {
        let mut market = Market::default();
        market.leagues.insert("Settlers".into(), Listing { t: T, ..Listing::default() });
        market.last = Listing { t: T, ..Listing::default() };
        let mut asked = Vec::new();
        assert_eq!(market.renew(&["Settlers".to_string()], T + HOUR, site(&mut asked)), Ok(true));
        assert_eq!(market.leagues["Settlers"].find("Goldrim", true).unwrap().chaos, 99.0);
    }

    #[test]
    fn either_apostrophe_finds_it() {
        let quote = Quote { chaos: 5.0, divine: 0.0, rough: false };
        let l = Listing { uniques: HashMap::from([(key("Emperor\u{2019}s Vigilance"), quote)]), ..Listing::default() };
        assert_eq!(l.find("Emperor's Vigilance", true), Some(quote));
        assert_eq!(l.find("Emperor\u{2019}s Vigilance", true), Some(quote));
    }
}
