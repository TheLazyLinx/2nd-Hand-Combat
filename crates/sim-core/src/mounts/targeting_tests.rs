//! Native behavioral tests for heavy-MG target priority: a crew under fire answers the rifleman
//! shooting at it before a nearer enemy that is not, and before its ordered beaten zone; under
//! `FireDiscipline::HoldFire` it stays silent until fired upon.

use super::super::tests::{crew_unit, mg_scenario};
use crate::{
    aim::timing::{AimKey, AimState},
    types::*,
    Battle,
};

const GUNNER: u32 = 1;
const NEAR_PASSIVE: u32 = 10;
const FAR_RIFLEMAN: u32 = 11;

/// Runs an MG 08 crew against a pistol-armed officer at 80 m and, at 130 m, either a rifleman
/// (who fires on the crew) or a second officer (who cannot); with `beaten_zone`, the team's
/// standing plan sweeps an empty in-arc zone. Returns the unit ID the MG's first burst on or
/// after the farther enemy's first shot was aimed at (`None` for a beaten-zone burst; the very
/// first burst if that enemy never fires), and whether the nearer enemy was still standing.
fn first_burst_target(far_rifleman_engages: bool, beaten_zone: bool) -> (Option<u32>, bool) {
    first_burst(far_rifleman_engages, beaten_zone, FireDiscipline::AtWill).unwrap_or_else(|| {
        panic!("MG never fired a qualifying burst (far rifleman engages: {far_rifleman_engages})")
    })
}

