//! Light artillery. All strikes in a tick see the same pre-impact terrain.
//! Only the end-of-tick pass changes cover, routes and the public terrain delta.
use crate::{
    aim::FireContext,
    ballistics::Blast,
    changed_ground::ChangedGround,
    definitions::STEP,
    dispersion::next_uniform,
    morale,
    types::*,
    unit::Unit,
    wounds::{HitSource, IncomingHit},
};

pub(crate) struct Strike {
    pub at: Point,
    /// Where its fragments fly from: `at`, or just short of a wall it struck from the side.
    pub burst: Point,
    pub shell: Shell,
    pub faction: u32,
    pub shooter: Option<u32>,
}

/// How near its target a battery's side must have spotted an enemy for it to fire (provisional):
/// about as far as shrapnel frightens.
const NEAR_TARGET_M: f64 = 40.0;
/// How long the battery goes by a sighting (provisional).
const SIGHTING_SECONDS: f64 = 10.0;

/// Whether the battery must spare `at` because its own men are near.
fn spares(a: &Battery, units: &[Unit], at: Point) -> bool {
    a.lift_for_friendlies
        && units.iter().any(|u| {
            u.placement.faction == a.faction && u.can_act() && u.nav.position.distance(at) < 18.
        })
}

/// Where the battery would lay its next round now: the target an officer asked for, otherwise the
/// enemy nearest its target whom its own men have lately seen there, where they judge him to be.
/// `None` when there is nobody to shoot at or its own men are too near.
fn aim_point(a: &Battery, units: &[Unit], tick: u32) -> Option<Point> {
    if a.requested {
        return (!spares(a, units, a.target)).then_some(a.target);
    }
    units
        .iter()
        .filter(|u| u.placement.faction == a.faction && u.can_act())
        .flat_map(|u| u.perception.threats_slice())
        .filter(|t| {
            is_hostile(a.faction, t.faction)
                && f64::from(tick.saturating_sub(t.tick)) * STEP <= SIGHTING_SECONDS
        })
        .map(|t| (t.judged.distance(a.target), t.id, t.judged))
        .filter(|&(d, _, at)| d <= NEAR_TARGET_M && !spares(a, units, at))
        .min_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)))
        .map(|(_, _, at)| at)
}

/// Whether a battery has a mission it can shoot now. One that waits for a sighting is not counted:
/// none may ever come.
pub(crate) fn fire_pending(map: &ArenaMap, units: &[Unit], tick: u32) -> bool {
    map.battlefield.as_ref().is_some_and(|b| {
        b.batteries
            .iter()
            .any(|a| a.rounds > 0 && !a.hold_for_orders && aim_point(a, units, tick).is_some())
    })
}

pub(crate) fn schedule(
    map: &mut ArenaMap,
    units: &[Unit],
    tick: u32,
    rng: &mut u64,
    out: &mut Vec<Strike>,
) {
    out.clear();
    let Some(b) = &mut map.battlefield else {
        return;
    };
    for a in &mut b.batteries {
        if a.rounds == 0 || a.hold_for_orders || tick < a.start_seconds.max(1) * 20 {
            continue;
        }
        a.start_seconds = tick.div_ceil(20) + a.interval_seconds;
        let Some(aim) = aim_point(a, units, tick) else {
            continue;
        };
        let angle = next_uniform(rng) * std::f64::consts::TAU;
        let radius = next_uniform(rng).sqrt() * if a.gun == "fk-77" { 6. } else { 5. };
        let at = Point {
            x: (aim.x + angle.cos() * radius).clamp(0.01, map.width as f64 - 0.01),
            y: (aim.y + angle.sin() * radius).clamp(0.01, map.height as f64 - 0.01),
        };
        a.rounds -= 1;
        out.push(Strike {
            at,
            burst: at,
            shell: a.shell,
            faction: a.faction,
            shooter: None,
        });
    }
}

/// How far a high-explosive shell's blast reaches.
pub(crate) const HE_BLAST_RADIUS_M: f64 = 7.0;

pub(crate) fn resolve(ctx: &mut FireContext<'_>) {
    for s in ctx.shells.iter() {
        let he = s.shell == Shell::He;
        let radius = if he { HE_BLAST_RADIUS_M } else { 12. };
        let blast = Blast::shell(ctx.terrain, s.at, s.burst, radius);
        let mut friendly_blast_victims = Vec::new();
        for (i, u) in ctx.units.iter().enumerate() {
            let p = u.nav.position;
            let d = p.distance(s.at);
            if !u.can_act() || d >= radius || !blast.reaches(ctx.terrain, p, u.body()) {
                continue;
            }
            let covered = ctx.terrain.map.battlefield.as_ref().is_some_and(|b| {
                b.rooms
                    .iter()
                    .any(|r| r.contains(p) && r.roof_damage < r.strength())
            });
            if covered && !he {
                continue;
            }
            let damage =
                if he { 110. } else { 65. } * (1. - d / radius) * if covered { 0.25 } else { 1. };
            if u.placement.faction == s.faction {
                friendly_blast_victims.push(i);
            }
            ctx.hits.push(IncomingHit {
                target_idx: i,
                damage,
                source: HitSource::Blast,
                hit_height_above_ground: None,
            });
        }
        if ctx.pads.blast > 0. {
            morale::events::record_blast(
                ctx.units,
                ctx.spatial,
                ctx.terrain,
                blast,
                ctx.pads.blast,
                ctx.suppression_scratch,
            );
        }
        morale::noise::record_blast(ctx.units, ctx.spatial, s.at, ctx.suppression_scratch);
        ctx.impacts.push(ImpactEvent {
            tick: ctx.tick,
            shooter_id: s.shooter.unwrap_or(0),
            origin: None,
            source: ImpactSource::Blast,
            kind: ImpactKind::Blast,
            impact: s.at,
            hit_unit_id: None,
            friendly_fire: !friendly_blast_victims.is_empty(),
            blast_radius: Some(radius),
            friendly_blast_victims,
        });
    }
}

