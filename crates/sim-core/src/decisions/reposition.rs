//! Tactical repositioning proposal: selects nearby cover/concealment within engagement range.
//!
//! Legacy tactics score every cell in the reposition radius against every known threat. Tactics
//! with `reposition_threat_limit` / `reposition_sample_spacing` (1914 units, ADR 0016 §7
//! amendment, options P and Q) weigh only the nearest threats and score a ring sample of cells.
//! Soldiers with low postures judge each cell in the fire posture they would take there (ADR
//! 0025), so a crest line or the lee of a low wall counts as a firing position at its real value.
//! A man whose own cover keeps him from firing takes any spot he can fire from.
//! The player's officer standing by (`stand_by.rs`) takes cover from any enemy he knows of, however
//! far beyond the reach of his pistol.

use super::{grid_window, mission, scored_threats, settled, Decision, DecisionContext};
use crate::{
    definitions::TUNING,
    map,
    morale::posture,
    navigation::SearchScratch,
    types::*,
    unit::{Body, ThreatInfo},
};

#[derive(Clone, Copy)]
struct PositionCandidate {
    point: Point,
    score: f64,
    cost: f64,
}

impl PositionCandidate {
    fn is_better_than(&self, other: &Self) -> bool {
        let tol = TUNING.score_tolerance;
        self.score < other.score - tol
            || ((self.score - other.score).abs() <= tol && self.cost < other.cost)
    }
}

/// How much less exposed (of 1.0) another spot must leave him before he gets up under the eyes of
/// the enemy to take it.
const MIN_GAIN: f64 = 0.05;

/// How long a man must have had an enemy in view and fired at nobody before he gives up a spot from
/// which he cannot hit him (provisional).
const NO_SHOT_SECONDS: f64 = 10.0;

/// He sees `enemy` over a wall between the height of his muzzle and of his eyes, could not fire at
/// him from here even were that man standing upright, and has not fired at anybody else either, all
/// that for `NO_SHOT_SECONDS`.
/// An enemy who only keeps low does not make a spot useless.
fn cannot_fire_from_here(ctx: &DecisionContext<'_>, enemy: ThreatInfo) -> bool {
    let me = ctx.input.unit;
    let lately = |tick: u32| {
        f64::from(ctx.input.tick.saturating_sub(tick)) * crate::definitions::STEP < NO_SHOT_SECONDS
    };
    let waits = lately(ctx.input.visible_enemy_since)
        || me.combat.fire_target.is_some_and(|(_, tick)| lately(tick));
    let standing = ThreatInfo {
        body: Body::upright(me.standing_def),
        ..enemy
    };
    let blocked = |enemy| firing_body(ctx, me.nav.position, enemy).is_none();
    me.standing_def.prone.is_some() && !waits && blocked(enemy) && blocked(standing)
}

/// Candidate cell centres within `radius` of `anchor`: every free cell (legacy or tiny radius),
/// or a ring sample spaced `spacing` apart radially and about `2 * spacing` along each ring (option Q).
fn candidate_cells(
    ctx: &DecisionContext<'_>,
    anchor: Point,
    radius: f64,
    spacing: f64,
) -> Vec<Point> {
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
        let (x0, x1, y0, y1) = grid_window(map, anchor, radius);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = Point {
                    x: x as f64 + 0.5,
                    y: y as f64 + 0.5,
                };
                if free(p) && anchor.distance(p) <= radius {
                    cells.push(p);
                }
            }
        }
        return cells;
    }
    let mut seen: Vec<(i64, i64)> = Vec::new();
    let rings = (radius / spacing).floor() as u32;
    for ring in 1..=rings {
        let r = ring as f64 * spacing;
        let points = ((std::f64::consts::TAU * r) / (2.0 * spacing))
            .ceil()
            .max(4.0) as u32;
        for k in 0..points {
            let angle = std::f64::consts::TAU * k as f64 / points as f64;
            let raw = Point {
                x: anchor.x + r * angle.cos(),
                y: anchor.y + r * angle.sin(),
            };
            let key = (raw.x.floor() as i64, raw.y.floor() as i64);
            let p = Point {
                x: key.0 as f64 + 0.5,
                y: key.1 as f64 + 0.5,
            };
            if seen.contains(&key) || !free(p) || anchor.distance(p) > radius {
                continue;
            }
            seen.push(key);
            cells.push(p);
        }
    }
    cells
}

