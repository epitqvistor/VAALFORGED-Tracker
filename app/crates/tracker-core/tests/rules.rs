use tracker_core::events::{Event, EventKind, Pickup, PriceTable, Rarity, Tally};
use tracker_core::rules::Change::*;
use tracker_core::rules::{AreaKind, Areas, Change, Rules};

struct World;
impl Areas for World {
    fn kind(&self, area: &str) -> AreaKind {
        match area {
            "Hideout" => AreaKind::Haven,
            "Dunes" | "Strand" => AreaKind::Map,
            _ => AreaKind::Other, // Arena, Delve_Main
        }
    }
}

const HOUR: i64 = 3600;

fn loot(name: &str) -> Pickup {
    Pickup {
        base: name.into(),
        name: name.into(),
        word: None,
        count: 1,
        rarity: Rarity::Normal,
        item_level: 1,
        identified: true,
        prices: PriceTable::Current,
        foulborn: false,
        taken: false,
    }
}

/// "second what [detail]": `enter Dunes 7`, `leave`, `off` (disconnected), `pickup Divine`, `completed`, `alive`.
/// Lines other than `enter` happen where the last one led, or at `@Area:seed` when given. `#Name` is who.
fn events(script: &str) -> Vec<Event> {
    let (mut area, mut seed, mut who) = ("Dunes".to_string(), 7, "Ash".to_string());
    let mut out = Vec::new();
    for line in script.split(';').map(str::trim).filter(|l| !l.is_empty()) {
        let mut w: Vec<&str> = line.split_whitespace().collect();
        if let Some(name) = w.last().and_then(|l| l.strip_prefix('#')) {
            who = name.into();
            w.pop();
        }
        if let Some((a, s)) = w.last().and_then(|l| l.strip_prefix('@')).and_then(|l| l.split_once(':')) {
            (area, seed) = (a.into(), s.parse().unwrap());
            w.pop();
        }
        let t: i64 = w[0].parse::<i64>().unwrap() * 1000;
        let kind = match w[1] {
            "enter" => {
                (area, seed) = (w[2].into(), w[3].parse().unwrap());
                EventKind::Enter { level: Some(83) }
            }
            "leave" => EventKind::Leave { why: "left the area".into() },
            "off" => EventKind::Leave { why: "disconnected".into() },
            "pickup" => EventKind::Pickup(loot(w[2])),
            "completed" => EventKind::Completed,
            "alive" => EventKind::Alive,
            "tally" => EventKind::Tally(Tally { kills: [w[2].parse().unwrap(), 0, 0, 1], gold: 100 }),
            other => panic!("{other}"),
        };
        out.push(Event { t, character: who.clone(), league: "S".into(), area: area.clone(), seed, kind });
    }
    out
}

fn play(rules: &mut Rules, script: &str) -> Vec<Change> {
    events(script).iter().flat_map(|e| rules.apply(e, &World)).collect()
}

fn session(id: i64, s: i64) -> Change {
    SessionStarted { id, t: s * 1000, asks_about: None }
}
fn run(id: i64, session: i64, area: &str, seed: u32, s: i64) -> Change {
    RunStarted { id, session, area: area.into(), seed, t: s * 1000 }
}
fn open(run: i64, area: &str, seed: u32, s: i64) -> Change {
    VisitOpened { run, area: area.into(), seed, t: s * 1000 }
}
fn close(run: i64, s: i64) -> Change {
    VisitClosed { run, t: s * 1000 }
}
fn got(run: i64, name: &str, s: i64) -> Change {
    Looted { run, t: s * 1000, pickup: loot(name) }
}

#[test]
fn first_map_starts_a_session() {
    let c = play(&mut Rules::default(), "0 enter Hideout 1; 9 leave; 10 enter Dunes 7");
    assert_eq!(c, [session(1, 10), run(1, 1, "Dunes", 7, 10), open(1, "Dunes", 7, 10)]);
}

#[test]
fn a_line_before_the_enter_does_not_hide_the_first_map() {
    let c = play(&mut Rules::default(), "0 enter Hideout 1; 9 leave; 10 alive @Dunes:7; 11 enter Dunes 7; 41 alive; 50 leave");
    assert_eq!(c, [session(1, 11), run(1, 1, "Dunes", 7, 11), open(1, "Dunes", 7, 11), close(1, 50)]);
}

