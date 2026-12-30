//! Morale, suppression, exertion, and prone-posture specifications (ADR 0014).
//!
//! Invariant: every value here is provisional tuning data, referenced by `UnitSpec.morale` /
//! `UnitSpec.prone`. Units whose spec has `morale: None` (including legacy `infantry`) never
//! read these tables, so legacy outcomes stay bit-identical.

use super::UnitSpec;

/// Routing search bounds (ADR 0016 §7 amendment, options E and L). Provisional: a broken soldier
/// keeps following its route and replans at most this often, weighing only the nearest threat
/// (option L narrowed E's nearest four to the nearest one).
/// Option T raised the replan interval from 2 s to 6 s, plus an ID-spread stagger of up to
/// `ROUTING_REPLAN_STAGGER_SECONDS` so replans do not bunch on one tick.
pub(crate) const ROUTING_REPLAN_SECONDS: f64 = 6.0;
pub(crate) const ROUTING_REPLAN_STAGGER_SECONDS: f64 = 2.0;
/// Option U: a protected retreat is planned in stages of about this many metres toward the
/// retreat edge (search cost grows with distance squared).
pub(crate) const ROUTING_STAGE_METRES: f64 = 30.0;
/// Option V: a stage search stops at this multiple of the stage's straight-line travel time; a
/// soldier with no protected stage within it runs straight back on a fastest route instead.
/// Provisional: protected cost on open ground is about 3x travel time, so 4 leaves room for a
/// short detour (2 capped nearly every search).
pub(crate) const ROUTING_STAGE_COST_FACTOR: f64 = 4.0;
pub(crate) const ROUTING_THREAT_LIMIT: usize = 1;
/// Protected routing searches allowed per tick (option I). Provisional: one search costs about
/// 21 ms at 1914 scale, so two in one tick would already exceed the 40 ms step gate.
pub(crate) const ROUTING_SEARCHES_PER_TICK: u32 = 1;

