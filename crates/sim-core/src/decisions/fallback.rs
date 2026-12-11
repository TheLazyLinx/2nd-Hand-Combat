//! Withdrawal decision proposal: selects bounded cover or rally points for low-HP / out-of-ammo units.

use super::{grid_window, scored_threats, Decision, DecisionContext};
use crate::{
    definitions::TUNING,
    map,
    navigation::SearchScratch,
    types::*,
    unit::{Body, ThreatInfo},
};

#[derive(Clone, Copy)]
struct FallbackCandidate {
    point: Point,
    protection: f64,
    enemy_distance: f64,
    cost: f64,
    is_ally: bool,
}

impl FallbackCandidate {
    fn is_better_than(&self, other: &Self, current_protection: f64) -> bool {
        let tol = TUNING.score_tolerance;
        if self.protection > other.protection + tol {
            return true;
        }
        if (self.protection - other.protection).abs() > tol {
            return false;
        }
        if self.is_ally != other.is_ally {
            return self.is_ally;
        }
        if self.protection > current_protection + tol {
            self.cost < other.cost - tol
        } else {
            self.enemy_distance > other.enemy_distance + tol
        }
    }
}

fn safety(ctx: &DecisionContext<'_>, threats: &[ThreatInfo], p: Point) -> (f64, f64) {
    let me = ctx.input.unit;
    let exposure = threats
        .iter()
        .copied()
        .map(|enemy| {
            map::exposure_t(
                ctx.terrain,
                enemy.position,
                p,
                enemy.body,
                Body::upright(me.def),
                ctx.revealed,
            )
        })
        .fold(0.0_f64, f64::max);
    let nearest = threats
        .iter()
        .map(|enemy| p.distance(enemy.position))
        .fold(f64::INFINITY, f64::min);
    (1.0 - exposure, nearest)
}

/// Candidate cells within `radius`: every free cell when `spacing == 0` (legacy), or a two-tier
/// concentric ring sample (fine near the soldier so immediate cover is never missed, coarser out
/// to `radius`) so realistic 40 m fallback searches stay bounded (ADR 0016 §7 Option Q).
fn fallback_cells(ctx: &DecisionContext<'_>, radius: f64, spacing: f64) -> Vec<Point> {
    let me = ctx.input.unit;
    let map = ctx.terrain.map;
    let width = ctx.terrain.cache.width;
    let free = |p: Point| {
        let (x, y) = (p.x.floor(), p.y.floor());
        x >= 0.0
            && y >= 0.0
            && (x as u32) < map.width
            && (y as u32) < map.height
            && !ctx.terrain.cache.occupied[y as usize * width + x as usize]
    };
    let mut cells = Vec::new();
    if spacing <= 0.0 {
        let (x0, x1, y0, y1) = grid_window(map, me.nav.position, radius);
        for y in y0..=y1 {
            let row = y as usize * width;
            for x in x0..=x1 {
                if ctx.terrain.cache.occupied[row + x as usize] {
                    continue;
                }
                let p = Point {
                    x: x as f64 + 0.5,
                    y: y as f64 + 0.5,
                };
                if me.nav.position.distance(p) <= radius {
                    cells.push(p);
                }
            }
        }
        return cells;
    }

    let mut seen: Vec<(i64, i64)> = Vec::new();
    let fine_limit = me.def.tactics.reposition_radius.min(radius);
    let mut r = 1.5_f64.min(spacing);
    while r <= radius + 1e-6 {
        let step = if r <= fine_limit {
            spacing
        } else {
            spacing * 2.0
        };
        let points = ((std::f64::consts::TAU * r) / (2.0 * step)).ceil().max(6.0) as u32;
        for k in 0..points {
            let angle = std::f64::consts::TAU * k as f64 / points as f64;
            let raw = Point {
                x: me.nav.position.x + r * angle.cos(),
                y: me.nav.position.y + r * angle.sin(),
            };
            let key = (raw.x.floor() as i64, raw.y.floor() as i64);
            let p = Point {
                x: key.0 as f64 + 0.5,
                y: key.1 as f64 + 0.5,
            };
            if seen.contains(&key) || !free(p) || me.nav.position.distance(p) > radius {
                continue;
            }
            seen.push(key);
            cells.push(p);
        }
        r += step;
    }
    cells
}

pub(crate) fn propose(ctx: &DecisionContext<'_>, scratch: &mut SearchScratch) -> Option<Decision> {
    let me = ctx.input.unit;
    if !me.withdrawing() {
        return None;
    }
    if ctx.threat.is_none() {
        return Some(Decision::hold(
            Behavior::Defending,
            None,
            me.nav.patrol_index,
        ));
    }
    propose_forced(ctx, scratch)
}

