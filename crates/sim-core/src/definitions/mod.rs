//! Game-wide catalog definitions: surfaces, map presets, unit specs, weapon specs,
//! default factions, doctrine rules, and centralized simulation tuning constants.
//! `mod.rs` wires the catalog together (factions, doctrine rules, `catalog()`); `weapons.rs`,
//! `units.rs`, `tuning.rs`, and `maps.rs` hold weapon specs, unit and tactics specs, `TUNING`,
//! and surfaces with map presets; `squads.rs` holds the deployable squad templates.
//!
//! Invariant: base materials (units, weapons, items, surfaces) are defined game-wide here
//! and referenced by compact static IDs in simulation loops; scenarios only compose loadouts.

use crate::{
    inventory::{
        item_spec, ItemId, ITEM_BAYONET, ITEM_ENTRENCHING_TOOL, ITEM_MEDICAL_SUPPLY, ITEM_RATION,
        ITEM_RIFLE, ITEM_RIFLE_AMMO, ITEM_WATER,
    },
    types::*,
};

mod maps;
mod nations;
mod tuning;
mod units;
mod weapons;
pub use maps::*;
pub(crate) use tuning::*;
pub(crate) use units::*;
pub(crate) use weapons::*;

mod chateau_bois1914;
mod cottages1914;
mod cottages_orders1914;
mod counterattack1914;
mod encounter1914;
mod firearms;
mod hamlet1914;
mod la_ferte1914;
mod la_ferte_orders1914;
mod melee;
mod mg_teams1914;
mod morale;
mod presets;
pub(crate) use presets::default_doctrine;
mod scenarios;
mod squads;
#[cfg(test)]
mod squads_formation_tests;
#[cfg(test)]
mod squads_platoon_tests;
#[cfg(test)]
mod squads_tests;
#[cfg(test)]
mod test_specs;
#[cfg(test)]
pub(crate) use test_specs::*;
pub(crate) mod ww1;
#[cfg(test)]
mod ww1_tests;
pub(crate) use firearms::{MagazineSpec, Reload};
pub(crate) use melee::{bayonet_spec, blade_spec, BayonetSpec, BladeSpec, Grip, MeleeSpec, MELEE};
#[cfg(test)]
pub(crate) use morale::STANDARD_MORALE;
pub(crate) use morale::{
    MoraleSpec, ProneSpec, ROUTING_REPLAN_SECONDS, ROUTING_REPLAN_STAGGER_SECONDS,
    ROUTING_SEARCHES_PER_TICK, ROUTING_STAGE_COST_FACTOR, ROUTING_STAGE_METRES,
    ROUTING_THREAT_LIMIT,
};

pub(crate) const STEP: f64 = 0.05;
pub(crate) const REVEAL_TICKS: u32 = 40;
pub(crate) const LOW_OBSTACLE_HEIGHT: f64 = 0.9;
pub(crate) const FULL_OBSTACLE_HEIGHT: f64 = 2.4;

pub fn default_factions() -> Vec<FactionDefinition> {
    vec![
        FactionDefinition {
            id: 0,
            name: "North".into(),
            color: 0x315f62,
            patrol_direction: PatrolDirection::Forward,
            doctrine: DoctrineOverrides::default(),
        },
        FactionDefinition {
            id: 1,
            name: "South".into(),
            color: 0xa24f32,
            patrol_direction: PatrolDirection::Reverse,
            doctrine: DoctrineOverrides::default(),
        },
    ]
}

fn weapon_definitions() -> Vec<WeaponDefinition> {
    WEAPONS
        .iter()
        .map(|w| WeaponDefinition {
            id: w.id.into(),
            range: w.range,
            max_range: w.max_range,
            damage: w.damage,
            dispersion_moa: w.dispersion_moa,
            ammo_item_id: item_spec(w.ammo_item).id.into(),
            cooldown: w.cooldown,
            moving_fire_multiplier: w.moving_fire_multiplier,
            line_up_factor: w.line_up_factor,
            sight_floor_moa: w.sight_floor_moa,
        })
        .collect()
}

