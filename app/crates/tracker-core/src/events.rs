//! The lines the server mod writes. `fixtures/events/contract.jsonl` is the agreed format.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Event {
    /// UTC milliseconds.
    pub t: i64,
    pub character: String,
    pub league: String,
    pub area: String,
    /// Tells two visits of one area apart: a new map of the same kind has another seed.
    pub seed: u32,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "e", rename_all = "lowercase")]
pub enum EventKind {
    Enter { level: Option<u32> },
    Leave { why: String },
    Pickup(Pickup),
    Completed,
    Alive,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pickup {
    pub base: String,
    pub name: String,
    /// A unique's own name, by the HASH32 of the client's Words table.
    pub word: Option<u32>,
    pub count: u32,
    pub rarity: Rarity,
    pub item_level: u32,
    pub identified: bool,
    pub prices: PriceTable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

/// The prices the server's Currency Exchange uses for the character's league.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PriceTable {
    Standard,
    Current,
}

/// `None` for a line this version does not understand.
pub fn parse_line(line: &str) -> Option<Event> {
    #[derive(Deserialize)]
    struct Version {
        v: u32,
    }
    let Version { v } = serde_json::from_str(line).ok()?;
    if v == 1 { serde_json::from_str(line).ok() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_contract_file() {
        let text = include_str!("../../../../fixtures/events/contract.jsonl");
        let events: Vec<Event> = text.lines().map(|l| parse_line(l).unwrap()).collect();
        let at = |t, kind| Event {
            t,
            character: "Ash".into(),
            league: "Standard".into(),
            area: "MapWorldsDunes".into(),
            seed: 7,
            kind,
        };
        let divine = Pickup {
            base: "Metadata/Items/Currency/CurrencyModValues".into(),
            name: "Divine Orb".into(),
            word: None,
            count: 2,
            rarity: Rarity::Normal,
            item_level: 1,
            identified: true,
            prices: PriceTable::Current,
        };
        assert_eq!(
            events,
            [
                at(1797469200000, EventKind::Enter { level: Some(83) }),
                at(1797469260000, EventKind::Pickup(divine)),
                at(1797469500000, EventKind::Completed),
                at(1797469530000, EventKind::Alive),
                at(1797469560000, EventKind::Leave { why: "left the area".into() }),
            ]
        );
    }

    #[test]
    fn lines_of_a_newer_mod_are_skipped() {
        let line = |v, e| format!(r#"{{"v":{v},"e":"{e}","t":1,"character":"A","league":"S","area":"X","seed":1,"new":[1]}}"#);
        assert!(parse_line(&line(1, "alive")).is_some());
        assert!(parse_line(&line(2, "alive")).is_none());
        assert!(parse_line(&line(1, "danced")).is_none());
        assert!(parse_line("not json").is_none());
        assert!(parse_line("").is_none());
    }

    #[test]
    fn a_uniques_word_is_read() {
        let line = r#"{"v":1,"e":"pickup","t":1,"character":"A","league":"S","area":"X","seed":4294967295,"base":"B","name":"Leather Belt","word":3900067093,"count":1,"rarity":"unique","itemLevel":83,"identified":true,"prices":"standard"}"#;
        let EventKind::Pickup(p) = parse_line(line).unwrap().kind else { panic!() };
        assert_eq!((p.word, p.rarity, p.prices), (Some(3900067093), Rarity::Unique, PriceTable::Standard));
    }
}
