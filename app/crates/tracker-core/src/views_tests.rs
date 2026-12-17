use super::*;
use crate::engine::tests::{DAY1, Desk, START, played_live};

const C: &str = "Metadata/Items/Currency/";
const DIV: Option<f64> = Some(368.4);

/// Writes `what` happening at `s` seconds in the area, as the mod would.
struct Player<'a>(&'a Desk, &'static str, u32);

impl Player<'_> {
    fn line(&self, s: i64, e: &str, more: &str) {
        let t = START + s * 1000;
        let (area, seed) = (self.1, self.2);
        self.0.write(
            DAY1,
            &format!("{{\"v\":1,\"e\":\"{e}\",\"t\":{t},\"character\":\"A\",\"league\":\"S\",\"area\":\"{area}\",\"seed\":{seed}{more}}}\n"),
        );
    }
    fn enter(&mut self, s: i64, area: &'static str, seed: u32) {
        (self.1, self.2) = (area, seed);
        self.line(s, "enter", "");
    }
    fn leave(&self, s: i64) {
        self.line(s, "leave", ",\"why\":\"left the area\"");
    }
    fn pick(&self, s: i64, base: &str, count: u32, rarity: &str) {
        self.line(
            s,
            "pickup",
            &format!(",\"base\":\"{base}\",\"name\":\"{base}\",\"word\":null,\"count\":{count},\"rarity\":\"{rarity}\",\"itemLevel\":1,\"identified\":true,\"prices\":\"current\""),
        );
    }
}

fn at(s: i64) -> i64 {
    START + s * 1000
}

/// Plays, then looks at the running session at `now` seconds.
fn look(now: i64, play: impl FnOnce(&mut Player)) -> (SessionView, OverlayView) {
    let desk = Desk::new();
    play(&mut Player(&desk, "", 0));
    let mut e = desk.engine();
    e.poll().unwrap();
    let now = at(now);
    (session(e.store(), e.data(), 1, now, DIV).unwrap().unwrap(), overlay(e.store(), e.data(), now, DIV).unwrap().unwrap())
}

#[test]
fn per_hour_needs_10_minutes_in_maps() {
    let of = |end: i64| {
        look(9999, |p| {
            p.enter(0, "MapWorldsDunes", 1);
            p.pick(10, &format!("{C}CurrencyRerollRare"), 100, "normal");
            p.leave(end);
        })
        .0
        .per_hour
    };
    assert_eq!(of(599), None);
    assert_eq!(of(600), Some(600.0));
}

#[test]
fn time_counts_visits_only() {
    let (v, _) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.leave(100);
        p.enter(101, "Hideout1", 1);
        p.leave(400);
        p.enter(401, "MapWorldsDunes", 1);
        p.leave(451);
    });
    assert_eq!((v.maps.len(), v.maps[0].seconds, v.seconds), (1, 150, 150));
}

#[test]
fn open_visit_stops_90_s_after_the_last_line() {
    let map = |now| look(now, |p| p.enter(0, "MapWorldsDunes", 1)).0.maps.remove(0);
    assert_eq!((map(60).seconds, map(60).live), (60, true));
    assert_eq!((map(90).seconds, map(90).live), (90, true));
    assert_eq!((map(500).seconds, map(500).live), (90, false));
}

#[test]
fn a_clock_behind_the_files_does_not_go_negative() {
    assert_eq!(look(-50, |p| p.enter(0, "MapWorldsDunes", 1)).0.seconds, 0);
}

#[test]
fn drop_time_skips_hideout_pauses() {
    let (v, _) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(30, "x", 1, "normal");
        p.leave(100);
        p.enter(101, "Hideout1", 1);
        p.leave(400);
        p.enter(401, "MapWorldsDunes", 1);
        p.pick(411, "y", 1, "normal");
    });
    assert_eq!(v.maps[0].drops.iter().map(|d| d.at).collect::<Vec<_>>(), [30, 110]);
}

#[test]
fn best_is_the_dearest_single_item() {
    let (v, _) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(5, &format!("{C}CurrencyModValues"), 2, "normal");
        p.pick(6, &format!("{C}CurrencyRerollRare"), 5000, "normal");
    });
    let best = v.best.unwrap();
    assert_eq!((best.base.as_str(), best.count, best.chaos), ("Metadata/Items/Currency/CurrencyModValues", 1, Some(368.4)));
    assert_eq!(v.maps[0].drops[0].chaos, Some(736.8), "a stack in the list is worth all of it");
    assert_eq!(v.chaos, Some(5736.8));
}

#[test]
fn unpriced_counts_by_rarity() {
    let (v, _) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(1, "belt", 1, "unique");
        p.pick(2, "ring", 1, "unique");
        p.pick(3, "boots", 1, "rare");
        p.pick(4, "gem", 1, "magic");
        p.pick(5, "modded orb", 7, "normal");
        p.pick(6, &format!("{C}CurrencyRerollRare"), 1, "normal");
    });
    assert_eq!(v.maps[0].unpriced, Unpriced { uniques: 2, rares: 1, other: 8 });
    assert_eq!(v.maps[0].drops.len(), 6);
}

