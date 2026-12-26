//! The conduct collector counts what it says it counts: each fault is written out tick by tick as
//! records, next to the ordinary conduct it must not be confused with.

use crate::conduct1914::{Collector, Conduct, Fault};
use sim_core::*;

/// A sound man standing at the origin who saw an enemy at tick 1.
fn man() -> ConductRecord {
    ConductRecord {
        unit_id: 7,
        faction: 0,
        position: Point { x: 0.0, y: 0.0 },
        behavior: Behavior::Defending,
        stance: Stance::Prone,
        able: true,
        broken: false,
        moved: false,
        shots: 0,
        last_contact: 1,
        suppressed: false,
        hands_busy: false,
        digging: false,
        dressing: None,
    }
}

/// Feeds one man's ticks to a collector, from tick 1.
fn watch(ticks: impl IntoIterator<Item = ConductRecord>) -> Conduct {
    let mut collector = Collector::default();
    for (i, record) in ticks.into_iter().enumerate() {
        collector.men(i as u32 + 1, &[record]);
    }
    collector.sides[&0].clone()
}

/// He stands a tick, walks `ticks` ticks of 0.1 m, and stops.
fn walk(ticks: u32, base: &ConductRecord) -> Vec<ConductRecord> {
    (0..=ticks + 1)
        .map(|i| ConductRecord {
            position: Point {
                x: 0.1 * f64::from(i.min(ticks)),
                y: 0.0,
            },
            moved: (1..=ticks).contains(&i),
            ..base.clone()
        })
        .collect()
}

#[test]
fn a_move_under_a_metre_and_a_half_is_a_shuffle() {
    let short = watch(walk(5, &man()));
    assert_eq!((short.moves, short.short_moves), (1, 1));
    assert_eq!(short.examples[&Fault::ShortMove][0].id, 7);
    let long = watch(walk(40, &man()));
    assert_eq!((long.moves, long.short_moves), (1, 0));
}

#[test]
fn only_moves_begun_in_contact_and_finished_on_his_feet_count() {
    let quiet = ConductRecord {
        last_contact: 0,
        ..man()
    };
    assert_eq!(watch(walk(5, &quiet)).moves, 0);
    let mut shot_down = walk(5, &man());
    shot_down.last_mut().unwrap().able = false;
    assert_eq!(watch(shot_down).moves, 0);
}

fn behaviours(spans: &[(Behavior, usize)]) -> Vec<ConductRecord> {
    spans
        .iter()
        .flat_map(|(behavior, ticks)| {
            std::iter::repeat_n(
                ConductRecord {
                    behavior: behavior.clone(),
                    ..man()
                },
                *ticks,
            )
        })
        .collect()
}

#[test]
fn going_back_at_once_is_one_change_of_mind_and_seeing_it_through_is_none() {
    use Behavior::{Defending, Investigating, Searching};
    let count = |spans: &[(Behavior, usize)]| -> u32 {
        watch(behaviours(spans)).changes_of_mind.values().sum()
    };
    assert_eq!(
        count(&[(Defending, 5), (Investigating, 5), (Defending, 5)]),
        1
    );
    let twice = [
        (Defending, 5),
        (Investigating, 5),
        (Defending, 5),
        (Investigating, 5),
        (Defending, 5),
    ];
    assert_eq!(count(&twice), 2);
    assert_eq!(
        count(&[(Defending, 5), (Investigating, 40), (Defending, 5)]),
        0
    );
    assert_eq!(
        count(&[(Defending, 5), (Investigating, 5), (Searching, 5)]),
        0
    );
}

#[test]
fn a_rise_is_undone_only_when_he_soon_goes_down_again() {
    let postures = |spans: &[(Stance, usize)]| {
        let ticks = spans.iter().flat_map(|&(stance, ticks)| {
            std::iter::repeat_n(ConductRecord { stance, ..man() }, ticks)
        });
        let c = watch(ticks);
        (c.rises, c.rises_undone)
    };
    use Stance::{Kneeling, Prone, Standing};
    assert_eq!(postures(&[(Prone, 3), (Standing, 20), (Prone, 3)]), (1, 1));
    assert_eq!(postures(&[(Prone, 3), (Kneeling, 100), (Prone, 3)]), (1, 0));
    assert_eq!(postures(&[(Standing, 3), (Prone, 20)]), (0, 0));
}

#[test]
fn digging_counts_as_busy_only_while_his_hands_are() {
    let dig = |hands_busy| ConductRecord {
        digging: true,
        hands_busy,
        ..man()
    };
    let c = watch([man(), dig(false), dig(false), dig(true), man()]);
    assert_eq!((c.dig_ticks, c.dig_busy_ticks), (3, 1));
}

#[test]
fn dressings_are_told_apart_by_patient_state_and_end() {
    let dress = |comrade, broken| ConductRecord {
        broken,
        dressing: Some(DressingRecord {
            comrade,
            done_tick: 4,
        }),
        ..man()
    };
    // Begun on tick 2, done on tick 4.
    let c = watch([man(), dress(true, false), dress(true, false), man()]);
    let t = c.comrade_dressings;
    assert_eq!((t.begun, t.finished, t.begun_in_contact), (1, 1, 1));
    assert_eq!(c.own_dressings.begun, 0);
    // Dropped on tick 3.
    let c = watch([man(), dress(false, true), man()]);
    let t = c.own_dressings;
    assert_eq!((t.begun, t.finished, t.begun_broken), (1, 0, 1));
    assert!(c.examples.contains_key(&Fault::DressingDropped));
}

