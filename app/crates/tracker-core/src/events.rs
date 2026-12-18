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
    Craft(Craft),
    Open(Box<Open>),
    Tally(Tally),
}

/// What was killed and how much gold came in, since the last such line or altogether.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// Normal, magic, rare and unique monsters.
    pub kills: [u32; 4],
    pub gold: i64,
}

impl std::iter::Sum for Tally {
    fn sum<I: Iterator<Item = Tally>>(all: I) -> Tally {
        all.fold(Tally::default(), |a, b| Tally {
            kills: std::array::from_fn(|i| a.kills[i] + b.kills[i]),
            gold: a.gold + b.gold,
        })
    }
}

/// A currency item used on a map.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Craft {
    /// Which map it was before, and which it is now.
    pub from: String,
    pub to: String,
    pub base: String,
    pub name: String,
    pub prices: PriceTable,
}

/// A map device that opened an area.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Open {
    /// The area.
    pub opens: String,
    pub prices: PriceTable,
    #[serde(flatten)]
    pub stats: Opened,
    /// Everything the device took, the map among it.
    pub spent: Vec<Taken>,
}

/// What an opened area plays with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub quantity: i64,
    pub item_rarity: i64,
    pub pack_size: i64,
    /// `None` when fragments alone opened it.
    pub map: Option<MapItem>,
    pub mods: Vec<Mod>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapItem {
    pub key: String,
    pub base: String,
    pub name: String,
    pub rarity: Rarity,
    pub quality: i64,
    /// The row of the client's AlternateQualityTypes, for another kind of quality than the ordinary one.
    pub quality_type: Option<i64>,
    pub corrupted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mod {
    pub id: String,
    pub stats: Vec<(String, i64)>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Taken {
    pub base: String,
    pub name: String,
    pub count: u32,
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
    #[serde(default)]
    pub foulborn: bool,
    /// Another mod picked it up for the player: it left the ground without the player's click.
    #[serde(default)]
    pub taken: bool,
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
            foulborn: false,
            taken: false,
        };
        let taken = |base: &str, name: &str, count| Taken { base: base.into(), name: name.into(), count };
        let open = Open {
            opens: "MapWorldsDunes".into(),
            prices: PriceTable::Current,
            stats: Opened {
                quantity: 96,
                item_rarity: 45,
                pack_size: 32,
                map: Some(MapItem {
                    key: "b2".into(),
                    base: "Metadata/Items/Maps/MapKeyTier16".into(),
                    name: "Map (Tier 16)".into(),
                    rarity: Rarity::Rare,
                    quality: 20,
                    quality_type: Some(12),
                    corrupted: true,
                }),
                mods: vec![Mod {
                    id: "MapMonsterLife3".into(),
                    stats: vec![("map_monsters_life_+%".into(), 40), ("map_item_drop_quantity_+%".into(), 13)],
                }],
            },
            spent: vec![
                taken("Metadata/Items/Maps/MapKeyTier16", "Map (Tier 16)", 1),
                taken("Metadata/Items/Scarabs/ScarabMapsNew1", "Cartography Scarab", 2),
            ],
        };
        assert_eq!(
            events,
            [
                at(1797469200000, EventKind::Enter { level: Some(83) }),
                at(1797469260000, EventKind::Pickup(divine)),
                at(1797469500000, EventKind::Completed),
                at(1797469530000, EventKind::Alive),
                at(1797469560000, EventKind::Leave { why: "left the area".into() }),
                Event {
                    area: "Hideout1".into(),
                    seed: 1,
                    ..at(
                        1797469570000,
                        EventKind::Craft(Craft {
                            from: "a1".into(),
                            to: "b2".into(),
                            base: "Metadata/Items/Currency/CurrencyRerollRare".into(),
                            name: "Chaos Orb".into(),
                            prices: PriceTable::Current,
                        })
                    )
                },
                Event { area: "Hideout1".into(), seed: 1, ..at(1797469580000, EventKind::Open(Box::new(open))) },
                at(1797469590000, EventKind::Tally(Tally { kills: [41, 12, 3, 1], gold: 1250 })),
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
        assert!(!p.taken);
    }

    #[test]
    fn what_another_mod_took_is_read() {
        let line = r#"{"v":1,"e":"pickup","t":1,"character":"A","league":"S","area":"X","seed":4,"base":"B","name":"N","word":null,"count":1,"rarity":"normal","itemLevel":1,"identified":true,"prices":"current","taken":true}"#;
        let EventKind::Pickup(p) = parse_line(line).unwrap().kind else { panic!() };
        assert!(p.taken);
    }
}
