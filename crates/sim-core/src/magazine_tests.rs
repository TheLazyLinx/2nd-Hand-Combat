//! Out-of-contact magazine top-ups with the 1914 catalog (ADR 0016 §3): a Gewehr 98 left with a
//! partly filled box is thumbed full one cartridge at a time, while a C96, whose charger is its
//! only way in, keeps its partial load until it is empty.

use crate::{
    battle::Battle,
    definitions::{default_factions, STEP},
    types::*,
};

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
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            unit(1, 1, definition, 20.5),
            unit(2, 0, "fr-infantry-1914", 350.5),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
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
