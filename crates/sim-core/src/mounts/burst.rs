//! Heavy-MG bursts at the gun's cyclic rate (ADR 0029, amending ADR 0022 §1): a burst spreads
//! its rounds over ticks on an exact integer cadence and re-checks the gun, its gunner, the target
//! and friendly safety before every round.
//!
//! Invariants:
//! - Cadence is integer arithmetic. A round is due once `tick × cyclic_rpm` reaches
//!   `MountRuntime::next_round`, which grows by `TICKS_PER_MINUTE` per round, so a gun fires at
//!   exactly its cyclic rate whatever the rate, and never faster, even across back-to-back bursts.
//! - At most one round is ever banked: starting a burst lifts `next_round` to `tick × cyclic_rpm`.
//! - Checked every tick, so before each round: the burst halts at once if the gun has left
//!   `Emplaced`, is empty or jammed; if its gunner is no longer the one who began it, falls,
//!   leaves the seat, closes in melee, drops below the sights or is now holding fire; if a target
//!   soldier can no longer act; or, for an ordered beaten zone not accepted danger-close, if a
//!   known friendly is now in the zone or corridor. The jam itself is rolled per round, at
//!   `jam_chance / burst_rounds` (the per-burst chance spread over its rounds).
//! - Heat accrues per round (`heat_per_burst / burst_rounds`); an air-cooled gun that overheats
//!   stops after that round.
//! - Every round traces with the battle RNG in a fixed order; nothing here reads unseen enemies.

use super::{
    fire::{start_reload, top_up_reserve_from_crew},
    shell,
    targeting::{friend_at_muzzle, holding_fire, sigma_rad, BurstTarget},
    MountRuntime,
};
use crate::{
    aim::{self, timing::AimKey, FireCompliance, FireContext, BEATEN_ZONE_AIM_HEIGHT_M},
    ballistics::{self, ShotParams},
    definitions::{REVEAL_TICKS, STEP},
    dispersion, map, morale,
    perception::Sighting,
    types::*,
};

/// Simulation ticks per minute (60 s at the 20 Hz `STEP`): the cadence's unit for one round.
pub(crate) const TICKS_PER_MINUTE: u64 = 1200;

/// Slack for float rounding when checking the gunner's eye against the sight line.
pub(super) const SIGHT_TOLERANCE_M: f64 = 0.01;

/// A burst in progress: what it is laid on and what it has fired.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Burst {
    gunner: usize,
    target: BurstTarget,
    /// Rounds the burst was begun with: `burst_rounds`, or fewer left in the feed.
    planned: u32,
    fired: u32,
    sigma_rad: f64,
    /// Where the burst was laid when it began, before the ranging error.
    centre: Point,
    /// Ranging error along the line of fire (ADR 0026 §4a), and its x/y shift.
    offset: f64,
    shift: Point,
    /// Begun despite a friendly near an ordered zone (ADR 0024 §4): no reticence re-check.
    danger_close: bool,
    trained: bool,
}

/// Starts a burst on `target`, laid with `key`, then fires whatever is due this tick.
#[expect(
    clippy::too_many_arguments,
    reason = "a burst is begun from the one place in `fire.rs` that has decided all of these"
)]
pub(super) fn begin(
    mount: &mut MountRuntime,
    ctx: &mut FireContext<'_>,
    observed: &[Sighting],
    g_idx: usize,
    target: BurstTarget,
    key: AimKey,
    danger_close: bool,
    trained: bool,
) {
    let sigma_rad = sigma_rad(mount, &ctx.units[g_idx], trained, ctx.tick);
    let centre = match target {
        BurstTarget::Unit { target_idx, .. } => ctx.units[target_idx].nav.position,
        BurstTarget::BeatenZone { center, .. } => center,
    };
    let (lof_x, lof_y) = (centre.x - mount.position.x, centre.y - mount.position.y);
    let range = lof_x.hypot(lof_y).max(1e-6);
    let half_arc = mount.spec.traverse_half_arc_rad();
    let mut offset = mount
        .lay
        .ranging_offset(key, lof_y.atan2(lof_x), range, half_arc, ctx.rng);
    // A crew firing over a crest lays long rather than into the ground just ahead of it.
    let aim_height = match target {
        BurstTarget::Unit { aim_height, .. } => aim_height,
        BurstTarget::BeatenZone { .. } => BEATEN_ZONE_AIM_HEIGHT_M,
    };
    let short = Point {
        x: centre.x + lof_x / range * offset,
        y: centre.y + lof_y / range * offset,
    };
    if offset < 0.0 && !shell::clears_crest(mount, g_idx, ctx.view(), short, aim_height) {
        offset = -offset;
    }
    mount.burst = Some(Burst {
        gunner: g_idx,
        target,
        planned: mount.spec.burst_rounds.min(mount.loaded_rounds),
        fired: 0,
        sigma_rad,
        centre,
        offset,
        shift: Point {
            x: lof_x / range * offset,
            y: lof_y / range * offset,
        },
        danger_close,
        trained,
    });
    // The pause to the next burst counts from this one's start (ADR 0029).
    let cycle_mult = if trained {
        1.0
    } else {
        super::spec::UNTRAINED_CYCLE_MULT
    } * morale::cooldown_multiplier(&ctx.units[g_idx]);
    let cycle_ticks = ((mount.spec.cycle_seconds * cycle_mult) / STEP)
        .round()
        .max(1.0) as u32;
    mount.cooldown_until_tick = ctx.tick.saturating_add(cycle_ticks);
    mount.next_round = mount.next_round.max(cadence_now(mount, ctx.tick));
    advance(mount, ctx, observed, g_idx);
}

