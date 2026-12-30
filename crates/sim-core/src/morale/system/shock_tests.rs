//! Who stands when he sees a man charge (ADR 0015 §9, amendment of 30 December 2026).

use super::*;
use crate::{
    morale::MoraleState,
    perception::Sighting,
    test_builders::{scenario, soldier},
    types::{ArenaMap, Point},
};

const ROLLS: u32 = 20_000;

/// A Frenchman with `morale`, and `chargers` Germans charging him from 38 m.
fn charged(morale: f64, chargers: u32) -> Vec<Unit> {
    let at = |x: f64, y: u32| Point {
        x,
        y: 10.5 + f64::from(y),
    };
    let mut units = vec![Unit::new(soldier(1, 0, "fr-infantry-1914", at(20.5, 0)))];
    let german = |i| Unit::new(soldier(100 + i, 1, "de-infantry-1914", at(58.5, i)));
    units.extend((0..chargers).map(german));
    units[0].morale.as_mut().unwrap().morale = morale;
    for german in &mut units[1..] {
        german.combat.behavior = Behavior::Charging;
    }
    units
}

/// How many of `ROLLS` tests end in `outcome` for the first of `units`.
fn count(units: &[Unit], inputs: &Inputs, outcome: Shock) -> u32 {
    let sight = |index: usize| Sighting {
        index,
        position: units[index].nav.position,
        body: units[index].body(),
        observed_tick: 0,
        fresh: true,
        range_error: 0.0,
        in_view_since: 0,
    };
    let seen: Vec<Sighting> = (1..units.len()).map(sight).collect();
    let system = MoraleSystem::new(&scenario(ArenaMap::flat(80, 40), vec![]), units);
    let mut rng = 7;
    (0..ROLLS)
        .filter(|_| system.shock_test(0, units, inputs, 0, Some(&seen), &mut rng) == outcome)
        .count() as u32
}

/// Ten friends and his leader by him.
fn supported() -> Inputs {
    Inputs {
        leader_present: true,
        allies: 10,
        ..Inputs::default()
    }
}

#[test]
fn a_steady_man_among_friends_never_runs_from_a_lone_charger() {
    assert_eq!(count(&charged(68.0, 1), &supported(), Shock::Broke), 0);
}

#[test]
fn a_worn_or_outnumbered_man_may_still_run() {
    // 0.45 + 0.15 for his leader + 0.20 for his friends.
    let worn = count(&charged(45.0, 1), &supported(), Shock::Broke);
    assert!((3_600..4_400).contains(&worn), "{worn}");
    // Alone against six: 0.68 - 0.20.
    let alone = count(&charged(68.0, 6), &Inputs::default(), Shock::Broke);
    assert!((9_900..10_900).contains(&alone), "{alone}");
    // However hopeless, one in twenty stands.
    let hopeless = count(&charged(0.0, 6), &Inputs::default(), Shock::Held);
    assert!((800..1_200).contains(&hopeless), "{hopeless}");
}

#[test]
fn even_the_steadiest_charge_may_go_to_ground_when_a_comrade_falls() {
    let mut units = charged(80.0, 1);
    let him = &mut units[0];
    him.combat.behavior = Behavior::Charging;
    let m: &mut MoraleState = him.morale.as_mut().unwrap();
    m.pending_casualty = true;
    let halted = count(&units, &supported(), Shock::GoToGround);
    assert!((800..1_200).contains(&halted), "{halted}");
}
