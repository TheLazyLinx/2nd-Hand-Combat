//! Game-wide catalog definitions: surfaces, map presets, unit specs, weapon specs,
//! default factions, doctrine rules, and centralized simulation tuning constants.
//!
//! Invariant: base materials (units, weapons, items, surfaces) are defined game-wide here
//! and referenced by compact static IDs in simulation loops; scenarios only compose loadouts.

#[cfg(test)]
use crate::inventory::{
    ITEM_FRAG_GRENADE, ITEM_TEST_BAYONET, ITEM_TEST_BAYONET_RIFLE, ITEM_TEST_CARBINE,
    ITEM_TEST_RIFLE,
};
use crate::{
    inventory::{
        item_spec, ItemId, ITEM_BAYONET, ITEM_ENTRENCHING_TOOL, ITEM_MEDICAL_SUPPLY, ITEM_RATION,
        ITEM_RIFLE, ITEM_RIFLE_AMMO, ITEM_WATER,
    },
    types::*,
};

mod chateau_bois1914;
mod encounter1914;
mod firearms;
mod la_ferte1914;
mod melee;
mod morale;
mod presets;
mod scenarios;
pub(crate) mod ww1;
#[cfg(test)]
mod ww1_tests;
pub(crate) use firearms::{MagazineSpec, Reload};
pub(crate) use melee::{bayonet_spec, blade_spec, BayonetSpec, BladeSpec, Grip, MeleeSpec, MELEE};
#[cfg(test)]
pub(crate) use morale::TEST_RIFLEMAN_SPEC;
pub(crate) use morale::{
    MoraleSpec, ProneSpec, ROUTING_REPLAN_SECONDS, ROUTING_REPLAN_STAGGER_SECONDS,
    ROUTING_SEARCHES_PER_TICK, ROUTING_STAGE_COST_FACTOR, ROUTING_STAGE_METRES,
    ROUTING_THREAT_LIMIT,
};

pub(crate) const STEP: f64 = 0.05;
pub(crate) const REVEAL_TICKS: u32 = 40;
pub(crate) const LOW_OBSTACLE_HEIGHT: f64 = 0.9;
pub(crate) const FULL_OBSTACLE_HEIGHT: f64 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WeaponId(pub(crate) usize);

pub(crate) const WEAPON_RIFLE: WeaponId = WeaponId(0);
// WeaponIds 1..=5 are the 1914 catalog (`ww1`); test weapons follow.
#[cfg(test)]
pub(crate) const WEAPON_TEST_CARBINE: WeaponId = WeaponId(6);
#[cfg(test)]
pub(crate) const WEAPON_TEST_BAYONET_RIFLE: WeaponId = WeaponId(7);
#[cfg(test)]
pub(crate) const WEAPON_TEST_RIFLE: WeaponId = WeaponId(8);

#[derive(Debug)]
pub(crate) struct WeaponSpec {
    pub id: &'static str,
    pub range: f64,
    pub max_range: f64,
    pub damage: f64,
    /// Mechanical spread of the weapon and ammunition (50%-circle diameter in MOA).
    pub dispersion_moa: f64,
    pub ammo_item: ItemId,
    pub cooldown: f64,
    /// Shooter-term dispersion multiplier applied while moving (still 1.0 in Phase 9).
    pub moving_fire_multiplier: f64,
    /// Close-combat mode without a bayonet (butt stroke); `None` = cannot strike (ADR 0015).
    pub melee: Option<MeleeSpec>,
    /// Bayonet items that fix onto this weapon (ADR 0015).
    pub compatible_bayonets: &'static [ItemId],
    /// Magazine and reload model (ADR 0016 §3); `None` draws rounds from carried ammunition.
    pub magazine: Option<MagazineSpec>,
}