/// Re-checks everything that may have changed since the last round, ending the burst at once if
/// it must halt; otherwise fires its round if one is due this tick, and ends the burst when it is
/// spent.
pub(super) fn advance(
    mount: &mut MountRuntime,
    ctx: &mut FireContext<'_>,
    observed: &[Sighting],
    g_idx: usize,
) {
    let Some(mut b) = mount.burst else {
        return;
    };
    if must_halt(mount, ctx, observed, g_idx, &b) {
        end(mount, ctx);
        return;
    }
    if cadence_now(mount, ctx.tick) < mount.next_round {
        return;
    }
    let jam_chance = if mount.heat >= mount.spec.hot_heat_threshold {
        mount.spec.jam_chance_hot
    } else {
        mount.spec.jam_chance_cool
    } / f64::from(mount.spec.burst_rounds.max(1));
    if dispersion::next_uniform(ctx.rng) < jam_chance {
        mount.jammed = true;
        if b.trained {
            let dur = (mount.spec.clear_jam_seconds / STEP).round().max(1.0) as u32;
            mount.clearing_until_tick = Some(ctx.tick.saturating_add(dur));
        }
        end(mount, ctx);
        return;
    }
    fire_round(mount, ctx, &b);
    b.fired += 1;
    mount.next_round += TICKS_PER_MINUTE;
    mount.burst = Some(b);
    let overheated = mount
        .spec
        .overheat_threshold
        .is_some_and(|th| mount.heat >= th);
    if overheated {
        let pause = (mount.spec.overheat_pause_seconds / STEP).round().max(1.0) as u32;
        mount.overheat_until_tick = ctx.tick.saturating_add(pause);
    }
    if overheated || b.fired >= b.planned || mount.loaded_rounds == 0 {
        end(mount, ctx);
    }
}

/// Ends any burst in progress: the gunner corrects onto the strike if he, or a friend with
/// binoculars up within voice of him (ADR 0028), saw where it fell, and an empty feed starts a
/// reload.
pub(super) fn end(mount: &mut MountRuntime, ctx: &mut FireContext<'_>) {
    let Some(b) = mount.burst.take() else {
        return;
    };
    if b.fired > 0 {
        let strike = Point {
            x: b.centre.x + b.shift.x,
            y: b.centre.y + b.shift.y,
        };
        let gunner = &ctx.units[b.gunner];
        let strike_seen = b.offset == 0.0
            || map::visible_t(
                ctx.terrain,
                gunner.nav.position,
                strike,
                gunner.body().eye_height(),
                BEATEN_ZONE_AIM_HEIGHT_M,
            )
            || crate::optics::observer_sees_strike(ctx.units, ctx.terrain, b.gunner, strike);
        mount
            .lay
            .after_burst(strike_seen, mount.facing_rad, ctx.tick);
    }
    let gunner_on_gun = mount.gunner == Some(b.gunner);
    if mount.loaded_rounds == 0 && gunner_on_gun && !mount.jammed {
        top_up_reserve_from_crew(mount, ctx.units);
        if mount.reserve_rounds > 0 {
            start_reload(mount, ctx.units, b.gunner, b.trained, ctx.tick);
        }
    }
}

/// The cadence clock at `tick`, in the same units as `next_round`.
fn cadence_now(mount: &MountRuntime, tick: u32) -> u64 {
    u64::from(tick) * u64::from(mount.spec.cyclic_rpm)
}

