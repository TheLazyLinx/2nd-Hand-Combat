//! ADR 0031: the owner-approved first-hit trauma table, and timed field dressing (finishing after
//! `dressing_seconds`, interrupted by a fresh hit or routing, comrades included).

use super::*;
use crate::{definitions::STEP, types::*, Battle};

#[path = "aid_tests.rs"]
mod aid;

/// Shares of `Killed` and `Incapacitated` among `n` seeded first hits on a healthy soldier.
fn first_hit_shares(zone: HitZone, n: u64) -> (f64, f64) {
    let (mut kia, mut wia) = (0u32, 0u32);
    for seed in 1..=n {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let out = zones::resolve_trauma(
            zone,
            55.0,
            InjuryState::Healthy,
            100.0,
            0,
            &STANDARD_WOUNDS,
            &mut rng,
        );
        match out.injury {
            InjuryState::Killed => kia += 1,
            InjuryState::Incapacitated => wia += 1,
            _ => {}
        }
    }
    (f64::from(kia) / n as f64, f64::from(wia) / n as f64)
}

#[test]
fn first_rifle_hits_follow_the_approved_trauma_table() {
    for (zone, kia, wia) in [
        (HitZone::Torso, 0.12, 0.38),
        (HitZone::Head, 0.65, 0.30),
        (HitZone::Limb, 0.01, 0.18),
    ] {
        let (k, w) = first_hit_shares(zone, 20_000);
        assert!(
            (k - kia).abs() < 0.015 && (w - wia).abs() < 0.015,
            "{zone:?}: KIA {k:.3} (want {kia}), WIA {w:.3} (want {wia})"
        );
    }
    // First torso hits wound about three men for every one they kill.
    let (k, w) = first_hit_shares(HitZone::Torso, 20_000);
    assert!((2.0..=3.6).contains(&(w / k)), "WIA:KIA {:.2}", w / k);
}

fn place(id: u32, faction: u32, x: f64, medical: MedicalPolicy) -> UnitPlacement {
    let mut d = crate::catalog().default_doctrine;
    d.fallback_hp = 0.0;
    d.mission = Mission::Hold;
    d.medical = MedicalDoctrine {
        policy: medical,
        ..Default::default()
    };
    UnitPlacement {
        id,
        faction,
        definition_id: if faction == 0 {
            "fr-infantry-1914"
        } else {
            "de-infantry-1914"
        }
        .into(),
        position: Point { x, y: 5.5 },
        doctrine: d.into(),
        ..Default::default()
    }
}

/// Open ground, with a wall across it at 20 m.
fn walled_map() -> ArenaMap {
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(Obstacle {
        x: 20,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 3.0,
    });
    map
}

/// French soldiers at `xs` (the first lightly wounded and bleeding, the rest healthy) out of
/// sight of one German behind a wall.
fn walled_battle(xs: &[(f64, MedicalPolicy)]) -> Battle {
    let mut units: Vec<UnitPlacement> = xs
        .iter()
        .enumerate()
        .map(|(i, &(x, policy))| place(i as u32 + 1, 0, x, policy))
        .collect();
    units.push(place(10, 1, 35.5, MedicalPolicy::Never));
    let mut battle = Battle::new(Scenario {
        time_limit: Some(120.0),
        ..crate::test_builders::scenario(walled_map(), units)
    })
    .unwrap();
    let u = &mut battle.units_mut_for_test()[0];
    u.vitals.hp = 60.0;
    let w = u.vitals.wounds.as_mut().unwrap();
    w.injury = InjuryState::LightlyWounded;
    w.bleeding_rate = 0.2;
    battle
}

/// Steps until unit `idx` starts a dressing; returns the tick it is due to finish.
fn dressing_started(battle: &mut Battle, idx: usize) -> u32 {
    dressing_started_within(battle, idx, 10.0)
}

