//! How the game words a modifier's numbers: the client's stat descriptions, as `client.db` has them.

use std::collections::{HashMap, HashSet};

/// In every map modifier, and shown as the map's own numbers.
const TOLD_APART: [&str; 3] = ["map_item_drop_quantity_+%", "map_item_drop_rarity_+%", "map_pack_size_+%"];

struct Variant {
    /// One per stat: "#" any, "5" that value, "1|#" from 1, "#|-1" up to -1, "!0" not 0.
    when: Vec<String>,
    text: String,
    /// What to do with a value before it is shown, and with which one.
    with: Vec<(String, usize)>,
}

struct Description {
    stats: Vec<String>,
    variants: Vec<Variant>,
}

#[derive(Default)]
pub struct StatTexts {
    all: Vec<Description>,
    by_stat: HashMap<String, usize>,
}

impl StatTexts {
    pub fn read(blocks: impl IntoIterator<Item = String>) -> StatTexts {
        let mut out = StatTexts::default();
        for block in blocks {
            let Some(d) = description(&block) else { continue };
            for stat in &d.stats {
                // Of two texts for one stat the first holds, as on the server.
                out.by_stat.entry(stat.clone()).or_insert(out.all.len());
            }
            out.all.push(d);
        }
        out
    }

    /// Nothing for what the game does not describe.
    pub fn lines(&self, stats: &[(String, i64)]) -> Vec<String> {
        let mut told = HashSet::new();
        let mut out = Vec::new();
        for (stat, value) in stats {
            if *value == 0 || TOLD_APART.contains(&stat.as_str()) {
                continue;
            }
            let Some(&at) = self.by_stat.get(stat) else { continue };
            if !told.insert(at) {
                continue;
            }
            let d = &self.all[at];
            let values: Vec<i64> =
                d.stats.iter().map(|s| stats.iter().find(|(id, _)| id == s).map_or(0, |(_, value)| *value)).collect();
            if let Some(v) = d.variants.iter().find(|v| v.when.iter().zip(&values).all(|(when, value)| meets(when, *value))) {
                out.extend(v.say(&values).split("\\n").map(str::to_owned).filter(|line| !line.is_empty()));
            }
        }
        out
    }
}

impl Variant {
    fn say(&self, values: &[i64]) -> String {
        let shown = |at: usize| {
            let mut v = values.get(at).copied().unwrap_or(0) as f64;
            for (what, _) in self.with.iter().filter(|(_, stat)| *stat == at + 1) {
                v = match what.as_str() {
                    "negate" => -v,
                    "divide_by_one_hundred" | "divide_by_one_hundred_2dp_if_required" => v / 100.0,
                    "per_minute_to_per_second" => v / 60.0,
                    "milliseconds_to_seconds" => v / 1000.0,
                    _ => v,
                };
            }
            (v * 100.0).round() / 100.0
        };
        let mut out = String::new();
        let mut rest = self.text.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            let Some((field, after)) = after.split_once('}') else { break };
            out.push_str(before);
            let (at, form) = field.split_once(':').unwrap_or((field, ""));
            let v = shown(at.parse().unwrap_or(0));
            if form.starts_with('+') && v >= 0.0 {
                out.push('+');
            }
            out.push_str(&v.to_string());
            rest = after;
        }
        out + rest
    }
}

fn meets(when: &str, value: i64) -> bool {
    if let Some(not) = when.strip_prefix('!') {
        return !meets(not, value);
    }
    let bound = |text: &str, open: i64| if text == "#" { Some(open) } else { text.parse().ok() };
    let (from, to) = when.split_once('|').unwrap_or((when, when));
    matches!((bound(from, i64::MIN), bound(to, i64::MAX)), (Some(from), Some(to)) if (from..=to).contains(&value))
}

/// `description`, then "2 stat_a stat_b", then how many variants, then those.
fn description(block: &str) -> Option<Description> {
    let mut lines = block.lines().skip_while(|l| !l.trim_start().starts_with("description")).skip(1);
    let mut head = lines.next()?.split_whitespace();
    let count: usize = head.next()?.parse().ok()?;
    let stats: Vec<String> = head.take(count).map(Into::into).collect();
    let variants: usize = lines.next()?.trim().parse().ok()?;
    let variants = lines.take(variants).filter_map(|l| variant(l, stats.len())).collect();
    Some(Description { stats, variants })
}

/// `1|# "text" negate 1 reminderstring Name canonical_line`
fn variant(line: &str, stats: usize) -> Option<Variant> {
    let (when, rest) = line.split_once('"')?;
    let (text, tail) = rest.rsplit_once('"')?;
    let tail: Vec<&str> = tail.split_whitespace().collect();
    let with = tail.windows(2).filter_map(|w| Some((w[0].to_owned(), w[1].parse().ok()?))).collect();
    Some(Variant { when: when.split_whitespace().take(stats).map(Into::into).collect(), text: plain(text), with })
}

/// Without the client's links: "[ContainsAbyss|Abyss]" is "Abyss", "[Toughness]" is "Toughness".
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((link, after)) = after.split_once(']') else { break };
        out.push_str(before);
        out.push_str(link.split_once('|').map_or(link, |(_, shown)| shown));
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(block: &str, stats: &[(&str, i64)]) -> Vec<String> {
        let stats: Vec<_> = stats.iter().map(|(id, v)| ((*id).to_owned(), *v)).collect();
        StatTexts::read([block.to_owned()]).lines(&stats)
    }

    const LIFE: &str =
        "description\n\t1 life\n\t2\n\t\t1|# \"{0}% more Monster Life\"\n\t\t#|-1 \"{0}% less Monster Life\" negate 1";

    #[test]
    fn the_variant_for_the_value() {
        assert_eq!(say(LIFE, &[("life", 40)]), ["40% more Monster Life"]);
        assert_eq!(say(LIFE, &[("life", -5)]), ["5% less Monster Life"]);
        assert!(say(LIFE, &[("life", 0)]).is_empty());
        assert!(say(LIFE, &[("other", 3)]).is_empty(), "not described");
    }

    #[test]
    fn one_text_for_two_stats_is_told_once() {
        let two = "description\n\t2 low high\n\t1\n\t\t# !0 \"Adds {0} to {1:+d} [Damage|Fire Damage] as [Extra]\"";
        assert_eq!(say(two, &[("low", 3), ("high", 9)]), ["Adds 3 to +9 Fire Damage as Extra"]);
        assert!(say(two, &[("low", 3)]).is_empty());
    }

    #[test]
    fn values_are_turned_into_what_the_player_reads() {
        let regen = "description\n\t1 regen\n\t1\n\t\t# \"Lose {0} Life per second\\nAlways\" per_minute_to_per_second 1 reminderstring Some";
        assert_eq!(say(regen, &[("regen", 90)]), ["Lose 1.5 Life per second", "Always"]);
    }

    #[test]
    fn the_maps_own_numbers_are_left_out() {
        let quantity = "description\n\t1 map_item_drop_quantity_+%\n\t1\n\t\t# \"{0}% increased Quantity\"";
        assert!(say(quantity, &[("map_item_drop_quantity_+%", 13)]).is_empty());
    }

    #[test]
    fn broken_blocks_are_skipped() {
        for block in ["", "description", "description\n\tx", "description\n\t1 life\n\tmany", "no_description life"] {
            assert!(say(block, &[("life", 1)]).is_empty(), "{block}");
        }
    }
}
