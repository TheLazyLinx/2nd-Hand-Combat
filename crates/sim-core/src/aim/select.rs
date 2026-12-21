//! Fire target selection (ADR 0019, ADR 0026 §1): an explicit beaten-zone order first, then a
//! direct target the shooter has identified, spread by `maxShootersPerTarget`, then opportunistic
//! fire at a suspected contact: his primary threat memory, else his freshest cue (a far man he
//! detected but has not identified, `recognition.rs`).
//!
//! Invariants:
//! - Reads only the shooter's own sightings (`AimContext::observed`) and `ThreatMemory`, never the
//!   live position of an enemy he does not see.
//! - Direct `AimTarget::Unit` fire keeps the legacy selection order, so soldiers without an
//!   aiming skill (the reference doctrine suite) choose exactly as before.
//! - A soldier with an aiming skill holds his aim on a man he can no longer shoot (ducked below
//!   his cover or out of sight) while he knows of him from within `AIM_HOLD_SECONDS` (his own
//!   look or a friend's report: his aim began on a man he saw himself) and has waited no
//!   longer than that with his aim complete (ADR 0026 §1, holding amendment), instead of lining
//!   up on someone else behind cover; a man in the open (`HOLD_YIELDS_TO_EXPOSED`) he still
//!   takes. The wait bound ends the hold on a man who stays in view behind cover that stops the
//!   shot. The rule reads his own threat memory, his own aim, and the man's fall, which he would
//!   see, never where a hidden man is now.

use super::{
    assess_friendly_safety, evaluate_fire_compliance, muzzle_clear, timing, AimContext, AimTarget,
    BeatenZoneSource, FireCompliance, FriendlySafety, WithholdReason, MAX_BEATEN_RADIUS_M,
    MIN_BEATEN_RADIUS_M, SUSPECTED_AMMO_RESERVE, SUSPECTED_BASE_RADIUS_M,
    SUSPECTED_FIRE_MAX_AGE_SECONDS,
};
use crate::{
    definitions::{WeaponSpec, STEP, TUNING},
    dispersion, map, morale,
    perception::Sighting,
    world::WorldView,
};

/// How long a rifleman holds his aim on a man who has gone out of sight before giving him up
/// (ADR 0026 §1, holding amendment): long enough for a man behind cover to work a 3.5 s bolt and
/// take 0.4 s to rise, with a second to spare (provisional).
pub(crate) const AIM_HOLD_SECONDS: f64 = 5.0;
/// A holding shooter still takes a man showing at least this share of his body: a man in the open,
/// not another one behind cover who may duck before the new line-up is done (provisional).
pub(crate) const HOLD_YIELDS_TO_EXPOSED: f64 = 0.9;

/// What fire selection chose this tick.
pub(crate) struct FireChoice {
    pub target: Option<AimTarget>,
    /// A target the shooter would fire on but for fire discipline or friendly safety.
    pub withheld: Option<(WithholdReason, AimTarget)>,
    /// No shot this tick, but he keeps his aim on a man who has just gone out of sight.
    pub holding: bool,
}

impl FireChoice {
    fn target(target: Option<AimTarget>) -> Self {
        Self {
            target,
            withheld: None,
            holding: false,
        }
    }
}

enum Direct {
    Target(AimTarget),
    Holding,
    None,
}

/// Chooses a fire target for a weapon-ready soldier: explicit beaten-zone order first, then
/// direct observed enemy (when `can_attack_direct`), then opportunistic suspected-contact fire.
/// The target only, for tests; combat and volleys read the whole `FireChoice`.
#[cfg(test)]
pub(crate) fn select_fire(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    can_attack_direct: bool,
    degraded_self_defense: bool,
) -> Option<AimTarget> {
    select_fire_with_compliance(
        ctx,
        weapon,
        moving_multiplier,
        can_attack_direct,
        degraded_self_defense,
    )
    .target
}

pub(crate) fn select_fire_with_compliance(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    can_attack_direct: bool,
    degraded_self_defense: bool,
) -> FireChoice {
    if !degraded_self_defense {
        if let Some((center, raw_radius)) = ctx.unit.combat.beaten_zone_order {
            let dist = ctx.unit.nav.position.distance(center);
            if dist <= map::EPS || dist > weapon.range {
                return FireChoice::target(None);
            }
            let target = AimTarget::BeatenZone {
                center,
                radius: raw_radius.clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M),
                source: BeatenZoneSource::Order,
            };
            return match check_beaten_zone(ctx, weapon, moving_multiplier, target) {
                FireCompliance::Allow => FireChoice::target(Some(target)),
                FireCompliance::Withhold(reason) => FireChoice {
                    target: None,
                    withheld: Some((reason, target)),
                    holding: false,
                },
            };
        }
    }
    if !can_attack_direct {
        return FireChoice::target(None);
    }
    let range_cap = if degraded_self_defense {
        weapon
            .range
            .min(crate::formations::LOW_INIT_SELF_DEFENSE_RANGE_M)
    } else {
        weapon.range
    };
    match select_direct_target(ctx, range_cap) {
        Direct::Target(direct) => return FireChoice::target(Some(direct)),
        Direct::Holding => {
            return FireChoice {
                target: None,
                withheld: None,
                holding: true,
            }
        }
        Direct::None => {}
    }
    if !degraded_self_defense && ctx.unit.doctrine.fire_at_suspected {
        return FireChoice::target(select_suspected_target(ctx, weapon, moving_multiplier));
    }
    FireChoice::target(None)
}

