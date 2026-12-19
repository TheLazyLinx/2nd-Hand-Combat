//! Ducking between shots (ADR 0027 Phase 3) with the 1914 specs: a rifleman fitted over a low
//! wall gets down below it while his rifle cycles, is back up whenever he fires, and keeps his
//! fight (he holds his sightings while down); in the open there is nothing to duck behind.

use super::posture::{duel, low_wall, FRENCH, GERMAN};
use super::*;

/// Steps `seconds`, returning (ticks ducked, shots fired while ducked, shots fired, ticks the
/// rifleman left `Engaging` once engaged, lowest body height while ducked). The German target is
/// kept unhurt, so a lucky early hit does not end the duel.
fn watch(battle: &mut Battle, seconds: f64) -> (u32, u32, u32, u32, f64) {
    let (mut ducked, mut shots_down, mut shots, mut lapses) = (0, 0, 0, 0);
    let mut low = f64::INFINITY;
    let mut engaged = false;
    for _ in 0..(seconds / STEP) as usize {
        let before = unit_by_id(battle, FRENCH).combat.shots;
        let was_ducked = unit_by_id(battle, FRENCH).combat.duck.ducked;
        battle.bench_keep_unhurt(GERMAN, true);
        battle.step();
        let me = unit_by_id(battle, FRENCH);
        let fired = me.combat.shots - before;
        shots += fired;
        if was_ducked && me.combat.duck.ducked {
            shots_down += fired;
        }
        if me.combat.duck.ducked {
            ducked += 1;
            low = low.min(me.body().body_height());
        }
        engaged |= me.combat.behavior == Behavior::Engaging;
        if engaged && me.combat.behavior != Behavior::Engaging {
            lapses += 1;
        }
    }
    (ducked, shots_down, shots, lapses, low)
}

#[test]
fn rifleman_behind_a_wall_ducks_while_his_rifle_cycles_and_rises_to_fire() {
    let mut b = duel(140.5, vec![low_wall(22, 6, 9, 0.9)], |_| {});
    let (ducked, shots_down, shots, lapses, low) = watch(&mut b, 30.0);
    assert!(shots >= 3, "keeps firing over the wall, {shots} shots");
    assert!(ducked >= 40, "ducks between shots, {ducked} ticks down");
    assert_eq!(shots_down, 0, "never fires while down");
    assert!(low < 0.9, "down below the 0.9 m wall, body {low}");
    assert_eq!(lapses, 0, "holds his sightings and his fight while down");
}

#[test]
fn rifleman_in_the_open_never_ducks() {
    let mut b = duel(140.5, vec![], |_| {});
    let (ducked, _, shots, _, _) = watch(&mut b, 30.0);
    assert!(shots >= 3);
    assert_eq!(
        ducked, 0,
        "prone in the open, he has no cover to duck behind"
    );
}
