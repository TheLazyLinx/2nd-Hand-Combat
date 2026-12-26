//! Behavioral tests for the two-layer wound and combat fitness model (ADR 0023).

use super::*;
use crate::{types::*, unit::Unit, Battle};

fn place(id: u32, faction: u32, def: &str, x: f64, y: f64) -> UnitPlacement {
    let mut d = crate::catalog().default_doctrine;
    d.fallback_hp = 0.0;
    d.mission = Mission::Hold;
    UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: Point { x, y },
        doctrine: d.into(),
        ..Default::default()
    }
}

fn flat_scenario(units: Vec<UnitPlacement>, seed: u32) -> Scenario {
    Scenario {
        seed,
        time_limit: Some(120.0),
        ..crate::test_builders::scenario(ArenaMap::flat(40, 20), units)
    }
}

#[test]
fn hit_zone_maps_standing_and_prone_heights_physically() {
    let mut rng = 7;
    let shot = |h: f64| IncomingHit {
        target_idx: 0,
        damage: 55.0,
        source: HitSource::Shot,
        hit_height_above_ground: Some(h),
    };
    // Standing body_height = 1.75 m: >= 1.54 Head, 0.70..1.54 Torso, < 0.70 Limb.
    assert_eq!(
        zones::resolve_hit_zone(shot(1.58), 1.75, false, &mut rng),
        HitZone::Head
    );
    assert_eq!(
        zones::resolve_hit_zone(shot(1.10), 1.75, false, &mut rng),
        HitZone::Torso
    );
    assert_eq!(
        zones::resolve_hit_zone(shot(0.45), 1.75, false, &mut rng),
        HitZone::Limb
    );
    // Prone body_height = 0.45 m: >= 0.36 Head, 0.1125..0.36 Torso, < 0.1125 Limb.
    assert_eq!(
        zones::resolve_hit_zone(shot(0.38), 0.45, true, &mut rng),
        HitZone::Head
    );
    assert_eq!(
        zones::resolve_hit_zone(shot(0.20), 0.45, true, &mut rng),
        HitZone::Torso
    );
    assert_eq!(
        zones::resolve_hit_zone(shot(0.05), 0.45, true, &mut rng),
        HitZone::Limb
    );
    // Shot zone mapping consumes zero RNG draws.
    assert_eq!(rng, 7);
}

#[test]
fn head_armor_hook_reduces_head_kia_rate() {
    let helmet = WoundSpec {
        head_armor_factor: 0.6,
        ..STANDARD_WOUNDS
    };
    let mut unarmored_kia = 0u32;
    let mut helmet_kia = 0u32;
    for seed in 1..=500u64 {
        let mut r1 = seed;
        let out1 = zones::resolve_trauma(
            HitZone::Head,
            55.0,
            InjuryState::Healthy,
            100.0,
            0,
            &STANDARD_WOUNDS,
            &mut r1,
        );
        if out1.injury == InjuryState::Killed {
            unarmored_kia += 1;
        }
        let mut r2 = seed;
        let out2 = zones::resolve_trauma(
            HitZone::Head,
            55.0,
            InjuryState::Healthy,
            100.0,
            0,
            &helmet,
            &mut r2,
        );
        if out2.injury == InjuryState::Killed {
            helmet_kia += 1;
        }
    }
    assert!(
        unarmored_kia > 170 && helmet_kia < 120,
        "expected helmet hook to sharply lower head KIA rate: unarmored={unarmored_kia}, helmet={helmet_kia}"
    );
}

#[test]
fn walking_wounded_suffer_speed_dispersion_and_exertion_penalties() {
    let healthy = Unit::new(place(1, 0, "fr-infantry-1914", 5.5, 5.5));
    let mut wounded = healthy.clone();
    wounded.vitals.hp = 60.0;
    wounded.vitals.wounds.as_mut().unwrap().injury = InjuryState::LightlyWounded;

    assert!((movement_factor(&healthy) - 1.0).abs() < 1e-9);
    assert!(movement_factor(&wounded) < 0.80);
    assert!((dispersion_multiplier(&healthy) - 1.0).abs() < 1e-9);
    assert!(dispersion_multiplier(&wounded) > 1.45);
    assert!((exertion_multiplier(&healthy) - 1.0).abs() < 1e-9);
    assert!(exertion_multiplier(&wounded) >= 1.29);
    assert!(winded_exertion_threshold(&wounded, 80.0) < winded_exertion_threshold(&healthy, 80.0));
}