#[test]
fn loot_without_any_price_has_no_value() {
    let (v, _) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(1, "belt", 1, "unique");
        p.leave(700);
    });
    assert!(v.best.is_none());
    assert_eq!((v.chaos, v.maps[0].chaos, v.divine, v.per_hour), (None, None, DIV, None));
}

#[test]
fn a_map_without_loot_is_worth_nothing() {
    let (v, o) = look(9999, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.leave(700);
    });
    let all = [v.chaos, v.maps[0].chaos, v.per_hour, o.chaos];
    assert_eq!(all, [Some(0.0); 4]);
    assert!(all.iter().flatten().all(|n| n.is_sign_positive()), "the window would write -0");
}

#[test]
fn one_priced_item_is_enough_for_a_value() {
    let (v, o) = look(60, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(2, &format!("{C}CurrencyRerollRare"), 5, "normal");
        p.leave(5);
        p.enter(5, "Hideout1", 1);
        p.leave(6);
        p.enter(6, "MapWorldsStrand", 2);
        p.pick(8, "belt", 1, "unique");
    });
    assert_eq!((v.chaos, v.maps[0].chaos, v.maps[1].chaos), (Some(5.0), Some(5.0), None));
    assert_eq!(o.chaos, None, "the open map's");
}

#[test]
fn divine_is_the_last_priced_pickups_rate() {
    let desk = Desk::new();
    let mut p = Player(&desk, "", 0);
    p.enter(-7200, "MapWorldsDunes", 1);
    p.pick(-7100, &format!("{C}CurrencyRerollRare"), 1, "normal"); // two hours before the prices: 350 c then
    let mut e = desk.engine();
    e.poll().unwrap();
    assert_eq!(session(e.store(), e.data(), 1, at(0), DIV).unwrap().unwrap().divine, Some(350.0));
    p.pick(10, &format!("{C}CurrencyRerollRare"), 1, "normal");
    e.poll().unwrap();
    assert_eq!(session(e.store(), e.data(), 1, at(20), None).unwrap().unwrap().divine, Some(368.4));
}

#[test]
fn overlay_in_a_map_shows_the_map() {
    let (_, o) = look(60, |p| {
        p.enter(0, "MapWorldsStrand", 1);
        p.pick(2, &format!("{C}CurrencyRerollRare"), 50, "normal");
        p.leave(5);
        p.enter(6, "Hideout1", 1);
        p.leave(9);
        p.enter(10, "MapWorldsDunes", 2);
        for (s, n) in [(20, 1), (21, 2), (22, 3), (23, 4)] {
            p.pick(s, &format!("{C}CurrencyRerollRare"), n, "normal");
        }
    });
    assert!(o.in_map && o.ticking);
    assert_eq!((o.map_name.as_deref(), o.seconds, o.chaos, o.maps), (Some("Dunes"), 50, Some(10.0), 2));
    assert_eq!(o.recent.iter().map(|d| (d.count, d.t)).collect::<Vec<_>>(), [(4, at(23)), (3, at(22)), (2, at(21))]);
}

#[test]
fn overlay_in_the_hideout_shows_the_session() {
    let (_, o) = look(60, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.pick(2, &format!("{C}CurrencyRerollRare"), 50, "normal");
        p.leave(40);
        p.enter(41, "Hideout1", 1);
    });
    assert!(!o.in_map && !o.ticking);
    assert_eq!((o.map_name, o.chaos, o.maps, o.seconds), (None, Some(50.0), 1, 40));
}

#[test]
fn no_overlay_without_a_session() {
    let desk = played_live();
    let mut e = desk.engine();
    e.end_session(at(9999)).unwrap();
    assert!(overlay(e.store(), e.data(), at(9999), DIV).unwrap().is_none());
    assert!(session(e.store(), e.data(), 77, at(0), DIV).unwrap().is_none());
}

#[test]
fn a_question_tells_how_long_ago() {
    let desk = Desk::new();
    let mut p = Player(&desk, "", 0);
    p.enter(0, "MapWorldsDunes", 1);
    p.leave(60);
    p.enter(60 + 11 * 3600 + 1800, "MapWorldsStrand", 2);
    let mut e = desk.engine();
    e.poll().unwrap();
    let v = session(e.store(), e.data(), 2, at(50_000), DIV).unwrap().unwrap();
    assert_eq!(v.asks_about, Some(Question { hours_ago: 11 }));
}

/// The frontend's tests draw these files. `TRACKER_UPDATE_FIXTURES=1` writes them again.
#[test]
fn views_match_the_fixtures() {
    let desk = played_live();
    let mut e = desk.engine();
    let check = |name: &str, view: serde_json::Value| {
        let path = format!("{}/../../../fixtures/views/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let text = serde_json::to_string_pretty(&view).unwrap() + "\n";
        if std::env::var("TRACKER_UPDATE_FIXTURES").is_ok() {
            std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(&path, &text).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
    };
    let now = e.last_line().unwrap() + 1000;
    check("session", serde_json::to_value(session(e.store(), e.data(), 1, now, DIV).unwrap()).unwrap());
    e.end_session(now).unwrap();
    assert_eq!(last_saved(e.store(), e.data(), DIV).unwrap().as_ref(), history(e.store(), e.data(), DIV).unwrap().first());
    check("history", serde_json::to_value(history(e.store(), e.data(), DIV).unwrap()).unwrap());
}