/// Stripped-down generic service rifle (Sprint E Phase 21a, decision E9): modeled on the 1914
/// French Lebel — 8-round tube magazine reloaded one cartridge at a time, 3.5 s bolt cycle,
/// butt stroke, and compatible standard bayonet.
const RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "rifle",
    range: 400.0,
    max_range: 800.0,
    damage: 55.0,
    dispersion_moa: 4.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 3.5,
    moving_fire_multiplier: 2.5,
    melee: Some(melee::STANDARD_BUTT_STROKE),
    compatible_bayonets: &[ITEM_BAYONET],
    magazine: Some(MagazineSpec {
        capacity: 8,
        reload: Reload::PerRound {
            seconds: 2.0,
            setup_seconds: 0.0,
        },
    }),
};

/// Test-only compressed-scale rifle for small-arena morale/melee unit tests (no magazine, no melee).
#[cfg(test)]
const TEST_RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-rifle",
    range: 12.0,
    max_range: 40.0,
    damage: 20.0,
    dispersion_moa: 60.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 1.0,
    moving_fire_multiplier: 1.0,
    melee: None,
    compatible_bayonets: &[],
    magazine: None,
};

#[cfg(test)]
const TEST_CARBINE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-carbine",
    range: 5.0,
    max_range: 25.0,
    damage: 20.0,
    dispersion_moa: 80.0,
    ammo_item: ITEM_RIFLE_AMMO,
    cooldown: 1.0,
    moving_fire_multiplier: 1.0,
    melee: None,
    compatible_bayonets: &[],
    magazine: None,
};

/// Test rifle: compressed-scale rifle ballistics plus a butt stroke and a compatible test bayonet.
#[cfg(test)]
const TEST_BAYONET_RIFLE_SPEC: WeaponSpec = WeaponSpec {
    id: "test-bayonet-rifle",
    melee: Some(melee::TEST_BUTT_STROKE),
    compatible_bayonets: &[ITEM_TEST_BAYONET],
    ..TEST_RIFLE_SPEC
};

#[cfg(not(test))]
const WEAPONS: [WeaponSpec; 6] = [
    RIFLE_SPEC,
    ww1::LEBEL,
    ww1::GEWEHR_98,
    ww1::M1892,
    ww1::C96,
    ww1::C96_RED9,
];

#[cfg(test)]
const WEAPONS: [WeaponSpec; 9] = [
    RIFLE_SPEC,
    ww1::LEBEL,
    ww1::GEWEHR_98,
    ww1::M1892,
    ww1::C96,
    ww1::C96_RED9,
    TEST_CARBINE_SPEC,
    TEST_BAYONET_RIFLE_SPEC,
    TEST_RIFLE_SPEC,
];

#[inline]
pub(crate) fn weapon_spec(id: WeaponId) -> &'static WeaponSpec {
    &WEAPONS[id.0]
}

#[derive(Debug)]
pub(crate) struct UnitSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub max_hp: f64,
    pub speed: f64,
    pub eye_height: f64,
    pub muzzle_height: f64,
    pub body_radius: f64,
    pub body_height: f64,
    pub target_heights: [f64; 3],
    pub spotting_range: f64,
    /// World-space distance (metres) over which this unit can exchange voice contact reports (ADR 0011).
    pub voice_range: f64,
    /// Per-hop voice contact report latency in seconds (ADR 0011).
    pub report_delay_seconds: f64,
    /// Baseline shooter angular dispersion (50%-circle diameter in MOA).
    pub marksmanship_moa: f64,
    /// Shooter-term dispersion multiplier applied while moving (still 1.0 in Phase 9).
    pub moving_fire_multiplier: f64,
    pub max_weight_grams: u32,
    pub max_stowed_volume_ml: u32,
    pub default_loadout: &'static [(ItemId, u32)],
    /// Morale/suppression model (ADR 0014); `None` keeps legacy behaviour (no morale state).
    pub morale: Option<&'static MoraleSpec>,
    /// Prone posture companion spec (ADR 0014 §8); `None` means the unit never goes prone.
    pub prone: Option<&'static ProneSpec>,
    /// Running speed multiplier while charging (ADR 0015); `1.0` for units that never charge.
    pub charge_speed_multiplier: f64,
    /// Close-combat skill factor in the melee contest (ADR 0015 §4).
    pub melee_skill: f64,
    /// Scale-dependent tactical radii (ADR 0016 §2, Sprint D decision D3).
    pub tactics: &'static TacticsSpec,
    /// Body geometry for melee reach (ADR 0017 §8): shoulder offset from the body centre and
    /// shoulder-to-grip arm length (metres, provisional).
    pub shoulder_offset_m: f64,
    pub arm_length_m: f64,
    /// How noticeable the uniform is: multiplies an observer's spotting budget against this
    /// unit (ADR 0016 §4). `1.0` for legacy units, so legacy sight is unchanged.
    pub conspicuity: f64,
    /// Two-layer wound & combat fitness model (ADR 0023); `None` keeps legacy flat HP damage.
    pub wounds: Option<&'static crate::wounds::WoundSpec>,
    /// Default weapon proficiency traits for this unit definition (ADR 0022 §4).
    pub default_proficiencies: &'static [WeaponProficiency],
}

