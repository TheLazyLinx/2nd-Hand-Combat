//! Emplaced heavy machine gun cooling, malfunctions/jams, reload, traverse-arc targeting,
//! lay and ranging (ADR 0026 §4, §4a, in `lay.rs`), and multi-round grazing beaten-zone burst
//! execution (ADR 0022 §1, §4, §5).
//!
//! Invariant: every round in a burst traces through `ballistics::trace_shot_from_muzzle` with
//! deterministic battle RNG, honoring `aim::safety` friendly-fire reticence and near-miss
//! suppression collection.

use super::{
    crew::{handling_ticks, normalize_angle, LOADER_ASSIST_RADIUS_M, SEAT_RADIUS_M},
    spec::{UNTRAINED_CYCLE_MULT, UNTRAINED_DISPERSION_MULT, UNTRAINED_RELOAD_MULT},
    targeting::{
        holding_fire, publish_gun_state, select_beaten_zone_target, select_direct_target,
        BurstTarget, TargetDecision,
    },
    MountRuntime, MountState,
};
use crate::{
    aim::{self, FireContext, BEATEN_ZONE_AIM_HEIGHT_M},
    ballistics::{self, ShotParams},
    definitions::{REVEAL_TICKS, STEP},
    dispersion, map, morale,
    perception::Sighting,
    types::*,
    unit::Unit,
};

/// Slack for float rounding when checking the gunner's eye against the sight line.
const SIGHT_TOLERANCE_M: f64 = 0.01;

