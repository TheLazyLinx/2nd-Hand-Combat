//! Immediate-muzzle obstruction (walls for area fire, friends for direct fire), known-friendly safety reticence (beaten-zone margin, corridor,
//! and overhead clearance), and the fire-compliance seam (ADR 0019 §2.4, §4–§5).
//!
//! Invariant: `is_known_friendly` relies solely on direct sight (`map::detectable_t`) and voice
//! proximity (`min(voice_range)`), preserving fog-of-war blue-on-blue risk for unseen,
//! out-of-voice allies.

use super::AimTarget;
use crate::{
    map,
    terrain::Terrain,
    types::*,
    unit::{Body, Unit},
    world::WorldView,
};

// Provisional constants (ADR 0019 §2, §4).
pub(crate) const BEATEN_ZONE_AIM_HEIGHT_M: f64 = 0.75;
pub(crate) const MIN_CLEAR_MUZZLE_M: f64 = 3.0;
pub(crate) const FRIENDLY_ZONE_MARGIN_M: f64 = 5.0;
pub(crate) const FRIENDLY_CORRIDOR_MIN_M: f64 = 2.5;
pub(crate) const FRIENDLY_OVERHEAD_CLEARANCE_M: f64 = 1.5;
/// Room a direct shot needs past the body of a friend right in front of the muzzle.
pub(crate) const FRIEND_CLEARANCE_M: f64 = 0.1;
/// How much farther than just clear a man steps to see past a friend: far enough that the friend is
/// not back on his line as soon as he turns to another enemy (provisional), or barely clear where
/// `MAX_SIDE_STEP_M` or another friend leaves no room for that.
const SIDE_STEP_SPARES_M: [f64; 2] = [0.3, 0.02];
/// The longest step aside to see past a friend; past one farther along the line who needs more, he
/// takes another man or waits (provisional).
pub(crate) const MAX_SIDE_STEP_M: f64 = 1.0;
/// Wider than any soldier's body radius, for the search along the line.
const MAX_BODY_RADIUS_M: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FriendlySafety {
    Clear,
    FriendlyInZone,
    FriendlyInCorridor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WithholdReason {
    FriendlyInZone,
    FriendlyInCorridor,
    MuzzleObstructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FireCompliance {
    Allow,
    Withhold(WithholdReason),
}

/// Checks that the nominal 3D ray from `shooter_pos` toward `(center, BEATEN_ZONE_AIM_HEIGHT_M)`
/// clears solid obstacles and terrain for the first `MIN_CLEAR_MUZZLE_M` (or full distance).
pub(crate) fn muzzle_clear(
    terrain: Terrain<'_>,
    shooter_pos: Point,
    shooter: Body,
    center: Point,
) -> bool {
    muzzle_clear_from(terrain, shooter_pos, shooter.muzzle_height(), center)
}

/// `muzzle_clear` from an explicit muzzle height above ground: an emplaced gun fires from its
/// mount's muzzle (ADR 0022), whatever posture its gunner is in.
pub(crate) fn muzzle_clear_from(
    terrain: Terrain<'_>,
    shooter_pos: Point,
    muzzle_height: f64,
    center: Point,
) -> bool {
    let dist = shooter_pos.distance(center);
    if dist <= map::EPS {
        return false;
    }
    let z0 = terrain.cache.ground_height(terrain.map, shooter_pos) + muzzle_height;
    let z_target = terrain.cache.ground_height(terrain.map, center) + BEATEN_ZONE_AIM_HEIGHT_M;
    let frac = dist.min(MIN_CLEAR_MUZZLE_M) / dist;
    let probe = map::point(shooter_pos, center, frac);
    let z_probe = z0 + (z_target - z0) * frac;
    let probe_height = z_probe - terrain.cache.ground_height(terrain.map, probe);
    map::visible_t(terrain, shooter_pos, probe, muzzle_height, probe_height)
}

/// True when `shooter` knows `ally`'s presence by voice proximity or direct sight (ADR 0019 §4).
#[inline]
pub(crate) fn is_known_friendly(terrain: Terrain<'_>, shooter: &Unit, ally: &Unit) -> bool {
    let dist = shooter.nav.position.distance(ally.nav.position);
    let voice_range = crate::morale::noise::effective_voice_range(shooter, ally);
    if dist <= voice_range + 1e-9 {
        return true;
    }
    map::detectable_t(
        terrain,
        shooter.nav.position,
        ally.nav.position,
        shooter.body(),
        shooter.spotting_range(),
        ally.body(),
        false,
    )
}

/// Checks whether any known living friendly unit lies inside the beaten-zone safety margin or the
/// firing corridor (respecting overhead clearance for elevated fire bases; ADR 0019 §4).
pub(crate) fn assess_friendly_safety(
    shooter: &Unit,
    shooter_idx: usize,
    world: WorldView<'_>,
    center: Point,
    radius: f64,
    sigma_rad: f64,
) -> FriendlySafety {
    let (units, spatial, terrain) = (world.units, world.spatial, world.terrain);
    let a = shooter.nav.position;
    let faction = shooter.placement.faction;
    let zone_radius = radius + FRIENDLY_ZONE_MARGIN_M;

    if spatial.any_ally_in_radius(center, zone_radius, faction, |entry| {
        let idx = entry.index();
        idx != shooter_idx
            && !is_hostile(faction, entry.faction)
            && entry.position.distance(center) <= zone_radius + 1e-9
            && is_known_friendly(terrain, shooter, &units[idx])
    }) {
        return FriendlySafety::FriendlyInZone;
    }

    let dx = center.x - a.x;
    let dy = center.y - a.y;
    let dist = dx.hypot(dy);
    if dist <= map::EPS {
        return FriendlySafety::Clear;
    }
    let (ux, uy) = (dx / dist, dy / dist);
    let s_end = dist + zone_radius;
    let b_ext = Point {
        x: a.x + ux * s_end,
        y: a.y + uy * s_end,
    };
    let max_half_width = FRIENDLY_CORRIDOR_MIN_M.max(s_end * 3.0 * sigma_rad);
    let z0 = terrain.cache.ground_height(terrain.map, a) + shooter.body().muzzle_height();
    let z_target = terrain.cache.ground_height(terrain.map, center) + BEATEN_ZONE_AIM_HEIGHT_M;
    let dz_per_m = (z_target - z0) / dist;

    let mut in_corridor = false;
    spatial.query_segment(a, b_ext, max_half_width, |entry| {
        if in_corridor {
            return;
        }
        let idx = entry.index();
        if idx == shooter_idx || is_hostile(faction, entry.faction) {
            return;
        }
        let vx = entry.position.x - a.x;
        let vy = entry.position.y - a.y;
        let s = vx * ux + vy * uy;
        if s <= 1e-6 || s > s_end + 1e-9 {
            return;
        }
        let perp = (vx * uy - vy * ux).abs();
        // Ramp from muzzle width (0.5 m) to full 2.5 m corridor by s = 2.0 m so elbow-to-elbow
        // neighbours in a 1.5 m firing line do not block beaten-zone volleys at s ≈ 0.
        let half_width = (0.5 + s)
            .min(FRIENDLY_CORRIDOR_MIN_M)
            .max(s * 3.0 * sigma_rad);
        if perp >= half_width {
            return;
        }
        let ally = &units[idx];
        let ray_z = z0 + dz_per_m * s;
        let ally_top =
            terrain.cache.ground_height(terrain.map, entry.position) + ally.body().body_height();
        if ray_z > ally_top + FRIENDLY_OVERHEAD_CLEARANCE_M {
            return;
        }
        if is_known_friendly(terrain, shooter, ally) {
            in_corridor = true;
        }
    });
    if in_corridor {
        FriendlySafety::FriendlyInCorridor
    } else {
        FriendlySafety::Clear
    }
}

/// A friend the shooter knows of on the line of a direct shot, and where he would go to see past
/// him (ADR 0019 §4, direct-fire amendment).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FriendInWay {
    /// Where he steps to clear the line of every friend he knows of: his own place when one is
    /// on the move within `MIN_CLEAR_MUZZLE_M` (he waits for him to pass), `None` when no single
    /// step of at most `MAX_SIDE_STEP_M` clears them all.
    pub(crate) step_to: Option<Point>,
}

/// Whether a friend the shooter knows of (`is_known_friendly`: within voice range, or in sight)
/// stands on his line to `aim_height` metres above the ground at `aim_pos`, short of it, where a
/// direct shot would strike the friend instead; `None` when no such friend is in the way. The step
/// past them clears every friend he knows of on or beside the line, not only the nearest. Within
/// `MIN_CLEAR_MUZZLE_M` every friend counts, being within voice range. A friend lower than the
/// line, or a step to the side of it, is no obstacle, and one he does not know of stays a risk he
/// takes (ADR 0009). `muzzle_height` is above his ground: his rifle's, or his gun's.
pub(crate) fn way_past_friend(
    shooter: &Unit,
    shooter_idx: usize,
    world: WorldView<'_>,
    muzzle_height: f64,
    aim_pos: Point,
    aim_height: f64,
) -> Option<FriendInWay> {
    let (units, terrain) = (world.units, world.terrain);
    let a = shooter.nav.position;
    let faction = shooter.placement.faction;
    let dist = a.distance(aim_pos);
    if dist <= map::EPS {
        return None;
    }
    let (ux, uy) = ((aim_pos.x - a.x) / dist, (aim_pos.y - a.y) / dist);
    let ground = |p| terrain.cache.ground_height(terrain.map, p);
    let z0 = ground(a) + muzzle_height;
    let dz_per_m = (ground(aim_pos) + aim_height - z0) / dist;
    // Every friend he knows of on the line, or near enough beside it that a step of at most
    // `MAX_SIDE_STEP_M` could put the line on him. A step `d` at the muzzle moves the line at a
    // friend `s` metres along it by its share `k = 1 - s / dist`, to the friend's `off - d * k`.
    let mut near: Vec<NearLine> = Vec::new();
    world.spatial.query_segment(
        a,
        aim_pos,
        MAX_BODY_RADIUS_M + FRIEND_CLEARANCE_M + MAX_SIDE_STEP_M,
        |entry| {
            let idx = entry.index();
            if idx == shooter_idx || is_hostile(faction, entry.faction) {
                return;
            }
            let (vx, vy) = (entry.position.x - a.x, entry.position.y - a.y);
            let s = vx * ux + vy * uy;
            if s <= 1e-6 || s >= dist {
                return;
            }
            let friend = &units[idx];
            let body = friend.body();
            let off = vx * uy - vy * ux;
            let room = body.body_radius() + FRIEND_CLEARANCE_M;
            let k = 1.0 - s / dist;
            if (off.abs() - room) / k >= MAX_SIDE_STEP_M
                || z0 + dz_per_m * s
                    >= ground(entry.position) + body.body_height() + FRIEND_CLEARANCE_M
                || (s >= MIN_CLEAR_MUZZLE_M && !is_known_friendly(terrain, shooter, friend))
            {
                return;
            }
            // On the move: walking under an order, and he moved last tick.
            // Or stepping aside himself: of two in each other's way the first in the roll steps,
            // or each would follow the other sideways.
            let moving = friend.en_route() && friend.nav.movement_multiplier > 0.0
                || friend.nav.side_step.is_some() && idx < shooter_idx;
            near.push(NearLine {
                s,
                off,
                room,
                k,
                moving,
            });
        },
    );
    let in_way = |f: &&NearLine| f.off.abs() < f.room;
    if !near.iter().any(|f| in_way(&f)) {
        return None;
    }
    // A man crossing just in front of the muzzle: he waits for him to pass. (A squad leader who
    // stepped past men still taking their slots, which follow him, would chase them sideways.)
    if near
        .iter()
        .filter(in_way)
        .any(|f| f.moving && f.s < MIN_CLEAR_MUZZLE_M)
    {
        return Some(FriendInWay { step_to: Some(a) });
    }
    // The shortest step that clears every one of them, just past one friend's edge. Past a man
    // dead ahead, either side does.
    let right = shooter.placement.id.is_multiple_of(2);
    let clear = |d: f64| near.iter().all(|f| (f.off - d * f.k).abs() >= f.room);
    let shortest = |spare: f64| {
        let mut best: Option<f64> = None;
        for f in &near {
            for edge in [f.room + spare, -(f.room + spare)] {
                let d = (f.off + edge) / f.k;
                let better = best.is_none_or(|b| {
                    d.abs() < b.abs() || (d.abs() == b.abs() && (d > 0.0) == right)
                });
                if d.abs() <= MAX_SIDE_STEP_M && better && clear(d) {
                    best = Some(d);
                }
            }
        }
        best
    };
    Some(FriendInWay {
        step_to: SIDE_STEP_SPARES_M
            .into_iter()
            .find_map(shortest)
            .map(|d| Point {
                x: a.x + uy * d,
                y: a.y - ux * d,
            }),
    })
}

/// A friend on or beside the line of a direct shot (`way_past_friend`): his distance `s` along it,
/// his offset to the right of it, the room the line must leave him, the share `k` of a step at the
/// muzzle that moves the line at him, and whether he is on the move.
struct NearLine {
    s: f64,
    off: f64,
    room: f64,
    k: f64,
    moving: bool,
}

/// Pure fire-compliance gate (ADR 0019 §5). Disobedience is decided in `orders::compliance`
/// (ADR 0024), not here.
pub(crate) fn evaluate_fire_compliance(
    unit: &Unit,
    target: AimTarget,
    muzzle_ok: bool,
    safety: FriendlySafety,
) -> FireCompliance {
    let _ = unit;
    match target {
        AimTarget::Unit { .. } => FireCompliance::Allow,
        AimTarget::BeatenZone { .. } => {
            if !muzzle_ok {
                return FireCompliance::Withhold(WithholdReason::MuzzleObstructed);
            }
            match safety {
                FriendlySafety::Clear => FireCompliance::Allow,
                FriendlySafety::FriendlyInZone => {
                    FireCompliance::Withhold(WithholdReason::FriendlyInZone)
                }
                FriendlySafety::FriendlyInCorridor => {
                    FireCompliance::Withhold(WithholdReason::FriendlyInCorridor)
                }
            }
        }
    }
}
