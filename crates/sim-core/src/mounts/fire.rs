//! Emplaced heavy machine gun cooling, jam clearing, reload, traverse-arc targeting, and lay and
//! ranging (ADR 0026 §4, §4a, in `lay.rs`) before a burst; the burst itself fires at the gun's
//! cyclic rate over several ticks in `burst.rs` (ADR 0022 §1, §4, §5; ADR 0029).
//!
//! Invariants: a burst in progress ends as soon as its gun or gunner is not ready, and no new
//! target is chosen while one is in progress; every round traces through
//! `ballistics::trace_shot_from_muzzle` with the battle RNG, honoring `aim::safety`
//! friendly-fire reticence and near-miss suppression collection.

use super::{
    burst,
    crew::{angle_diff, handling_ticks, normalize_angle, LOADER_ASSIST_RADIUS_M, SEAT_RADIUS_M},
    spec::UNTRAINED_RELOAD_MULT,
    targeting::{
        holding_fire, publish_gun_state, select_beaten_zone_target, select_direct_target,
        BurstTarget, TargetDecision,
    },
    MountRuntime, MountState,
};
use crate::{
    aim::{self, FireContext},
    definitions::STEP,
    perception::Sighting,
    types::*,
    unit::Unit,
};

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

        let ready_gunner = mount.gunner.filter(|&g| {
            let u = &ctx.units[g];
            u.is_combat_effective()
                && !mount.gunner_let_go
                && !u.melee.contact
                && u.combat.dressing.is_none()
                && u.nav.position.distance(mount.position) <= SEAT_RADIUS_M
                && mount.state.kind() == MountStateKind::Emplaced
        });
        let Some(g_idx) = ready_gunner else {
            burst::end(mount, ctx);
            continue;
        };
        publish_gun_state(mount, g_idx, ctx.units, &observations[g_idx], ctx.tick);
        mount.lay.settle(mount.position, mount.facing_rad, ctx.tick);
        if mount.burst.is_some() {
            burst::advance(mount, ctx, &observations[g_idx], g_idx);
            continue;
        }

        let trained = ctx.units[g_idx].has_proficiency(mount.spec.proficiency());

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
        if gunner.body().eye_height() < mount.spec.sight_height() - burst::SIGHT_TOLERANCE_M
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

        let mut danger_close = false;
        let target = match chosen {
            TargetDecision::Fire(t) => t,
            TargetDecision::PivotTo(bearing) => {
                let turn = angle_diff(mount.facing_rad, bearing);
                let dur = handling_ticks(mount.spec.turn_seconds(turn), trained);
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
                danger_close = true;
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

        // Fire at the cyclic rate, a round per due tick, re-checking before each (ADR 0029).
        let observed = &observations[g_idx];
        burst::begin(
            mount,
            ctx,
            observed,
            g_idx,
            target,
            key,
            danger_close,
            trained,
        );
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

pub(super) fn start_reload(
    mount: &mut MountRuntime,
    units: &[Unit],
    g_idx: usize,
    trained: bool,
    tick: u32,
) {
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
pub(super) fn top_up_reserve_from_crew(mount: &mut MountRuntime, units: &mut [Unit]) {
    if mount.spec.field_gun() || mount.reserve_rounds >= mount.spec.feed_capacity {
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
