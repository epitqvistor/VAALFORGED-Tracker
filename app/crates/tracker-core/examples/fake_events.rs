//! Writes believable event files, to look at the program without playing:
//! `cargo run -p tracker-core --example fake_events -- <events folder> [--days 5] [--maps 8] [--out] [--live]`
//! The last day ends now, inside its last map (`--out`: in the hideout). `--live` goes on in real time.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const C: &str = "Metadata/Items/Currency/";
const MAPS: [(&str, &str); 7] = [
    ("MapWorldsDunes", "Dunes"),
    ("MapWorldsStrand", "Strand"),
    ("MapWorldsMesa", "Mesa"),
    ("MapWorldsCitySquare", "City Square"),
    ("MapWorldsJungleValley", "Jungle Valley"),
    ("MapWorldsTower", "Tower"),
    ("MapWorldsPromenadeUnique", "The Hall of Grandmasters"),
];
/// (base, name, how often, most in a stack)
const LOOT: [(&str, &str, u32, u32); 24] = [
    ("CurrencyRerollRare", "Chaos Orb", 20, 9),
    ("CurrencyRerollSocketLinks", "Orb of Fusing", 14, 12),
    ("CurrencyCorrupt", "Vaal Orb", 8, 3),
    ("CurrencyGemQuality", "Gemcutter's Prism", 7, 2),
    ("CurrencyUpgradeToRare", "Orb of Alchemy", 8, 6),
    ("CurrencyPassiveRefund", "Orb of Regret", 6, 2),
    ("CurrencyAddModToRare", "Exalted Orb", 6, 2),
    ("CurrencyRemoveMod", "Orb of Annulment", 3, 1),
    ("CurrencyRerollUnique", "Ancient Orb", 3, 1),
    ("CurrencyModValues", "Divine Orb", 2, 1),
    ("Metadata/Items/DivinationCards/DivinationCardDeck", "Stacked Deck", 10, 3),
    ("Metadata/Items/Scarabs/ScarabUber1", "Horned Scarab of Bloodlines", 1, 1),
    ("Metadata/Items/Scarabs/ScarabHarvest3", "Harvest Scarab of Cornucopia", 2, 1),
    ("Metadata/Items/Scarabs/ScarabBreachNew6", "Breach Scarab of Resonant Cascade", 2, 1),
    ("Metadata/Items/Scarabs/ScarabLegionNew3", "Legion Scarab of Treasures", 6, 2),
    ("Metadata/Items/Scarabs/ScarabAbyssNew1", "Abyss Scarab", 6, 2),
    ("Metadata/Items/Scarabs/ScarabBetrayal2", "Betrayal Scarab of the Allflame", 5, 1),
    ("Metadata/Items/DivinationCards/DivinationCardTheFortunate", "The Fortunate", 2, 1),
    ("Metadata/Items/DivinationCards/DivinationCardRainOfChaos", "Rain of Chaos", 6, 2),
    ("Metadata/Items/MapFragments/CurrencyVaalFragment2_4", "Mortal Grief", 3, 1),
    ("Metadata/Items/Maps/MapKeyTier16", "Map (Tier 16)", 6, 1),
    ("Metadata/Items/Gems/SkillGemAutomation", "Automation", 2, 1),
    ("Metadata/Items/Belts/Belt3", "Leather Belt", 2, 1),
    ("Metadata/Items/Rings/Ring12", "Two-Stone Ring", 4, 1),
];

/// (name, stash type, folder, colour, which of LOOT from, to, how many of each)
type FakeTab = (&'static str, &'static str, Option<&'static str>, &'static str, usize, usize, u32);
const TABS: [FakeTab; 16] = [
    ("Breach", "BreachStash", None, "7a3fa0", 17, 18, 40),
    ("Map", "MapStash", None, "5082b4", 20, 21, 300),
    ("Currency", "CurrencyStash", None, "d2b428", 0, 10, 2600),
    ("1", "NormalStash", None, "7c5436", 21, 24, 3),
    ("2", "NormalStash", None, "7c5436", 0, 0, 0),
    ("3", "NormalStash", None, "7c5436", 22, 24, 2),
    ("Premium", "PremiumStash", None, "c88c1e", 10, 14, 12),
    ("Loot", "PremiumStash", None, "3f8f4a", 0, 24, 9),
    ("Quad", "QuadStash", None, "b02020", 10, 20, 60),
    ("Essence", "EssenceStash", None, "9b59b6", 0, 0, 0),
    ("Fragment", "FragmentStash", None, "8e5a2a", 11, 20, 90),
    ("Divination", "DivinationCardStash", None, "a0b4c8", 17, 19, 70),
    ("Unique", "UniqueStash", None, "af6025", 22, 23, 8),
    ("Quad 1", "QuadStash", Some("Dump"), "2d6cb5", 14, 24, 20),
    ("Quad 2", "QuadStash", Some("Dump"), "2d6cb5", 5, 12, 30),
    ("Quad 3 with a rather long name", "QuadStash", Some("Dump"), "2d6cb5", 0, 0, 0),
];

struct Writer {
    dir: PathBuf,
    files: HashMap<i64, String>,
    seed: u64,
}