#[test]
fn after_an_ended_session_the_next_map_starts_one_even_with_a_line_before_its_enter() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.end_session(30_000);
    let c = play(&mut r, "40 leave; 40 enter Hideout 1; 50 leave; 51 alive @Strand:9; 52 enter Strand 9");
    assert_eq!(c, [session(2, 52), run(2, 2, "Strand", 9, 52), open(2, "Strand", 9, 52)]);
}

#[test]
fn an_ended_session_stays_ended_in_the_maps_own_arena() {
    let mut r = Rules::default();
    play(&mut r, "0 alive @Dunes:7");
    r.end_session(30_000);
    assert_eq!(play(&mut r, "40 leave; 41 alive @Arena:3; 42 enter Arena 3"), []);
}

#[test]
fn hideout_pauses_and_return_continues() {
    let c =
        play(&mut Rules::default(), "0 enter Dunes 7; 100 leave; 101 enter Hideout 1; 190 leave; 200 enter Dunes 7; 260 leave");
    assert_eq!(
        c,
        [session(1, 0), run(1, 1, "Dunes", 7, 0), open(1, "Dunes", 7, 0), close(1, 100), open(1, "Dunes", 7, 200), close(1, 260)]
    );
}

#[test]
fn same_map_other_seed_is_a_new_run() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 100 leave; 101 enter Hideout 1; 190 leave; 200 enter Dunes 8");
    assert_eq!(c[4..], [run(2, 1, "Dunes", 8, 200), open(2, "Dunes", 8, 200)]);
}

#[test]
fn arena_belongs_to_the_map() {
    let c = play(
        &mut Rules::default(),
        "0 enter Dunes 7; 50 leave; 50 enter Arena 3; 60 pickup Orb; 70 leave; 70 enter Dunes 7; 90 leave",
    );
    assert_eq!(
        c[2..],
        [
            open(1, "Dunes", 7, 0),
            close(1, 50),
            open(1, "Arena", 3, 50),
            got(1, "Orb", 60),
            close(1, 70),
            open(1, "Dunes", 7, 70),
            close(1, 90)
        ]
    );
}

#[test]
fn map_area_entered_from_a_map_belongs_to_it() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 50 leave; 50 enter Strand 3");
    assert_eq!(c[3..], [close(1, 50), open(1, "Strand", 3, 50)]);
}

#[test]
fn relog_inside_an_arena_continues() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 50 leave; 50 enter Arena 3; 60 off; 90 enter Arena 3");
    assert_eq!(c[5..], [close(1, 60), open(1, "Arena", 3, 90)]);
}

#[test]
fn login_into_another_map_is_a_new_run() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 60 off; 90 enter Strand 3");
    assert_eq!(c[3..], [close(1, 60), run(2, 1, "Strand", 3, 90), open(2, "Strand", 3, 90)]);
}

#[test]
fn delve_is_not_tracked() {
    let c = play(&mut Rules::default(), "0 enter Hideout 1; 9 leave; 10 enter Delve_Main 5; 20 pickup Orb; 30 alive");
    assert_eq!(c, []);
}

#[test]
fn crash_ends_at_the_last_line() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 30 alive; 500 enter Hideout 1");
    assert_eq!(c[3..], [close(1, 30)]);
}

#[test]
fn reload_in_mid_map_reopens() {
    let c = play(&mut Rules::default(), "40 pickup Orb");
    assert_eq!(c, [session(1, 40), run(1, 1, "Dunes", 7, 40), open(1, "Dunes", 7, 40), got(1, "Orb", 40)]);
}

#[test]
fn a_lost_enter_is_made_up_for() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 50 leave; 51 enter Hideout 1");
    // The mod was reloaded while the player walked into the next map.
    let next = Event { area: "Strand".into(), seed: 9, ..events("100 alive").remove(0) };
    assert_eq!(r.apply(&next, &World), [run(2, 1, "Strand", 9, 100), open(2, "Strand", 9, 100)]);
}