/// As `first_burst_target`, with the team under `discipline`; `None` if the gun never fires.
fn first_burst(
    far_rifleman_engages: bool,
    beaten_zone: bool,
    discipline: FireDiscipline,
) -> Option<(Option<u32>, bool)> {
    let map = ArenaMap::flat(200, 60);
    // Officers carry a ~50 m pistol, so they cannot answer the gun; only a rifleman can.
    let units = vec![
        crew_unit(
            1,
            0,
            "de-mg-crew-1914",
            Point { x: 20.5, y: 30.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "de-mg-crew-1914",
            Point { x: 19.5, y: 31.3 },
            Some(1),
            vec![],
        ),
        crew_unit(
            NEAR_PASSIVE,
            1,
            "fr-officer-1914",
            Point { x: 100.5, y: 26.5 },
            None,
            vec![],
        ),
        crew_unit(
            FAR_RIFLEMAN,
            1,
            if far_rifleman_engages {
                "fr-infantry-1914"
            } else {
                "fr-officer-1914"
            },
            Point { x: 150.5, y: 34.5 },
            None,
            vec![],
        ),
    ];
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG 08 Team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            fire_discipline: Some(discipline),
            ..Default::default()
        },
        standing_plan: beaten_zone.then(|| OrderPlan {
            steps: vec![OrderStep {
                payload: OrderPayload::FireOnBeatenZone {
                    center: Point { x: 100.5, y: 45.5 },
                    radius: 8.0,
                },
                advance_when: StepCompletion::Immediate,
            }],
            contingencies: vec![],
        }),
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: Point { x: 20.5, y: 30.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map, 11, units, groups, mounts, None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut battle = Battle::new(sc).expect("mg scenario starts");
    // The rifleman has identified the gunner and has his sights on him before the opening:
    // without it, the gun cuts him down before he has lined up his first shot (ADR 0026 §1), and
    // the priority goes untested. The gunner has identified the rifleman too (`recognition.rs`),
    // so what is tested is whom he answers, not how soon he makes the man out.
    for u in battle.units_mut_for_test() {
        if far_rifleman_engages && u.placement.id == FAR_RIFLEMAN {
            u.combat.aim = AimState {
                target: Some(AimKey::Unit(GUNNER)),
                ..AimState::default()
            };
        }
    }
    if far_rifleman_engages {
        battle.identify_for_test(FAR_RIFLEMAN, GUNNER);
        battle.identify_for_test(GUNNER, FAR_RIFLEMAN);
    }

    let unit = |battle: &Battle, id: u32| {
        battle
            .units_for_test()
            .iter()
            .find(|u| u.placement.id == id)
            .cloned()
            .expect("unit present")
    };
    let mut rounds_at_trigger: Option<u32> = None;
    for _ in 0..600 {
        // Rifle fire resolves before mount fire within a tick, so a burst in the same tick as
        // the rifleman's first shot already counts as answering it.
        let rounds_before = battle.mounts_for_test()[0].shots_fired;
        battle.step();
        let rounds = battle.mounts_for_test()[0].shots_fired;
        let triggered = !far_rifleman_engages || unit(&battle, FAR_RIFLEMAN).combat.shots > 0;
        if triggered && rounds_at_trigger.is_none() {
            rounds_at_trigger = Some(rounds_before);
        }
        if rounds_at_trigger.is_some_and(|r| rounds > r) {
            let target = unit(&battle, GUNNER).combat.fire_target.map(|(id, _)| id);
            return Some((target, unit(&battle, NEAR_PASSIVE).is_combat_effective()));
        }
    }
    None
}

#[test]
fn mg_crew_under_fire_engages_the_rifleman_shooting_at_it_before_a_nearer_target() {
    let (control, _) = first_burst_target(false, false);
    assert_eq!(
        control,
        Some(NEAR_PASSIVE),
        "with nobody firing at the crew, the MG takes the nearest target"
    );
    let (answered, near_standing) = first_burst_target(true, false);
    assert!(near_standing, "the nearer target should still be available");
    assert_eq!(
        answered,
        Some(FAR_RIFLEMAN),
        "the MG should answer the rifleman firing at its crew first"
    );
}

#[test]
fn mg_crew_under_fire_answers_the_rifleman_before_resuming_its_ordered_beaten_zone() {
    let (control, _) = first_burst_target(false, true);
    assert_eq!(
        control, None,
        "with nobody firing at the crew, the MG sweeps its ordered beaten zone"
    );
    let (answered, _) = first_burst_target(true, true);
    assert_eq!(
        answered,
        Some(FAR_RIFLEMAN),
        "the MG should answer the rifleman firing at its crew before its beaten zone"
    );
}

#[test]
fn mg_under_hold_fire_lets_a_harmless_enemy_pass_and_answers_the_rifleman_firing_on_it() {
    assert_eq!(
        first_burst(false, false, FireDiscipline::HoldFire),
        None,
        "holding fire, the gun stays silent while nobody shoots at its crew"
    );
    assert_eq!(
        first_burst(false, true, FireDiscipline::HoldFire),
        None,
        "holding fire also withholds an ordered beaten zone"
    );
    let (answered, _) = first_burst(true, false, FireDiscipline::HoldFire)
        .expect("fired upon, the held gun opens fire");
    assert_eq!(answered, Some(FAR_RIFLEMAN));
}

/// Rounds a St-Étienne fires in 10 s on an ordered beaten zone 80 m ahead, with its crew forced
/// prone behind a parapet `parapet_m` high 1.5 m in front of the gun. The only enemy is screened
/// by a tall wall, so nothing but the parapet stands between the gun and its zone.
fn rounds_over_parapet(parapet_m: f64) -> u32 {
    let mut map = ArenaMap::flat(200, 60);
    for (x, y, height, height_metres) in [(22, 25, 11, parapet_m), (150, 0, 60, 4.0)] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 1,
            height,
            height_metres,
        });
    }
    let units = vec![
        crew_unit(
            1,
            0,
            "fr-mg-crew-1914",
            Point { x: 20.5, y: 30.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "fr-mg-crew-1914",
            Point { x: 19.6, y: 31.3 },
            Some(1),
            vec![],
        ),
        crew_unit(
            10,
            1,
            "de-officer-1914",
            Point { x: 180.5, y: 30.5 },
            None,
            vec![],
        ),
    ];
    let groups = vec![GroupDefinition {
        id: 1,
        name: "St-Étienne section".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            fire_posture: Some(FirePosture::Prone),
            ..Default::default()
        },
        standing_plan: Some(OrderPlan {
            steps: vec![OrderStep {
                payload: OrderPayload::FireOnBeatenZone {
                    center: Point { x: 100.5, y: 30.5 },
                    radius: 8.0,
                },
                advance_when: StepCompletion::Immediate,
            }],
            contingencies: vec![],
        }),
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: "st-etienne-1907".into(),
        position: Point { x: 20.5, y: 30.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map, 5, units, groups, mounts, None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut battle = Battle::new(sc).expect("st-etienne scenario starts");
    for _ in 0..200 {
        battle.step();
    }
    battle.mounts_for_test()[0].shots_fired
}

#[test]
fn emplaced_gun_fires_from_its_own_muzzle_over_a_parapet_that_hides_its_prone_crew() {
    // The St-Étienne's muzzle stands 0.70 m high; its prone gunner's own would be 0.30 m. A
    // 0.6 m parapet must not obstruct the gun, while a 1.0 m one, above the muzzle, must.
    let over_low = rounds_over_parapet(0.6);
    let over_high = rounds_over_parapet(1.0);
    assert!(
        over_low > 0,
        "gun must fire over a parapet below its muzzle"
    );
    assert_eq!(over_high, 0, "a parapet above the muzzle obstructs the gun");
}

/// A friend in front of the muzzle (ADR 0019 §4, direct-fire amendment) keeps every gun silent
/// until he has passed, and one who steps there stops the burst.
#[test]
fn a_gun_does_not_fire_through_a_friend_in_front_of_its_muzzle() {
    let at = |x, y| Point { x, y };
    let (blocking, aside) = (at(22.0, 30.5), at(22.0, 34.5));
    for (gun, crew) in [("mg-08", "de-mg-crew-1914"), ("canon-75", "fr-gunner-1914")] {
        let mount = EmplacedWeaponPlacement {
            id: 1,
            definition_id: gun.into(),
            position: at(20.5, 30.5),
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(0),
            ammo_rounds: 500,
            assigned_group: None,
            ranged_in: None,
        };
        let units = vec![
            crew_unit(1, 0, crew, at(20.5, 30.5), None, vec![]),
            crew_unit(2, 0, "test-dummy", blocking, None, vec![]),
            crew_unit(10, 1, "test-dummy", at(140.5, 30.5), None, vec![]),
        ];
        let mut sc = mg_scenario(ArenaMap::flat(200, 60), 5, units, vec![], vec![mount], None);
        sc.factions[1].doctrine.mission = Some(Mission::Hold);
        let mut battle = Battle::new(sc).unwrap();
        let mut run = |ticks, friend| {
            for _ in 0..ticks {
                for u in battle.units_mut_for_test() {
                    (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
                    if u.placement.id == 2 {
                        u.nav.position = friend;
                    }
                }
                battle.step();
            }
            battle.mounts_for_test()[0].shots_fired
        };
        assert_eq!(run(200, blocking), 0, "{gun} fired through its friend");
        let mut fired = 0;
        for _ in 0..200 {
            fired = run(1, aside);
            if fired > 0 {
                break;
            }
        }
        assert!(fired > 0, "{gun} fires once he has passed");
        assert_eq!(run(100, blocking), fired, "{gun} stops when he is back");
    }
}

/// With a friend in front of the nearer enemy, a machine gun takes the farther one, who is clear.
#[test]
fn a_gun_takes_another_target_while_a_friend_blocks_the_nearest() {
    let at = |x, y| Point { x, y };
    let units = vec![
        crew_unit(1, 0, "de-mg-crew-1914", at(20.5, 30.5), None, vec![]),
        crew_unit(2, 0, "test-dummy", at(23.0, 30.5), None, vec![]),
        crew_unit(10, 1, "test-dummy", at(120.5, 30.5), None, vec![]),
        crew_unit(11, 1, "test-dummy", at(130.5, 57.5), None, vec![]),
    ];
    let mount = EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: at(20.5, 30.5),
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: None,
        ranged_in: None,
    };
    let map = ArenaMap::flat(200, 60);
    let mut sc = mg_scenario(map, 5, units, vec![], vec![mount], None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    let mut battle = Battle::new(sc).unwrap();
    battle.record_shots(true);
    for _ in 0..200 {
        // He stays there, though the crew would have him join it.
        battle.units_mut_for_test()[1].nav.position = at(23.0, 30.5);
        battle.step();
        if let Some(shot) = battle.take_shot_records().first() {
            assert_eq!(shot.intended_target_id, Some(11));
            return;
        }
    }
    panic!("the gun waited for the man behind its friend");
}