/// Per-unit-type tactical radii that scale with engagement distances (ADR 0016 §2).
#[derive(Debug)]
pub(crate) struct TacticsSpec {
    pub reposition_radius: f64,
    pub fallback_radius: f64,
    pub investigate_max_radius: f64,
    pub investigate_max_cost: f64,
    pub threat_moved_distance: f64,
    /// Decision cadence (ticks) while no seen enemy is within `contact_radius` (ADR 0016 §7
    /// amendment); `TUNING.decision_interval_ticks` applies otherwise.
    pub quiet_decision_interval_ticks: u32,
    pub contact_radius: f64,
    /// Spread first decisions (and so first route plans) over the first
    /// `quiet_decision_interval_ticks` ticks by unit ID (option F).
    pub stagger_first_decision: bool,
    /// Fastest routes ignore threat-list changes when deciding whether to replan (option M):
    /// threats do not enter fastest-route costs. Revisit if other factors start to.
    pub fastest_route_ignores_threats: bool,
    /// Firing-position searches weigh only this many nearest known threats; `0` weighs all
    /// (option P).
    pub reposition_threat_limit: usize,
    /// Firing-position candidates are sampled on rings this far apart (points about twice this
    /// apart along each ring); `0.0` scores every cell in the radius (option Q).
    pub reposition_sample_spacing: f64,
    /// A change of nearest visible target forces a new decision; when `false`, only gaining or
    /// losing all targets does, and position is otherwise reconsidered on cadence (option R).
    pub decide_on_retarget: bool,
    /// A `hold` soldier investigates only within its hold radius (option W); otherwise the
    /// mission filter discards the result after a costly search.
    pub investigate_within_hold_radius: bool,
}

/// Realistic-scale tactical radii (shared by base infantry and 1914 units; ADR 0016 §2 & §7).
pub(crate) const STANDARD_TACTICS: TacticsSpec = TacticsSpec {
    reposition_radius: 10.0,
    fallback_radius: 40.0,
    investigate_max_radius: 250.0,
    investigate_max_cost: 60.0,
    threat_moved_distance: 5.0,
    quiet_decision_interval_ticks: 20,
    contact_radius: 100.0,
    stagger_first_decision: true,
    fastest_route_ignores_threats: true,
    reposition_threat_limit: 4,
    reposition_sample_spacing: 2.0,
    decide_on_retarget: false,
    investigate_within_hold_radius: true,
};

/// Pre-Sprint-D compressed-scale tactical radii (used by test-only small-arena specs).
#[cfg(test)]
pub(crate) const LEGACY_TACTICS: TacticsSpec = TacticsSpec {
    reposition_radius: 3.0,
    fallback_radius: 5.0,
    investigate_max_radius: 24.0,
    investigate_max_cost: 40.0,
    threat_moved_distance: 2.0,
    quiet_decision_interval_ticks: 10,
    contact_radius: 0.0,
    stagger_first_decision: false,
    fastest_route_ignores_threats: false,
    reposition_threat_limit: 0,
    reposition_sample_spacing: 0.0,
    decide_on_retarget: true,
    investigate_within_hold_radius: false,
};

/// Stripped-down generic infantry default loadout (Sprint E Phase 21a, decision E9): rifle,
/// 60 rounds, bayonet, entrenching tool, medical supplies, rations, and water — no grenades.
const INFANTRY_DEFAULT_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_BAYONET, 1),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