/// Direct-fire target selection across `ctx.observed` with `maxShootersPerTarget` spread.
fn select_direct_target(ctx: &AimContext<'_>, max_range: f64) -> Direct {
    let u = ctx.unit;
    let limit = u.doctrine.max_shooters_per_target;
    // A soldier already lining up or aiming on a unit stays on it while he can still shoot it
    // (ADR 0026 §1), rather than restarting as friends' fire shifts the spread. Men who saw the
    // enemy on the same tick all chose the nearest man, so while still lining up he gives way to
    // friends ahead of him (lower ID) who already fill `maxShootersPerTarget` on it. Once his aim
    // has lapsed his place may have gone to any friend, so he comes back to it only if there is room.
    let mut holding = false;
    if let Some(timing::AimKey::Unit(id)) = u.combat.aim.target {
        match ctx
            .observed
            .iter()
            .find(|s| ctx.units[s.index].placement.id == id)
            .and_then(|&s| Some((s, direct_candidate(ctx, s, max_range)?)))
        {
            Some((s, kept)) => {
                let lapsed = u.combat.aim.current(ctx.tick).is_none();
                let settled = !lapsed && ctx.tick >= u.combat.aim.aim_from_tick;
                let ahead = if lapsed { Ahead::Any } else { Ahead::Only };
                if settled || limit == 0 || friends_on(ctx, s.index, ahead) < limit {
                    return Direct::Target(kept);
                }
            }
            None => holding = holds_on(ctx, id, max_range),
        }
    }
    let mut saturated: Option<AimTarget> = None;
    for &s in ctx.observed {
        let j = s.index;
        if u.nav.position.distance(s.position) > max_range {
            // `ctx.observed` is sorted by ascending observed distance (then unit ID).
            break;
        }
        if let Some(candidate) =
            direct_candidate(ctx, s, max_range).filter(|&c| !holding || in_the_open(c))
        {
            if limit == 0 || friends_on(ctx, j, Ahead::Any) < limit {
                return Direct::Target(candidate);
            }
            saturated.get_or_insert(candidate);
        }
    }
    match saturated {
        Some(target) => Direct::Target(target),
        None if holding => Direct::Holding,
        None => Direct::None,
    }
}

/// Whether a holding shooter gives up his man for `target`: only for a man in the open, who will
/// not be gone before the new line-up is done.
fn in_the_open(target: AimTarget) -> bool {
    matches!(target, AimTarget::Unit { exposed, .. } if exposed >= HOLD_YIELDS_TO_EXPOSED)
}

/// Whether an aim-skilled shooter keeps his aim on unit `id`, whom he can no longer shoot: his
/// threat memory of him (his own sighting, or a friend's report that replaced it) is no older than
/// `AIM_HOLD_SECONDS` and within range, he has not seen him fall, and he has waited no longer
/// than `AIM_HOLD_SECONDS` with his aim complete. His aim itself began on a man he saw. An aim he
/// has left and let lapse is over: he cannot take it up again without seeing the man.
fn holds_on(ctx: &AimContext<'_>, id: u32, max_range: f64) -> bool {
    let u = ctx.unit;
    if u.def.aim.is_none() || u.combat.aim.current(ctx.tick).is_none() {
        return false;
    }
    let hold = (AIM_HOLD_SECONDS / STEP).round() as u32;
    if ctx.tick > u.combat.aim.ready_tick.saturating_add(hold) {
        return false;
    }
    let standing = ctx
        .units
        .binary_search_by_key(&id, |x| x.placement.id)
        .is_ok_and(|j| ctx.units[j].can_act());
    standing
        && u.perception.threats_slice().iter().any(|t| {
            t.id == id
                && ctx.tick.saturating_sub(t.tick) <= hold
                && u.nav.position.distance(t.position) <= max_range
        })
}

/// `s` as a direct target if the shooter can shoot it now.
fn direct_candidate(ctx: &AimContext<'_>, s: Sighting, max_range: f64) -> Option<AimTarget> {
    let u = ctx.unit;
    let target = &ctx.units[s.index];
    if u.nav.position.distance(s.position) > max_range {
        return None;
    }
    let revealed = ctx.tick < target.combat.revealed_until;
    // What he aims at is what he observed: the live man on a fresh sighting; on a held far
    // sighting, the position and posture of the last sample, never where the man has gone since.
    // `shot_aim_t` applies exactly `detectable_t` (range, sight line, spotting cost) to it.
    let (aim_pos, body) = if s.fresh {
        (target.nav.position, target.body())
    } else {
        (s.position, s.body)
    };
    let (aim_height, exposed) = map::shot_aim_t(
        ctx.terrain,
        u.nav.position,
        aim_pos,
        u.body(),
        body,
        revealed,
    )?;
    Some(AimTarget::Unit {
        target_idx: s.index,
        aim_pos,
        body,
        fresh: s.fresh,
        aim_height,
        exposed,
        range_error: s.range_error,
        in_view_since: s.in_view_since,
    })
}