/// Evaluates withdrawal cover search unconditionally (shared by doctrine withdrawal and active
/// `UnauthorizedFallback` disobedience under ADR 0024 §4). Returns `None` when no threat is known.
pub(crate) fn propose_forced(
    ctx: &DecisionContext<'_>,
    scratch: &mut SearchScratch,
) -> Option<Decision> {
    let me = ctx.input.unit;
    let enemy = ctx.threat?;

    let tol = TUNING.score_tolerance;
    let threats = scored_threats(ctx);
    let current = safety(ctx, &threats, me.nav.position);
    if let (Some(goal), Some(old_threat)) = (me.nav.fallback_goal, me.nav.fallback_threat) {
        let safe = safety(ctx, &threats, goal);
        if old_threat.distance(enemy.position) < me.def.tactics.threat_moved_distance
            && (safe.0 > current.0 + tol
                || (safe.0 >= current.0 - tol
                    && me.nav.position.distance(goal) > TUNING.fallback_arrive_distance)
                || me.nav.position.distance(goal) <= TUNING.fallback_arrive_distance)
        {
            if me.nav.position.distance(goal) <= TUNING.fallback_arrive_distance {
                return Some(Decision::hold(
                    Behavior::Defending,
                    Some(goal),
                    me.nav.patrol_index,
                ));
            }
            return Some(Decision::move_to(
                Behavior::FallingBack,
                goal,
                Some(goal),
                me.nav.patrol_index,
                None,
            ));
        }
    }

    let radius = me.def.tactics.fallback_radius;
    let spacing = me.def.tactics.reposition_sample_spacing;
    let mut raw_targets = fallback_cells(ctx, radius, spacing);
    for &ally in ctx.input.allies {
        if me.nav.position.distance(ally) <= radius {
            raw_targets.push(ally);
        }
    }

    // Filter to genuinely safer positions before running Dijkstra so unreachable or exposed
    // cells never expand the search.
    let mut scored: Vec<(Point, f64, f64)> = Vec::new();
    for p in raw_targets {
        let (protection, enemy_distance) = safety(ctx, &threats, p);
        if protection <= current.0 + tol
            && !(protection >= current.0 - tol
                && enemy_distance > current.1 + TUNING.fallback_distance_margin)
        {
            continue;
        }
        scored.push((p, protection, enemy_distance));
    }
    if scored.is_empty() {
        return Some(Decision::hold(
            Behavior::Defending,
            None,
            me.nav.patrol_index,
        ));
    }

    let mut params = ctx.search_params();
    let pick_best = |scratch: &SearchScratch, items: &[(Point, f64, f64, bool)]| {
        let mut best: Option<FallbackCandidate> = None;
        for &(p, protection, enemy_distance, is_ally) in items {
            let Some(cost) = scratch.cost(p) else {
                continue;
            };
            let candidate = FallbackCandidate {
                point: p,
                protection,
                enemy_distance,
                cost,
                is_ally,
            };
            if best
                .as_ref()
                .is_none_or(|b| candidate.is_better_than(b, current.0))
            {
                best = Some(candidate);
            }
        }
        best
    };

    let scored_all: Vec<(Point, f64, f64, bool)> = scored
        .into_iter()
        .map(|(p, prot, dist)| (p, prot, dist, ctx.input.allies.contains(&p)))
        .collect();

    let mut best: Option<FallbackCandidate> = None;
    if spacing > 0.0 {
        params.threats = &threats;
        params.coarse_risk = true;
        let search = &crate::definitions::TUNING.search;
        let risk_budget = if params.preference == RoutePreference::Protected {
            search.fallback_protected_risk
        } else {
            1.0
        };
        let max_cost =
            (radius * search.fallback_cost_multiple) / me.def.speed.max(0.1) * risk_budget;
        let max_radius = radius + search.fallback_radius_margin_m;

        // When safer cover exists (`max_prot > current + tol`), any reachable candidate in the
        // highest protection tier wins by lowest travel cost (allies first). Stopping Dijkstra as
        // soon as the cheapest top-tier candidate is settled avoids expanding the full 40 m ring.
        let max_prot = scored_all.iter().map(|c| c.1).fold(0.0_f64, f64::max);
        if max_prot > current.0 + tol {
            let top_allies: Vec<_> = scored_all
                .iter()
                .copied()
                .filter(|c| c.3 && c.1 >= max_prot - tol)
                .collect();
            if !top_allies.is_empty() {
                let ally_pts: Vec<Point> = top_allies.iter().map(|c| c.0).collect();
                scratch.run_dijkstra_until_best_target(
                    ctx.terrain,
                    &params,
                    &ally_pts,
                    tol,
                    max_cost,
                    max_radius,
                );
                best = pick_best(scratch, &top_allies);
            }
            if best.is_none() {
                let top_cover: Vec<_> = scored_all
                    .iter()
                    .copied()
                    .filter(|c| !c.3 && c.1 >= max_prot - tol)
                    .collect();
                if !top_cover.is_empty() {
                    let cover_pts: Vec<Point> = top_cover.iter().map(|c| c.0).collect();
                    scratch.run_dijkstra_until_best_target(
                        ctx.terrain,
                        &params,
                        &cover_pts,
                        tol,
                        max_cost,
                        max_radius,
                    );
                    best = pick_best(scratch, &top_cover);
                }
            }
        }
        if best.is_none() {
            let fallback_cost = (radius * search.fallback_retry_cost_multiple)
                / me.def.speed.max(0.1)
                * risk_budget.min(search.fallback_retry_risk_cap);
            let targets: Vec<Point> = scored_all.iter().map(|c| c.0).collect();
            scratch.run_dijkstra_bounded_radius(
                ctx.terrain,
                &params,
                &targets,
                fallback_cost,
                radius + search.fallback_retry_radius_margin_m,
            );
            best = pick_best(scratch, &scored_all);
        }
    } else {
        let targets: Vec<Point> = scored_all.iter().map(|c| c.0).collect();
        scratch.run_dijkstra(ctx.terrain, &params, Some(&targets));
        best = pick_best(scratch, &scored_all);
    }

    if let Some(chosen) = best {
        let route =
            scratch.route_with_threats(ctx.terrain, chosen.point, params.threats, ctx.preference);
        return Some(Decision::move_to(
            Behavior::FallingBack,
            chosen.point,
            Some(chosen.point),
            me.nav.patrol_index,
            Some(route),
        ));
    }
    Some(Decision::hold(
        Behavior::Defending,
        None,
        me.nav.patrol_index,
    ))
}
