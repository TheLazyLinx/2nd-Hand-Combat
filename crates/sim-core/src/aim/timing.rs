//! Aiming time, fire tempo and condition-slowed cycling (ADR 0026 §1–3, §5).
//!
//! A shot by a soldier with an `AimSkill` takes three phases: the weapon cycle (the cooldown set
//! when he fires), a line-up on the target, then aiming, which narrows his shooter spread from
//! `snap` toward the floor. `AimState` (`state.rs`) keeps the phase he is in; combat execution
//! writes it, and action selection reads it.
//!
//! The hurried shot: a man the shooter has had in view for less than `FLEETING_SECONDS` when he
//! starts to line up may drop out of sight before a full aim, so `aimed` and `deliberate` aim at
//! most `HURRIED_AIM_SECONDS` at him. A man who stays in view gets the full aim on the next shot.
//!
//! A man who shows again after dropping out of sight is lined up again (quickly, where the rifle is
//! laid) and gets the hurried shot: a held aim is on the place, not on the man, so nobody fires in
//! the instant a head comes up.
//!
//! Invariants:
//! - Pure functions of state: no battle RNG and no new terrain rays. Target size and exposure come
//!   from target selection (`AimTarget::Unit::exposed`), vegetation from the cached cell surface.
//! - Soldiers without an `AimSkill` (generic infantry, test specs) never reach this module: they
//!   keep the legacy fire model, so the standard doctrine fingerprints are unchanged.

pub(crate) use super::condition::{cycle_multiplier, line_up_stress};
pub(crate) use super::state::{AimKey, AimStart, AimState};
use super::{laid::Laid, AimContext, AimTarget};
use crate::{
    definitions::{AimSkill, WeaponSpec, STEP},
    dispersion,
    types::*,
    unit::Unit,
};

// Provisional constants (ADR 0026 §3, §5).
/// `rapid` tempo aim, and the aim on a beaten zone, which has no point to hold the sights on.
pub(crate) const RAPID_AIM_SECONDS: f64 = 0.3;
/// Cap on the `aimed` tempo's aim.
pub(crate) const AIMED_MAX_SECONDS: f64 = 4.0;
/// `deliberate` aims this many time constants (to near the floor).
pub(crate) const DELIBERATE_TAUS: f64 = 3.0;
/// A man the shooter has had in view for less than this when he starts to line up is fleeting:
/// he may drop out of sight before a full aim, so the shooter hurries (provisional).
pub(crate) const FLEETING_SECONDS: f64 = 3.0;
/// Most `aimed` or `deliberate` aim at a fleeting man: the hurried shot (provisional; against
/// Hitchman's 3 s exposures, ORO-T-160 tables A1–A2).
pub(crate) const HURRIED_AIM_SECONDS: f64 = 1.0;
/// `tempoLatitude` ranges: faster within, slower beyond.
pub(crate) const LATITUDE_CLOSE_M: f64 = 50.0;
pub(crate) const LATITUDE_FAR_M: f64 = 300.0;
/// Line-up grows by this share of the hidden body fraction, and of the extra vegetation spotting
/// cost at the target (brush ×2, woodland ×3 spotting cost).
const HIDDEN_LINE_UP_FACTOR: f64 = 0.5;
const CONCEALMENT_LINE_UP_FACTOR: f64 = 0.25;
/// Beaten-zone centres within one cell of this size count as the same target.
const ZONE_KEY_CELL_M: f64 = 2.0;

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

/// Aim at a man first seen at `in_view_since`, at `tick`: a fleeting man gets the hurried shot.
/// `rapid` already aims less.
pub(crate) fn hurried(aim: f64, in_view_since: u32, tick: u32) -> f64 {
    let in_view = f64::from(tick.saturating_sub(in_view_since)) * STEP;
    if in_view < FLEETING_SECONDS {
        aim.min(HURRIED_AIM_SECONDS)
    } else {
        aim
    }
}

/// Whether `target` has come back into the shooter's view since he began this aim.
fn shows_again(state: &AimState, target: AimTarget) -> bool {
    matches!(target, AimTarget::Unit { in_view_since, .. }
        if state.laid.is_some_and(|l| in_view_since > l.tick))
}

/// Line-up and aim for a new aim by `ctx.unit` at `target`, begun this tick, as `(line_up, aim)`
/// seconds.
fn phase_seconds(
    ctx: &AimContext<'_>,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    target: AimTarget,
    follow_up: bool,
) -> (f64, f64) {
    let AimContext {
        unit,
        units,
        terrain,
        tick,
        ..
    } = *ctx;
    let stress = line_up_stress(unit);
    match target {
        AimTarget::Unit {
            target_idx,
            aim_pos,
            body,
            fresh,
            exposed,
            in_view_since,
            ..
        } => {
            // What he observed (`AimTarget::Unit`): a held sighting does not show a charge begun
            // since the sample.
            let distance = unit.nav.position.distance(aim_pos);
            let spot_mult = terrain.cache.cell_surface(aim_pos).spot_mult;
            let difficulty = line_up_difficulty(exposed, spot_mult);
            let line_up = line_up_seconds(skill, weapon, distance, follow_up, difficulty, stress);
            let charging = fresh && units[target_idx].combat.behavior == Behavior::Charging;
            let height = exposed * body.body_height();
            let aim = doctrine_aim_seconds(unit, skill, weapon, distance, height, charging);
            (line_up, hurried(aim, in_view_since, tick))
        }
        AimTarget::BeatenZone { center, .. } => {
            let distance = unit.nav.position.distance(center);
            let line_up = line_up_seconds(skill, weapon, distance, follow_up, 1.0, stress);
            (line_up, RAPID_AIM_SECONDS)
        }
    }
}

/// What the aim-skilled soldier `ctx.unit` does with `target` this tick: start a line-up (new
/// target, changed posture or movement, a man showing again), keep aiming, or fire with the aim
/// time he has had.
pub(crate) fn plan_shot(
    ctx: &AimContext<'_>,
    skill: &AimSkill,
    weapon: &WeaponSpec,
    target: AimTarget,
    moving: bool,
    release: Release,
) -> ShotPlan {
    let AimContext {
        unit, units, tick, ..
    } = *ctx;
    let key = key_of(target, units);
    let stance = stance_of(unit);
    let state = &unit.combat.aim;
    if state.current(tick) != Some(key)
        || state.stance != stance
        || state.moving != moving
        || shows_again(state, target)
    {
        let from = unit.nav.position;
        // A follow-up on the man he last fired at, or a man showing where his rifle is laid.
        let follow_up = state.last_fired == Some(key)
            || state
                .laid
                .is_some_and(|l| l.covers(target, from, stance, tick));
        let (line_up, aim) = phase_seconds(ctx, skill, weapon, target, follow_up);
        let aim_from_tick = tick + seconds_to_ticks(line_up);
        return ShotPlan::Start(AimStart {
            key,
            aim_from_tick,
            ready_tick: aim_from_tick + seconds_to_ticks(aim),
            stance,
            moving,
            laid: Laid::on(target, from, stance, tick),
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
