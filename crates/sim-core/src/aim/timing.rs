//! Aiming time, fire tempo and condition-slowed cycling (ADR 0026 §1–3, §5).
//!
//! A shot by a soldier with an `AimSkill` takes three phases: the weapon cycle (the cooldown set
//! when he fires), a line-up on the target, then aiming, which narrows his shooter spread from
//! `snap` toward the floor. `AimState` keeps the phase he is in; combat execution writes it, and
//! action selection reads it.
//!
//! Invariants:
//! - Pure functions of state: no battle RNG and no new terrain rays. Target size and exposure come
//!   from target selection (`AimTarget::Unit::exposed`), vegetation from the cached cell surface.
//! - Soldiers without an `AimSkill` (generic infantry, test specs) never reach this module: they
//!   keep the legacy fire model, so the standard doctrine fingerprints are unchanged.

use super::{AimContext, AimTarget};
use crate::{
    definitions::{AimSkill, WeaponSpec, STEP},
    dispersion,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

// Provisional constants (ADR 0026 §3, §5), calibrated in Sprint G Phase 42.
/// `rapid` tempo aim, and the aim on a beaten zone, which has no point to hold the sights on.
pub(crate) const RAPID_AIM_SECONDS: f64 = 0.3;
/// Cap on the `aimed` tempo's aim.
pub(crate) const AIMED_MAX_SECONDS: f64 = 4.0;
/// `deliberate` aims this many time constants (to near the floor).
pub(crate) const DELIBERATE_TAUS: f64 = 3.0;
/// `tempoLatitude` ranges: faster within, slower beyond.
pub(crate) const LATITUDE_CLOSE_M: f64 = 50.0;
pub(crate) const LATITUDE_FAR_M: f64 = 300.0;
/// Cycling slows above 50 exertion, up to this multiplier at 100.
pub(crate) const FATIGUE_CYCLE_MAX: f64 = 1.3;
/// `k` in `1 + k · suppression / 100 · (1 − drill)`.
pub(crate) const SUPPRESSION_CYCLE_FACTOR: f64 = 1.0;
/// Line-up grows by this share of the hidden body fraction, and of the extra vegetation spotting
/// cost at the target (brush ×2, woodland ×3 spotting cost).
const HIDDEN_LINE_UP_FACTOR: f64 = 0.5;
const CONCEALMENT_LINE_UP_FACTOR: f64 = 0.25;
/// Beaten-zone centres within one cell of this size count as the same target.
const ZONE_KEY_CELL_M: f64 = 2.0;

/// What a soldier is aiming at: a unit by ID, or a beaten zone by its centre's cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AimKey {
    Unit(u32),
    Zone(i32, i32),
}

/// A soldier's aim in progress (ADR 0026 §1). `target` is `None` while he is not aiming: after a
/// shot, a reload, or before he has a target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AimState {
    pub target: Option<AimKey>,
    /// Tick the line-up ends and aiming begins.
    pub aim_from_tick: u32,
    /// Tick his tempo's aim is complete.
    pub ready_tick: u32,
    /// Target of his last shot: a follow-up shot on it takes the shorter line-up.
    pub last_fired: Option<AimKey>,
    /// Posture and movement when aiming began; a change starts the line-up again.
    pub stance: Stance,
    pub moving: bool,
}

/// A line-up starting this tick, chosen in action selection and written in execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AimStart {
    pub key: AimKey,
    pub aim_from_tick: u32,
    pub ready_tick: u32,
    pub stance: Stance,
    pub moving: bool,
}

impl AimState {
    pub(crate) fn begin(&mut self, start: AimStart) {
        self.target = Some(start.key);
        self.aim_from_tick = start.aim_from_tick;
        self.ready_tick = start.ready_tick;
        self.stance = start.stance;
        self.moving = start.moving;
    }

    /// The shot is away: the next one starts with a cycle, then a follow-up line-up.
    pub(crate) fn fired(&mut self) {
        if self.target.is_some() {
            self.last_fired = self.target.take();
        }
    }

    /// A reload or anything else that takes the rifle off the target.
    pub(crate) fn interrupt(&mut self) {
        self.target = None;
    }
}

/// When a soldier may let his shot go, from his fire permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Release {
    /// Once his tempo's aim is complete (fire at will, or out of step with a volley).
    Aimed,
    /// As soon as he is lined up: the volley's fire order (ADR 0026 §6).
    OnCommand,
    /// Not at all: he lines up and aims, waiting for the fire order.
    Hold,
}

/// What action selection does with an aim-skilled soldier's chosen target this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ShotPlan {
    Start(AimStart),
    Wait,
    Fire { aim_seconds: f64 },
}

#[inline]
pub(crate) fn seconds_to_ticks(seconds: f64) -> u32 {
    (seconds.max(0.0) / STEP).round() as u32
}

