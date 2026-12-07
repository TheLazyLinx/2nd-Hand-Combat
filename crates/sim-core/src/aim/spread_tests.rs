//! Fire spreading under aiming time (ADR 0026 §1 with `maxShootersPerTarget`): men who are lining
//! up or aiming on a target count against its limit before anyone has fired, and men who chose the
//! same target on the same tick give way to friends ahead of them (lower ID), so a squad spreads
//! its aim instead of all lining up on the nearest enemy.

use super::*;
use crate::{default_factions, Battle};

/// Four French riflemen 2 m apart at x = 10.5 and two unarmed men 150 m and 152 m east, everyone
/// holding; `limit` is the riflemen's `maxShootersPerTarget` (0 = no limit).
fn two_target_battle(limit: u32) -> Battle {
    let hold = |limit: Option<u32>| DoctrineOverrides {
        mission: Some(Mission::Hold),
        fire_posture: Some(FirePosture::Standing),
        fire_tempo: Some(FireTempo::Deliberate),
        tempo_latitude: Some(TempoLatitude::Strict),
        engagement_distance: Some(220.0),
        max_shooters_per_target: limit,
        ..Default::default()
    };
    let mut units: Vec<UnitPlacement> = (1..=4)
        .map(|id| UnitPlacement {
            id,
            faction: 0,
            definition_id: "fr-infantry-1914".into(),
            position: Point {
                x: 10.5,
                y: 12.5 + 2.0 * f64::from(id),
            },
            doctrine: hold(Some(limit)),
            ..Default::default()
        })
        .collect();
    for (id, x, y) in [(50, 160.5, 14.5), (51, 162.5, 20.5)] {
        units.push(UnitPlacement {
            id,
            faction: 1,
            definition_id: "fr-infantry-1914".into(),
            position: Point { x, y },
            doctrine: hold(None),
            loadout: Some(UnitLoadout::Inline { entries: vec![] }),
            ..Default::default()
        });
    }
    Battle::new(Scenario {
        map: ArenaMap::flat(200, 40),
        seed: 7,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    })
    .unwrap()
}

/// The number of riflemen aiming at each enemy (IDs 50 and 51) once all four are lined up, before
/// any shot.
fn aim_split(limit: u32) -> [usize; 2] {
    let mut battle = two_target_battle(limit);
    for _ in 0..400 {
        battle.step();
        let tick = battle.tick();
        let riflemen: Vec<&Unit> = battle
            .units_for_test()
            .iter()
            .filter(|u| u.placement.faction == 0)
            .collect();
        assert!(
            riflemen.iter().all(|u| u.combat.fire_target.is_none()),
            "the riflemen line up and aim before anyone fires"
        );
        if riflemen
            .iter()
            .all(|u| u.combat.aim.target.is_some() && tick >= u.combat.aim.aim_from_tick)
        {
            let on = |id| {
                riflemen
                    .iter()
                    .filter(|u| u.combat.aim.target == Some(timing::AimKey::Unit(id)))
                    .count()
            };
            return [on(50), on(51)];
        }
    }
    panic!("the riflemen never all lined up");
}

#[test]
fn without_a_limit_every_rifleman_aims_at_the_nearest_enemy() {
    assert_eq!(aim_split(0), [4, 0]);
}

#[test]
fn two_shooters_per_target_splits_the_squad_before_anyone_has_fired() {
    assert_eq!(aim_split(2), [2, 2]);
}