#[test]
fn end_in_mid_map_saves_it_and_later_loot_starts_anew() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 20 pickup Orb");
    assert_eq!(r.end_session(30_000), [close(1, 30), SessionEnded { id: 1, t: 30_000 }]);
    assert_eq!(
        play(&mut r, "50 pickup Gem"),
        [session(2, 50), run(2, 2, "Dunes", 7, 50), open(2, "Dunes", 7, 50), got(2, "Gem", 50)]
    );
}

#[test]
fn nothing_but_loot_starts_anew_in_the_same_map() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.end_session(30_000);
    assert_eq!(play(&mut r, "60 alive; 70 completed; 80 leave; 80 enter Arena 3; 90 alive"), []);
    assert_eq!(
        play(&mut r, "95 pickup Orb @Arena:3"),
        [session(2, 95), run(2, 2, "Dunes", 7, 95), open(2, "Arena", 3, 95), got(2, "Orb", 95)]
    );
}

#[test]
fn end_long_after_the_last_line_does_not_stretch_the_map() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 30 alive");
    assert_eq!(r.end_session(5 * HOUR * 1000)[0], close(1, 120));
}

#[test]
fn start_inside_a_map_tracks_it_at_once() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.end_session(30_000);
    assert_eq!(r.start_session(40_000), [session(2, 40), run(2, 2, "Dunes", 7, 40), open(2, "Dunes", 7, 40)]);
    assert_eq!(r.start_session(41_000), []);
}

#[test]
fn start_after_a_crash_in_a_map_does_not_track_a_ghost() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.end_session(30_000);
    assert_eq!(r.start_session(HOUR * 1000), [session(2, HOUR)]);
}

#[test]
fn session_without_maps_is_dropped() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Hideout 1");
    assert_eq!(r.start_session(5_000), [session(1, 5)]);
    assert_eq!(r.end_session(9_000), [SessionDropped { id: 1 }]);
    assert_eq!(r.end_session(9_000), []);
}

const LATER: &str = "0 enter Dunes 7; 100 leave; 100 enter Hideout 1; 28900 alive; 28959 leave; 28960 enter Strand 9";

#[test]
fn break_over_8_hours_asks() {
    let mut r = Rules::default();
    let c = play(&mut r, LATER); // 8 h 1 min after the last map
    assert_eq!(
        c[4..],
        [
            SessionEnded { id: 1, t: 100_000 },
            SessionStarted { id: 2, t: 28_960_000, asks_about: Some(1) },
            run(2, 2, "Strand", 9, 28_960),
            open(2, "Strand", 9, 28_960)
        ]
    );
    assert_eq!(r.answer(true), [SessionsJoined { from: 2, into: 1 }]);
    assert_eq!(r.answer(true), []);
    assert_eq!(
        play(&mut r, "29000 leave @Strand:9; 29000 enter Hideout 1; 29100 leave; 29100 enter Dunes 11")[1],
        run(3, 1, "Dunes", 11, 29_100)
    );
}

#[test]
fn keeping_the_new_session_closes_the_question() {
    let mut r = Rules::default();
    play(&mut r, LATER);
    assert_eq!(r.answer(false), [QuestionClosed { id: 2 }]);
    assert_eq!(r.end_session(28_970_000), [close(2, 28_970), SessionEnded { id: 2, t: 28_970_000 }]);
}

#[test]
fn ending_the_new_session_closes_the_question() {
    let mut r = Rules::default();
    play(&mut r, LATER);
    assert_eq!(r.end_session(28_970_000)[0], QuestionClosed { id: 2 });
    assert_eq!(r.answer(true), []);
}

#[test]
fn a_second_long_break_replaces_the_question() {
    let mut r = Rules::default();
    play(&mut r, LATER);
    let c = play(&mut r, "29000 off @Strand:9; 60000 enter Dunes 20");
    assert_eq!(
        c[1..4],
        [
            QuestionClosed { id: 2 },
            SessionEnded { id: 2, t: 29_000_000 },
            SessionStarted { id: 3, t: 60_000_000, asks_about: Some(2) }
        ]
    );
}

#[test]
fn break_of_7_hours_does_not_ask() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 100 off; 25300 enter Strand 9");
    assert_eq!(c[4..], [run(2, 1, "Strand", 9, 25_300), open(2, "Strand", 9, 25_300)]);
}

