//! Controlled scenario builders for the standard suite. Each family's variants differ in one
//! doctrine field, so outcome differences between them are attributable to that field.

use super::*;

pub(super) fn base_doctrine() -> Doctrine {
    let mut d = catalog().default_doctrine;
    d.fallback_hp = 0.0;
    d.grenades.policy = GrenadePolicy::Never;
    d.medical.policy = MedicalPolicy::Never;
    d
}

pub(super) fn place(id: u32, faction: u32, x: f64, y: f64, doctrine: Doctrine) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: Point { x, y },
        doctrine: doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    }
}

pub(super) fn engagement_scenario(seed: u32, engagement_distance: f64) -> Scenario {
    let mut d0 = base_doctrine();
    d0.engagement_distance = engagement_distance;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 180.0;
    Scenario {
        map: ArenaMap::flat(240, 12),
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![place(1, 0, 10.5, 6.5, d0), place(2, 1, 230.5, 6.5, d1)],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn engagement_short(seed: u32) -> Scenario {
    engagement_scenario(seed, 180.0)
}

pub(super) fn engagement_long(seed: u32) -> Scenario {
    engagement_scenario(seed, 230.0)
}

pub(super) fn position_scenario(seed: u32, pref: PositionPreference) -> Scenario {
    // Open starting ground between a low wall 1 m to the north and a woodland belt 0.5 m to the
    // south (extending to x=0 so Concealment steps directly into the woods rather than behind it).
    let mut map = ArenaMap::flat(180, 30);
    for y in 16..29 {
        for x in 0..48 {
            map.surfaces[y * 180 + x] = Surface::Woodland;
        }
    }
    map.obstacles.push(Obstacle {
        x: 18,
        y: 13,
        width: 1,
        height: 2,
        height_metres: 0.9,
    });
    let mut d0 = base_doctrine();
    d0.engagement_distance = 170.0;
    d0.position_preference = pref;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 145.0;
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, 15.5, 15.5, d0.clone()),
            place(2, 0, 16.5, 15.5, d0),
            place(3, 1, 165.5, 14.5, d1.clone()),
            place(4, 1, 165.5, 16.5, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn position_cover(seed: u32) -> Scenario {
    position_scenario(seed, PositionPreference::Cover)
}
pub(super) fn position_balanced(seed: u32) -> Scenario {
    position_scenario(seed, PositionPreference::Balanced)
}
pub(super) fn position_concealment(seed: u32) -> Scenario {
    position_scenario(seed, PositionPreference::Concealment)
}

pub(super) fn route_scenario(seed: u32, pref: RoutePreference) -> Scenario {
    // Direct open lane along y=14 vs shielded northern flank behind a chest-high parapet wall
    // (1.45 m blocks muzzle/body fire at <=1.4 m while eye height 1.6 m preserves visual contact).
    let mut map = ArenaMap::flat(56, 20);
    map.obstacles.push(Obstacle {
        x: 24,
        y: 4,
        width: 2,
        height: 10,
        height_metres: 1.45,
    });
    let mut d0 = base_doctrine();
    // 20 m, so a soldier who takes the parapet flank still closes to a fire fight: aimed riflemen
    // (ADR 0026) hold fire on a man hidden behind the parapet, and at 12 m neither side ever fired
    // (remediation PR 4a).
    d0.engagement_distance = 20.0;
    d0.route_preference = pref;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 50.0;
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, 6.5, 13.5, d0.clone()),
            place(2, 0, 7.5, 13.5, d0),
            place(3, 1, 46.5, 14.5, d1.clone()),
            place(4, 1, 46.5, 15.5, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn route_protected(seed: u32) -> Scenario {
    route_scenario(seed, RoutePreference::Protected)
}
pub(super) fn route_fastest(seed: u32) -> Scenario {
    route_scenario(seed, RoutePreference::Fastest)
}

pub(super) fn grenade_scenario(seed: u32, policy: GrenadePolicy) -> Scenario {
    let e = |item_id: &str, quantity: u32| LoadoutEntry {
        item_id: item_id.into(),
        quantity,
    };
    let grenadier_name = "Grenadier";
    let place_grenadier = |id: u32, faction: u32, x: f64, y: f64, doctrine: Doctrine| {
        let mut u = place(id, faction, x, y, doctrine);
        u.loadout = Some(UnitLoadout::Named {
            name: grenadier_name.into(),
        });
        u
    };
    let mut d0 = base_doctrine();
    d0.engagement_distance = 6.0;
    d0.grenades.policy = policy;
    d0.grenades.max_distance = 6.0;
    d0.grenades.safety_margin = 0.25;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 8.0;
    Scenario {
        map: ArenaMap::flat(16, 10),
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![NamedLoadout {
            name: grenadier_name.into(),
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
        }],
        units: vec![
            place_grenadier(1, 0, 4.5, 4.5, d0.clone()),
            place_grenadier(2, 0, 4.5, 5.5, d0),
            place_grenadier(3, 1, 9.5, 4.5, d1.clone()),
            place_grenadier(4, 1, 9.5, 5.5, d1.clone()),
            place_grenadier(5, 1, 10.2, 5.0, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn grenades_any_safe(seed: u32) -> Scenario {
    grenade_scenario(seed, GrenadePolicy::AnySafeTarget)
}
pub(super) fn grenades_never(seed: u32) -> Scenario {
    grenade_scenario(seed, GrenadePolicy::Never)
}

pub(super) fn medical_scenario(seed: u32, policy: MedicalPolicy) -> Scenario {
    // The lines stand 58 m apart. At 48 m aimed fire (ADR 0026) often killed both medics outright
    // before either could treat a wound (remediation PR 4a).
    let mut map = ArenaMap::flat(90, 20);
    for y in [7, 12] {
        map.obstacles.push(Obstacle {
            x: 18,
            y,
            width: 1,
            height: 2,
            height_metres: 0.9,
        });
        map.obstacles.push(Obstacle {
            x: 72,
            y,
            width: 1,
            height: 2,
            height_metres: 0.9,
        });
    }
    let mut d0 = base_doctrine();
    d0.engagement_distance = 60.0;
    d0.medical.policy = policy;
    d0.medical.hp_threshold = 80.0;
    d0.medical.cooldown_seconds = 3.0;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 60.0;
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, 16.5, 7.5, d0.clone()),
            place(2, 0, 16.5, 12.5, d0),
            place(3, 1, 74.5, 7.5, d1.clone()),
            place(4, 1, 74.5, 12.5, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn medical_low_health(seed: u32) -> Scenario {
    medical_scenario(seed, MedicalPolicy::LowHealth)
}
pub(super) fn medical_never(seed: u32) -> Scenario {
    medical_scenario(seed, MedicalPolicy::Never)
}

pub(super) fn fallback_scenario(seed: u32, fallback_hp: f64) -> Scenario {
    let mut map = ArenaMap::flat(90, 20);
    for (x, y) in [(14, 6), (14, 12)] {
        map.obstacles.push(Obstacle {
            x,
            y,
            width: 2,
            height: 3,
            height_metres: 2.4,
        });
    }
    let mut d0 = base_doctrine();
    d0.engagement_distance = 60.0;
    d0.fallback_hp = fallback_hp;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 60.0;
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, 26.5, 7.5, d0.clone()),
            place(2, 0, 26.5, 12.5, d0),
            place(3, 1, 76.5, 7.5, d1.clone()),
            place(4, 1, 76.5, 12.5, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn fallback_high(seed: u32) -> Scenario {
    fallback_scenario(seed, 80.0)
}
pub(super) fn fallback_none(seed: u32) -> Scenario {
    fallback_scenario(seed, 0.0)
}

pub(super) fn fire_on_move_scenario(seed: u32, fire_while_moving: bool) -> Scenario {
    let mut d0 = base_doctrine();
    d0.engagement_distance = 20.0;
    d0.fire_while_moving = fire_while_moving;
    // Isolate `fireWhileMoving`: no shots from the halts between rushes (ADR 0025 §6).
    d0.fire_while_rushing = false;
    let mut d1 = base_doctrine();
    d1.engagement_distance = 90.0;
    Scenario {
        map: ArenaMap::flat(100, 20),
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, 10.5, 9.5, d0.clone()),
            place(2, 0, 10.5, 10.5, d0),
            place(3, 1, 80.5, 9.5, d1.clone()),
            place(4, 1, 80.5, 10.5, d1),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

pub(super) fn fire_on_move_on(seed: u32) -> Scenario {
    fire_on_move_scenario(seed, true)
}
pub(super) fn fire_on_move_off(seed: u32) -> Scenario {
    fire_on_move_scenario(seed, false)
}