#[test]
fn a_prisoner_seeing_to_his_wound_is_no_broken_man_at_fault() {
    let prisoner = |dressing| ConductRecord {
        able: false,
        broken: true,
        behavior: Behavior::Surrendered,
        dressing,
        ..man()
    };
    let bandaging = Some(DressingRecord {
        comrade: false,
        done_tick: 3,
    });
    let c = watch([prisoner(None), prisoner(bandaging), prisoner(None)]);
    let t = c.own_dressings;
    assert_eq!((t.begun, t.finished, t.begun_broken), (1, 1, 0));
    assert!(!c.examples.contains_key(&Fault::DressesWhileBroken));
}

#[test]
fn walking_back_the_way_he_came_is_turning_back_and_a_corner_is_not() {
    let steps = |turn: (f64, f64), rest: usize| {
        let mut p = Point { x: 0.0, y: 0.0 };
        let mut out = vec![man()];
        let mut go = |(dx, dy): (f64, f64), n: usize, moved: bool| {
            for _ in 0..n {
                p = Point {
                    x: p.x + dx,
                    y: p.y + dy,
                };
                out.push(ConductRecord {
                    position: p,
                    moved,
                    ..man()
                });
            }
        };
        go((0.1, 0.0), 10, true);
        go((0.0, 0.0), rest, false);
        go(turn, 10, true);
        watch(out)
    };
    let back = steps((-0.1, 0.0), 0);
    assert_eq!((back.turns_back, back.walk_ticks), (1, 20));
    assert_eq!(back.examples[&Fault::TurnedBack].len(), 1);
    assert_eq!(steps((0.0, 0.1), 0).turns_back, 0, "a corner");
    assert_eq!(steps((-0.1, 0.0), 60).turns_back, 0, "after a halt of 3 s");
}

#[test]
fn a_gun_is_counted_under_the_first_thing_that_keeps_it_silent() {
    let mut scenario = crate::report1914_variants::preset_scenario("la-ferte-1914");
    scenario.seed = 1;
    let mut battle = Battle::new(scenario).unwrap();
    battle.step();
    let mut gun = battle.mounts_for_viewer(&Viewer::AllSeeing).remove(0);
    let mut records = Vec::new();
    battle.conduct(&mut records);
    gun.faction = Some(0);
    (gun.state, gun.gunner_id) = (MountStateKind::Emplaced, Some(7));
    let packed = EmplacedWeaponSnapshot {
        state: MountStateKind::Packed,
        ..gun.clone()
    };
    let unmanned = EmplacedWeaponSnapshot {
        gunner_id: None,
        ..packed.clone()
    };
    let dry = EmplacedWeaponSnapshot {
        loaded_rounds: Some(0),
        reserve_rounds: Some(0),
        ..unmanned.clone()
    };
    let wrecked = EmplacedWeaponSnapshot {
        destroyed: true,
        ..gun.clone()
    };
    let mut collector = Collector::default();
    collector.men(1, &records);
    collector.guns(1, &[gun, packed, unmanned, dry, wrecked]);
    let time = collector.sides[&0].guns;
    assert_eq!(
        (time.ready, time.not_set_up, time.unmanned, time.dry),
        (1, 1, 1, 1)
    );
    assert_eq!(time.total(), 4, "a wrecked gun is not counted");
}

#[test]
fn an_unmanned_gun_is_neglected_only_with_a_sound_man_of_its_side_near() {
    let mut battle =
        Battle::new(crate::report1914_variants::preset_scenario("la-ferte-1914")).unwrap();
    battle.step();
    let gun = EmplacedWeaponSnapshot {
        gunner_id: None,
        faction: Some(0),
        position: Point { x: 20.0, y: 0.0 },
        ..battle.mounts_for_viewer(&Viewer::AllSeeing).remove(0)
    };
    let neglected = |man: ConductRecord| {
        let enemy = ConductRecord {
            unit_id: 8,
            faction: 1,
            position: gun.position,
            ..self::man()
        };
        let mut collector = Collector::default();
        collector.men(1, &[man, enemy]);
        collector.guns(1, std::slice::from_ref(&gun));
        let side = &collector.sides[&0];
        assert_eq!(side.guns.unmanned, 1);
        assert_eq!(
            side.examples.contains_key(&Fault::GunNeglected),
            side.guns.neglected == 1
        );
        side.guns.neglected
    };
    assert_eq!(neglected(man()), 1);
    let far = Point { x: -20.0, y: 0.0 };
    for unfit in [
        ConductRecord {
            position: far,
            ..man()
        },
        ConductRecord {
            broken: true,
            ..man()
        },
        ConductRecord {
            able: false,
            ..man()
        },
    ] {
        assert_eq!(neglected(unfit), 0);
    }
}

#[test]
fn a_real_battle_reports_every_man_and_repeats() {
    let scenario = || {
        let mut s = crate::report1914_variants::preset_scenario("bois-le-comte-1914");
        s.time_limit = Some(20.0);
        s
    };
    let men = scenario().units.len() as u64;
    let sides = crate::conduct1914::run_conduct(scenario(), 2);
    let able: u64 = sides.values().map(|c| c.able_ticks).sum();
    // Every man but those hit is able on every tick after the first.
    assert!(able <= men * 399 && able > men * 300, "{able}");
    assert_eq!(sides, crate::conduct1914::run_conduct(scenario(), 2));
}