/// Per-unit-type morale constants (ADR 0014 §12). All values are provisional.
#[derive(Debug)]
pub(crate) struct MoraleSpec {
    pub base_morale: f64,
    /// Multiplier on every morale loss (lower is steadier).
    pub discipline: f64,
    pub suppression_radius: f64,
    pub near_miss_suppression: f64,
    pub impact_suppression: f64,
    pub blast_suppression: f64,
    pub blast_suppression_radius_factor: f64,
    pub suppression_decay_per_second: f64,
    pub suppression_decay_cover_multiplier: f64,
    pub suppression_loss_per_second: f64,
    pub wound_morale_per_hp: f64,
    /// Shock per noticed friendly death while recent losses stay within `casualty_threshold`.
    pub casualty_shock: f64,
    /// Shock per noticed friendly death past `casualty_threshold` (ADR 0014 §4 amendment).
    pub casualty_surge_shock: f64,
    /// Fraction of local strength (friends within notice reach plus recent losses) that can be
    /// lost recently before casualty shock surges.
    pub casualty_threshold: f64,
    /// Half-life of the recent-loss memory.
    pub casualty_half_life_seconds: f64,
    /// Distance within which a casualty can be noticed by sight (voice range always notices).
    pub casualty_notice_radius: f64,
    /// Sight notice (and local strength) counts only the soldier's own group; voice range
    /// always notices (ADR 0014 §4 amendment).
    pub casualty_notice_group_only: bool,
    /// Share of his section fallen at which an average man breaks, without his leader; `0.0`
    /// never (ADR 0014 §4, `morale/system/attrition.rs`).
    pub attrition_break_share: f64,
    /// How far that share differs between men, either way (spread by unit ID).
    pub attrition_break_spread: f64,
    /// Added to that share while his leader is by him.
    pub attrition_leader_share: f64,
    pub break_shock: f64,
    pub leader_loss_shock: f64,
    pub flank_radius: f64,
    /// Least angle between the known enemies that flank him, at most 90 (`Spread::flanks`).
    pub flank_arc_degrees: f64,
    pub flanked_loss_per_second: f64,
    /// Multiplies that loss for a man in a building. A rifle pit gives no such relief.
    pub flanked_building_multiplier: f64,
    pub outnumbered_loss_per_second: f64,
    pub leader_loss_multiplier: f64,
    pub cohesion_radius: f64,
    pub cohesion_per_ally: f64,
    pub cohesion_cap: f64,
    pub cover_protection_threshold: f64,
    pub cover_loss_multiplier: f64,
    /// Shooter-term dispersion multiplier for a stationary, unpinned soldier firing from solid
    /// cover (rested weapon on a wall/parapet; `< 1.0` steadies aim, `1.0` disables).
    pub rested_cover_aim_multiplier: f64,
    pub morale_recovery_per_second: f64,
    pub recovery_suppression_max: f64,
    pub recovery_quiet_seconds: f64,
    pub shaken_below: f64,
    pub shaken_recover: f64,
    pub pinned_above: f64,
    pub pinned_release: f64,
    pub broken_below: f64,
    /// Longest hesitation (spread by unit ID) between falling below `broken_below` and breaking;
    /// `0.0` breaks at once. A charge shock always breaks at once.
    pub break_delay_seconds: f64,
    pub rally_morale: f64,
    pub rally_suppression_max: f64,
    pub surrender_range: f64,
    /// A broken man held down by fire surrenders to an enemy he sees this near; `0.0` never.
    pub pinned_surrender_range: f64,
    /// A seen enemy within `surrender_range` bars a broken man's way out when it runs this close to
    /// straight at him, or bends as near to him.
    pub surrender_escape_arc_degrees: f64,
    /// He does not surrender with this many unbroken friends in sight within
    /// `surrender_friend_radius`, or with as many as the enemies he sees.
    pub surrender_friends: usize,
    pub surrender_friend_radius: f64,
    /// How long an unbroken friend must be within `surrender_friend_radius` of a prisoner to free
    /// him, seeing no enemy near enough to take him.
    pub rescue_seconds: f64,
    pub flee_edge_distance: f64,
    pub rout_speed_multiplier: f64,
    pub shaken_advance_multiplier: f64,
    pub pinned_cooldown_multiplier: f64,
    pub pinned_move_radius: f64,
    pub suppression_aim_factor: f64,
    pub exertion_aim_factor: f64,
    pub shaken_aim_multiplier: f64,
    pub pinned_aim_multiplier: f64,
    pub exertion_walk_per_second: f64,
    pub exertion_walk_ceiling: f64,
    pub exertion_recovery_per_second: f64,
    pub exertion_move_penalty: f64,
    /// Range at which a charging (seen) enemy forces a shock check (ADR 0015 §9).
    pub shock_range: f64,
    /// Added to a charging soldier's chance to press on when a comrade falls (ADR 0015 §9,
    /// ADR 0032 §5); `0.0` for most soldiers.
    pub charge_steadiness: f64,
}

/// Low postures: static companion `UnitSpec`s carrying prone (and optionally kneeling) body
/// geometry and speed, swapped into `Unit::def` while in that posture so every sight/shot/cover
/// query uses the posture's geometry (ADR 0014 §8; kneeling and fire postures, ADR 0025).
#[derive(Debug)]
pub(crate) struct ProneSpec {
    pub posture: &'static UnitSpec,
    /// Shooter-term multiplier while prone (`< 1.0` is better than standing).
    pub shooter_multiplier: f64,
    pub down_seconds: f64,
    /// Seconds to rise from prone to kneeling or standing.
    pub up_seconds: f64,
    /// Kneeling posture, or `None` for a spec with only standing and prone.
    pub kneeling: Option<&'static UnitSpec>,
    /// Shooter-term multiplier while kneeling.
    pub kneel_shooter_multiplier: f64,
    /// Seconds to kneel from standing, or to rise from kneeling.
    pub kneel_seconds: f64,
}

