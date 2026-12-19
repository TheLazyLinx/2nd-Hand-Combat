//! Observed aim (BAL-1 step 2): a rifleman aims at what he observed. On a held far sighting that
//! is the sampled position and posture, never where the man has gone since; on a fresh sighting
//! it is the man as he is.

use super::*;
use crate::{catalog, Battle};

fn soldier(id: u32, faction: u32, def: &str, pos: Point) -> Unit {
    let mut u = Unit::new(UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: pos,
        doctrine: catalog().default_doctrine.into(),
        ..Default::default()
    });
    u.combat.behavior = Behavior::Defending;
    u
}

const SHOOTER_AT: Point = Point { x: 10.5, y: 20.5 };
const SAMPLED_AT: Point = Point { x: 210.5, y: 20.5 };

/// The direct target a French rifleman picks from `sighting` of a German whose live position is
/// `live`, on open ground.
fn pick(live: Point, sighting: impl Fn(&[Unit]) -> Sighting) -> Option<AimTarget> {
    let map = ArenaMap::flat(320, 60);
    let units = vec![
        soldier(1, 0, "fr-infantry-1914", SHOOTER_AT),
        soldier(2, 1, "de-infantry-1914", live),
    ];
    let cache = crate::terrain::TerrainCache::without_neighbors(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let weapon = crate::definitions::weapon_spec(units[0].inventory.held_weapon_entry().unwrap().1);
    select_fire(
        &AimContext {
            unit_idx: 0,
            unit: &units[0],
            units: &units,
            spatial: &spatial,
            terrain: cache.view(&map),
            tick: 20,
            observed: &[sighting(&units)],
        },
        weapon,
        1.0,
        true,
        false,
    )
}

fn held(units: &[Unit]) -> Sighting {
    Sighting {
        index: 1,
        position: SAMPLED_AT,
        body: units[1].body(),
        observed_tick: 15,
        fresh: false,
        range_error: 0.0,
        in_view_since: 0,
    }
}

#[test]
fn a_held_sighting_is_aimed_at_its_sample_wherever_the_man_has_gone() {
    let mut picks = [
        Point { x: 212.5, y: 26.5 },
        Point { x: 300.5, y: 55.5 },
        SAMPLED_AT,
    ]
    .map(|live| pick(live, held));
    for p in &picks {
        match p {
            Some(AimTarget::Unit {
                aim_pos,
                fresh,
                target_idx,
                ..
            }) => {
                assert_eq!((*aim_pos, *fresh, *target_idx), (SAMPLED_AT, false, 1));
            }
            other => panic!("{other:?}"),
        }
    }
    // Nothing about the choice depends on where he is now.
    let key = |t: &mut Option<AimTarget>| format!("{t:?}");
    let first = key(&mut picks[0]);
    assert!(picks.iter_mut().all(|p| key(p) == first));
}

#[test]
fn a_fresh_sighting_is_aimed_at_the_man_as_he_is() {
    let live = Point { x: 150.5, y: 30.5 };
    let fresh = |units: &[Unit]| Sighting {
        index: 1,
        position: live,
        body: units[1].body(),
        observed_tick: 20,
        fresh: true,
        range_error: 0.0,
        in_view_since: 0,
    };
    match pick(live, fresh) {
        Some(AimTarget::Unit { aim_pos, fresh, .. }) => assert_eq!((aim_pos, fresh), (live, true)),
        other => panic!("{other:?}"),
    }
}

/// A rifleman at 200 m fires on a man walking across his front. Between his far-sight samples he
/// holds the last one, so each round is aimed where the man was at a sample no more than one
/// refresh interval old, not where he is when it is fired.
#[test]
fn rounds_at_a_man_walking_between_samples_go_where_he_was_seen() {
    let units = vec![
        UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "fr-infantry-1914".into(),
            position: SHOOTER_AT,
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(260.0),
                ..Default::default()
            },
            ..Default::default()
        },
        UnitPlacement {
            id: 2,
            faction: 1,
            definition_id: "de-infantry-1914".into(),
            position: Point { x: 210.5, y: 5.5 },
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
            loadout: Some(UnitLoadout::Inline { entries: vec![] }),
            ..Default::default()
        },
    ];
    let mut battle = Battle::new(crate::test_builders::scenario(
        ArenaMap::flat(230, 60),
        units,
    ))
    .unwrap();
    battle.record_shots(true);
    let refresh = crate::definitions::TUNING.sight_far_refresh_ticks as usize;
    let mut history: Vec<Point> = Vec::new();
    let (mut rounds, mut behind) = (0, 0);
    for _ in 0..1600 {
        {
            let target = &mut battle.units_mut_for_test()[1];
            target.vitals.wounds = None;
            (target.vitals.hp, target.vitals.max_hp) = (10_000.0, 10_000.0);
            // A steady 1 m/s walk across the line of fire.
            target.nav.position.y += 0.05;
            history.push(target.nav.position);
        }
        battle.step();
        let now = *history.last().unwrap();
        for r in battle.take_shot_records() {
            if r.shooter_id != 1 {
                continue;
            }
            rounds += 1;
            let window = &history[history.len().saturating_sub(refresh + 1)..];
            assert!(
                window.contains(&r.aim_point),
                "round aimed at {:?}, not where he was in the last {refresh} ticks",
                r.aim_point
            );
            behind += usize::from(r.aim_point != now);
        }
    }
    assert!(rounds >= 3, "{rounds} rounds");
    assert!(
        behind >= 1,
        "every round followed him live ({rounds} rounds)"
    );
}