const INFANTRY_BASE: UnitSpec = UnitSpec {
    id: "infantry",
    name: "Infantry",
    max_hp: 100.0,
    speed: 1.4,
    eye_height: 1.6,
    muzzle_height: 1.4,
    body_radius: 0.25,
    body_height: 1.75,
    target_heights: [0.4, 0.9, 1.4],
    spotting_range: 300.0,
    voice_range: 30.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 20.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: INFANTRY_DEFAULT_LOADOUT,
    morale: Some(&morale::STANDARD_MORALE),
    prone: None,
    charge_speed_multiplier: 2.2,
    melee_skill: 1.0,
    tactics: &STANDARD_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    conspicuity: 1.0,
    wounds: Some(&crate::wounds::STANDARD_WOUNDS),
    default_proficiencies: &[],
};

const INFANTRY_PRONE_POSTURE: UnitSpec = morale::prone_posture(INFANTRY_BASE);
const INFANTRY_KNEELING_POSTURE: UnitSpec = morale::kneeling_posture(INFANTRY_BASE);
const INFANTRY_PRONE: ProneSpec =
    morale::prone_spec(&INFANTRY_PRONE_POSTURE, &INFANTRY_KNEELING_POSTURE);

pub(crate) const INFANTRY_SPEC: UnitSpec = UnitSpec {
    prone: Some(&INFANTRY_PRONE),
    ..INFANTRY_BASE
};

/// Test-only morale-free, compressed-scale infantry spec for small-arena morale/melee unit tests.
#[cfg(test)]
const TEST_LEGACY_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_TEST_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_FRAG_GRENADE, 2),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

#[cfg(test)]
pub(crate) const TEST_LEGACY_INFANTRY_SPEC: UnitSpec = UnitSpec {
    id: "test-dummy",
    name: "Test Dummy",
    max_hp: 100.0,
    speed: 2.0,
    eye_height: 1.6,
    muzzle_height: 1.4,
    body_radius: 0.25,
    body_height: 1.75,
    target_heights: [0.4, 0.9, 1.4],
    spotting_range: 14.0,
    voice_range: 25.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 360.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: TEST_LEGACY_LOADOUT,
    morale: None,
    prone: None,
    charge_speed_multiplier: 1.0,
    melee_skill: 1.0,
    tactics: &LEGACY_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    conspicuity: 1.0,
    wounds: None,
    default_proficiencies: &[],
};

#[cfg(test)]
const TEST_SCOUT_DEFAULT_LOADOUT: &[(ItemId, u32)] =
    &[(ITEM_TEST_CARBINE, 1), (ITEM_RIFLE_AMMO, 60)];

#[cfg(test)]
pub(crate) const TEST_SCOUT_SPEC: UnitSpec = UnitSpec {
    id: "test-scout",
    name: "Test Scout",
    max_hp: 100.0,
    speed: 4.0,
    eye_height: 2.2,
    muzzle_height: 2.0,
    body_radius: 0.25,
    body_height: 2.3,
    target_heights: [0.6, 1.2, 1.9],
    spotting_range: 18.0,
    voice_range: 25.0,
    report_delay_seconds: 2.0,
    marksmanship_moa: 360.0,
    moving_fire_multiplier: 1.0,
    max_weight_grams: 20_000,
    max_stowed_volume_ml: 15_000,
    default_loadout: TEST_SCOUT_DEFAULT_LOADOUT,
    morale: None,
    prone: None,
    charge_speed_multiplier: 1.0,
    melee_skill: 1.0,
    tactics: &LEGACY_TACTICS,
    shoulder_offset_m: 0.20,
    arm_length_m: 0.65,
    conspicuity: 1.0,
    wounds: None,
    default_proficiencies: &[],
};

/// Test rifleman loadout: the legacy infantry loadout with the test bayonet rifle and a bayonet.
#[cfg(test)]
pub(crate) const TEST_RIFLEMAN_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_TEST_BAYONET_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_TEST_BAYONET, 1),
    (ITEM_FRAG_GRENADE, 2),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