fn unit_definitions() -> Vec<UnitDefinition> {
    UNIT_SPECS
        .iter()
        .map(|u| UnitDefinition {
            id: u.id.into(),
            name: u.name.into(),
            max_hp: u.max_hp,
            speed: u.speed,
            eye_height: u.eye_height,
            muzzle_height: u.muzzle_height,
            body_radius: u.body_radius,
            body_height: u.body_height,
            target_heights: u.target_heights.to_vec(),
            spotting_range: u.spotting_range,
            voice_range: u.voice_range,
            report_delay_seconds: u.report_delay_seconds,
            marksmanship_moa: u.marksmanship_moa,
            aim: u.aim.map(|a| AimSkillDefinition {
                line_up_new_s: a.line_up_new_s,
                line_up_per_100m_s: a.line_up_per_100m_s,
                line_up_follow_s: a.line_up_follow_s,
                snap_moa: a.snap_moa,
                floor_moa: a.floor_moa,
                tau_s: a.tau_s,
            }),
            drill: u.drill,
            moving_fire_multiplier: u.moving_fire_multiplier,
            max_weight_grams: u.max_weight_grams,
            max_stowed_volume_ml: u.max_stowed_volume_ml,
            default_loadout: u
                .default_loadout
                .iter()
                .map(|&(item, quantity)| LoadoutEntry {
                    item_id: item_spec(item).id.into(),
                    quantity,
                })
                .collect(),
            default_proficiencies: u.default_proficiencies.to_vec(),
            nation: nations::nation_of(u.id),
        })
        .collect()
}

fn rule(min: f64, max: f64, step: f64) -> Rule {
    Rule { min, max, step }
}

pub(crate) fn doctrine_rules() -> DoctrineRules {
    DoctrineRules {
        // 2–12 m covered the legacy rifle (range 12 m); 400 m covers 1914 rifles
        // (approved 29 November 2026). Per soldier the useful maximum is the weapon's range.
        engagement_distance: rule(2.0, 400.0, 1.0),
        fallback_hp: rule(
            crate::wounds::STANDARD_WOUNDS.collapse_condition + 1.0,
            100.0,
            1.0,
        ),
        grenade_max_distance: rule(2.0, 6.0, 0.5),
        grenade_min_enemies: rule(2.0, 8.0, 1.0),
        grenade_safety_margin: rule(0.0, 2.0, 0.25),
        medical_safe_seconds: rule(0.0, 30.0, 1.0),
        medical_cooldown_seconds: rule(1.0, 60.0, 1.0),
        // Provisional: metres; 0 = never charge (ADR 0015).
        charge_distance: rule(0.0, 200.0, 1.0),
        // Friends already firing at a target before a soldier spreads fire; 0 = no limit.
        max_shooters_per_target: rule(0.0, 16.0, 1.0),
        // Metres; 0 = formation catalog default (ADR 0018).
        formation_spacing: rule(0.0, 15.0, 0.5),
        // Multiplier scaling formation-change / wheeling reorganization time (ADR 0018).
        deployment_inertia: rule(0.0, 3.0, 0.25),
    }
}

pub fn catalog() -> Catalog {
    let maps = presets();
    Catalog {
        editor_rules: editor_rules(),
        maps,
        scenarios: scenarios::scenario_presets(),
        operations: vec![
            cottages1914::cottages_1914(),
            counterattack1914::counterattack_1914(),
        ],
        surfaces: [
            Surface::Open,
            Surface::Road,
            Surface::Mud,
            Surface::Brush,
            Surface::Woodland,
        ]
        .into_iter()
        .map(|s| surface_definition(s).clone())
        .collect(),
        low_obstacle_height: LOW_OBSTACLE_HEIGHT,
        full_obstacle_height: FULL_OBSTACLE_HEIGHT,
        units: unit_definitions(),
        weapons: weapon_definitions(),
        emplaced_weapons: crate::mounts::emplaced_weapon_definitions()
            .into_iter()
            .map(|d| EmplacedWeaponDefinition {
                nation: nations::nation_of(&d.id),
                ..d
            })
            .collect(),
        gun_crew_radius: crate::mounts::ASSIGNED_RECRUIT_RADIUS_M,
        gun_pickup_radius: crate::mounts::OPPORTUNISTIC_RECRUIT_RADIUS_M,
        squad_templates: squads::squad_templates(),
        default_factions: default_factions(),
        default_doctrine: presets::default_doctrine(),
        doctrine_presets: presets::doctrine_presets(),
        items: crate::inventory::items(),
        item_use_properties: crate::consumables::catalog(),
        default_inventory: crate::inventory::Inventory::default_infantry().snapshot(),
        doctrine_rules: doctrine_rules(),
        max_per_faction: crate::validation::SKIRMISH_MAX_PER_FACTION,
        default_time_limit: 600.0,
        default_seed: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map;
    #[test]
    fn presets_connect_opposite_sides() {
        for preset in catalog().maps {
            for point in &preset.map.patrol {
                assert!(
                    !map::blocked(&preset.map, *point),
                    "{} has a blocked patrol point",
                    preset.name
                );
            }
            let search = crate::navigation::Search::new(
                &preset.map,
                Point { x: 10.5, y: 40.5 },
                None,
                RoutePreference::Fastest,
            );
            assert!(
                search.cost(Point { x: 117.5, y: 40.5 }).is_some(),
                "{}",
                preset.name
            );
        }
    }
}