impl Writer {
    /// What lies in the stash, as the mod writes it.
    fn stash(&mut self) -> std::io::Result<()> {
        let mut tabs = Vec::new();
        for (index, (name, kind, folder, colour, from, to, most)) in TABS.into_iter().enumerate() {
            let items: Vec<String> = LOOT[from..to]
                .iter()
                .map(|(base, item, ..)| {
                    let base = if base.contains('/') { (*base).to_owned() } else { format!("{C}{base}") };
                    let rarity = if base.contains("/Belts/") {
                        "unique"
                    } else if base.contains("/Rings/") {
                        "rare"
                    } else {
                        "normal"
                    };
                    let count = 1 + self.random(most);
                    format!(
                        r#"{{"base":"{base}","name":"{item}","word":null,"count":{count},"rarity":"{rarity}","identified":true}}"#
                    )
                })
                .collect();
            let folder = folder.map_or("null".into(), |f| format!("\"{f}\""));
            tabs.push(format!(
                r#"{{"index":{index},"name":"{name}","type":"{kind}","folder":{folder},"colour":"{colour}","items":[{}]}}"#,
                items.join(",")
            ));
        }
        std::fs::create_dir_all(&self.dir)?;
        let text = format!(r#"{{"v":1,"t":{},"league":"Standard","prices":"current","tabs":[{}]}}"#, now(), tabs.join(","));
        std::fs::write(self.dir.join("stash-0000fa4e.json"), text)
    }

    fn random(&mut self, below: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.seed >> 33) % u64::from(below.max(1))) as u32
    }

    fn line(&mut self, t: i64, kind: &str, area: &str, seed: u32, more: &str) {
        let text = self.files.entry(t.div_euclid(86_400_000)).or_default();
        let _ = writeln!(
            text,
            "{{\"v\":1,\"e\":\"{kind}\",\"t\":{t},\"character\":\"Vaalytics\",\"league\":\"Standard\",\"area\":\"{area}\",\"seed\":{seed}{more}}}"
        );
    }

    fn loot(&mut self, t: i64, area: &str, seed: u32) {
        let mut roll = self.random(LOOT.iter().map(|l| l.2).sum());
        let (base, name, _, most) = LOOT
            .iter()
            .find(|l| {
                if roll < l.2 {
                    true
                } else {
                    roll -= l.2;
                    false
                }
            })
            .expect("within the sum");
        let count = 1 + self.random(*most);
        let base = if base.contains('/') { (*base).to_string() } else { format!("{C}{base}") };
        let (rarity, word) = match *name {
            "Leather Belt" => ("unique", "3900067093"),
            "Two-Stone Ring" => ("rare", "null"),
            _ => ("normal", "null"),
        };
        let more = format!(
            ",\"base\":\"{base}\",\"name\":\"{name}\",\"word\":{word},\"count\":{count},\"rarity\":\"{rarity}\",\"itemLevel\":83,\"identified\":true,\"prices\":\"current\""
        );
        self.line(t, "pickup", area, seed, &more);
    }

    fn save(&mut self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        for (day, text) in self.files.drain() {
            let path = self.dir.join(format!("events-{}.jsonl", date(day)));
            std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())?;
        }
        Ok(())
    }

    /// Maps one after another, the last one ending (or still going on) at `end`.
    fn evening(&mut self, end: i64, maps: u32, finished: bool) -> (&'static str, u32) {
        let plans: Vec<(usize, i64, i64)> = (0..maps)
            .map(|_| (self.random(7) as usize, 330 + i64::from(self.random(330)), 20 + i64::from(self.random(90))))
            .collect();
        let mut t = end - plans.iter().map(|p| (p.1 + p.2) * 1000).sum::<i64>();
        let mut last = ("", 0);
        for (i, (map, seconds, pause)) in plans.into_iter().enumerate() {
            let (area, seed) = (MAPS[map].0, self.random(1_000_000));
            self.line(t, "enter", "Hideout4_3", 1, ",\"level\":1");
            t += pause * 1000;
            self.line(t - 500, "leave", "Hideout4_3", 1, ",\"why\":\"left the area\"");
            self.line(t, "enter", area, seed, ",\"level\":83");
            let drops = 3 + i64::from(self.random(7));
            for d in 0..drops {
                let at = t + seconds * 1000 * (2 * d + 1) / (2 * drops) + i64::from(self.random(9000));
                self.loot(at, area, seed);
            }
            t += seconds * 1000;
            if i as u32 + 1 < maps || finished {
                if self.random(8) > 0 {
                    self.line(t - 4000, "completed", area, seed, "");
                }
                self.line(t - 300, "leave", area, seed, ",\"why\":\"left the area\"");
            } else {
                self.line(t, "alive", area, seed, "");
            }
            last = (area, seed);
        }
        last
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |name: &str, or: u32| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or(or)
    };
    let has = |name: &str| args.iter().any(|a| a == name);
    let Some(dir) = args.first().filter(|a| !a.starts_with("--")) else {
        eprintln!("usage: fake_events <events folder> [--days 5] [--maps 8] [--out] [--live]");
        std::process::exit(2);
    };
    let mut w = Writer { dir: dir.into(), files: HashMap::new(), seed: 11 };
    for day in (1..i64::from(number("--days", 5))).rev() {
        let maps = 8 + w.random(30);
        let end = now() - day * 86_400_000;
        w.evening(end, maps, true);
        w.line(end + 1, "leave", "Hideout4_3", 1, ",\"why\":\"disconnected\"");
    }
    w.stash()?;
    let (area, seed) = w.evening(now(), number("--maps", 8), has("--out"));
    w.save()?;
    while has("--live") {
        std::thread::sleep(Duration::from_millis(1500 + u64::from(w.random(4000))));
        w.loot(now(), area, seed);
        w.save()?;
    }
    Ok(())
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Days since 1970 as a date (Howard Hinnant's algorithm).
fn date(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{month:02}-{:02}", yoe + era * 400 + i64::from(month <= 2), doy - (153 * mp + 2) / 5 + 1)
}