fn must_halt(
    mount: &MountRuntime,
    ctx: &FireContext<'_>,
    observed: &[Sighting],
    g_idx: usize,
    b: &Burst,
) -> bool {
    let gunner = &ctx.units[g_idx];
    if b.gunner != g_idx
        || mount.state.kind() != MountStateKind::Emplaced
        || mount.loaded_rounds == 0
        || mount.jammed
        || mount.reloading_until_tick.is_some()
        || gunner.body().eye_height() < mount.spec.sight_height() - SIGHT_TOLERANCE_M
        || holding_fire(mount, g_idx, ctx.units, observed, ctx.tick)
    {
        return true;
    }
    match b.target {
        BurstTarget::Unit {
            target_idx,
            aim_height,
        } => {
            let target = &ctx.units[target_idx];
            !target.can_act()
                || friend_at_muzzle(mount, g_idx, ctx.view(), target.nav.position, aim_height)
        }
        BurstTarget::BeatenZone { center, radius } => {
            if b.danger_close {
                return false;
            }
            let zone = aim::AimTarget::BeatenZone {
                center,
                radius,
                source: aim::BeatenZoneSource::Order,
            };
            let safety =
                aim::assess_friendly_safety(gunner, g_idx, ctx.view(), center, radius, b.sigma_rad);
            !matches!(
                aim::evaluate_fire_compliance(gunner, zone, true, safety),
                FireCompliance::Allow
            )
        }
    }
}

/// Traces and lands round `b.fired` of the burst.
fn fire_round(mount: &mut MountRuntime, ctx: &mut FireContext<'_>, b: &Burst) {
    let g_idx = b.gunner;
    let shooter_pos = ctx.units[g_idx].nav.position;
    let (aim_pos, aim_height) = match b.target {
        BurstTarget::Unit {
            target_idx,
            aim_height,
        } => {
            // Follows the target as he moves, with a slight lateral grazing sweep across the
            // burst lane (~0.45 m span).
            let base = ctx.units[target_idx].nav.position;
            let sweep = if b.planned > 1 {
                (f64::from(b.fired) / f64::from(b.planned - 1) - 0.5) * 0.45
            } else {
                0.0
            };
            let (dx, dy) = (base.x - shooter_pos.x, base.y - shooter_pos.y);
            let len = dx.hypot(dy).max(1e-6);
            (
                Point {
                    x: base.x - (dy / len) * sweep + b.shift.x,
                    y: base.y + (dx / len) * sweep + b.shift.y,
                },
                aim_height,
            )
        }
        BurstTarget::BeatenZone { center, radius } => {
            let centre = Point {
                x: center.x + b.shift.x,
                y: center.y + b.shift.y,
            };
            (
                aim::sample_beaten_zone(ctx.terrain.map, centre, radius, ctx.rng),
                BEATEN_ZONE_AIM_HEIGHT_M,
            )
        }
    };
    let trace = ballistics::trace_shot_from_muzzle(
        ctx.units,
        ctx.spatial,
        ctx.terrain,
        ShotParams {
            shooter_idx: g_idx,
            aim_pos,
            aim_height,
            max_range: mount.spec.max_range,
            sigma_rad: b.sigma_rad,
            suppression_pad: ctx.pads.shot,
            ballistics: Some(mount.spec.ballistics),
            range_factor: 1.0,
        },
        mount.spec.muzzle_height,
        ctx.rng,
        ctx.near_misses,
    );
    let intent = crate::shot_log::ShotIntent {
        weapon_id: mount.spec.id,
        mounted: true,
        aim: match b.target {
            BurstTarget::Unit { .. } => crate::shot_log::ShotAim::Direct,
            BurstTarget::BeatenZone { .. } => crate::shot_log::ShotAim::OrderedArea,
        },
        target_idx: match b.target {
            BurstTarget::Unit { target_idx, .. } => Some(target_idx),
            BurstTarget::BeatenZone { .. } => None,
        },
        aim_point: aim_pos,
    };
    ctx.land_round(g_idx, &trace, mount.spec.damage, intent);
    if mount.spec.field_gun() && trace.kind != ImpactKind::MaxRange {
        ctx.shells.push(crate::artillery::Strike {
            at: trace.impact,
            burst: if trace.kind == ImpactKind::Obstacle {
                trace.approach
            } else {
                trace.impact
            },
            shell: Shell::He,
            faction: ctx.units[g_idx].placement.faction,
            shooter: Some(ctx.units[g_idx].placement.id),
        });
    }
    mount.loaded_rounds -= 1;
    mount.shots_fired += 1;
    mount.heat = (mount.heat
        + mount.spec.heat_per_burst / f64::from(mount.spec.burst_rounds.max(1)))
    .min(100.0);
    mount.revealed_until_tick = ctx.tick.saturating_add(REVEAL_TICKS);
    let gunner = &mut ctx.units[g_idx];
    gunner.combat.shots += 1;
    gunner.combat.revealed_until = ctx.tick.saturating_add(REVEAL_TICKS);
    if let BurstTarget::Unit { target_idx, .. } = b.target {
        let id = ctx.units[target_idx].placement.id;
        ctx.units[g_idx].combat.fire_target = Some((id, ctx.tick));
    }
}

#[cfg(test)]
#[path = "burst_tests.rs"]
mod tests;