#[test]
fn started_by_hand_only() {
    let mut r = Rules::default();
    r.manual = true;
    assert_eq!(play(&mut r, "0 enter Dunes 7; 5 pickup Orb; 60 leave"), []);
    assert_eq!(r.start_session(100_000), [session(1, 100)]);
    let c = play(&mut r, "200 enter Dunes 7; 205 pickup Orb");
    assert_eq!(c, [run(1, 1, "Dunes", 7, 200), open(1, "Dunes", 7, 200), got(1, "Orb", 205)]);
}

#[test]
fn completed_marks_the_run() {
    let c = play(&mut Rules::default(), "0 enter Dunes 7; 50 completed");
    assert_eq!(c[3..], [RunCompleted { run: 1 }]);
}

#[test]
fn another_character_is_ignored_until_they_enter() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    assert_eq!(play(&mut r, "10 pickup Orb #Bo; 20 leave #Bo"), []);
    assert_eq!(play(&mut r, "30 alive #Ash; 40 enter Hideout 1 #Bo"), [close(1, 30)]);
    assert_eq!(play(&mut r, "50 pickup Orb #Ash"), []);
}

#[test]
fn state_survives_serialization() {
    let script = LATER.to_string() + "; 29000 pickup Orb; 29010 completed; 29020 off; 29100 enter Strand 9; 29200 pickup Gem";
    let whole = play(&mut Rules::default(), &script);
    let mut r = Rules::default();
    let mut pieces = Vec::new();
    for e in events(&script) {
        pieces.extend(r.apply(&e, &World));
        r = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    }
    assert_eq!(pieces, whole);
    assert_eq!(r.answer(true), [SessionsJoined { from: 2, into: 1 }]);
}

#[test]
fn kills_count_for_the_map_the_player_is_in() {
    let mut r = Rules::default();
    assert_eq!(play(&mut r, "0 enter Hideout 1; 1 tally 5"), []);
    let c = play(&mut r, "10 enter Dunes 7; 11 tally 5; 12 tally 2; 13 leave; 14 enter Hideout 1; 15 tally 9");
    let tallied = |n| Tallied { run: 1, tally: Tally { kills: [n, 0, 0, 1], gold: 100 } };
    assert_eq!(c.into_iter().filter(|c| matches!(c, Tallied { .. })).collect::<Vec<_>>(), [tallied(5), tallied(2)]);
}

#[test]
fn nothing_counts_while_paused_and_the_same_map_goes_on_after() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 20 pickup Orb");
    assert_eq!(r.pause_session(30_000), [close(1, 30)]);
    assert!(r.paused());
    assert_eq!(r.pause_session(31_000), []);
    assert_eq!(
        play(&mut r, "40 pickup Gem; 41 tally 5; 42 completed; 50 leave; 50 enter Hideout 1; 60 leave; 60 enter Dunes 7"),
        []
    );
    assert_eq!(r.resume_session(70_000), [open(1, "Dunes", 7, 70)]);
    assert!(!r.paused());
    assert_eq!(r.resume_session(71_000), []);
    assert_eq!(play(&mut r, "80 pickup Gem"), [got(1, "Gem", 80)]);
}

#[test]
fn a_map_run_only_while_paused_is_not_in_the_session() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 100 leave; 100 enter Hideout 1");
    assert_eq!(r.pause_session(110_000), []);
    assert_eq!(play(&mut r, "120 enter Strand 9; 130 pickup Orb; 200 leave; 200 enter Hideout 1"), []);
    assert_eq!(r.resume_session(210_000), [], "in the hideout there is nothing to go on with");
    assert_eq!(play(&mut r, "220 enter Dunes 8"), [run(2, 1, "Dunes", 8, 220), open(2, "Dunes", 8, 220)]);
}

#[test]
fn a_paused_session_can_end_and_the_next_is_not_paused() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.pause_session(30_000);
    assert_eq!(r.end_session(40_000), [SessionEnded { id: 1, t: 40_000 }]);
    assert!(!r.paused());
    assert_eq!(play(&mut r, "50 leave; 50 enter Hideout 1; 59 leave; 60 enter Strand 9")[0], session(2, 60));
    assert_eq!(Rules::default().pause_session(1), []);
}