#[test]
fn unstabilized_incapacitated_bleeds_out_while_buddy_within_1_5m_stabilizes_wia() {
    // Case A: lone bleeding WIA with medical policy Never bleeds out to KIA.
    let mut p_lone = place(1, 0, "fr-infantry-1914", 5.5, 5.5);
    p_lone.doctrine.medical = Some(MedicalDoctrine {
        policy: MedicalPolicy::Never,
        ..Default::default()
    });
    let mut enemy = place(2, 1, "de-infantry-1914", 35.5, 15.5);
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let mut wall_map = ArenaMap::flat(40, 20);
    wall_map.obstacles.push(Obstacle {
        x: 20,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 3.0,
    });
    let mut s_lone = Scenario {
        map: wall_map.clone(),
        ..flat_scenario(vec![p_lone, enemy.clone()], 1)
    };
    let mut b_lone = Battle::new(s_lone.clone()).unwrap();
    {
        let u = &mut b_lone.units_mut_for_test()[0];
        u.vitals.hp = 10.0;
        let w = u.vitals.wounds.as_mut().unwrap();
        w.injury = InjuryState::Incapacitated;
        w.bleeding_rate = 2.0;
        w.incapacitated_tick = Some(0);
        u.combat.behavior = Behavior::Incapacitated;
    }
    for _ in 0..120 {
        b_lone.step();
        if b_lone.is_finished() {
            break;
        }
    }
    let res_lone = b_lone
        .result()
        .expect("lone WIA faction ends by elimination");
    assert_eq!(res_lone.reason, ResultReason::Elimination);
    assert_eq!(res_lone.winner, Some(1));
    assert_eq!(res_lone.factions[0].wia, 1);

    // Case B: bleeding WIA stays alive when an out-of-contact ally within 1.5 m stabilizes them.
    let mut p_patient = place(1, 0, "fr-infantry-1914", 5.5, 5.5);
    p_patient.doctrine.medical = Some(MedicalDoctrine {
        policy: MedicalPolicy::Never,
        ..Default::default()
    });
    let mut p_buddy = place(3, 0, "fr-infantry-1914", 6.7, 5.5); // 1.2 m <= 1.5 m
    p_buddy.doctrine.medical = Some(MedicalDoctrine {
        policy: MedicalPolicy::OutOfContact,
        ..Default::default()
    });
    s_lone.units = vec![p_patient, enemy.clone(), p_buddy];
    let mut b_buddy = Battle::new(s_lone).unwrap();
    {
        let u = &mut b_buddy.units_mut_for_test()[0];
        u.vitals.hp = 12.0;
        let w = u.vitals.wounds.as_mut().unwrap();
        w.injury = InjuryState::Incapacitated;
        w.bleeding_rate = 1.5;
        w.incapacitated_tick = Some(0);
        u.combat.behavior = Behavior::Incapacitated;
    }
    // Stabilizing takes the buddy a 5 s field dressing (ADR 0031 §2).
    for _ in 0..110 {
        b_buddy.step();
    }
    let patient = &b_buddy.units_for_test()[0];
    let buddy = &b_buddy.units_for_test()[2];
    // The wounded man's own dressing goes on first; the buddy keeps his.
    assert!(patient.is_incapacitated());
    assert!(
        !patient.is_bleeding(),
        "ally within 1.5 m should stabilize bleeding WIA"
    );
    assert!(patient.vitals.wounds.unwrap().stabilized);
    assert_eq!(patient.inventory.count("field-dressing"), 0);
    assert_eq!(buddy.inventory.count("field-dressing"), 1);

    // Case C: ally at 2.2 m (> 1.5 m approved radius) does NOT stabilize across distance.
    let mut p_far = place(3, 0, "fr-infantry-1914", 7.7, 5.5); // 2.2 m > 1.5 m
    p_far.doctrine.medical = Some(MedicalDoctrine {
        policy: MedicalPolicy::OutOfContact,
        ..Default::default()
    });
    let mut s_far = Scenario {
        map: wall_map,
        ..flat_scenario(
            vec![
                {
                    let mut p = place(1, 0, "fr-infantry-1914", 5.5, 5.5);
                    p.doctrine.medical = Some(MedicalDoctrine {
                        policy: MedicalPolicy::Never,
                        ..Default::default()
                    });
                    p
                },
                enemy,
                p_far,
            ],
            1,
        )
    };
    s_far.time_limit = Some(120.0);
    let mut b_far = Battle::new(s_far).unwrap();
    {
        let u = &mut b_far.units_mut_for_test()[0];
        u.vitals.hp = 12.0;
        let w = u.vitals.wounds.as_mut().unwrap();
        w.injury = InjuryState::Incapacitated;
        w.bleeding_rate = 1.5;
        w.incapacitated_tick = Some(0);
        u.combat.behavior = Behavior::Incapacitated;
    }
    for _ in 0..20 {
        b_far.step();
    }
    assert!(
        b_far.units_for_test()[0].is_bleeding(),
        "ally beyond 1.5 m must not reach across distance to stabilize"
    );
    assert_eq!(
        b_far.units_for_test()[2].inventory.count("field-dressing"),
        1
    );
}

