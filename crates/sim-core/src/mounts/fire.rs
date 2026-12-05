//! Emplaced heavy machine gun cooling, malfunctions/jams, reload, traverse-arc targeting,
//! and multi-round grazing beaten-zone burst execution (ADR 0022 §1, §4, §5).
//!
//! Invariant: every round in a burst traces through `ballistics::trace_shot_from_muzzle` with
//! deterministic battle RNG, honoring `aim::safety` friendly-fire reticence and near-miss
//! suppression collection.

use super::{
    crew::{angle_diff, handling_ticks, normalize_angle, LOADER_ASSIST_RADIUS_M, SEAT_RADIUS_M},
    spec::{UNTRAINED_CYCLE_MULT, UNTRAINED_DISPERSION_MULT, UNTRAINED_RELOAD_MULT},
    MountRuntime, MountState,
};
use crate::{
    aim::{
        self, assess_friendly_safety, evaluate_fire_compliance, muzzle_clear, AimTarget,
        BeatenZoneSource, FireCompliance, BEATEN_ZONE_AIM_HEIGHT_M,
    },
    ballistics::{self, NearMiss, ShotParams},
    definitions::{REVEAL_TICKS, STEP},
    dispersion, map,
    morale::{self, events::SuppressionPads},
    perception::Sighting,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn step_combat(
    mounts: &mut [MountRuntime],
    units: &mut [Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    observations: &[Vec<Sighting>],
    rng: &mut u64,
    tick: u32,
    pads: SuppressionPads,
    near_misses: &mut Vec<NearMiss>,
    suppression_scratch: &mut Vec<(usize, f64)>,
    hits: &mut Vec<crate::wounds::IncomingHit>,
    impacts: &mut Vec<ImpactEvent>,
    compliance_out: &mut Vec<(usize, ComplianceEventKind)>,
) {
    for mount in mounts.iter_mut() {
        // Passive cooling every tick regardless of crew status.
        if mount.heat > 0.0 {
            mount.heat = (mount.heat - mount.spec.cool_per_second * STEP).max(0.0);
        }

        let Some(g_idx) = mount.gunner else {
            continue;
        };
        if !units[g_idx].is_combat_effective() || units[g_idx].melee.contact {
            continue;
        }
        if units[g_idx].nav.position.distance(mount.position) > SEAT_RADIUS_M {
            continue;
        }
        if mount.state.kind() != MountStateKind::Emplaced {
            continue;
        }

        let trained = units[g_idx].has_proficiency(WeaponProficiency::HeavyMg);

        // Complete pending reload.
        if let Some(ready) = mount.reloading_until_tick {
            if tick >= ready {
                top_up_reserve_from_crew(mount, units);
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
                    Some(ready) if tick >= ready => {
                        mount.jammed = false;
                        mount.clearing_until_tick = None;
                    }
                    Some(_) => continue,
                    None => {
                        let dur = (mount.spec.clear_jam_seconds / STEP).round().max(1.0) as u32;
                        mount.clearing_until_tick = Some(tick.saturating_add(dur));
                        continue;
                    }
                }
            } else {
                mount.clearing_until_tick = None;
                continue;
            }
        }

        // Air-cooled forced overheat pause (ADR 0022 Q2) & crew takeover / burst cycle gates.
        if tick < mount.overheat_until_tick
            || tick < mount.cooldown_until_tick
            || tick < mount.takeover_ready_tick
        {
            continue;
        }

        // Start reload if feed is empty.
        if mount.loaded_rounds == 0 {
            top_up_reserve_from_crew(mount, units);
            if mount.reserve_rounds > 0 {
                start_reload(mount, units, g_idx, trained, tick);
            }
            continue;
        }

        // Pick target inside traverse arc, or pivot toward out-of-arc target.
        let half_arc = mount.spec.traverse_half_arc_rad();
        let active_bz = mount
            .beaten_zone_order
            .or(units[g_idx].combat.beaten_zone_order);
        let chosen = if let Some((center, radius)) = active_bz {
            select_beaten_zone_target(
                mount, g_idx, units, spatial, terrain, center, radius, half_arc, trained, tick,
            )
        } else {
            select_direct_target(
                mount,
                g_idx,
                units,
                terrain,
                &observations[g_idx],
                half_arc,
                tick,
            )
        };

        let target = match chosen {
            TargetDecision::Fire(t) => t,
            TargetDecision::PivotTo(bearing) => {
                let dur = handling_ticks(mount.spec.pivot_seconds, trained);
                mount.state = MountState::Pivoting {
                    target_facing_rad: normalize_angle(bearing),
                    ready_tick: tick.saturating_add(dur),
                };
                continue;
            }
            TargetDecision::RefusedDangerClose => {
                compliance_out.push((g_idx, ComplianceEventKind::RefusedDangerCloseFire));
                continue;
            }
            TargetDecision::None => continue,
        };

        // Malfunction / jam roll once per burst.
        let jam_prob = if mount.heat >= mount.spec.hot_heat_threshold {
            mount.spec.jam_chance_hot
        } else {
            mount.spec.jam_chance_cool
        };
        if dispersion::next_uniform(rng) < jam_prob {
            mount.jammed = true;
            if trained {
                let dur = (mount.spec.clear_jam_seconds / STEP).round().max(1.0) as u32;
                mount.clearing_until_tick = Some(tick.saturating_add(dur));
            }
            continue;
        }

        // Execute multi-round grazing burst.
        let burst_n = mount.spec.burst_rounds.min(mount.loaded_rounds);
        let mut mods = morale::shooter_modifiers(&units[g_idx], 1.0, tick);
        if !trained {
            mods.equipment *= UNTRAINED_DISPERSION_MULT;
        }
        let sigma_rad = dispersion::total_sigma_rad(
            mount.spec.dispersion_moa,
            units[g_idx].def.marksmanship_moa,
            mods,
        );
        let muzzle_h = mount.spec.muzzle_height;
        let max_range = mount.spec.max_range;
        let damage = mount.spec.damage;
        let shooter_pos = units[g_idx].nav.position;
        let shooter_id = units[g_idx].placement.id;
        let shooter_faction = units[g_idx].placement.faction;

        for round_k in 0..burst_n {
            let (aim_pos, aim_height) = match target {
                BurstTarget::Unit {
                    target_idx,
                    aim_height,
                } => {
                    let base = units[target_idx].nav.position;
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
                            x: base.x - (dy / len) * sweep,
                            y: base.y + (dx / len) * sweep,
                        },
                        aim_height,
                    )
                }
                BurstTarget::BeatenZone { center, radius } => (
                    aim::sample_beaten_zone(terrain.map, center, radius, rng),
                    BEATEN_ZONE_AIM_HEIGHT_M,
                ),
            };
            let trace = ballistics::trace_shot_from_muzzle(
                units,
                spatial,
                terrain,
                ShotParams {
                    shooter_idx: g_idx,
                    aim_pos,
                    aim_height,
                    max_range,
                    sigma_rad,
                    suppression_pad: pads.shot,
                },
                muzzle_h,
                rng,
                near_misses,
            );
            if pads.shot > 0.0 {
                morale::events::record_shot(
                    units,
                    spatial,
                    terrain,
                    g_idx,
                    &trace,
                    near_misses,
                    pads.shot,
                    suppression_scratch,
                );
            }
            morale::noise::record_shot(
                units,
                spatial,
                shooter_pos,
                trace.impact,
                trace.kind,
                suppression_scratch,
            );
            let (hit_unit_id, friendly_fire) = if let Some(victim_idx) = trace.hit_unit_idx {
                hits.push(crate::wounds::IncomingHit {
                    target_idx: victim_idx,
                    damage,
                    source: crate::wounds::HitSource::Shot,
                    hit_height_above_ground: trace.hit_height_above_ground,
                });
                (
                    Some(units[victim_idx].placement.id),
                    !is_hostile(shooter_faction, units[victim_idx].placement.faction),
                )
            } else {
                (None, false)
            };
            impacts.push(ImpactEvent {
                tick,
                shooter_id,
                source: ImpactSource::Shot,
                origin: Some(shooter_pos),
                impact: trace.impact,
                kind: trace.kind,
                hit_unit_id,
                friendly_fire,
            });
        }

        mount.loaded_rounds -= burst_n;
        mount.shots_fired += burst_n;
        units[g_idx].combat.shots += burst_n;
        mount.revealed_until_tick = tick.saturating_add(REVEAL_TICKS);
        units[g_idx].combat.revealed_until = tick.saturating_add(REVEAL_TICKS);
        if let BurstTarget::Unit { target_idx, .. } = target {
            units[g_idx].combat.fire_target = Some((units[target_idx].placement.id, tick));
        }

        mount.heat = (mount.heat + mount.spec.heat_per_burst).min(100.0);
        if mount
            .spec
            .overheat_threshold
            .is_some_and(|th| mount.heat >= th)
        {
            let pause = (mount.spec.overheat_pause_seconds / STEP).round().max(1.0) as u32;
            mount.overheat_until_tick = tick.saturating_add(pause);
        }

        let cycle_mult = if trained { 1.0 } else { UNTRAINED_CYCLE_MULT }
            * morale::cooldown_multiplier(&units[g_idx]);
        let cycle_ticks = ((mount.spec.cycle_seconds * cycle_mult) / STEP)
            .round()
            .max(1.0) as u32;
        mount.cooldown_until_tick = tick.saturating_add(cycle_ticks);

        if mount.loaded_rounds == 0 {
            top_up_reserve_from_crew(mount, units);
            if mount.reserve_rounds > 0 {
                start_reload(mount, units, g_idx, trained, tick);
            }
        }
    }
}

