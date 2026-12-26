//! Combat-pass tests through `execute`: firing reveal and concealment, target choice, rifle and
//! grenade fire (blast cover, ally safety, fire on the move), consumables, cooldowns, and
//! simultaneous damage resolution.

use super::*;
use crate::{catalog, movement, perception};

fn soldier(id: u32, x: f64) -> Unit {
    let mut unit = Unit::new(UnitPlacement {
        id,
        faction: id - 1,
        definition_id: "test-instant-infantry".into(),
        position: Point { x, y: 2.5 },
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    });
    unit.combat.behavior = Behavior::Engaging;
    unit.perception.target = Some(if id == 1 { 2 } else { 1 });
    unit
}
/// Explicit grenade-carrying fixture preserving grenade-action tests after generic infantry
/// dropped default grenades.
fn soldier_with_grenades(id: u32, x: f64) -> Unit {
    let e = |item_id: &str, quantity: u32| LoadoutEntry {
        item_id: item_id.into(),
        quantity,
    };
    let mut unit = Unit::new(UnitPlacement {
        id,
        faction: id - 1,
        definition_id: "test-instant-infantry".into(),
        position: Point { x, y: 2.5 },
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline {
            entries: vec![
                e("rifle", 1),
                e("rifle-ammo", 60),
                e("bayonet", 1),
                e("frag-grenade", 2),
                e("entrenching-tool", 1),
                e("medical-supply", 2),
                e("ration", 2),
                e("water", 2),
            ],
        }),
        ..Default::default()
    });
    unit.combat.behavior = Behavior::Engaging;
    unit.perception.target = Some(if id == 1 { 2 } else { 1 });
    unit
}
#[test]
fn firing_reveal_does_not_change_other_shooters_visibility_in_the_same_tick() {
    let mut map = ArenaMap::flat(120, 6);
    map.surfaces.fill(Surface::Woodland);
    // 104 m through Woodland (x3 = 312 > 300 m spotting) hides unrevealed shooters.
    let mut units = vec![soldier(1, 2.5), soldier(2, 106.5)];
    units[1].combat.revealed_until = 100;
    let mut rng = 2;
    execute(&mut units, &map, &mut rng, 1);
    assert_eq!(units[0].combat.shots, 1);
    assert_eq!(units[1].combat.shots, 0);
    execute(&mut units, &map, &mut rng, 2);
    assert_eq!(units[1].combat.shots, 1);
}
#[test]
fn firing_reveal_expires_on_simulation_tick_and_never_bypasses_solid_cover() {
    let mut map = ArenaMap::flat(120, 6);
    map.surfaces.fill(Surface::Woodland);
    let mut units = vec![soldier(1, 2.5), soldier(2, 106.5)];
    units[1].combat.revealed_until = 41;
    assert_eq!(perception::observe(&units, &map, 0, 40), Some(1));
    assert_eq!(perception::observe(&units, &map, 0, 41), None);
    map.obstacles.push(Obstacle {
        x: 50,
        y: 2,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    assert_eq!(perception::observe(&units, &map, 0, 40), None);
}
#[test]
fn movement_into_concealment_prevents_a_stale_target_from_being_shot() {
    let mut map = ArenaMap::flat(120, 6);
    for x in 4..110 {
        map.surfaces[2 * 120 + x] = Surface::Woodland;
    }
    // Open 1.5 m (2.5..4.0) + Woodland 99.48 m * 3 = 299.94 <= 300 m; one tick right exceeds 300 m.
    let mut units = vec![soldier(1, 2.5), soldier(2, 103.48)];
    assert_eq!(perception::observe(&units, &map, 0, 1), Some(1));
    units[1].nav.goal = Some(Point { x: 105.5, y: 2.5 });
    units[1].combat.behavior = Behavior::Advancing;
    movement::execute(&mut units, &map, 1);
    assert!(units[1].nav.position.x > 103.48);
    assert_eq!(perception::observe(&units, &map, 0, 1), None);
    execute(&mut units, &map, &mut 2, 1);
    assert_eq!(units[0].combat.shots, 0);
    assert_eq!(units[1].vitals.hp, 100.0);
}
#[test]
fn mutually_visible_lethal_shots_are_resolved_simultaneously() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
    for u in &mut units {
        u.vitals.hp = 15.0;
    }
    execute(&mut units, &map, &mut 2, 1);
    assert!(!units[0].can_act());
    assert!(!units[1].can_act());
    assert_eq!(units[0].combat.shots, 1);
    assert_eq!(units[1].combat.shots, 1);
}
#[test]
fn grenade_cluster_damages_visible_enemies_and_spends_one() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![
        soldier_with_grenades(1, 2.5),
        soldier(2, 6.5),
        soldier(3, 7.0),
    ];
    units[2].placement.faction = 1;
    units[1].combat.set_attack_cooldown(10);
    units[2].combat.set_attack_cooldown(10);
    execute(&mut units, &map, &mut 2, 1);
    assert_eq!(units[0].inventory.count("frag-grenade"), 1);
    assert!(units[1].vitals.hp < 100.0 && units[1].injury() != InjuryState::Healthy);
    assert!(units[2].vitals.hp < 100.0 && units[2].injury() != InjuryState::Healthy);
    assert_eq!(units[0].inventory.count("rifle-ammo"), 52);
    assert_eq!(units[0].combat.weapons[0].loaded, 8);
}
#[test]
fn dead_soldier_neither_progresses_needs_nor_consumes_supplies() {
    let map = ArenaMap::flat(16, 6);
    let mut dead = soldier(1, 2.5);
    dead.vitals.hp = 0.0;
    dead.sustainment.nutrition = 50.0;
    dead.sustainment.hydration = 50.0;
    let before = dead.inventory.snapshot();
    crate::sustainment::advance(&mut dead);
    execute(std::slice::from_mut(&mut dead), &map, &mut 2, 1);
    assert_eq!(dead.inventory.snapshot(), before);
    assert_eq!(
        (
            dead.sustainment.nutrition,
            dead.sustainment.hydration,
            dead.vitals.hp
        ),
        (50.0, 50.0, 0.0)
    );
}
#[test]
fn grenade_safety_checks_all_allies_even_when_cluster_exists() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![
        soldier_with_grenades(1, 2.5),
        soldier(2, 6.5),
        soldier(3, 7.0),
        soldier(4, 7.5),
    ];
    units[2].placement.faction = 1;
    units[3].placement.faction = 0;
    for u in &mut units[1..] {
        u.combat.set_attack_cooldown(10);
    }
    execute(&mut units, &map, &mut 2, 1);
    assert_eq!(units[0].inventory.count("frag-grenade"), 2);
    assert_eq!(units[0].combat.shots, 1);
    assert_eq!(units[0].combat.weapons[0].loaded, 7);
    assert_eq!(units[0].inventory.count("rifle-ammo"), 52);
}
#[test]
fn needs_action_precedes_a_valid_shot() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
    units[0].sustainment.hydration = 50.0;
    units[1].combat.set_attack_cooldown(10);
    execute(&mut units, &map, &mut 2, 1);
    assert_eq!(units[0].sustainment.hydration, 90.0);
    assert_eq!(units[0].inventory.count("water"), 1);
    assert_eq!(units[0].combat.shots, 0);
}
/// Brings `u` down to `hp` with a wound that still bleeds.
fn bleed(u: &mut Unit, hp: f64) {
    u.vitals.hp = hp;
    u.vitals.wounds.as_mut().unwrap().bleeding_rate = 0.1;
}
#[test]
fn safe_medical_use_restores_health_and_interrupts_fallback() {
    let mut map = ArenaMap::flat(32, 6);
    map.obstacles.push(Obstacle {
        x: 15,
        y: 0,
        width: 1,
        height: 6,
        height_metres: 2.5,
    });
    let mut units = vec![soldier(1, 2.5), soldier(2, 29.5)];
    bleed(&mut units[0], 20.0);
    // The field dressing takes 5 s (100 ticks) and heals when it is done (ADR 0031 §2).
    for tick in 100..=200 {
        execute(&mut units, &map, &mut 2, tick);
    }
    assert_eq!(units[0].vitals.hp, 45.0);
    assert_eq!(units[0].inventory.count("medical-supply"), 1);
    assert!(units[0].needs_decision);
}
#[test]
fn empty_ammo_never_advances_rng_or_fires() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
    while units[0].inventory.consume("rifle-ammo").is_ok() {}
    for w in &mut units[0].combat.weapons {
        w.loaded = 0;
    }
    units[0].doctrine.grenades.policy = GrenadePolicy::Never;
    units[1].combat.set_attack_cooldown(10);
    let mut rng = 2;
    execute(&mut units, &map, &mut rng, 1);
    assert_eq!(rng, 2);
    assert_eq!(units[0].combat.shots, 0);
    assert_eq!(units[1].vitals.hp, 100.0);
}
#[test]
fn solid_cover_blocks_blast_to_hidden_victim() {
    let mut map = ArenaMap::flat(16, 6);
    map.obstacles.push(Obstacle {
        x: 7,
        y: 2,
        width: 1,
        height: 1,
        height_metres: 2.4,
    });
    let mut units = vec![
        soldier_with_grenades(1, 2.5),
        soldier(2, 6.9),
        soldier(3, 8.1),
    ];
    units[2].placement.faction = 1;
    units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
    units[1].combat.set_attack_cooldown(10);
    units[2].combat.set_attack_cooldown(10);
    execute(&mut units, &map, &mut 2, 1);
    assert!(units[1].vitals.hp < 100.0 && units[1].injury() != InjuryState::Healthy);
    assert_eq!(units[2].vitals.hp, 100.0);
}
#[test]
fn committed_medical_supply_is_spent_if_simultaneous_shot_kills() {
    let map = ArenaMap::flat(32, 6);
    // Unit 0 (test-scout, 18 m sight) is out of contact with unit 1 (infantry, 300 m sight) at 25 m,
    // so unit 0 commits its medical supply on the same tick unit 1 shoots and kills it.
    let mut killed_while_treating = 0usize;
    for seed in 1..=30_u64 {
        let mut patient = Unit::new(UnitPlacement {
            id: 1,
            faction: 0,
            definition_id: "test-scout".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: Some(UnitLoadout::Inline {
                entries: vec![LoadoutEntry {
                    item_id: "medical-supply".into(),
                    quantity: 2,
                }],
            }),
            ..Default::default()
        });
        patient.combat.behavior = Behavior::Engaging;
        patient.vitals.hp = 20.0;
        patient.doctrine.medical.safe_seconds = 0.0;
        let shooter = soldier(2, 27.5);
        let mut units = vec![patient, shooter];
        let mut rng = seed;
        let mut impacts = Vec::new();
        execute_recording(&mut units, &map, &mut rng, 1, &mut impacts);
        assert_eq!(units[0].inventory.count("medical-supply"), 1);
        assert_eq!(units[1].combat.shots, 1);
        if impacts.iter().any(|ev| ev.hit_unit_id == Some(1)) {
            assert_eq!(units[0].vitals.hp, 0.0);
            killed_while_treating += 1;
        } else {
            assert_eq!(units[0].vitals.hp, 45.0);
        }
    }
    assert!(
        killed_while_treating > 0,
        "expected at least one seeded simultaneous shot to hit and kill the treating soldier"
    );
}
#[test]
fn low_health_treats_under_fire_but_out_of_contact_waits() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
    bleed(&mut units[0], 40.0);
    units[0].doctrine.medical.policy = MedicalPolicy::LowHealth;
    // The enemy holds fire through the 5 s dressing (ADR 0031 §2): a fresh hit would interrupt it.
    units[1].combat.set_attack_cooldown(150);
    for tick in 1..=101 {
        execute(&mut units, &map, &mut 2, tick);
    }
    assert_eq!(units[0].vitals.hp, 65.0);
    assert_eq!(units[0].inventory.count("medical-supply"), 1);
    bleed(&mut units[0], 40.0);
    units[0].combat.last_medical = None;
    units[0].doctrine.medical.policy = MedicalPolicy::OutOfContact;
    execute(&mut units, &map, &mut 2, 102);
    assert_eq!(units[0].vitals.hp, 40.0);
    assert_eq!(units[0].inventory.count("medical-supply"), 1);
}
#[test]
fn out_of_contact_leaves_a_wound_that_does_not_bleed_and_obeys_cooldown() {
    let mut map = ArenaMap::flat(32, 6);
    map.obstacles.push(Obstacle {
        x: 15,
        y: 0,
        width: 1,
        height: 6,
        height_metres: 2.5,
    });
    let mut units = vec![soldier(1, 2.5), soldier(2, 29.5)];
    units[0].vitals.hp = 40.0;
    execute(&mut units, &map, &mut 2, 100);
    assert_eq!(units[0].inventory.count("medical-supply"), 2);
    bleed(&mut units[0], 40.0);
    // Started at tick 101, the 5 s dressing heals at tick 201 (ADR 0031 §2).
    for tick in 101..=201 {
        execute(&mut units, &map, &mut 2, tick);
    }
    assert_eq!(units[0].vitals.hp, 65.0);
    bleed(&mut units[0], 40.0);
    execute(&mut units, &map, &mut 2, 202);
    assert_eq!(units[0].vitals.hp, 40.0);
    assert_eq!(units[0].inventory.count("medical-supply"), 1);
}
#[test]
fn blast_reaches_unseen_victim_through_vegetation() {
    let mut map = ArenaMap::flat(16, 6);
    map.surfaces.fill(Surface::Woodland);
    // Use 14 m spotting test-dummy so victim 1 at 4 m (cost 12) is seen while victim 2 at 5 m (cost 15) is hidden inside blast radius.
    let dummy = |id: u32, x: f64| {
        let mut u = Unit::new(UnitPlacement {
            id,
            faction: if id == 1 { 0 } else { 1 },
            definition_id: "test-dummy".into(),
            position: Point { x, y: 2.5 },
            doctrine: catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        u.combat.behavior = Behavior::Engaging;
        u.perception.target = Some(if id == 1 { 2 } else { 1 });
        u
    };
    let mut units = vec![dummy(1, 2.5), dummy(2, 6.5), dummy(3, 7.5)];
    units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
    units[1].combat.set_attack_cooldown(10);
    units[2].combat.set_attack_cooldown(10);
    assert_eq!(perception::observe_all(&units, &map, 0, 1), vec![1]);
    execute(&mut units, &map, &mut 2, 1);
    assert_eq!(units[1].vitals.hp, 60.0);
    assert_eq!(units[2].vitals.hp, 60.0);
}
#[test]
fn grenade_and_rifle_resolve_simultaneously() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier_with_grenades(1, 2.5), soldier(2, 6.5)];
    units[0].vitals.hp = 15.0;
    units[1].vitals.hp = 15.0;
    units[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
    units[1].doctrine.grenades.policy = GrenadePolicy::Never;
    execute(&mut units, &map, &mut 2, 1);
    assert!(!units[0].can_act() && !units[1].can_act());
    assert_eq!(units[0].inventory.count("frag-grenade"), 1);
    assert_eq!(units[1].combat.shots, 1);
}
#[test]
fn moving_behaviors_require_fire_while_moving_for_rifle_and_grenades() {
    let map = ArenaMap::flat(16, 6);
    for behavior in [
        Behavior::Advancing,
        Behavior::FallingBack,
        Behavior::Investigating,
    ] {
        // Default off: neither rifle nor grenade attacks while moving.
        let mut off = vec![soldier_with_grenades(1, 2.5), soldier(2, 6.5)];
        off[0].combat.behavior = behavior.clone();
        off[0].doctrine.fire_while_moving = false;
        off[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
        off[1].combat.set_attack_cooldown(10);
        execute(&mut off, &map, &mut 2, 1);
        assert_eq!(off[0].combat.shots, 0, "{behavior:?} off should not fire");
        assert_eq!(
            off[0].inventory.count("frag-grenade"),
            2,
            "{behavior:?} off should not throw grenade"
        );

        // Enabled: throws grenade when policy matches, or fires rifle when grenades disabled.
        let mut on_grenade = vec![soldier_with_grenades(1, 2.5), soldier(2, 6.5)];
        on_grenade[0].combat.behavior = behavior.clone();
        on_grenade[0].doctrine.fire_while_moving = true;
        on_grenade[0].doctrine.grenades.policy = GrenadePolicy::AnySafeTarget;
        on_grenade[1].combat.set_attack_cooldown(10);
        execute(&mut on_grenade, &map, &mut 2, 1);
        assert_eq!(
            on_grenade[0].inventory.count("frag-grenade"),
            1,
            "{behavior:?} on should allow grenade"
        );

        let mut on_rifle = vec![soldier(1, 2.5), soldier(2, 6.5)];
        on_rifle[0].combat.behavior = behavior.clone();
        on_rifle[0].doctrine.fire_while_moving = true;
        on_rifle[0].doctrine.grenades.policy = GrenadePolicy::Never;
        on_rifle[1].combat.set_attack_cooldown(10);
        execute(&mut on_rifle, &map, &mut 2, 1);
        assert_eq!(
            on_rifle[0].combat.shots, 1,
            "{behavior:?} on should allow rifle fire"
        );
    }
}

#[test]
fn combat_ticks_cooldowns_independently_of_movement() {
    let map = ArenaMap::flat(16, 6);
    let mut units = vec![soldier(1, 2.5), soldier(2, 6.5)];
    units[0].doctrine.grenades.policy = GrenadePolicy::Never;
    units[0].combat.set_attack_cooldown(2);
    units[1].combat.set_attack_cooldown(10);
    let mut rng = 2;
    execute(&mut units, &map, &mut rng, 1);
    assert_eq!(units[0].combat.shots, 0);
    assert_eq!(units[0].combat.action_cooldown, 1);
    execute(&mut units, &map, &mut rng, 2);
    assert_eq!(units[0].combat.shots, 1);
}

#[test]
fn rifle_skips_covered_nearest_enemy_and_breaks_ties_by_distance_then_id() {
    let mut map = ArenaMap::flat(16, 12);
    // 1.45 m parapet allows eye-height (1.6 m) sight while blocking muzzle (1.4 m) and all target heights.
    map.obstacles.push(Obstacle {
        x: 5,
        y: 4,
        width: 1,
        height: 1,
        height_metres: 1.45,
    });
    let mut shooter = soldier(1, 2.5);
    shooter.nav.position = Point { x: 2.5, y: 4.5 };
    shooter.placement.faction = 0;
    shooter.doctrine.grenades.policy = GrenadePolicy::Never;

    let mut covered = soldier(2, 7.5);
    covered.nav.position = Point { x: 7.5, y: 4.5 };
    covered.placement.faction = 1;
    covered.combat.set_attack_cooldown(10);

    // Two equidistant exposed enemies (distance 7.0 m > covered 5.0 m): ID 3 must be chosen over ID 4.
    let mut exposed_low_id = soldier(3, 2.5);
    exposed_low_id.nav.position = Point { x: 2.5, y: 11.5 };
    exposed_low_id.placement.faction = 1;
    exposed_low_id.combat.set_attack_cooldown(10);

    let mut exposed_high_id = soldier(4, 2.5);
    exposed_high_id.nav.position = Point { x: 2.5, y: 11.5 };
    exposed_high_id.placement.faction = 1;
    exposed_high_id.combat.set_attack_cooldown(10);

    let mut units = vec![shooter, covered, exposed_low_id, exposed_high_id];
    let mut rng = 2; // first roll hits on exposure=1.0
    execute(&mut units, &map, &mut rng, 1);
    assert_eq!(units[0].combat.shots, 1);
    assert_eq!(units[1].vitals.hp, 100.0);
    assert!(units[2].vitals.hp < 100.0 && units[2].injury() != InjuryState::Healthy);
    assert_eq!(units[3].vitals.hp, 100.0);
}