#[test]
fn incapacitated_units_cannot_hold_objectives_and_are_ignored_by_enemy_targeting() {
    let mut s = flat_scenario(
        vec![
            place(1, 0, "fr-infantry-1914", 10.5, 10.5),
            place(2, 0, "fr-infantry-1914", 2.5, 2.5),
            place(3, 1, "de-infantry-1914", 20.5, 10.5),
        ],
        5,
    );
    s.objective_zones.push(ObjectiveZoneDefinition {
        id: 1,
        name: "Crossroads".into(),
        shape: ObjectiveZoneShape::Circle {
            center: Point { x: 10.5, y: 10.5 },
            radius: 3.0,
        },
        hold_seconds: 10.0,
        initial_owner: None,
    });
    // Hide unit 2 behind a wall so unit 3 can only see the incapacitated unit 1.
    s.map.obstacles.push(Obstacle {
        x: 6,
        y: 0,
        width: 1,
        height: 6,
        height_metres: 3.0,
    });
    let mut battle = Battle::new(s).unwrap();
    {
        let u1 = &mut battle.units_mut_for_test()[0];
        u1.vitals.hp = 35.0;
        let w = u1.vitals.wounds.as_mut().unwrap();
        w.injury = InjuryState::Incapacitated;
        w.bleeding_rate = 0.0;
        w.stabilized = true;
        u1.combat.behavior = Behavior::Incapacitated;
    }
    for _ in 0..30 {
        battle.step();
    }
    let snap = battle.snapshot();
    assert_eq!(snap.objectives[0].owner, None);
    assert_eq!(
        snap.objectives[0].progress, 0.0,
        "WIA must not capture objectives"
    );
    assert_eq!(
        snap.units[2].shots_fired, 0,
        "enemy must not fire at downed WIA body"
    );
}

#[test]
fn non_battle_condition_and_starting_condition_apply_and_stay_deterministic() {
    let mut p1 = place(1, 0, "fr-infantry-1914", 5.5, 5.5);
    p1.non_battle_condition = Some(NonBattleCondition::Dysentery);
    p1.starting_condition = Some(90.0); // clamped to Dysentery ceiling 72.0
    let p2 = place(2, 1, "de-infantry-1914", 30.5, 5.5);

    let s = flat_scenario(vec![p1, p2], 42);
    let mut a = Battle::new(s.clone()).unwrap();
    let mut b = Battle::new(s).unwrap();
    assert!((a.units_for_test()[0].vitals.hp - 72.0).abs() < 1e-9);
    for _ in 0..40 {
        a.step();
        b.step();
    }
    assert_eq!(a.snapshot(), b.snapshot());
    // Dysentery drains hydration faster than a healthy soldier.
    assert!(
        a.units_for_test()[0].sustainment.hydration < a.units_for_test()[1].sustainment.hydration
    );
}

#[test]
fn dysentery_drains_water_a_third_faster_than_normal() {
    let mut sick = place(1, 0, "fr-infantry-1914", 5.5, 5.5);
    sick.non_battle_condition = Some(NonBattleCondition::Dysentery);
    let well = place(2, 1, "de-infantry-1914", 30.5, 5.5);
    let mut battle = Battle::new(flat_scenario(vec![sick, well], 42)).unwrap();
    let water = |b: &Battle, i: usize| b.units_for_test()[i].sustainment.hydration;
    let before = [water(&battle, 0), water(&battle, 1)];
    for _ in 0..40 {
        battle.step();
    }
    let lost = [before[0] - water(&battle, 0), before[1] - water(&battle, 1)];
    assert!((lost[0] / lost[1] - 1.35).abs() < 1e-6, "{lost:?}");
}

#[test]
fn enemy_wound_telemetry_stays_hidden_under_fog_of_war() {
    let s = flat_scenario(
        vec![
            place(1, 0, "fr-infantry-1914", 5.5, 5.5),
            place(2, 1, "de-infantry-1914", 20.5, 5.5),
        ],
        3,
    );
    let mut battle = Battle::new(s).unwrap();
    battle.step();
    let all = battle.snapshot();
    assert!(all.units[0].vitals.is_some());
    assert!(all.units[1].vitals.is_some());

    let f0 = battle.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 });
    let u0 = f0.units.iter().find(|u| u.id == 1).unwrap();
    let u1 = f0.units.iter().find(|u| u.id == 2).unwrap();
    assert!(u0.vitals.is_some());
    assert!(
        u1.vitals.is_none(),
        "private enemy wound snapshot must not leak in Faction view"
    );
}