enum BurstTarget {
    Unit { target_idx: usize, aim_height: f64 },
    BeatenZone { center: Point, radius: f64 },
}

enum TargetDecision {
    Fire(BurstTarget),
    PivotTo(f64),
    RefusedDangerClose,
    None,
}

#[allow(clippy::too_many_arguments)]
fn select_beaten_zone_target(
    mount: &MountRuntime,
    g_idx: usize,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    center: Point,
    raw_radius: f64,
    half_arc: f64,
    trained: bool,
    tick: u32,
) -> TargetDecision {
    let dist = mount.position.distance(center);
    if dist <= map::EPS || dist > mount.spec.range {
        return TargetDecision::None;
    }
    let bearing = (center.y - mount.position.y).atan2(center.x - mount.position.x);
    if angle_diff(bearing, mount.facing_rad) > half_arc {
        return TargetDecision::PivotTo(bearing);
    }
    let radius = raw_radius.clamp(aim::MIN_BEATEN_RADIUS_M, aim::MAX_BEATEN_RADIUS_M);
    let gunner = &units[g_idx];
    let target = AimTarget::BeatenZone {
        center,
        radius,
        source: BeatenZoneSource::Order,
    };
    if !muzzle_clear(terrain, mount.position, gunner.def, center) {
        return TargetDecision::None;
    }
    let mut mods = morale::shooter_modifiers(gunner, 1.0, tick);
    if !trained {
        mods.equipment *= UNTRAINED_DISPERSION_MULT;
    }
    let sigma_rad =
        dispersion::total_sigma_rad(mount.spec.dispersion_moa, gunner.def.marksmanship_moa, mods);
    let safety = assess_friendly_safety(
        gunner, g_idx, units, spatial, terrain, center, radius, sigma_rad,
    );
    match evaluate_fire_compliance(gunner, target, true, safety) {
        FireCompliance::Allow => TargetDecision::Fire(BurstTarget::BeatenZone { center, radius }),
        FireCompliance::Withhold(
            aim::WithholdReason::FriendlyInZone | aim::WithholdReason::FriendlyInCorridor,
        ) => TargetDecision::RefusedDangerClose,
        FireCompliance::Withhold(_) => TargetDecision::None,
    }
}