/// Standard realistic-scale morale spec (shared by base infantry and 1914 riflemen; ADR 0014 §12).
/// All values are provisional.
pub(crate) const STANDARD_MORALE: MoraleSpec = MoraleSpec {
    base_morale: 80.0,
    discipline: 1.0,
    suppression_radius: 3.0,
    near_miss_suppression: 25.0,
    impact_suppression: 15.0,
    blast_suppression: 40.0,
    blast_suppression_radius_factor: 3.0,
    suppression_decay_per_second: 8.0,
    suppression_decay_cover_multiplier: 1.5,
    suppression_loss_per_second: 3.0,
    wound_morale_per_hp: 0.5,
    casualty_shock: 3.0,
    casualty_surge_shock: 25.0,
    // Raised from 0.15 (ADR 0014, casualty-threshold amendment of 20 December 2026): a section
    // went to pieces on two or three men falling within seconds.
    casualty_threshold: 0.35,
    casualty_half_life_seconds: 5.0,
    casualty_notice_radius: 50.0,
    casualty_notice_group_only: true,
    attrition_break_share: 0.60,
    attrition_break_spread: 0.20,
    attrition_leader_share: 0.10,
    break_shock: 3.0,
    leader_loss_shock: 10.0,
    flank_radius: 150.0,
    flank_arc_degrees: 90.0,
    flanked_loss_per_second: 1.5,
    flanked_building_multiplier: 0.5,
    outnumbered_loss_per_second: 0.5,
    leader_loss_multiplier: 0.6,
    cohesion_radius: 10.0,
    cohesion_per_ally: 0.05,
    cohesion_cap: 0.30,
    cover_protection_threshold: 0.30,
    cover_loss_multiplier: 0.5,
    rested_cover_aim_multiplier: 0.75,
    morale_recovery_per_second: 1.0,
    recovery_suppression_max: 20.0,
    recovery_quiet_seconds: 5.0,
    shaken_below: 60.0,
    shaken_recover: 70.0,
    pinned_above: 40.0,
    pinned_release: 20.0,
    broken_below: 20.0,
    break_delay_seconds: 1.0,
    rally_morale: 40.0,
    rally_suppression_max: 20.0,
    surrender_range: 15.0,
    pinned_surrender_range: 60.0,
    surrender_escape_arc_degrees: 60.0,
    surrender_friends: 3,
    surrender_friend_radius: 10.0,
    rescue_seconds: 3.0,
    flee_edge_distance: 1.0,
    rout_speed_multiplier: 1.4,
    shaken_advance_multiplier: 0.8,
    pinned_cooldown_multiplier: 2.0,
    pinned_move_radius: 5.0,
    suppression_aim_factor: 1.0,
    exertion_aim_factor: 0.6,
    shaken_aim_multiplier: 1.25,
    pinned_aim_multiplier: 1.5,
    exertion_walk_per_second: 0.4,
    exertion_walk_ceiling: 30.0,
    exertion_recovery_per_second: 2.0,
    exertion_move_penalty: 0.3,
    shock_range: 50.0,
    charge_steadiness: 0.0,
};

/// Prone posture companion of a standing base spec (ADR 0014 §8, provisional geometry).
pub(crate) const fn prone_posture(base: UnitSpec) -> UnitSpec {
    UnitSpec {
        eye_height: 0.35,
        muzzle_height: 0.30,
        body_height: 0.45,
        target_heights: [0.10, 0.22, 0.35],
        speed: base.speed * 0.25,
        ..base
    }
}

/// Kneeling posture companion of a standing base spec (ADR 0025, provisional geometry): the
/// muzzle clears a `LOW_OBSTACLE_HEIGHT` (0.9 m) wall, so a kneeling rifleman fires over one.
/// Its speed is the crouched walk of a soldier moving in the enemy's view (ADR 0025 §6).
pub(crate) const fn kneeling_posture(base: UnitSpec) -> UnitSpec {
    UnitSpec {
        eye_height: 1.15,
        muzzle_height: 1.0,
        body_height: 1.25,
        target_heights: [0.3, 0.7, 1.05],
        speed: base.speed * 0.6,
        ..base
    }
}

pub(crate) const fn prone_spec(
    posture: &'static UnitSpec,
    kneeling: &'static UnitSpec,
) -> ProneSpec {
    ProneSpec {
        posture,
        shooter_multiplier: 0.7,
        down_seconds: 1.0,
        up_seconds: 1.5,
        kneeling: Some(kneeling),
        kneel_shooter_multiplier: 0.85,
        kneel_seconds: 0.7,
    }
}