#[test]
fn a_pause_forgotten_for_over_8_hours_is_over_and_the_next_map_asks() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 100 leave; 100 enter Hideout 1");
    r.pause_session(110_000);
    assert_eq!(
        play(&mut r, "28959 leave @Hideout:1; 28960 enter Strand 9")[..2],
        [SessionEnded { id: 1, t: 100_000 }, SessionStarted { id: 2, t: 28_960_000, asks_about: Some(1) }]
    );
    assert!(!r.paused());
}

#[test]
fn resuming_by_hand_after_a_long_pause_does_not_ask() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 100 leave; 100 enter Hideout 1");
    r.pause_session(110_000);
    r.resume_session(9 * HOUR * 1000);
    let c = play(&mut r, "32500 leave @Hideout:1; 32501 enter Strand 9");
    assert_eq!(c, [run(2, 1, "Strand", 9, 32501), open(2, "Strand", 9, 32501)]);
}

#[test]
fn a_removed_map_no_longer_counts_and_the_next_one_does() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 50 leave; 50 enter Hideout 1; 60 leave; 60 enter Strand 9; 70 pickup Orb");
    assert_eq!(r.remove_run(2, false), [RunRemoved { run: 2 }]);
    let rest = "80 pickup Gem @Strand:9; 81 tally 5; 82 completed; 83 enter Arena 3; 84 pickup Gem; 90 leave; 90 enter Hideout 1; 95 leave; 95 enter Strand 9; 96 pickup Gem; 100 leave; 100 enter Hideout 1";
    assert_eq!(play(&mut r, rest), [], "neither the rest of it, nor its arena, nor coming back");
    assert_eq!(play(&mut r, "110 leave @Hideout:1; 110 enter Dunes 8"), [run(3, 1, "Dunes", 8, 110), open(3, "Dunes", 8, 110)]);
}

#[test]
fn removing_an_earlier_map_leaves_the_open_one_alone() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 50 leave; 50 enter Hideout 1; 60 leave; 60 enter Strand 9");
    assert_eq!(r.remove_run(1, false), [RunRemoved { run: 1 }]);
    assert_eq!(play(&mut r, "70 pickup Orb @Strand:9; 80 leave"), [got(2, "Orb", 70), close(2, 80)]);
}

#[test]
fn a_session_whose_maps_were_all_removed_goes_on_and_is_not_kept_empty() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7");
    r.remove_run(1, true);
    assert_eq!(r.running(), Some(1));
    assert_eq!(play(&mut r, "20 pickup Orb"), []);
    assert_eq!(r.end_session(30_000), [SessionDropped { id: 1 }]);
    assert_eq!(
        play(&mut r, "40 pickup Orb; 50 leave; 50 enter Hideout 1; 60 leave; 60 enter Dunes 7"),
        [],
        "it starts no session"
    );
    assert_eq!(play(&mut r, "70 leave; 70 enter Hideout 1; 80 leave; 80 enter Strand 9")[0], session(2, 80));
}

#[test]
fn a_removed_map_stays_out_after_a_pause_and_counts_again_in_a_session_started_by_hand() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 10 pickup Orb");
    r.pause_session(20_000);
    r.remove_run(1, true);
    assert_eq!(r.resume_session(30_000), []);
    r.end_session(40_000);
    assert_eq!(r.start_session(50_000), [session(2, 50), run(2, 2, "Dunes", 7, 50), open(2, "Dunes", 7, 50)]);
}

#[test]
fn an_older_session_continued_from_an_emptied_one_is_kept() {
    let mut r = Rules::default();
    play(&mut r, "0 enter Dunes 7; 100 leave; 100 enter Hideout 1; 30000 leave; 30000 enter Strand 9");
    assert_eq!(r.asks_about(), Some(1));
    r.remove_run(2, true);
    assert_eq!(r.answer(true), [SessionsJoined { from: 2, into: 1 }]);
    assert_eq!(r.end_session(30_010_000), [SessionEnded { id: 1, t: 30_010_000 }]);
}