/// Which friends `friends_on` counts: all of them, or only those ahead of the shooter (lower ID).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ahead {
    Any,
    Only,
}

/// Friends within voice range who fired at unit `j` within `fire_target_memory_seconds`, or who
/// are lining up or aiming at it now (ADR 0026: a man commits to his target seconds before he
/// fires, so counting only shots let a whole squad pick the same man). An aim he has left and let
/// lapse no longer counts (`AimState::current`). Read from friendly state before this tick's fire
/// (simultaneous resolution is kept).
fn friends_on(ctx: &AimContext<'_>, j: usize, ahead: Ahead) -> u32 {
    let u = ctx.unit;
    let target_id = ctx.units[j].placement.id;
    let window = (TUNING.fire_target_memory_seconds / STEP).round() as u32;
    let (pos, faction, radius) = (u.nav.position, u.placement.faction, u.def.voice_range);
    let mut n = 0;
    ctx.spatial
        .query_ally_radius(pos, radius, faction, |entry| {
            let friend = &ctx.units[entry.index()];
            if entry.faction == faction
                && friend.placement.id != u.placement.id
                && (ahead == Ahead::Any || friend.placement.id < u.placement.id)
                && entry.position.distance(pos)
                    <= morale::noise::effective_voice_range(u, friend) + 1e-9
                && friend.can_act()
                && (friend.combat.aim.current(ctx.tick) == Some(timing::AimKey::Unit(target_id))
                    || friend.combat.fire_target.is_some_and(|(id, t)| {
                        id == target_id && ctx.tick.saturating_sub(t) <= window
                    }))
            {
                n += 1;
            }
        });
    n
}

/// Opportunistic beaten-zone target from the shooter's own primary `ThreatMemory` (ADR 0019 §3),
/// or, failing that, from his own freshest cue with the base radius.
fn select_suspected_target(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
) -> Option<AimTarget> {
    let u = ctx.unit;
    if crate::magazine::rounds_available(u) <= SUSPECTED_AMMO_RESERVE {
        return None;
    }
    let max_dist = u.effective_engagement_distance();
    let usable = |position: crate::types::Point, tick: u32| {
        let age_ticks = ctx.tick.saturating_sub(tick);
        let dist = u.nav.position.distance(position);
        age_ticks <= TUNING.memory_expiry_ticks
            && age_ticks as f64 * STEP <= SUSPECTED_FIRE_MAX_AGE_SECONDS + 1e-9
            && dist > map::EPS
            && dist <= max_dist
    };
    let (center, error_radius) = match u.perception.primary() {
        Some(mem) if usable(mem.judged, mem.tick) => (mem.judged, mem.error_radius),
        _ => {
            let cue = u.perception.cue.filter(|c| usable(c.position, c.tick))?;
            (cue.position, 0.0)
        }
    };
    let radius = SUSPECTED_BASE_RADIUS_M
        .max(error_radius)
        .clamp(MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M);
    let target = AimTarget::BeatenZone {
        center,
        radius,
        source: BeatenZoneSource::SuspectedContact,
    };
    match check_beaten_zone(ctx, weapon, moving_multiplier, target) {
        FireCompliance::Allow => Some(target),
        FireCompliance::Withhold(_) => None,
    }
}

fn check_beaten_zone(
    ctx: &AimContext<'_>,
    weapon: &'static WeaponSpec,
    moving_multiplier: f64,
    target: AimTarget,
) -> FireCompliance {
    let AimTarget::BeatenZone { center, radius, .. } = target else {
        return FireCompliance::Allow;
    };
    let muzzle_ok = muzzle_clear(ctx.terrain, ctx.unit.nav.position, ctx.unit.body(), center);
    if !muzzle_ok {
        return evaluate_fire_compliance(ctx.unit, target, false, FriendlySafety::Clear);
    }
    // An aim-skilled soldier gives a beaten zone the short zone aim (ADR 0026 §1).
    let shooter_moa = ctx
        .unit
        .def
        .aim
        .map_or(ctx.unit.def.marksmanship_moa, |skill| {
            timing::shooter_moa(skill, weapon, timing::RAPID_AIM_SECONDS)
        });
    let sigma_rad = dispersion::total_sigma_rad(
        weapon.dispersion_moa,
        shooter_moa,
        morale::shooter_modifiers(ctx.unit, moving_multiplier, ctx.tick),
    );
    let safety = assess_friendly_safety(
        ctx.unit,
        ctx.unit_idx,
        WorldView {
            units: ctx.units,
            spatial: ctx.spatial,
            terrain: ctx.terrain,
            tick: ctx.tick,
        },
        center,
        radius,
        sigma_rad,
    );
    evaluate_fire_compliance(ctx.unit, target, true, safety)
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod hold_tests;
