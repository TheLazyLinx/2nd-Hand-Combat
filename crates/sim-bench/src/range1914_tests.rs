//! The range fixture does what its report says: targets stay up however often they are hit,
//! the prone target lies prone, the fleeting targets are hidden, then seen, then hidden again
//! (straight ahead and on the flank), the incoming fire is area fire that is never aimed at the
//! rifleman, a struck rifleman stays in the fight, and the same seed repeats a trial exactly.

use crate::range1914::*;
use crate::range1914_scenario::scenario;
use sim_core::*;

fn case(range_m: u32, exposure: Exposure, condition: Condition) -> Case {
    Case {
        arm: Arm::Lebel,
        range_m,
        exposure,
        condition,
    }
}

fn sees_target(battle: &Battle) -> bool {
    battle.unit_contacts(SHOOTER).is_some_and(|cs| {
        cs.iter().any(|c| {
            c.enemy_id == FIRST_TARGET && c.source == ContactSource::Seen && c.age_seconds <= 0.5
        })
    })
}

/// Steps `seconds`, keeping the target and rifleman unhurt as the fixture does.
fn run(battle: &mut Battle, seconds: f64, mut each: impl FnMut(&mut Battle)) {
    for _ in 0..(seconds / 0.05) as u32 {
        battle.bench_keep_unhurt(FIRST_TARGET, true);
        battle.bench_keep_unhurt(SHOOTER, false);
        battle.step();
        each(battle);
    }
}

#[test]
fn the_target_stays_up_through_every_hit_and_the_rifleman_fires_ten() {
    let trial = run_trial(case(100, Exposure::Open, Condition::Unopposed), 1);
    assert_eq!(trial.rounds, 10);
    assert!(trial.hits >= 2, "{trial:?}");
    assert_eq!((trial.off_target, trial.other_target_hits), (0, 0));
    assert!(!trial.shooter_fled);
}

#[test]
fn the_line_counts_hits_on_every_man_in_it() {
    let trials: Vec<Trial> = (1..=4)
        .map(|seed| run_trial(case(200, Exposure::Line, Condition::Unopposed), seed))
        .collect();
    assert!(trials.iter().all(|t| t.rounds == 10 && t.off_target == 0));
    assert!(trials.iter().map(|t| t.hits).sum::<u32>() > 0);
    assert!(trials.iter().all(|t| t.other_target_hits <= t.hits));
}

#[test]
fn the_prone_target_lies_prone() {
    let mut battle = Battle::new(scenario(
        case(200, Exposure::Prone, Condition::Unopposed),
        1,
    ))
    .unwrap();
    run(&mut battle, 5.0, |_| {});
    let stance = battle
        .snapshot()
        .units
        .into_iter()
        .find(|u| u.id == FIRST_TARGET)
        .and_then(|u| u.morale)
        .map(|m| m.stance);
    assert_eq!(stance, Some(Stance::Prone));
}

#[test]
fn the_fleeting_targets_are_hidden_then_seen_then_hidden() {
    for exposure in [
        Exposure::Fleeting { seconds: 3 },
        Exposure::FleetingFlank { seconds: 8 },
    ] {
        let mut battle =
            Battle::new(scenario(case(200, exposure, Condition::Unopposed), 1)).unwrap();
        let mut seen_at = Vec::new();
        run(&mut battle, 45.0, |b| {
            if b.tick().is_multiple_of(10) && sees_target(b) {
                seen_at.push(f64::from(b.tick()) * 0.05);
            }
        });
        let (first, last) = (seen_at[0], *seen_at.last().unwrap());
        assert!(
            (12.0..17.0).contains(&first),
            "{exposure:?}: first seen at {first} s"
        );
        assert!(
            (first..first + 14.0).contains(&last),
            "{exposure:?}: last seen at {last} s"
        );
    }
}

#[test]
fn incoming_fire_is_area_fire_never_aimed_at_the_rifleman_who_stays_in_the_fight() {
    let mut battle = Battle::new(scenario(
        case(200, Exposure::Open, Condition::SustainedWithCasualty),
        2,
    ))
    .unwrap();
    battle.record_shots(true);
    let mut incoming = 0;
    run(&mut battle, 60.0, |b| {
        for r in b.take_shot_records() {
            if r.shooter_id != SHOOTER {
                incoming += 1;
                assert_eq!(r.aim, ShotAim::OrderedArea, "{r:?}");
                assert_eq!(r.intended_target_id, None);
            }
        }
        let me = b.snapshot().units.into_iter().find(|u| u.id == SHOOTER);
        assert!(me.is_some_and(|u| u.behavior != Behavior::Incapacitated));
    });
    assert!(incoming > 20, "{incoming} incoming rounds in a minute");
}

#[test]
fn the_same_seed_repeats_a_trial() {
    let c = case(200, Exposure::BehindWall, Condition::Intermittent);
    assert_eq!(run_trial(c, 4), run_trial(c, 4));
}