fn select_direct_target(
    mount: &MountRuntime,
    g_idx: usize,
    units: &[Unit],
    terrain: Terrain<'_>,
    observed: &[Sighting],
    half_arc: f64,
    tick: u32,
) -> TargetDecision {
    let gunner = &units[g_idx];
    let max_range = mount.spec.range;
    let mut out_of_arc_bearing: Option<f64> = None;

    for &s in observed {
        let j = s.index;
        let target = &units[j];
        let dist = mount.position.distance(target.nav.position);
        if dist > max_range || dist <= map::EPS {
            continue;
        }
        let revealed = tick < target.combat.revealed_until;
        let Some(aim_height) = map::shot_aim_height_t(
            terrain,
            mount.position,
            target.nav.position,
            gunner.def,
            target.def,
            revealed,
        ) else {
            continue;
        };
        let bearing = (target.nav.position.y - mount.position.y)
            .atan2(target.nav.position.x - mount.position.x);
        if angle_diff(bearing, mount.facing_rad) <= half_arc {
            return TargetDecision::Fire(BurstTarget::Unit {
                target_idx: j,
                aim_height,
            });
        }
        out_of_arc_bearing.get_or_insert(bearing);
    }

    if mount.locked_facing {
        return TargetDecision::None;
    }
    match out_of_arc_bearing {
        Some(b) => TargetDecision::PivotTo(b),
        None => TargetDecision::None,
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