#[cfg(not(test))]
const UNIT_SPECS: [&UnitSpec; 7] = [
    &INFANTRY_SPEC,
    &ww1::FR_INFANTRY,
    &ww1::DE_INFANTRY,
    &ww1::FR_OFFICER,
    &ww1::DE_OFFICER,
    &ww1::FR_MG_CREW,
    &ww1::DE_MG_CREW,
];

#[cfg(test)]
const UNIT_SPECS: [&UnitSpec; 10] = [
    &INFANTRY_SPEC,
    &ww1::FR_INFANTRY,
    &ww1::DE_INFANTRY,
    &ww1::FR_OFFICER,
    &ww1::DE_OFFICER,
    &ww1::FR_MG_CREW,
    &ww1::DE_MG_CREW,
    &TEST_SCOUT_SPEC,
    &TEST_RIFLEMAN_SPEC,
    &TEST_LEGACY_INFANTRY_SPEC,
];

/// Largest `conspicuity` of any unit type: perception radius queries use
/// `spotting_range × max_conspicuity()` and then apply each target's own value exactly.
pub(crate) fn max_conspicuity() -> f64 {
    UNIT_SPECS
        .iter()
        .map(|u| u.conspicuity)
        .fold(1.0_f64, f64::max)
}

pub(crate) fn unit_spec(id: &str) -> Option<&'static UnitSpec> {
    UNIT_SPECS.iter().copied().find(|spec| spec.id == id)
}

#[inline]
pub(crate) fn default_unit_spec() -> &'static UnitSpec {
    &INFANTRY_SPEC
}

// Re-export infantry defaults strictly for tests/oracles referencing baseline unit metrics.
#[cfg(test)]
pub(crate) const SPEED: f64 = INFANTRY_SPEC.speed;

/// Centralized simulation tuning constants for decision cadence, tactical radii, sustainment,
/// and consumables. Keeps gameplay parameters in one place rather than scattered literals.
pub(crate) struct Tuning {
    pub decision_interval_ticks: u32,
    /// Hostiles within this distance are sight-checked every pass (ADR 0016 §7 amendment).
    pub sight_near_radius: f64,
    /// Farther hostiles are sight-checked fresh every this many ticks, staggered by observer ID.
    pub sight_far_refresh_ticks: u32,
    pub sharing_interval_ticks: u32,
    pub memory_expiry_ticks: u32,
    pub contact_report_error_per_hop: f64,
    pub max_contact_hops: u32,
    pub score_tolerance: f64,
    pub advance_arrive_distance: f64,
    pub fallback_arrive_distance: f64,
    pub fallback_distance_margin: f64,
    pub patrol_arrive_distance: f64,
    pub nutrition_drain_per_second: f64,
    pub hydration_drain_per_second: f64,
    pub shortage_threshold: f64,
    pub nutrition_shortage_penalty: f64,
    pub hydration_shortage_penalty: f64,
    pub blast_radius: f64,
    pub grenade_blast_height: f64,
    pub grenade_damage: f64,
    pub grenade_cooldown_seconds: f64,
    pub grenade_throw_dispersion_moa: f64,
    pub medical_heal: f64,
    pub need_use_threshold: f64,
    pub need_restore: f64,
    /// How long a soldier's last shot marks its target as engaged (`maxShootersPerTarget`).
    pub fire_target_memory_seconds: f64,
}

pub(crate) const TUNING: Tuning = Tuning {
    decision_interval_ticks: 10,
    // Provisional: beyond 50 m a 0.5 s sight sample (option S, was 0.25 s) is a small delay;
    // legacy spotting is 14 m.
    sight_near_radius: 50.0,
    sight_far_refresh_ticks: 10,
    sharing_interval_ticks: 10,
    memory_expiry_ticks: 200,
    contact_report_error_per_hop: 1.5,
    max_contact_hops: 8,
    score_tolerance: 0.01,
    advance_arrive_distance: 0.2,
    fallback_arrive_distance: 0.3,
    fallback_distance_margin: 0.25,
    patrol_arrive_distance: 0.4,
    nutrition_drain_per_second: 0.5,
    hydration_drain_per_second: 1.0,
    shortage_threshold: 25.0,
    nutrition_shortage_penalty: 0.15,
    hydration_shortage_penalty: 0.25,
    blast_radius: 1.5,
    grenade_blast_height: 0.3,
    grenade_damage: 40.0,
    grenade_cooldown_seconds: 3.0,
    // Provisional throw dispersion term (50%-circle diameter in MOA), combined in quadrature with shooter marksmanship.
    grenade_throw_dispersion_moa: 360.0,
    medical_heal: 25.0,
    need_use_threshold: 50.0,
    need_restore: 40.0,
    // Provisional: about two bolt-action cycles.
    fire_target_memory_seconds: 5.0,
};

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