pub(crate) fn key_of(target: AimTarget, units: &[Unit]) -> AimKey {
    match target {
        AimTarget::Unit { target_idx, .. } => AimKey::Unit(units[target_idx].placement.id),
        AimTarget::BeatenZone { center, .. } => AimKey::Zone(
            (center.x / ZONE_KEY_CELL_M).floor() as i32,
            (center.y / ZONE_KEY_CELL_M).floor() as i32,
        ),
    }
}

#[inline]
pub(crate) fn stance_of(unit: &Unit) -> Stance {
    unit.morale.as_ref().map_or(Stance::Standing, |m| m.stance)
}

/// Shooter term after `aim_seconds` of aiming: `floor + (snap − floor) · exp(−t / tau)`, with
/// the floor the higher of his training and his sights (ADR 0026 §1).
pub(crate) fn shooter_moa(skill: &AimSkill, weapon: &WeaponSpec, aim_seconds: f64) -> f64 {
    let floor = skill.floor_moa.max(weapon.sight_floor_moa);
    let span = (skill.snap_moa - floor).max(0.0);
    floor + span * (-aim_seconds.max(0.0) / skill.tau_s.max(1e-9)).exp()
}

/// Angular height (MOA) of `height` metres seen at `distance`.
#[inline]
pub(crate) fn angular_moa(height: f64, distance: f64) -> f64 {
    (height / distance.max(1e-6)) / dispersion::moa_to_radians(1.0)
}

fn faster(t: FireTempo) -> FireTempo {
    match t {
        FireTempo::Deliberate => FireTempo::Aimed,
        FireTempo::Aimed | FireTempo::Rapid => FireTempo::Rapid,
    }
}

fn slower(t: FireTempo) -> FireTempo {
    match t {
        FireTempo::Rapid => FireTempo::Aimed,
        FireTempo::Aimed | FireTempo::Deliberate => FireTempo::Deliberate,
    }
}

/// The tempo a soldier actually uses (ADR 0026 §3): `strict` keeps doctrine's; `limited` moves
/// one step faster within 50 m or against a charge, one slower beyond 300 m; `free` chooses from
/// range and target size (`small_target`: `aimed` could not bring his spread to half its height).
pub(crate) fn effective_tempo(
    base: FireTempo,
    latitude: TempoLatitude,
    distance: f64,
    charging: bool,
    small_target: bool,
) -> FireTempo {
    let close = charging || distance <= LATITUDE_CLOSE_M;
    let far = distance > LATITUDE_FAR_M;
    match latitude {
        TempoLatitude::Strict => base,
        TempoLatitude::Limited if close => faster(base),
        TempoLatitude::Limited if far => slower(base),
        TempoLatitude::Limited => base,
        TempoLatitude::Free if close => FireTempo::Rapid,
        TempoLatitude::Free if far || small_target => FireTempo::Deliberate,
        TempoLatitude::Free => FireTempo::Aimed,
    }
}

/// Seconds the `aimed` rule needs to bring the spread to half of `target_moa`; `None` when the
/// floor never gets there (the 4 s cap applies).
fn aimed_seconds(skill: &AimSkill, weapon: &WeaponSpec, target_moa: f64) -> Option<f64> {
    let floor = skill.floor_moa.max(weapon.sight_floor_moa);
    let goal = 0.5 * target_moa;
    if goal >= skill.snap_moa {
        return Some(0.0);
    }
    (goal > floor).then(|| skill.tau_s * ((skill.snap_moa - floor) / (goal - floor)).ln())
}

/// Aim time of a tempo on a target of angular height `target_moa` (ADR 0026 §3).
pub(crate) fn tempo_aim_seconds(
    tempo: FireTempo,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    target_moa: f64,
) -> f64 {
    match tempo {
        FireTempo::Rapid => RAPID_AIM_SECONDS,
        FireTempo::Aimed => aimed_seconds(skill, weapon, target_moa)
            .map_or(AIMED_MAX_SECONDS, |t| t.min(AIMED_MAX_SECONDS)),
        FireTempo::Deliberate => DELIBERATE_TAUS * skill.tau_s,
    }
}

/// The aim a soldier of `unit`'s doctrine gives a target `height` metres tall at `distance`.
pub(crate) fn doctrine_aim_seconds(
    unit: &Unit,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    distance: f64,
    height: f64,
    charging: bool,
) -> f64 {
    let target_moa = angular_moa(height, distance);
    let small = aimed_seconds(skill, weapon, target_moa).is_none();
    let tempo = effective_tempo(
        unit.doctrine.fire_tempo,
        unit.doctrine.tempo_latitude,
        distance,
        charging,
        small,
    );
    tempo_aim_seconds(tempo, skill, weapon, target_moa)
}