/// Damages the map and records it in `delta`; adds the ground each shell changed to `changed`.
/// A fallen roof changes nothing for routes or sight, so it adds none.
pub(crate) fn deform(
    map: &mut ArenaMap,
    delta: &mut TerrainDelta,
    shots: &[Strike],
    changed: &mut Vec<ChangedGround>,
) -> bool {
    let mut dirty = false;
    for s in shots.iter().filter(|s| s.shell == Shell::He) {
        let x = (s.at.x.floor() as u32).min(map.width - 1);
        let y = (s.at.y.floor() as u32).min(map.height - 1);
        let center = y * map.width + x;
        let mut ground: Option<ChangedGround> = None;
        let mut change = |x, y, opened| {
            let cell = ChangedGround::cell(x, y, opened);
            ground = Some(ground.map_or(cell, |g| g.join(cell)));
        };
        for cy in y.saturating_sub(3)..=(y + 3).min(map.height - 1) {
            for cx in x.saturating_sub(3)..=(x + 3).min(map.width - 1) {
                let cell = cy * map.width + cx;
                let surface = &mut map.surfaces[cell as usize];
                if cx.abs_diff(x).pow(2) + cy.abs_diff(y).pow(2) <= 9
                    && matches!(*surface, Surface::Brush | Surface::Woodland)
                {
                    *surface = Surface::Open;
                    delta.cleared.push(cell);
                    change(cx, cy, false);
                    dirty = true;
                }
            }
        }
        if !delta.craters.contains(&center) {
            delta.craters.push(center);
            change(x, y, false);
            map.surfaces[center as usize] = Surface::Mud;
            for dy in 0..=1 {
                for dx in 0..=1 {
                    let h = &mut map.elevations[((y + dy) * (map.width + 1) + x + dx) as usize];
                    *h = (*h - 0.12).max(-100.);
                }
            }
            dirty = true;
        }
        for r in map.battlefield.iter_mut().flat_map(|b| &mut b.rooms) {
            if x.abs_diff(r.x + 3) > 7 || y.abs_diff(r.y + 3) > 7 {
                continue;
            }
            if r.touches(s.at) && r.roof_damage < r.strength() {
                r.roof_damage += 3;
                if r.roof_damage >= r.strength() {
                    delta.roofs.push(r.y * map.width + r.x);
                    dirty = true;
                }
            }
            r.damage.resize((SIDE * SIDE) as usize, 0);
            for i in 0..SIDE * SIDE {
                let h = r.height(i);
                if h == 0 {
                    continue;
                }
                let (cx, cy) = (r.x + i % SIDE, r.y + i / SIDE);
                let d = s.at.distance(Point {
                    x: cx as f64 + 0.5,
                    y: cy as f64 + 0.5,
                });
                if d > 4. {
                    continue;
                }
                r.damage[i as usize] += if d < 2. { 3 } else { 1 };
                let after = r.height(i);
                if h != after {
                    let cell = cy * map.width + cx;
                    change(cx, cy, after == 0);
                    if after == 0 {
                        map.surfaces[cell as usize] = Surface::Mud;
                    }
                    if let Some(w) = delta.walls.iter_mut().find(|w| w.0 == cell) {
                        w.1 = after;
                    } else {
                        delta.walls.push((cell, after));
                    }
                    dirty = true;
                }
            }
        }
        changed.extend(ground);
    }
    if dirty {
        delta.revision += 1;
    }
    dirty
}

/// Keep cell readouts in sync with the battle map. A changed vertex can affect
/// the neighbouring cells as well as the actual crater.
pub(crate) fn update_readouts(
    delta: &mut TerrainDelta,
    terrain: crate::terrain::Terrain<'_>,
    shots: &[Strike],
    tick: u32,
) {
    delta.changed_tick = tick;
    let map = terrain.map;
    for s in shots.iter().filter(|s| s.shell == Shell::He) {
        let x = (s.at.x as u32).min(map.width - 1);
        let y = (s.at.y as u32).min(map.height - 1);
        for cy in y.saturating_sub(4)..=(y + 4).min(map.height - 1) {
            for cx in x.saturating_sub(4)..=(x + 4).min(map.width - 1) {
                let cell = cy * map.width + cx;
                let i = cell as usize;
                let p = Point {
                    x: cx as f64 + 0.5,
                    y: cy as f64 + 0.5,
                };
                delta.cells.insert(
                    cell,
                    TerrainCellInfo {
                        surface: map.surfaces[i],
                        elevation: terrain.cache.ground_height(map, p),
                        movement_multiplier: terrain.cache.cell_surfaces[i].move_mult,
                        traversable: !terrain.cache.occupied[i],
                    },
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "artillery_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "artillery_burst_tests.rs"]
mod burst_tests;
