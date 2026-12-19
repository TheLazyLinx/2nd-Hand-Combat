//! Unit and tactics specifications: the standard infantry spec and its postures, test-only
//! specs, the unit table, and lookups by definition ID.

use super::*;
use crate::const_table::{join, part_total};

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
    /// Baseline shooter angular dispersion (50%-circle diameter in MOA). For a soldier with an
    /// `aim` skill it is only the rest-state value (grenades); his rifle fire uses `aim`.
    pub marksmanship_moa: f64,
    /// Aiming skill (ADR 0026 §1–2); `None` keeps the legacy fire model: a shot every weapon
    /// cycle at the fixed `marksmanship_moa`, and the pinned cooldown multiplier.
    pub aim: Option<&'static AimSkill>,
    /// Drill (0–1, ADR 0026 §5–6): how little suppression slows the bolt, and how surely a man
    /// who misses a volley command holds for the next.
    pub drill: f64,
    /// Shooter-term dispersion multiplier applied while moving (still 1.0).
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
    /// Scale-dependent tactical radii (ADR 0016 §2).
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

/// How a soldier lines up and aims a shot (ADR 0026 §1–2). Line-up for a new target grows with
/// range; the shooter spread narrows from `snap_moa` toward the floor with aiming time:
/// `floor + (snap − floor) · exp(−t / tau)`.
#[derive(Debug)]
pub(crate) struct AimSkill {
    /// Rough sight picture on a new target at 100 m (seconds).
    pub line_up_new_s: f64,
    /// Extra line-up per further 100 m (seconds); nearer targets take less, down to half.
    pub line_up_per_100m_s: f64,
    /// Line-up for a follow-up shot on the same target (seconds).
    pub line_up_follow_s: f64,
    /// Shooter spread with no aiming time (50%-circle diameter, MOA).
    pub snap_moa: f64,
    /// Training floor of the shooter spread (MOA); the rifle's sight floor may be higher.
    pub floor_moa: f64,
    /// Aiming time constant (seconds).
    pub tau_s: f64,
}

/// 1914 line infantry, French and German alike (ADR 0026 §2, owner decision; provisional).
/// The floor is a field floor, not a range one: 20 MOA, so an ordinary man with ample time hits
/// the Hitchman (1952) head-and-torso target at 187.5 m about as often as the trial's experts did
/// in 3 s (ADR 0026, amendment of 19 December 2026).
pub(crate) const LINE_INFANTRY_AIM: AimSkill = AimSkill {
    line_up_new_s: 1.0,
    line_up_per_100m_s: 1.0,
    line_up_follow_s: 0.2,
    snap_moa: 60.0,
    floor_moa: 20.0,
    tau_s: 1.5,
};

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

/// Stripped-down generic infantry default loadout: rifle,
/// 60 rounds, bayonet, entrenching tool, medical supplies, rations, and water — no grenades.
pub(super) const INFANTRY_DEFAULT_LOADOUT: &[(ItemId, u32)] = &[
    (ITEM_RIFLE, 1),
    (ITEM_RIFLE_AMMO, 60),
    (ITEM_BAYONET, 1),
    (ITEM_ENTRENCHING_TOOL, 1),
    (ITEM_MEDICAL_SUPPLY, 2),
    (ITEM_RATION, 2),
    (ITEM_WATER, 2),
];

pub(super) const INFANTRY_BASE: UnitSpec = UnitSpec {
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
    // The same aiming skill as 1914 line infantry, so every production rifleman fires through
    // one pipeline.
    aim: Some(&LINE_INFANTRY_AIM),
    drill: 0.85,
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

pub(super) const INFANTRY_PRONE_POSTURE: UnitSpec = morale::prone_posture(INFANTRY_BASE);
pub(super) const INFANTRY_KNEELING_POSTURE: UnitSpec = morale::kneeling_posture(INFANTRY_BASE);
pub(super) const INFANTRY_PRONE: ProneSpec =
    morale::prone_spec(&INFANTRY_PRONE_POSTURE, &INFANTRY_KNEELING_POSTURE);

pub(crate) const INFANTRY_SPEC: UnitSpec = UnitSpec {
    prone: Some(&INFANTRY_PRONE),
    ..INFANTRY_BASE
};

#[cfg(test)]
const TEST_UNITS: &[&UnitSpec] = &super::test_specs::TEST_UNITS;
#[cfg(not(test))]
const TEST_UNITS: &[&UnitSpec] = &[];

/// The unit table's parts; test units are last.
const UNIT_PARTS: &[&[&UnitSpec]] = &[&[&INFANTRY_SPEC], &ww1::UNITS, TEST_UNITS];

pub(super) const UNIT_SPECS: [&UnitSpec; part_total(UNIT_PARTS)] = join(UNIT_PARTS);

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