/// Line-up time before aiming (ADR 0026 §1–2): new targets take longer with range (never less
/// than half the 100 m value), a follow-up on the same target is quick. Scaled by the weapon,
/// the target's difficulty, and the shooter's stress.
pub(crate) fn line_up_seconds(
    skill: &AimSkill,
    weapon: &WeaponSpec,
    distance: f64,
    follow_up: bool,
    difficulty: f64,
    stress: f64,
) -> f64 {
    let base = if follow_up {
        skill.line_up_follow_s
    } else {
        (skill.line_up_new_s + skill.line_up_per_100m_s * (distance - 100.0) / 100.0)
            .max(0.5 * skill.line_up_new_s)
    };
    base * weapon.line_up_factor * difficulty * stress
}

/// Target difficulty for the line-up: the hidden share of the body and the vegetation at it.
pub(crate) fn line_up_difficulty(exposed: f64, spot_mult: f64) -> f64 {
    (1.0 + HIDDEN_LINE_UP_FACTOR * (1.0 - exposed.clamp(0.0, 1.0)))
        * (1.0 + CONCEALMENT_LINE_UP_FACTOR * (spot_mult - 1.0).max(0.0))
}

/// Stress on the line-up (ADR 0026 §5): wounds, and suppression for everyone through the same
/// slot that widens his spread.
pub(crate) fn line_up_stress(unit: &Unit) -> f64 {
    let suppression = unit.morale.as_ref().map_or(1.0, |m| {
        1.0 + m.spec.suppression_aim_factor * m.suppression / 100.0
    });
    crate::wounds::dispersion_multiplier(unit) * suppression
}

/// Condition multiplier on cycling and reloading (ADR 0026 §5): wounds (the ADR 0023 curve),
/// fatigue above 50 exertion, and suppression, which a well-drilled soldier barely feels.
pub(crate) fn cycle_multiplier(unit: &Unit) -> f64 {
    let wounds = crate::wounds::dispersion_multiplier(unit);
    let Some(m) = &unit.morale else {
        return wounds;
    };
    let fatigue = 1.0 + (FATIGUE_CYCLE_MAX - 1.0) * ((m.exertion - 50.0).max(0.0) / 50.0);
    let drill = unit.def.drill.clamp(0.0, 1.0);
    let suppression = 1.0 + SUPPRESSION_CYCLE_FACTOR * m.suppression / 100.0 * (1.0 - drill);
    wounds * fatigue * suppression
}

/// Line-up and aim for a new aim at `target`, as `(line_up, aim)` seconds.
fn phase_seconds(
    unit: &Unit,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    target: AimTarget,
    units: &[Unit],
    terrain: Terrain<'_>,
    follow_up: bool,
) -> (f64, f64) {
    let stress = line_up_stress(unit);
    match target {
        AimTarget::Unit {
            target_idx,
            exposed,
            ..
        } => {
            let t = &units[target_idx];
            let distance = unit.nav.position.distance(t.nav.position);
            let spot_mult = terrain.cache.cell_surface(t.nav.position).spot_mult;
            let difficulty = line_up_difficulty(exposed, spot_mult);
            let line_up = line_up_seconds(skill, weapon, distance, follow_up, difficulty, stress);
            let charging = t.combat.behavior == Behavior::Charging;
            let height = exposed * t.body().body_height();
            let aim = doctrine_aim_seconds(unit, skill, weapon, distance, height, charging);
            (line_up, aim)
        }
        AimTarget::BeatenZone { center, .. } => {
            let distance = unit.nav.position.distance(center);
            let line_up = line_up_seconds(skill, weapon, distance, follow_up, 1.0, stress);
            (line_up, RAPID_AIM_SECONDS)
        }
    }
}

/// What the aim-skilled soldier `ctx.unit` does with `target` this tick: start a line-up (new
/// target, changed posture or movement), keep aiming, or fire with the aim time he has had.
pub(crate) fn plan_shot(
    ctx: &AimContext<'_>,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    target: AimTarget,
    moving: bool,
    release: Release,
) -> ShotPlan {
    let AimContext {
        unit,
        units,
        terrain,
        tick,
        ..
    } = *ctx;
    let key = key_of(target, units);
    let stance = stance_of(unit);
    let state = &unit.combat.aim;
    if state.target != Some(key) || state.stance != stance || state.moving != moving {
        let follow_up = state.last_fired == Some(key);
        let (line_up, aim) = phase_seconds(unit, skill, weapon, target, units, terrain, follow_up);
        let aim_from_tick = tick + seconds_to_ticks(line_up);
        return ShotPlan::Start(AimStart {
            key,
            aim_from_tick,
            ready_tick: aim_from_tick + seconds_to_ticks(aim),
            stance,
            moving,
        });
    }
    let fire_from = match release {
        Release::Hold => return ShotPlan::Wait,
        Release::OnCommand => state.aim_from_tick,
        Release::Aimed => state.ready_tick,
    };
    if tick < fire_from {
        return ShotPlan::Wait;
    }
    ShotPlan::Fire {
        aim_seconds: f64::from(tick - state.aim_from_tick) * STEP,
    }
}

#[cfg(test)]
#[path = "timing_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "timing_battle_tests.rs"]
mod battle_tests;
