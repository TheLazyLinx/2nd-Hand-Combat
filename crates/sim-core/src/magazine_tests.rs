//! Out-of-contact magazine top-ups with the 1914 catalog (ADR 0016 §3): a Gewehr 98 left with a
//! partly filled box is thumbed full one cartridge at a time, while a C96, whose charger is its
//! only way in, keeps its partial load until it is empty.

use crate::{battle::Battle, definitions::STEP, types::*};

/// A German soldier of `definition` with nobody in sight (the only enemy is boxed in 300 m away).
fn alone(definition: &str) -> Battle {
    let mut map = ArenaMap::flat(384, 20);
    map.patrol.clear();
    for (x, y, w, h) in [
        (349, 9, 3, 1),
        (349, 11, 3, 1),
        (349, 10, 1, 1),
        (351, 10, 1, 1),
    ] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: w,
            height: h,
            height_metres: 2.4,
        });
    }
    let unit = |id, faction, def: &str, x| UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: Point { x, y: 10.5 },
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        ..Default::default()
    };
    Battle::new(Scenario {
        seed: 5,
        ..crate::test_builders::scenario(
            map,
            vec![
                unit(1, 1, definition, 20.5),
                unit(2, 0, "fr-infantry-1914", 350.5),
            ],
        )
    })
    .unwrap()
}

/// Empties all but `left` rounds, then steps `seconds`; returns each load increase as
/// (rounds added, action cooldown set) and the final load.
fn top_up_after(definition: &str, left: u32, seconds: f64) -> (Vec<(u32, u32)>, u32) {
    let mut b = alone(definition);
    b.step();
    let me = b
        .units_mut_for_test()
        .iter_mut()
        .find(|u| u.placement.id == 1)
        .unwrap();
    me.combat.weapons[0].loaded = left;
    let mut last = left;
    let mut loads = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        b.step();
        let me = b
            .units_for_test()
            .iter()
            .find(|u| u.placement.id == 1)
            .unwrap();
        let now = me.combat.weapons[0].loaded;
        if now > last {
            loads.push((now - last, me.combat.action_cooldown));
        }
        last = now;
    }
    (loads, last)
}

#[test]
fn gewehr_98_tops_up_a_partly_filled_box_one_cartridge_at_a_time_out_of_contact() {
    let (loads, loaded) = top_up_after("de-infantry-1914", 2, 10.0);
    assert_eq!(loaded, 5, "thumbed full: {loads:?}");
    assert_eq!(loads, vec![(1, 40); 3], "three single rounds, 2 s each");
}

#[test]
fn c96_charger_only_pistol_keeps_its_partial_load_out_of_contact() {
    let (loads, loaded) = top_up_after("de-officer-1914", 4, 10.0);
    assert!(loads.is_empty(), "{loads:?}");
    assert_eq!(loaded, 4);
}

/// Rounds a German rifleman left with four has thumbed in by `seconds` after `disturb` last
/// happened to him.
fn topped_up_within(seconds: f64, disturb: impl Fn(&mut crate::unit::Unit, u32)) -> u32 {
    let mut b = alone("de-infantry-1914");
    b.step();
    let tick = b.tick();
    let me = &mut b.units_mut_for_test()[0];
    me.combat.weapons[0].loaded = 4;
    disturb(me, tick);
    for _ in 0..(seconds / STEP) as usize {
        b.step();
    }
    b.units_for_test()[0].combat.weapons[0].loaded - 4
}

#[test]
fn a_man_whose_enemy_has_just_ducked_out_of_sight_keeps_his_rifle_ready() {
    let saw_one = |me: &mut crate::unit::Unit, tick| me.perception.last_contact = tick;
    assert_eq!(topped_up_within(9.0, saw_one), 0, "still in the fight");
    assert_eq!(topped_up_within(11.0, saw_one), 1, "a lull");
}

#[test]
fn a_man_under_fire_keeps_his_rifle_ready() {
    let shot_at = |me: &mut crate::unit::Unit, _| {
        me.morale.as_mut().expect("1914 morale").suppression = 90.0;
    };
    assert_eq!(topped_up_within(3.0, shot_at), 0);
    assert_eq!(topped_up_within(3.0, |_, _| {}), 1, "nobody shooting");
}

#[test]
fn a_man_who_has_just_fired_at_a_suspected_enemy_keeps_his_rifle_ready() {
    let fired = |me: &mut crate::unit::Unit, tick| {
        me.combat.revealed_until = tick + crate::definitions::REVEAL_TICKS;
    };
    assert_eq!(topped_up_within(9.0, fired), 0, "still in the fight");
    assert_eq!(topped_up_within(11.0, fired), 1, "a lull");
}