/// The body `me` would fire from at `p` against `enemy` (its fitted fire posture there), or
/// `None` when it could not see and shoot `enemy` from `p`. Units without low postures keep their
/// current body, exactly as before fire postures.
fn firing_body(ctx: &DecisionContext<'_>, p: Point, enemy: ThreatInfo) -> Option<Body> {
    let me = ctx.input.unit;
    let revealed = ctx.input.visible_enemy_revealed;
    if me.standing_def.prone.is_none() {
        let body = Body::upright(me.def);
        return map::exposed_t(ctx.terrain, p, enemy.position, body, enemy.body, revealed)
            .then_some(body);
    }
    let body = posture::firing_body_at(
        ctx.terrain,
        me.doctrine.fire_posture,
        p,
        me.standing_def,
        enemy.position,
        enemy.body,
    )?
    .body(me.standing_def);
    (revealed || map::exposed_t(ctx.terrain, p, enemy.position, body, enemy.body, false))
        .then_some(body)
}

fn position_score(ctx: &DecisionContext<'_>, threats: &[ThreatInfo], p: Point, body: Body) -> f64 {
    let me = ctx.input.unit;
    let pref = me.doctrine.position_preference;
    threats
        .iter()
        .copied()
        .map(|enemy| match pref {
            PositionPreference::Cover => {
                map::shot_fraction_t(ctx.terrain, enemy.position, p, enemy.body, body)
            }
            PositionPreference::Concealment => {
                // Scale spotting cost by the observer's spotting range so concealment scoring
                // stays well-conditioned against `score_tolerance` at realistic (300 m) distances.
                let ratio = map::spotting_cost_t(ctx.terrain, enemy.position, p, enemy.body, body)
                    / enemy.body.spotting_range().max(1.0);
                1.0 / (1.0 + 4.0 * ratio)
            }
        })
        .fold(0.0_f64, f64::max)
}

/// Index of the best candidate, the first of equals.
fn best_of(candidates: &[PositionCandidate]) -> Option<usize> {
    (0..candidates.len()).reduce(|best, i| {
        if candidates[i].is_better_than(&candidates[best]) {
            i
        } else {
            best
        }
    })
}