pub(super) fn step_combat(
    mounts: &mut [MountRuntime],
    ctx: &mut FireContext<'_>,
    observations: &[Vec<Sighting>],
    compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
) {
    for mount in mounts.iter_mut() {
        // Passive cooling every ctx.tick regardless of crew status.
        if mount.heat > 0.0 {
            mount.heat = (mount.heat - mount.spec.cool_per_second * STEP).max(0.0);
        }

        let Some(g_idx) = mount.gunner else {
            continue;
        };
        if !ctx.units[g_idx].is_combat_effective() || ctx.units[g_idx].melee.contact {
            continue;
        }
        if ctx.units[g_idx].nav.position.distance(mount.position) > SEAT_RADIUS_M {
            continue;
        }
        if mount.state.kind() != MountStateKind::Emplaced {
            continue;
        }
        publish_gun_state(mount, g_idx, ctx.units, &observations[g_idx], ctx.tick);
        mount.lay.settle(mount.position, mount.facing_rad, ctx.tick);

        let trained = ctx.units[g_idx].has_proficiency(WeaponProficiency::HeavyMg);

        // Complete pending reload.
        if let Some(ready) = mount.reloading_until_tick {
            if ctx.tick >= ready {
                top_up_reserve_from_crew(mount, ctx.units);
                let load = mount.spec.feed_capacity.min(mount.reserve_rounds);
                mount.loaded_rounds = load;
                mount.reserve_rounds -= load;
                mount.reloading_until_tick = None;
            } else {
                continue;
            }
        }

        // Handle jammed state (ADR 0022 §4: only trained gunners can clear jams).
        if mount.jammed {
            if trained {
                match mount.clearing_until_tick {
                    Some(ready) if ctx.tick >= ready => {
                        mount.jammed = false;
                        mount.clearing_until_tick = None;
                    }
                    Some(_) => continue,
                    None => {
                        let dur = (mount.spec.clear_jam_seconds / STEP).round().max(1.0) as u32;
                        mount.clearing_until_tick = Some(ctx.tick.saturating_add(dur));
                        continue;
                    }
                }
            } else {
                mount.clearing_until_tick = None;
                continue;
            }
        }

        // Air-cooled forced overheat pause (ADR 0022 Q2) & crew takeover / burst cycle gates.
        if ctx.tick < mount.overheat_until_tick
            || ctx.tick < mount.cooldown_until_tick
            || ctx.tick < mount.takeover_ready_tick
        {
            continue;
        }

        // Start reload if feed is empty.
        if mount.loaded_rounds == 0 {
            top_up_reserve_from_crew(mount, ctx.units);
            if mount.reserve_rounds > 0 {
                start_reload(mount, ctx.units, g_idx, trained, ctx.tick);
            }
            continue;
        }

        // Pick target inside traverse arc, or pivot toward out-of-arc target.
        let half_arc = mount.spec.traverse_half_arc_rad();
        let active_bz = mount
            .beaten_zone_order
            .or(ctx.units[g_idx].combat.beaten_zone_order);
        let observed = &observations[g_idx];
        if holding_fire(mount, g_idx, ctx.units, observed, ctx.tick) {
            continue;
        }
        // A gunner whose eye is below the sights (ducked, getting down, pinned flat) or still
        // rising onto them cannot lay the gun (ADR 0027).
        let gunner = &ctx.units[g_idx];
        if gunner.body().eye_height() < mount.spec.sight_height() - SIGHT_TOLERANCE_M
            || ctx.tick < gunner.combat.duck.risen_tick
        {
            continue;
        }
        let chosen = if let Some((center, radius)) = active_bz {
            // A crew under fire answers an in-arc shooter before resuming its ordered zone.
            match select_direct_target(mount, g_idx, ctx.view(), observed, half_arc, true) {
                fire @ TargetDecision::Fire(_) => fire,
                _ => select_beaten_zone_target(
                    mount,
                    g_idx,
                    ctx.view(),
                    center,
                    radius,
                    half_arc,
                    trained,
                ),
            }
        } else {
            select_direct_target(mount, g_idx, ctx.view(), observed, half_arc, false)
        };

        let target = match chosen {
            TargetDecision::Fire(t) => t,
            TargetDecision::PivotTo(bearing) => {
                let dur = handling_ticks(mount.spec.pivot_seconds, trained);
                mount.state = MountState::Pivoting {
                    target_facing_rad: normalize_angle(bearing),
                    ready_tick: ctx.tick.saturating_add(dur),
                };
                continue;
            }
            TargetDecision::DangerClose(t) => {
                // Stressed gunners may fire anyway (ADR 0024 §4 blue-on-blue roll).
                if !crate::orders::compliance::danger_close_fires(&ctx.units[g_idx], ctx.rng) {
                    compliance_out.push((g_idx, ComplianceEventKind::RefusedDangerCloseFire));
                    continue;
                }
                compliance_out.push((g_idx, ComplianceEventKind::FiredDespiteFriendlies));
                t
            }
            TargetDecision::None => continue,
        };

        // Lay on the target before the burst (ADR 0026 §4); walking onto it again is free.
        let key = burst_key(&target, ctx.units);
        let stress = aim::timing::line_up_stress(&ctx.units[g_idx]);
        if !mount
            .lay
            .laid_on(key, mount.facing_rad, trained, stress, ctx.tick)
        {
            continue;
        }

        // Malfunction / jam roll once per burst.
        let jam_prob = if mount.heat >= mount.spec.hot_heat_threshold {
            mount.spec.jam_chance_hot
        } else {
            mount.spec.jam_chance_cool
        };
        if dispersion::next_uniform(ctx.rng) < jam_prob {
            mount.jammed = true;
            if trained {
                let dur = (mount.spec.clear_jam_seconds / STEP).round().max(1.0) as u32;
                mount.clearing_until_tick = Some(ctx.tick.saturating_add(dur));
            }
            continue;
        }

        // Execute multi-round grazing burst.
        let burst_n = mount.spec.burst_rounds.min(mount.loaded_rounds);
        let mut mods = morale::shooter_modifiers(&ctx.units[g_idx], 1.0, ctx.tick);
        if !trained {
            mods.equipment *= UNTRAINED_DISPERSION_MULT;
        }
        let sigma_rad = dispersion::total_sigma_rad(
            mount.spec.dispersion_moa,
            ctx.units[g_idx].def.marksmanship_moa,
            mods,
        );
        let muzzle_h = mount.spec.muzzle_height;
        let max_range = mount.spec.max_range;
        let damage = mount.spec.damage;
        let shooter_pos = ctx.units[g_idx].nav.position;
        // Ranging error along the line of fire outside ranged-in ground (ADR 0026 §4a).
        let centre = burst_centre(&target, ctx.units);
        let (lof_x, lof_y) = (centre.x - mount.position.x, centre.y - mount.position.y);
        let range = lof_x.hypot(lof_y).max(1e-6);
        let offset = mount
            .lay
            .ranging_offset(key, lof_y.atan2(lof_x), range, half_arc, ctx.rng);
        let (shift_x, shift_y) = (lof_x / range * offset, lof_y / range * offset);

        for round_k in 0..burst_n {
            let (aim_pos, aim_height) = match target {
                BurstTarget::Unit {
                    target_idx,
                    aim_height,
                } => {
                    let base = ctx.units[target_idx].nav.position;
                    // Subtle lateral grazing sweep across the burst lane (~0.4 m span).
                    let sweep = if burst_n > 1 {
                        let frac = round_k as f64 / (burst_n - 1) as f64 - 0.5;
                        frac * 0.45
                    } else {
                        0.0
                    };
                    let dx = base.x - shooter_pos.x;
                    let dy = base.y - shooter_pos.y;
                    let len = dx.hypot(dy).max(1e-6);
                    (
                        Point {
                            x: base.x - (dy / len) * sweep + shift_x,
                            y: base.y + (dx / len) * sweep + shift_y,
                        },
                        aim_height,
                    )
                }
                BurstTarget::BeatenZone { center, radius } => {
                    let centre = Point {
                        x: center.x + shift_x,
                        y: center.y + shift_y,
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
                    max_range,
                    sigma_rad,
                    suppression_pad: ctx.pads.shot,
                },
                muzzle_h,
                ctx.rng,
                ctx.near_misses,
            );
            ctx.land_round(g_idx, &trace, damage);
        }

        // The gunner corrects onto the strike when he, or a friend with binoculars up within
        // voice of him (ADR 0028), can see where the burst fell.
        let strike = Point {
            x: centre.x + shift_x,
            y: centre.y + shift_y,
        };
        let strike_seen = offset == 0.0
            || map::visible_t(
                ctx.terrain,
                shooter_pos,
                strike,
                ctx.units[g_idx].body().eye_height(),
                BEATEN_ZONE_AIM_HEIGHT_M,
            )
            || crate::optics::observer_sees_strike(ctx.units, ctx.terrain, g_idx, strike);
        mount
            .lay
            .after_burst(strike_seen, mount.facing_rad, ctx.tick);
        mount.loaded_rounds -= burst_n;
        mount.shots_fired += burst_n;
        ctx.units[g_idx].combat.shots += burst_n;
        mount.revealed_until_tick = ctx.tick.saturating_add(REVEAL_TICKS);
        ctx.units[g_idx].combat.revealed_until = ctx.tick.saturating_add(REVEAL_TICKS);
        if let BurstTarget::Unit { target_idx, .. } = target {
            ctx.units[g_idx].combat.fire_target =
                Some((ctx.units[target_idx].placement.id, ctx.tick));
        }

        mount.heat = (mount.heat + mount.spec.heat_per_burst).min(100.0);
        if mount
            .spec
            .overheat_threshold
            .is_some_and(|th| mount.heat >= th)
        {
            let pause = (mount.spec.overheat_pause_seconds / STEP).round().max(1.0) as u32;
            mount.overheat_until_tick = ctx.tick.saturating_add(pause);
        }

        let cycle_mult = if trained { 1.0 } else { UNTRAINED_CYCLE_MULT }
            * morale::cooldown_multiplier(&ctx.units[g_idx]);
        let cycle_ticks = ((mount.spec.cycle_seconds * cycle_mult) / STEP)
            .round()
            .max(1.0) as u32;
        mount.cooldown_until_tick = ctx.tick.saturating_add(cycle_ticks);

        if mount.loaded_rounds == 0 {
            top_up_reserve_from_crew(mount, ctx.units);
            if mount.reserve_rounds > 0 {
                start_reload(mount, ctx.units, g_idx, trained, ctx.tick);
            }
        }
    }
}

/// What a burst is laid on: the target unit, or the zone's cell.
fn burst_key(target: &BurstTarget, units: &[Unit]) -> aim::timing::AimKey {
    match *target {
        BurstTarget::Unit { target_idx, .. } => {
            aim::timing::AimKey::Unit(units[target_idx].placement.id)
        }
        BurstTarget::BeatenZone { center, radius } => aim::timing::key_of(
            aim::AimTarget::BeatenZone {
                center,
                radius,
                source: aim::BeatenZoneSource::Order,
            },
            units,
        ),
    }
}

fn burst_centre(target: &BurstTarget, units: &[Unit]) -> Point {
    match *target {
        BurstTarget::Unit { target_idx, .. } => units[target_idx].nav.position,
        BurstTarget::BeatenZone { center, .. } => center,
    }
}

fn start_reload(mount: &mut MountRuntime, units: &[Unit], g_idx: usize, trained: bool, tick: u32) {
    let g_pos = units[g_idx].nav.position;
    let has_loader = mount.loader.is_some_and(|l| {
        units[l].is_combat_effective()
            && units[l].nav.position.distance(g_pos) <= LOADER_ASSIST_RADIUS_M
    });
    let base = if has_loader {
        mount.spec.reload_with_loader_seconds
    } else {
        mount.spec.reload_solo_seconds
    };
    let mult = if trained { 1.0 } else { UNTRAINED_RELOAD_MULT };
    let ticks = ((base * mult) / STEP).round().max(1.0) as u32;
    mount.reloading_until_tick = Some(tick.saturating_add(ticks));
}

/// Transfers matching MG ammunition from adjacent crewmen's personal inventories into the mount's
/// reserve pool when the mount runs low.
fn top_up_reserve_from_crew(mount: &mut MountRuntime, units: &mut [Unit]) {
    if mount.reserve_rounds >= mount.spec.feed_capacity {
        return;
    }
    let ammo_item = mount.spec.ammo_item;
    let need = mount.spec.feed_capacity - mount.reserve_rounds;
    let mut pulled = 0u32;
    for &idx in &mount.crew {
        if pulled >= need {
            break;
        }
        if !units[idx].is_combat_effective()
            || units[idx].nav.position.distance(mount.position) > LOADER_ASSIST_RADIUS_M
        {
            continue;
        }
        while pulled < need && units[idx].inventory.use_item_by_id(ammo_item).is_ok() {
            pulled += 1;
        }
    }
    mount.reserve_rounds += pulled;
}
