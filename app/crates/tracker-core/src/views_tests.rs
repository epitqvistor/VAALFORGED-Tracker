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
    /// What another mod picked up for the player.
    fn taken(&self, s: i64, base: &str, count: u32) {
        self.line(
            s,
            "pickup",
            &format!(",\"base\":\"{base}\",\"name\":\"{base}\",\"word\":null,\"count\":{count},\"rarity\":\"normal\",\"itemLevel\":1,\"identified\":true,\"prices\":\"current\",\"taken\":true"),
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
    (session(e.store(), e.data(), 1, now, DIV).unwrap().unwrap(), overlay(e.store(), e.data(), now, DIV, 20.0).unwrap().unwrap())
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
    assert!(overlay(e.store(), e.data(), at(9999), DIV, 20.0).unwrap().is_none());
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

fn rates() -> Prices {
    let mut p = Prices::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/rates.json").into());
    p.refresh();
    p
}

/// Two sessions: Dunes with a Divine Orb two hours before the prices, Strand and Dunes after them.
fn two_sessions(p: &mut Player, e: &mut crate::engine::Engine) {
    p.enter(-7200, "MapWorldsDunes", 1);
    p.pick(-7100, &format!("{C}CurrencyModValues"), 1, "normal"); // 350 c then
    p.leave(-7000);
    e.poll().unwrap();
    p.enter(-6999, "Hideout1", 1);
    p.leave(-1);
    e.poll().unwrap();
    e.end_session(at(-6990)).unwrap();
    p.enter(0, "MapWorldsStrand", 2);
    p.pick(5, &format!("{C}CurrencyModValues"), 2, "normal");
    p.pick(6, "Metadata/Items/Belts/Belt3", 1, "unique");
    p.pick(7, "Metadata/Items/Scarabs/ScarabAbyssNew1", 1, "normal"); // traded, but without a price
    p.leave(50);
    p.enter(51, "Hideout1", 1);
    p.leave(59);
    p.enter(60, "MapWorldsDunes", 3);
    p.pick(65, &format!("{C}CurrencyRerollRare"), 30, "normal");
    e.poll().unwrap();
}

#[test]
fn what_is_known_about_a_price() {
    let desk = Desk::new();
    let mut e = desk.engine();
    two_sessions(&mut Player(&desk, "", 0), &mut e);
    let of = |id| session(e.store(), e.data(), id, at(100), DIV).unwrap().unwrap();
    assert_eq!(of(1).maps[0].drops[0].worth, Worth::Older, "the hour between two known ones");
    assert_eq!(
        of(2).maps[0].drops.iter().map(|d| d.worth).collect::<Vec<_>>(),
        [Worth::Market, Worth::Untraded, Worth::Unpriced]
    );
}

#[test]
fn a_map_tells_when_it_began_and_ended() {
    let (v, _) = look(130, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.leave(50);
        p.enter(60, "Hideout1", 1);
        p.leave(70);
        p.enter(70, "MapWorldsDunes", 1);
        p.leave(90);
        p.enter(91, "Hideout1", 1);
        p.leave(99);
        p.enter(100, "MapWorldsStrand", 2);
    });
    assert_eq!((v.maps[0].started, v.maps[0].ended), (at(0), Some(at(90))));
    assert_eq!((v.maps[1].started, v.maps[1].ended), (at(100), None));
}

#[test]
fn loot_of_all_sessions_by_kind() {
    let desk = Desk::new();
    let mut e = desk.engine();
    two_sessions(&mut Player(&desk, "", 0), &mut e);
    let l = loot(e.store(), e.data(), &rates(), at(100), &Scope::default()).unwrap();
    let div = &l.rows[0];
    assert_eq!((div.category, div.count, div.picks, div.maps), (Category::Currency, 3, 2, 2));
    assert_eq!(div.chaos, Some(3.0 * 368.4), "the old one is carried over to today: it was one Divine Orb then, too");
    assert_eq!((div.unit, div.now, div.last), (Some(368.4), Some(368.4), at(5)));
    assert_eq!((l.market, l.older), (2.0 * 368.4 + 30.0, 368.4));
    assert_eq!((l.unpriced, l.untraded, l.maps), (1, 1, 3));
    assert_eq!(l.rows.iter().filter(|r| r.chaos.is_none()).count(), 2, "listed, without a value");

    let of = |scope: Scope| loot(e.store(), e.data(), &rates(), at(100), &scope).unwrap();
    assert_eq!(of(Scope { session: Some(1), map: None }).rows.len(), 1);
    assert_eq!(of(Scope { session: None, map: Some("Dunes".into()) }).maps, 2);
    assert_eq!(of(Scope { session: Some(2), map: Some("Dunes".into()) }).rows[0].count, 30);
    assert!(of(Scope { session: Some(9), map: None }).rows.is_empty());
}

#[test]
fn every_map_and_every_find() {
    let desk = Desk::new();
    let mut e = desk.engine();
    two_sessions(&mut Player(&desk, "", 0), &mut e);
    let all = runs(e.store(), e.data(), at(100), DIV).unwrap();
    assert_eq!(
        all.iter().map(|r| (r.session, r.name.as_str(), r.items, r.seconds, r.live)).collect::<Vec<_>>(),
        [(1, "Dunes", 1, 200, false), (2, "Strand", 3, 50, false), (2, "Dunes", 1, 40, true)]
    );
    assert_eq!(all[1].best.as_ref().unwrap().count, 2, "a stack as it lay there");
    let orb = format!("{C}CurrencyModValues");
    let of = |rarity, session| finds(e.store(), e.data(), at(100), DIV, &orb, &orb, rarity, session).unwrap();
    assert_eq!(of(Rarity::Normal, Some(1)).len(), 1, "of that session alone");
    assert!(of(Rarity::Rare, None).is_empty());
    let found = of(Rarity::Normal, None);
    assert_eq!(
        found.iter().map(|f| (f.session, f.map.as_str(), f.count)).collect::<Vec<_>>(),
        [(2, "Strand", 2), (1, "Dunes", 1)]
    );
}

#[test]
fn history_rows_carry_their_numbers() {
    let desk = Desk::new();
    let mut e = desk.engine();
    two_sessions(&mut Player(&desk, "", 0), &mut e);
    e.end_session(at(100)).unwrap();
    let h = history(e.store(), e.data(), DIV).unwrap();
    assert_eq!((h[0].maps, h[0].items, h[0].ended), (2, 4, at(100)));
    assert_eq!(h[0].split, [2.0 * 368.4 + 30.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn the_export_has_a_line_for_every_pickup() {
    let desk = Desk::new();
    let mut e = desk.engine();
    two_sessions(&mut Player(&desk, "", 0), &mut e);
    e.rename(1, "=1+1").unwrap();
    e.rename(2, "Strand, \"fast\"").unwrap();
    let mut out = Vec::new();
    export(e.store(), e.data(), at(100), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with('\u{feff}'), "or Excel reads other letters");
    assert!(text.contains("1,\"'=1+1\","), "a name is no formula: {text}");
    assert_eq!(text.lines().count(), 1 + 5);
    assert!(text.contains("2,\"Strand, \"\"fast\"\"\",\"Strand\",false,"), "{text}");
    assert!(text.lines().nth(3).unwrap().ends_with(",unique,unique,1,,,untraded"), "{text}");
}

#[test]
fn the_overlay_knows_the_session_behind_the_map() {
    let (_, o) = look(160, |p| {
        p.enter(0, "MapWorldsStrand", 1);
        p.pick(2, &format!("{C}CurrencyRerollRare"), 50, "normal");
        p.pick(3, &format!("{C}CurrencyRerollRare"), 2, "normal");
        p.line(99, "completed", "");
        p.leave(100);
        p.enter(101, "Hideout1", 1);
        p.leave(109);
        p.enter(110, "MapWorldsDunes", 2);
        p.pick(120, &format!("{C}CurrencyRerollRare"), 5, "normal");
    });
    assert_eq!((o.items, o.session.items, o.session.completed, o.session.seconds), (1, 3, 1, 150));
    assert_eq!(o.session.average, Some(Average { chaos: Some(52.0), seconds: 100 }), "without the open map");
    assert_eq!(o.session.chaos, Some(57.0));
    assert_eq!(o.split, [Part { category: Category::Currency, chaos: 5.0 }]);
    assert_eq!(o.valuable.iter().map(|d| d.count).collect::<Vec<_>>(), [50], "only from 20 c up");
}

#[test]
fn maps_without_any_price_have_no_average_value() {
    let desk = played_live();
    let e = desk.engine();
    let mut s = session(e.store(), e.data(), 1, e.last_line().unwrap(), DIV).unwrap().unwrap();
    s.maps.iter_mut().for_each(|m| (m.chaos, m.live) = (None, false));
    assert_eq!(overlay_of(&s, 20.0).session.average.unwrap().chaos, None);
}

const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";

impl Player<'_> {
    fn craft(&self, s: i64, from: &str, to: &str) {
        self.line(
            s,
            "craft",
            &format!(",\"from\":\"{from}\",\"to\":\"{to}\",\"base\":\"{CHAOS}\",\"name\":\"Chaos Orb\",\"prices\":\"current\""),
        );
    }
    /// With one Exalted Orb (12.5 c) in the device beside the map.
    fn open(&self, s: i64, area: &str, key: &str) {
        self.line(s, "open", &format!(",\"opens\":\"{area}\",\"prices\":\"current\",\"quantity\":80,\"itemRarity\":40,\"packSize\":20,\"map\":{{\"key\":\"{key}\",\"base\":\"M\",\"name\":\"Map\",\"rarity\":\"rare\",\"quality\":20,\"qualityType\":12,\"corrupted\":true}},\"mods\":[{{\"id\":\"a\",\"stats\":[[\"map_monsters_life_+%\",40]]}}],\"spent\":[{{\"base\":\"{C}CurrencyAddModToRare\",\"name\":\"Exalted Orb\",\"count\":1}}]"));
    }
}

fn costs(v: &SessionView) -> Vec<Option<f64>> {
    v.maps.iter().map(|m| m.cost).collect()
}

#[test]
fn each_map_of_a_batch_pays_for_its_own_rolling() {
    let (v, o) = look(150, |p| {
        p.enter(0, "Hideout1", 1);
        p.craft(1, "white", "a1"); // one map, three orbs
        p.craft(2, "a1", "a2");
        p.craft(3, "a2", "a3");
        p.craft(4, "white", "b1"); // another, one orb
        p.open(5, "MapWorldsStrand", "b1");
        p.leave(9);
        p.enter(10, "MapWorldsStrand", 2);
        p.leave(100);
        p.enter(101, "Hideout1", 1);
        p.open(102, "MapWorldsDunes", "a3");
        p.leave(109);
        p.enter(110, "MapWorldsDunes", 3);
    });
    assert_eq!(costs(&v), [Some(13.5), Some(15.5)]);
    assert_eq!((v.cost, o.cost, o.session.cost), (Some(29.0), Some(15.5), Some(29.0)));
    let rolled = v.maps[1].costs.iter().find(|c| c.rolling).unwrap();
    assert_eq!((rolled.name.as_str(), rolled.count, rolled.chaos), ("Chaos Orb", 3, Some(3.0)));
    let like = v.maps[1].opened.as_ref().unwrap();
    assert_eq!((like.quantity, like.item_rarity, like.pack_size), (80, 40, 20));
    assert_eq!(like.mods, ["40% more Monster Life"]);
    assert_eq!(like.map.as_ref().unwrap().quality_of.as_deref(), Some("Pack Size"));
}

#[test]
fn two_maps_alike_are_paid_for_once_each() {
    let (v, _) = look(300, |p| {
        p.enter(0, "Hideout1", 1);
        p.craft(1, "white", "chiselled");
        p.craft(2, "white", "chiselled");
        for (n, s) in [(2, 10), (3, 110)] {
            p.open(s, "MapWorldsStrand", "chiselled");
            p.leave(s + 1);
            p.enter(s + 2, "MapWorldsStrand", n);
            p.leave(s + 50);
            p.enter(s + 51, "Hideout1", 1);
        }
        p.open(200, "MapWorldsStrand", "chiselled"); // a third one, found like that
        p.leave(201);
        p.enter(202, "MapWorldsStrand", 4);
    });
    assert_eq!(costs(&v), [Some(13.5), Some(13.5), Some(12.5)]);
}

#[test]
fn a_map_nobody_saw_being_opened_has_no_cost() {
    let (v, o) = look(300, |p| {
        p.enter(0, "Hideout1", 1);
        p.open(1, "MapWorldsDunes", "k"); // never entered: another's portal leads elsewhere
        p.leave(9);
        p.enter(10, "MapWorldsStrand", 2);
    });
    assert_eq!((costs(&v), v.cost, o.cost), (vec![None], None, None));
    assert!(v.maps[0].opened.is_none());
}

#[test]
fn a_map_that_goes_on_in_a_new_session_is_paid_for_once() {
    let desk = Desk::new();
    let mut e = desk.engine();
    let mut p = Player(&desk, "", 0);
    p.enter(0, "Hideout1", 1);
    p.open(1, "MapWorldsDunes", "k");
    p.leave(9);
    p.enter(10, "MapWorldsDunes", 2);
    e.poll().unwrap();
    e.end_session(at(20)).unwrap();
    e.start_session(at(21)).unwrap();
    let all = runs(e.store(), e.data(), at(30), DIV).unwrap();
    assert_eq!(all.iter().map(|r| r.cost).collect::<Vec<_>>(), [Some(12.5), Some(0.0)]);
    assert!(all.iter().all(|r| r.opened.is_some()), "it is the same map all the same");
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
    check("overlay", serde_json::to_value(overlay(e.store(), e.data(), now, DIV, 20.0).unwrap()).unwrap());
    e.end_session(now).unwrap();
    assert_eq!(last_saved(e.store(), e.data(), DIV).unwrap().as_ref(), history(e.store(), e.data(), DIV).unwrap().first());
    check("history", serde_json::to_value(history(e.store(), e.data(), DIV).unwrap()).unwrap());
    check("runs", serde_json::to_value(runs(e.store(), e.data(), now, DIV).unwrap()).unwrap());
    let all = loot(e.store(), e.data(), &rates(), now, &Scope::default()).unwrap();
    check("loot", serde_json::to_value(all).unwrap());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("stash-1234abcd.json"), include_str!("../../../../fixtures/stash.json")).unwrap();
    check("stash", serde_json::to_value(crate::stash::stashes(dir.path(), e.data(), &rates(), now)).unwrap());
}

#[test]
fn kills_and_gold_of_the_map_and_of_the_session() {
    let count = |kills, gold| Some(Tally { kills, gold });
    let (s, o) = look(700, |p| {
        p.enter(0, "MapWorldsDunes", 1);
        p.leave(100);
        p.enter(101, "Hideout1", 1);
        p.enter(200, "MapWorldsStrand", 2);
        p.line(210, "tally", ",\"kills\":[40,9,2,0],\"gold\":500");
        p.line(211, "tally", ",\"kills\":[1,0,0,1],\"gold\":0");
        p.leave(300);
        p.enter(301, "Hideout1", 1);
        p.enter(690, "MapWorldsDunes", 3);
        p.line(691, "tally", ",\"kills\":[0,0,0,0],\"gold\":0");
    });
    assert_eq!(s.maps.iter().map(|m| m.tally).collect::<Vec<_>>(), [None, count([41, 9, 2, 1], 500), count([0; 4], 0)]);
    assert_eq!((o.tally, o.session.tally), (count([0; 4], 0), count([41, 9, 2, 1], 500)));
    let (_, quiet) = look(10, |p| p.enter(0, "MapWorldsDunes", 1));
    assert_eq!((quiet.tally, quiet.session.tally), (None, None), "an older mod does not count");
}

#[test]
fn hidden_kinds_and_items_count_nowhere_and_come_back() {
    use crate::gamedata::{Category, Hidden, HiddenItem};
    const MAP: &str = "Metadata/Items/Maps/MapKeyTier16";
    const DOCTOR: &str = "Metadata/Items/DivinationCards/DivinationCardDoctor";
    let desk = Desk::new();
    let mut p = Player(&desk, "", 0);
    p.enter(0, "MapWorldsDunes", 1);
    p.pick(10, MAP, 1, "normal");
    p.pick(11, &format!("{C}CurrencyModValues"), 2, "normal");
    p.pick(12, DOCTOR, 1, "normal");
    p.leave(100);
    let mut e = desk.engine();
    e.poll().unwrap();
    let bases = |e: &crate::engine::Engine| {
        let v = session(e.store(), e.data(), 1, at(9999), DIV).unwrap().unwrap();
        let loot = loot(e.store(), e.data(), e.known_prices(), at(9999), &Scope { session: None, map: None }).unwrap();
        let mut rows: Vec<String> = loot.rows.into_iter().map(|r| r.base).collect();
        rows.sort();
        (v.maps[0].drops.iter().map(|d| d.base.clone()).collect::<Vec<_>>(), rows)
    };
    e.hide(Hidden { categories: vec![Category::Map], items: vec![HiddenItem { base: DOCTOR.into(), name: DOCTOR.into() }] });
    let divine = format!("{C}CurrencyModValues");
    assert_eq!(bases(&e), (vec![divine.clone()], vec![divine.clone()]));
    e.hide(Hidden::default());
    assert_eq!(bases(&e).0, [MAP.to_string(), divine, DOCTOR.into()]);
}

#[test]
fn what_other_mods_took_counts_only_when_asked_and_in_old_sessions_too() {
    const MAP: &str = "Metadata/Items/Maps/MapKeyTier16";
    let desk = Desk::new();
    let mut p = Player(&desk, "", 0);
    p.enter(0, "MapWorldsDunes", 1);
    p.pick(10, &format!("{C}CurrencyModValues"), 2, "normal");
    p.taken(11, MAP, 3);
    p.leave(100);
    let mut e = desk.engine();
    e.poll().unwrap();
    let counts = |e: &crate::engine::Engine| {
        let v = session(e.store(), e.data(), 1, at(9999), DIV).unwrap().unwrap();
        v.maps[0].drops.iter().map(|d| (d.base.clone(), d.count)).collect::<Vec<_>>()
    };
    assert_eq!(counts(&e), [(format!("{C}CurrencyModValues"), 2)]);
    e.count_taken(true);
    assert_eq!(counts(&e), [(format!("{C}CurrencyModValues"), 2), (MAP.into(), 3)]);
    // A new start leaves them out until the setting is read.
    drop(e);
    let e = desk.engine();
    assert_eq!(counts(&e).len(), 1);
}

#[test]
fn hidden_reads_what_settings_wrote() {
    use crate::gamedata::{Category, Hidden};
    let h: Hidden =
        serde_json::from_str(r#"{"categories":["map","fragment","card"],"items":[{"base":"b","name":"n"}]}"#).unwrap();
    assert_eq!(h.categories, [Category::Map, Category::Fragment, Category::Card]);
    assert!(h.hides(Category::Card, "x", "y") && h.hides(Category::Rare, "b", "n") && !h.hides(Category::Rare, "b", "m"));
    assert_eq!(serde_json::from_str::<Hidden>("{}").unwrap(), Hidden::default());
}

#[test]
fn a_paused_session_says_so_stands_still_and_stays_paused_after_a_restart() {
    let desk = Desk::new();
    let mut p = Player(&desk, "", 0);
    p.enter(0, "MapWorldsDunes", 1);
    p.pick(10, &format!("{C}CurrencyRerollRare"), 2, "normal");
    let mut e = desk.engine();
    e.pause_session(at(30)).unwrap();
    p.pick(40, &format!("{C}CurrencyRerollRare"), 5, "normal");
    drop(e);
    let mut e = desk.engine();
    e.poll().unwrap();
    let see = |e: &crate::engine::Engine| {
        let s = session(e.store(), e.data(), 1, at(60), DIV).unwrap().unwrap();
        let o = overlay_of(&s, 20.0);
        ((s.paused, s.seconds, s.maps[0].drops.len()), (o.paused, o.ticking))
    };
    assert_eq!(see(&e), ((true, 30, 1), (true, false)));
    e.resume_session(at(50)).unwrap();
    assert_eq!(see(&e), ((false, 40, 1), (false, true)));
    e.end_session(at(60)).unwrap();
    assert!(!session(e.store(), e.data(), 1, at(60), DIV).unwrap().unwrap().paused);
}