pub(crate) fn propose(ctx: &DecisionContext<'_>, scratch: &mut SearchScratch) -> Option<Decision> {
    let me = ctx.input.unit;
    let (enemy, engagement_distance) = if ctx.input.order.is_some_and(|o| o.stands_by) {
        (ctx.threat?, f64::INFINITY)
    } else {
        (ctx.input.visible_enemy?, me.effective_engagement_distance())
    };
    if me.nav.position.distance(enemy.position) > engagement_distance {
        return None;
    }

    // A man in his pit who can fire from it stays: the scoring below knows nothing of the berm.
    if settled::in_pit(ctx) && firing_body(ctx, me.nav.position, enemy).is_some() {
        return Some(Decision::hold(
            Behavior::Engaging,
            None,
            me.nav.patrol_index,
        ));
    }

    let (anchor, radius) = match ctx.input.formation {
        Some(f) if f.formation_over_cover => (
            f.slot.unwrap_or(me.nav.position),
            crate::formations::FORMATION_OVER_COVER_RADIUS_M,
        ),
        Some(f) if f.slot.is_some() => (
            f.slot.unwrap(),
            me.def
                .tactics
                .reposition_radius
                .min(crate::formations::FORMATION_LOCAL_COVER_RADIUS_M),
        ),
        _ => (me.nav.position, me.def.tactics.reposition_radius),
    };
    let tol = TUNING.score_tolerance;
    let threats = scored_threats(ctx);
    let here = firing_body(ctx, me.nav.position, enemy).unwrap_or_else(|| me.body());
    let blind = cannot_fire_from_here(ctx, enemy);
    // Any spot he can fire from beats one he cannot.
    let current = if blind {
        f64::INFINITY
    } else {
        position_score(ctx, &threats, me.nav.position, here)
    };
    if let Some(goal) = me.nav.goal {
        if me.combat.behavior == Behavior::Advancing
            && me.nav.position.distance(goal) > TUNING.advance_arrive_distance
            && goal.distance(anchor) <= radius + 1e-9
            && goal.distance(enemy.position) <= engagement_distance
            && firing_body(ctx, goal, enemy)
                .is_some_and(|body| position_score(ctx, &threats, goal, body) <= current + tol)
        {
            return Some(Decision::move_to(
                Behavior::Advancing,
                goal,
                None,
                me.nav.patrol_index,
                None,
            ));
        }
    }

    let sample_spacing = if radius <= crate::formations::FORMATION_OVER_COVER_RADIUS_M {
        0.0
    } else {
        me.def.tactics.reposition_sample_spacing
    };
    let mut candidates = Vec::new();
    for p in candidate_cells(ctx, anchor, radius, sample_spacing) {
        if p.distance(enemy.position) > engagement_distance || !mission::near_post(ctx, p) {
            continue;
        }
        let Some(body) = firing_body(ctx, p, enemy) else {
            continue;
        };
        let score = position_score(ctx, &threats, p, body);
        if score >= current - tol.max(MIN_GAIN) {
            continue;
        }
        candidates.push((p, score));
    }

    // With no such spot near, he goes on as if he saw nobody: a man on the attack closes in.
    if candidates.is_empty() {
        if blind {
            return None;
        }
        return Some(Decision::hold(
            Behavior::Engaging,
            None,
            me.nav.patrol_index,
        ));
    }

    let targets: Vec<_> = candidates.iter().map(|(p, _)| *p).collect();
    let mut params = ctx.search_params();
    if me.def.tactics.reposition_sample_spacing > 0.0 {
        params.threats = &threats;
        params.coarse_risk = true;
        let search = &crate::definitions::TUNING.search;
        let risk_budget = if params.preference == RoutePreference::Protected {
            search.reposition_protected_risk
        } else {
            1.0
        };
        let max_cost =
            (radius * search.reposition_cost_multiple) / me.def.speed.max(0.1) * risk_budget;
        scratch.run_dijkstra_bounded_radius(
            ctx.terrain,
            &params,
            &targets,
            max_cost,
            radius + search.reposition_radius_margin_m,
        );
    } else {
        scratch.run_dijkstra(ctx.terrain, &params, Some(&targets));
    }

    let mut reachable: Vec<PositionCandidate> = candidates
        .into_iter()
        .filter_map(|(point, score)| {
            let cost = scratch.cost(point)?;
            Some(PositionCandidate { point, score, cost })
        })
        .collect();
    // The best spot whose way there does not lead him off a post he was told to hold.
    while let Some(best) = best_of(&reachable) {
        let chosen = reachable.remove(best);
        let route =
            scratch.route_with_threats(ctx.terrain, chosen.point, params.threats, ctx.preference);
        if !mission::keeps_to_post(ctx, &route) {
            continue;
        }
        return Some(Decision::move_to(
            Behavior::Advancing,
            chosen.point,
            None,
            me.nav.patrol_index,
            Some(route),
        ));
    }
    if blind {
        return None;
    }

    Some(Decision::hold(
        Behavior::Engaging,
        None,
        me.nav.patrol_index,
    ))
}

#[cfg(test)]
#[path = "reposition_tests.rs"]
mod tests;
