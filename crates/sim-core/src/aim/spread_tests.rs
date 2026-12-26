//! Fire spreading under aiming time (ADR 0026 §1 with `maxShootersPerTarget`): men who are lining
//! up or aiming on a target count against its limit before anyone has fired, and men who chose the
//! same target on the same tick give way to friends ahead of them (lower ID), so a squad spreads
//! its aim instead of all lining up on the nearest enemy.

use super::*;
use crate::{aim::timing::AimState, definitions::TUNING, Battle};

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
        seed: 7,
        ..crate::test_builders::scenario(ArenaMap::flat(200, 40), units)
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

/// The riflemen's IDs with a limit of 2, once all four are lined up two on each enemy: the pair on
/// enemy 50, then the pair on enemy 51.
fn split_battle() -> (Battle, [u32; 2], [u32; 2]) {
    let mut battle = two_target_battle(2);
    for _ in 0..400 {
        battle.step();
        let on = |id| -> Vec<u32> {
            battle
                .units_for_test()
                .iter()
                .filter(|u| {
                    u.combat.aim.target == Some(timing::AimKey::Unit(id))
                        && battle.tick() >= u.combat.aim.aim_from_tick
                })
                .map(|u| u.placement.id)
                .collect()
        };
        if let ([a, b], [c, d]) = (&on(50)[..], &on(51)[..]) {
            return (battle, [*a, *b], [*c, *d]);
        }
    }
    panic!("the riflemen never split two and two");
}

/// The enemy rifleman `id` picks on the next tick with both in his sight, after `change` has set
/// the men's aims for that tick.
fn picks(battle: &Battle, id: u32, change: impl Fn(&mut AimState, u32, u32)) -> u32 {
    let tick = battle.tick() + 1;
    let mut units = battle.units_for_test().to_vec();
    for u in &mut units {
        change(&mut u.combat.aim, u.placement.id, tick);
    }
    let index = |id| units.iter().position(|u| u.placement.id == id).unwrap();
    let observed = [50, 51].map(|enemy| Sighting {
        index: index(enemy),
        position: units[index(enemy)].nav.position,
        body: units[index(enemy)].body(),
        observed_tick: tick,
        fresh: true,
        range_error: 0.0,
        in_view_since: 0,
    });
    let map = ArenaMap::flat(200, 40);
    let cache = crate::terrain::TerrainCache::new(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let shooter = &units[index(id)];
    let target = select_fire(
        &AimContext {
            unit_idx: index(id),
            unit: shooter,
            units: &units,
            spatial: &spatial,
            terrain: cache.view(&map),
            tick,
            observed: &observed,
        },
        shooter.inventory.held_weapon_spec().unwrap(),
        1.0,
        true,
        false,
    );
    match target {
        Some(AimTarget::Unit { target_idx, .. }) => units[target_idx].placement.id,
        other => panic!("he picks one of the two men, not {other:?}"),
    }
}

#[test]
fn a_friend_who_has_left_his_aim_frees_his_place_on_the_target() {
    let (battle, [friend, _], [chooser, _]) = split_battle();
    let left_for = |ticks: u32| {
        picks(&battle, chooser, |aim, id, tick| {
            if id == friend {
                aim.on_tick = tick - ticks;
            } else if id == chooser {
                aim.interrupt();
            }
        })
    };
    let lapse = TUNING.sight_far_refresh_ticks;
    assert_eq!(left_for(1), 51, "both friends still aim at the nearer man");
    assert_eq!(left_for(lapse), 51, "an aim lasts a far sample interval");
    assert_eq!(left_for(lapse + 1), 50, "a lapsed aim holds no place");
}

#[test]
fn a_man_back_from_a_lapsed_aim_takes_his_old_target_only_if_there_is_room() {
    let (battle, [back, _], [moved, _]) = split_battle();
    let after = |ticks: u32, place_taken: bool| {
        picks(&battle, back, |aim, id, tick| {
            if id == back {
                aim.on_tick = tick - ticks;
            } else if id == moved && place_taken {
                aim.target = Some(timing::AimKey::Unit(50));
            }
        })
    };
    let lapsed = TUNING.sight_far_refresh_ticks + 1;
    assert_eq!(after(1, true), 50, "a man still aiming keeps his target");
    assert_eq!(after(lapsed, false), 50, "his place is still open");
    assert_eq!(after(lapsed, true), 51, "a friend has taken his place");
}

#[test]
fn with_every_target_at_the_limit_the_extra_men_share_themselves_out() {
    assert_eq!(aim_split(1), [2, 2]);
}
