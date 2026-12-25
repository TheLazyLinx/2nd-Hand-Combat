//! Each count on rounds and fights written out by hand, next to what it must not count.

use super::*;

const FIRER: u32 = 7;

fn at(x: f64) -> Point {
    Point { x, y: 0.0 }
}

/// A round `FIRER` aims from the origin at a man 200 m off; it strikes the ground at `stops_at`.
fn round(aim: ShotAim, stops_at: f64) -> ShotRecord {
    ShotRecord {
        tick: 1,
        shooter_id: FIRER,
        weapon_id: "test",
        mounted: false,
        aim,
        intended_target_id: None,
        origin: at(0.0),
        aim_point: at(200.0),
        impact: at(stops_at),
        impact_kind: ImpactKind::Ground,
        hit_unit_id: None,
        friendly_fire: false,
    }
}

/// The French counts after `shots`, all fired by one Frenchman.
fn count(shots: &[ShotRecord]) -> Conduct {
    let scenario = crate::report1914_variants::preset_scenario("bois-le-comte-1914");
    let mut men = Vec::new();
    Battle::new(scenario).unwrap().conduct(&mut men);
    men.truncate(1);
    (men[0].unit_id, men[0].faction) = (FIRER, 0);
    let mut sides = BTreeMap::new();
    RoundsCollector::default().count(&mut sides, &men, shots);
    sides.remove(&0).unwrap_or_default()
}

#[test]
fn only_a_round_into_the_ground_or_a_wall_close_by_stops_short() {
    let near = round(ShotAim::Direct, 20.0);
    let hit = ShotRecord {
        hit_unit_id: Some(9),
        ..near.clone()
    };
    let point_blank = ShotRecord {
        aim_point: at(30.0),
        ..near.clone()
    };
    let gun = ShotRecord {
        mounted: true,
        ..near.clone()
    };
    let c = count(&[near, hit, point_blank, gun, round(ShotAim::Direct, 60.0)]);
    assert_eq!((c.rounds.aimed, c.rounds.aimed_short), (4, 1));
    assert_eq!(c.examples[&Fault::RoundStoppedShort].len(), 1);
    let c = count(&[
        round(ShotAim::OrderedArea, 20.0),
        round(ShotAim::SuspectedArea, 180.0),
    ]);
    assert_eq!((c.rounds.area, c.rounds.area_short), (2, 1));
}

#[test]
fn an_aimed_shot_ends_a_run_of_blind_rounds() {
    let blind = |n| vec![round(ShotAim::SuspectedArea, 180.0); n];
    let mut shots = blind(9);
    shots.push(round(ShotAim::Direct, 180.0));
    shots.extend(blind(4));
    let c = count(&shots);
    assert_eq!(c.rounds.most_blind, 9);
    assert!(!c.examples.contains_key(&Fault::BlindRounds));
    assert!(count(&blind(10)).examples.contains_key(&Fault::BlindRounds));
}

#[test]
fn a_stand_off_runs_until_a_man_is_lost_and_pauses_in_a_lull() {
    let mut watch = StandOff::default();
    let mut tick = 0;
    let mut run = |seconds: f64, fired: bool, sound: usize| {
        for _ in 0..(seconds / TICK_SECONDS).round() as u32 {
            tick += 1;
            watch.count(tick, fired, sound);
        }
        watch.longest_seconds().round()
    };
    assert_eq!(run(100.0, false, 20), 0.0, "nobody has fired");
    assert_eq!(run(50.0, true, 20), 50.0);
    assert_eq!(run(100.0, false, 20), 80.0, "a lull counts for 30 s");
    assert_eq!(run(20.0, true, 20), 100.0);
    assert_eq!(run(60.0, true, 19), 100.0, "a man lost");
    assert_eq!(run(60.0, true, 19), 120.0);
}