fn dressing_started_within(battle: &mut Battle, idx: usize, seconds: f64) -> u32 {
    for _ in 0..(seconds / STEP) as u32 {
        battle.step();
        if let Some(d) = battle.units_for_test()[idx].combat.dressing {
            return d.done_tick;
        }
    }
    panic!("unit {idx} never started a field dressing");
}

#[test]
fn bandaging_his_own_wound_takes_five_seconds_and_holds_his_fire() {
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    let done = dressing_started(&mut battle, 0);
    let started = battle.tick();
    assert_eq!(done - started, (5.0 / STEP) as u32, "5 s of bandaging");
    while battle.tick() + 1 < done {
        battle.step();
        let u = &battle.units_for_test()[0];
        assert!(u.is_bleeding(), "still bleeding at tick {}", battle.tick());
        assert!(!u.combat.attack_ready(), "no firing while bandaging");
        assert_eq!(u.inventory.count("field-dressing"), 1);
    }
    battle.step();
    let u = &battle.units_for_test()[0];
    assert!(u.combat.dressing.is_none());
    assert!(!u.is_bleeding(), "bandaged once done");
    assert!(u.vitals.wounds.unwrap().stabilized);
    assert_eq!(u.inventory.count("field-dressing"), 0);
}

#[test]
fn he_finishes_his_reload_before_he_bandages_himself() {
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    battle.units_mut_for_test()[0]
        .combat
        .set_attack_cooldown(20);
    for _ in 0..19 {
        battle.step();
        let u = &battle.units_for_test()[0];
        assert!(u.combat.dressing.is_none(), "tick {}", battle.tick());
    }
    dressing_started_within(&mut battle, 0, 0.5);
}

#[test]
fn a_fresh_hit_or_routing_interrupts_a_dressing_and_keeps_it() {
    // A fresh hit.
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    dressing_started(&mut battle, 0);
    let tick = battle.tick();
    let hit = IncomingHit {
        target_idx: 0,
        damage: 5.0,
        source: HitSource::Melee,
        hit_height_above_ground: None,
    };
    let units = battle.units_mut_for_test();
    let n = units.len();
    resolve_combat_effects(units, &[hit], &vec![0.0; n], &[], tick, &mut 3);
    let u = &battle.units_for_test()[0];
    assert!(
        u.combat.dressing.is_none(),
        "the hit broke off his bandaging"
    );
    assert!(u.combat.attack_ready(), "free to act at once");
    assert_eq!(u.inventory.count("field-dressing"), 1, "dressing not used");

    // Routing.
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    let done = dressing_started(&mut battle, 0);
    battle.units_mut_for_test()[0].combat.behavior = Behavior::Routing;
    battle.step();
    let u = &battle.units_for_test()[0];
    assert!(u.combat.dressing.is_none() && battle.tick() < done);
    assert_eq!(u.inventory.count("field-dressing"), 1);
}

/// A healthy rescuer (index 1) beside a comrade (index 0) bleeding on the ground.
fn beside_a_fallen_comrade() -> Battle {
    let mut battle = walled_battle(&[
        (5.5, MedicalPolicy::Never),
        (6.7, MedicalPolicy::OutOfContact),
    ]);
    let u = &mut battle.units_mut_for_test()[0];
    u.vitals.hp = 40.0;
    let w = u.vitals.wounds.as_mut().unwrap();
    w.injury = InjuryState::Incapacitated;
    w.bleeding_rate = 0.5;
    w.incapacitated_tick = Some(0);
    u.combat.behavior = Behavior::Incapacitated;
    battle
}