pub fn surface_definition(id: Surface) -> &'static SurfaceDefinition {
    static DEFS: std::sync::OnceLock<Vec<SurfaceDefinition>> = std::sync::OnceLock::new();
    let defs = DEFS.get_or_init(|| {
        [
            Surface::Open,
            Surface::Road,
            Surface::Mud,
            Surface::Brush,
            Surface::Woodland,
        ]
        .into_iter()
        .map(|id| {
            let (
                name,
                movement_multiplier,
                spotting_multiplier,
                vegetation_height,
                vegetation_stop_per_metre,
                color,
            ) = match id {
                Surface::Open => ("Open", 1.0, 1.0, 0.0, 0.0, 0x91a873),
                Surface::Road => ("Road", 1.15, 1.0, 0.0, 0.0, 0xc0ac83),
                Surface::Mud => ("Mud", 0.6, 1.0, 0.0, 0.0, 0x796b51),
                Surface::Brush => ("Brush", 0.8, 2.0, 1.8, 0.04, 0x71894e),
                Surface::Woodland => ("Woodland", 0.7, 3.0, 3.0, 0.10, 0x3e6845),
            };
            SurfaceDefinition {
                id,
                name: name.into(),
                movement_multiplier,
                spotting_multiplier,
                vegetation_height,
                vegetation_stop_per_metre,
                color,
            }
        })
        .collect()
    });
    &defs[match id {
        Surface::Open => 0,
        Surface::Road => 1,
        Surface::Mud => 2,
        Surface::Brush => 3,
        Surface::Woodland => 4,
    }]
}

const PRESET_WIDTH: u32 = 128;
const PRESET_HEIGHT: u32 = 80;

fn base() -> ArenaMap {
    let mut map = ArenaMap::flat(PRESET_WIDTH, PRESET_HEIGHT);
    map.patrol = vec![
        Point { x: 22.5, y: 22.5 },
        Point { x: 50.5, y: 22.5 },
        Point { x: 78.5, y: 58.5 },
        Point { x: 106.5, y: 58.5 },
    ];
    map
}

fn paint(m: &mut ArenaMap, x0: usize, y0: usize, x1: usize, y1: usize, s: Surface) {
    let w = m.width as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            m.surfaces[y * w + x] = s;
        }
    }
}

fn obstacle_rect(m: &mut ArenaMap, x: u32, y: u32, width: u32, height: u32, height_metres: f64) {
    m.obstacles.push(Obstacle {
        x,
        y,
        width,
        height,
        height_metres,
    });
}

