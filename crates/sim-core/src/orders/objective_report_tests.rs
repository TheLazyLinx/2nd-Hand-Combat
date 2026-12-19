//! Commander objective reports under fog, including delayed and out-of-order delivery.
use super::*;
use crate::{
    battle::Battle,
    test_builders::{hold_soldier, scenario},
};

#[test]
fn late_runner_cannot_reverse_direct_sight_or_newer_delivery() {
    let mut intel = CommanderIntel::default();
    intel
        .delivered_objective_owners
        .push((1, ObjectiveSight::default()));
    let sight = |owner, capture_tick| ObjectiveSight {
        owner: Some(owner),
        capture_tick,
    };
    for (owner, capture_tick, deliver_tick) in [(0, 900, 1900), (0, 2700, 2800), (1, 1800, 2900)] {
        intel.pending_objectives.push(PendingObjectiveReport {
            zone_id: 1,
            sight: sight(owner, capture_tick),
            deliver_tick,
        });
    }
    // The commander sees the recapture before the first runner arrives.
    intel.confirm_objective(1, sight(1, 1800));
    intel.deliver_objectives(1900);
    assert_eq!(intel.known_objective_owner(1), Some(Some(1)));
    intel.deliver_objectives(2800);
    assert_eq!(intel.known_objective_owner(1), Some(Some(0)));
    intel.deliver_objectives(2900);
    assert!(intel.pending_objectives.is_empty());
    assert_eq!(intel.known_objective_owner(1), Some(Some(0)));
}

#[test]
fn unseen_post_stays_captured_after_first_delayed_report() {
    let point = |x| Point { x, y: 10.5 };
    for include_blind_squad in [false, true] {
        let mut map = ArenaMap::flat(120, 24);
        map.obstacles = [40, 90]
            .map(|x| Obstacle {
                x,
                y: 0,
                width: 1,
                height: 24,
                height_metres: 4.0,
            })
            .to_vec();
        let mut sc = scenario(map, vec![]);
        sc.seed = 42;
        sc.time_limit = Some(240.0);
        sc.officer_mode = Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        });
        for (id, x) in [(1, 10.5), (2, 14.5), (3, 70.5), (4, 105.5)] {
            if id == 2 && !include_blind_squad {
                continue;
            }
            let faction = u32::from(id == 4);
            let mut u = hold_soldier(
                id,
                faction,
                if id == 1 {
                    "fr-officer-1914"
                } else {
                    "infantry"
                },
                point(x),
                Some(id),
            );
            u.doctrine.engagement_distance = Some(5.0);
            u.doctrine.charge_distance = Some(0.0);
            sc.units.push(u);
            sc.groups.push(GroupDefinition {
                id,
                name: format!("Group {id}"),
                faction,
                parent: None,
                leader: Some(id),
                doctrine: Default::default(),
                standing_plan: None,
            });
        }
        for (id, x) in [(1, 70.5), (2, 81.5)] {
            sc.objective_zones.push(ObjectiveZoneDefinition {
                id,
                name: format!("Post {id}"),
                shape: ObjectiveZoneShape::Circle {
                    center: point(x),
                    radius: 3.0,
                },
                hold_seconds: 45.0,
                initial_owner: None,
            });
        }
        let mut battle = Battle::new(sc).unwrap();
        for tick in 1..=2800 {
            battle.step();
            assert_eq!(
                battle.objectives_for_viewer(&Viewer::AllSeeing)[0].owner,
                (tick >= 900).then_some(0)
            );
            assert_eq!(
                battle.objectives_for_viewer(&Viewer::Commander { unit_id: 1 })[0].owner,
                (tick >= 1328).then_some(0),
                "tick {tick}, blind squad {include_blind_squad}"
            );
        }
    }
}