#[test]
fn stabilizing_a_comrade_takes_five_seconds_of_the_rescuer() {
    let mut battle = beside_a_fallen_comrade();
    let done = dressing_started(&mut battle, 1);
    assert_eq!(
        battle.units_for_test()[1].combat.dressing.unwrap().patient,
        Some(0)
    );
    while battle.tick() + 1 < done {
        battle.step();
        assert!(
            battle.units_for_test()[0].is_bleeding(),
            "not yet stabilized"
        );
    }
    battle.step();
    let patient = &battle.units_for_test()[0];
    assert!(!patient.is_bleeding() && patient.vitals.wounds.unwrap().stabilized);
    // The wounded man's own dressing goes on first; the rescuer keeps his.
    assert_eq!(patient.inventory.count("field-dressing"), 0);
    assert_eq!(
        battle.units_for_test()[1].inventory.count("field-dressing"),
        1
    );
}

#[test]
fn a_man_on_the_march_stops_until_his_comrade_is_bandaged_and_then_walks_on() {
    let mut battle = beside_a_fallen_comrade();
    dressing_started(&mut battle, 1);
    let map = ArenaMap::flat(40, 20);
    let mut units = battle.units_for_test().to_vec();
    let start = units[1].nav.position;
    let walks = |units: &mut [Unit], behavior: Behavior| {
        units[1].nav.goal = Some(Point { x: 16.5, y: 5.5 });
        units[1].combat.behavior = behavior;
        let before = units[1].nav.position;
        crate::movement::execute(units, &map, 1);
        units[1].nav.position != before
    };
    assert!(!walks(&mut units, Behavior::Searching));
    assert!(!walks(&mut units, Behavior::Advancing));
    assert_eq!(units[1].nav.position, start);
    // Falling back from the enemy he does not stay, and once done he walks on.
    assert!(walks(&mut units, Behavior::FallingBack));
    units[1].combat.dressing = None;
    assert!(walks(&mut units, Behavior::Searching));

    // His own wound he bandages on the way.
    let mut battle = walled_battle(&[(3.5, MedicalPolicy::Never), (5.5, MedicalPolicy::LowHealth)]);
    let w = battle.units_mut_for_test()[1]
        .vitals
        .wounds
        .as_mut()
        .unwrap();
    w.injury = InjuryState::LightlyWounded;
    w.bleeding_rate = 0.2;
    dressing_started(&mut battle, 1);
    assert!(walks(battle.units_mut_for_test(), Behavior::Searching));
}

#[test]
fn a_wound_taken_as_a_dressing_is_finished_still_bleeds() {
    let hit = |target_idx| IncomingHit {
        target_idx,
        damage: 5.0,
        source: HitSource::Melee,
        hit_height_above_ground: None,
    };
    for (own, seed) in (1..40).flat_map(|seed| [(true, seed), (false, seed)]) {
        let mut battle = if own {
            walled_battle(&[(5.5, MedicalPolicy::LowHealth)])
        } else {
            beside_a_fallen_comrade()
        };
        let units = battle.units_mut_for_test();
        let mut unhurt = units.to_vec();
        let old_wound = unhurt[0].vitals.wounds.as_mut().unwrap();
        old_wound.bleeding_rate = 0.0;
        old_wound.stabilized = true;
        let mut heals = vec![0.0; units.len()];
        let mut aids = vec![];
        if own {
            heals[0] = 25.0;
        } else {
            aids.push((1, 0));
        }
        let none = vec![0.0; units.len()];
        resolve_combat_effects(units, &[hit(0)], &heals, &aids, 9, &mut { seed });
        resolve_combat_effects(&mut unhurt, &[hit(0)], &none, &[], 9, &mut { seed });
        let (after, fresh) = (
            units[0].vitals.wounds.unwrap(),
            unhurt[0].vitals.wounds.unwrap(),
        );
        assert_eq!(
            after.bleeding_rate, fresh.bleeding_rate,
            "own {own}, seed {seed}"
        );
        assert_eq!(after.stabilized, fresh.stabilized, "own {own}, seed {seed}");
    }
}