fn presets() -> Vec<MapPreset> {
    let mut training = base();
    paint(&mut training, 0, 36, 128, 44, Surface::Road);
    // Central full-height wall split by the road opening at y = 36..44.
    obstacle_rect(&mut training, 62, 16, 2, 20, FULL_OBSTACLE_HEIGHT);
    obstacle_rect(&mut training, 62, 44, 2, 20, FULL_OBSTACLE_HEIGHT);
    for (x, y) in [(38, 22), (38, 52), (88, 22), (88, 52)] {
        obstacle_rect(&mut training, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }

    let mut ridge = base();
    let stride = (PRESET_WIDTH + 1) as usize;
    for y in 0..=PRESET_HEIGHT as usize {
        for x in 0..=PRESET_WIDTH as usize {
            let ridge_height = (1.0 - ((x as f64 - 64.0).abs() / 32.0)).max(0.0) * 6.0;
            let hollow = (1.0
                - (((x as f64 - 28.0).powi(2) + (y as f64 - 52.0).powi(2)).sqrt() / 20.0))
                .max(0.0)
                * 4.5;
            ridge.elevations[y * stride + x] = ridge_height - hollow;
        }
    }
    paint(&mut ridge, 0, 36, 128, 44, Surface::Road);
    paint(&mut ridge, 72, 12, 100, 28, Surface::Brush);
    for (x, y) in [(46, 22), (80, 54)] {
        obstacle_rect(&mut ridge, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }

    let mut woodland = base();
    paint(&mut woodland, 20, 8, 52, 36, Surface::Woodland);
    paint(&mut woodland, 76, 44, 108, 72, Surface::Woodland);
    paint(&mut woodland, 28, 48, 56, 68, Surface::Brush);
    paint(&mut woodland, 72, 12, 100, 32, Surface::Brush);
    paint(&mut woodland, 0, 36, 128, 44, Surface::Road);
    paint(&mut woodland, 56, 0, 72, 36, Surface::Mud);
    paint(&mut woodland, 56, 44, 72, 80, Surface::Mud);
    for (x, y) in [(44, 22), (82, 52)] {
        obstacle_rect(&mut woodland, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }
    vec![
        MapPreset {
            id: "training".into(),
            name: "Training Ground".into(),
            description: "A 128 × 80 m field with a central road, dividing stone wall, and low earthworks.".into(),
            map: training,
        },
        MapPreset {
            id: "ridge".into(),
            name: "Ridge and Hollow".into(),
            description: "A 128 × 80 m rolling ridge and hollow where elevation opens sightlines and shapes travel.".into(),
            map: ridge,
        },
        MapPreset {
            id: "woodland".into(),
            name: "Woodland Crossing".into(),
            description: "A 128 × 80 m crossing flanked by woodland groves, brush, and muddy ground.".into(),
            map: woodland,
        },
    ]
}

pub fn editor_rules() -> EditorRules {
    EditorRules {
        min_dimension: 1,
        // 384 m × 256 m for the 1914 scale (ADR 0016 §6); gated on the Phase 16 benchmarks.
        max_width: 384,
        max_height: 256,
        min_elevation: -100.0,
        max_elevation: 100.0,
        max_obstacle_height: 100.0,
    }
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
        })
        .collect()
}

fn rule(min: f64, max: f64, step: f64) -> Rule {
    Rule { min, max, step }
}

pub(crate) fn doctrine_rules() -> DoctrineRules {
    DoctrineRules {
        // 2–12 m covered the legacy rifle (range 12 m); 400 m covers 1914 rifles (Phase 17,
        // approved 29 November 2026). Per soldier the useful maximum is the weapon's range.
        engagement_distance: rule(2.0, 400.0, 1.0),
        grenade_max_distance: rule(2.0, 6.0, 0.5),
        grenade_min_enemies: rule(2.0, 8.0, 1.0),
        grenade_safety_margin: rule(0.0, 2.0, 0.25),
        medical_hp_threshold: rule(1.0, 99.0, 1.0),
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
        emplaced_weapons: crate::mounts::emplaced_weapon_definitions(),
        default_factions: default_factions(),
        default_doctrine: Doctrine {
            engagement_distance: 100.0,
            fallback_hp: 50.0,
            position_preference: PositionPreference::Balanced,
            route_preference: RoutePreference::Fastest,
            grenades: GrenadeDoctrine::default(),
            medical: MedicalDoctrine::default(),
            out_of_ammo_behavior: OutOfAmmoBehavior::default(),
            fire_while_moving: false,
            mission: Mission::Patrol,
            charge_distance: 0.0,
            bayonet: BayonetPolicy::OnCharge,
            max_shooters_per_target: 0,
            fire_at_suspected: false,
            formation: Formation::Loose,
            formation_spacing: 0.0,
            formation_over_cover: false,
            fire_discipline: FireDiscipline::AtWill,
            initiative: Initiative::High,
            deployment_inertia: 1.0,
            fire_posture: FirePosture::Auto,
            fire_while_rushing: true,
        },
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