#[test]
fn the_inspector_shows_his_dressing_and_the_seconds_left() {
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    let done = dressing_started(&mut battle, 0);
    let work = |battle: &Battle| {
        battle
            .snapshot_for_viewer(&Viewer::Faction { faction_id: 0 })
            .units[0]
            .fieldwork
            .clone()
            .expect("his dressing is shown to his own side")
    };
    let first = work(&battle);
    assert_eq!(first.task, FieldworkTask::DressingOwnWound);
    assert!((first.remaining_seconds.unwrap() - 5.0).abs() < 1e-9);
    assert!(first.progress.abs() < 1e-9);
    for _ in 0..40 {
        battle.step();
    }
    let later = work(&battle);
    assert!((later.remaining_seconds.unwrap() - 3.0).abs() < 1e-9);
    assert!((later.progress - 0.4).abs() < 1e-9);
    while battle.tick() < done {
        battle.step();
    }
    // Done, he is free (a holding rifleman with a spade turns to digging in).
    let after = battle.snapshot().units[0].fieldwork.clone().map(|w| w.task);
    assert_ne!(after, Some(FieldworkTask::DressingOwnWound));
}

#[test]
fn a_man_running_away_does_not_stop_to_bandage_himself() {
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    for _ in 0..100 {
        let morale = battle.units_mut_for_test()[0].morale.as_mut().unwrap();
        morale.band = crate::morale::Band::Broken;
        morale.morale = 0.0;
        battle.step();
        let u = &battle.units_for_test()[0];
        assert!(u.combat.dressing.is_none(), "at tick {}", battle.tick());
    }
}

#[test]
fn a_man_in_a_firefight_leaves_his_comrades_wound_for_a_lull() {
    // His enemy has just ducked out of sight.
    let mut battle = beside_a_fallen_comrade();
    let seen = 1;
    battle.units_mut_for_test()[1].perception.last_contact = seen;
    let started = dressing_started_within(&mut battle, 1, 15.0) - (5.0 / STEP) as u32;
    let waited = f64::from(started - seen) * STEP;
    assert!((10.0..11.0).contains(&waited), "waited {waited:.2} s");
}

#[test]
fn a_sick_man_at_his_best_keeps_his_dressing() {
    // Dysentery holds him at 72: with nothing to stop he used to spend every dressing he had.
    let mut sick = place(1, 0, 10.5, MedicalPolicy::LowHealth);
    sick.non_battle_condition = Some(NonBattleCondition::Dysentery);
    let doctrine = MedicalDoctrine {
        policy: MedicalPolicy::LowHealth,
        ..Default::default()
    };
    let ready = |bleeding: f64| {
        let mut u = crate::unit::Unit::new(sick.clone());
        u.doctrine.medical = doctrine.clone();
        u.vitals.hp = 72.0;
        u.vitals.wounds.as_mut().unwrap().bleeding_rate = bleeding;
        select_self_medical(&u, 100, true).is_some()
    };
    assert!(!ready(0.0));
    assert!(ready(1.0), "a wound that bleeds he dresses");
}

/// Whether the rescuer beside a bleeding comrade starts to bandage him within 12 s.
fn helps_his_comrade(policy: MedicalPolicy, aid_comrades: bool) -> bool {
    let mut battle = beside_a_fallen_comrade();
    let medical = &mut battle.units_mut_for_test()[1].doctrine.medical;
    medical.policy = policy;
    medical.aid_comrades = aid_comrades;
    (0..(12.0 / STEP) as u32).any(|_| {
        battle.step();
        battle.units_for_test()[1].combat.dressing.is_some()
    })
}

#[test]
fn whether_a_man_bandages_comrades_is_a_setting_of_its_own() {
    // Leaving his own wounds alone does not stop him from helping others, and the other way round.
    assert!(helps_his_comrade(MedicalPolicy::Never, true));
    assert!(!helps_his_comrade(MedicalPolicy::LowHealth, false));
    let mut battle = walled_battle(&[(5.5, MedicalPolicy::LowHealth)]);
    battle.units_mut_for_test()[0].doctrine.medical.aid_comrades = false;
    dressing_started(&mut battle, 0);
}
