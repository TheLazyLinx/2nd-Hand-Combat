//! Fire postures (ADR 0025) fitted to cover (ADR 0027): with doctrine `firePosture: auto`, a
//! soldier who has stopped to fight takes the lowest posture (prone, then kneeling, then
//! standing) from which he still sees and can shoot his primary known threat, then crouches in
//! it as far as that line stays open, so behind a wall he shows only what he needs to fire over
//! it. When the threat ducks out of sight he keeps watch on the spot from the lowest posture that
//! would see him stand up there, and never rises for losing him. He stands to move, but shifts
//! aside past a friend as low as he is; a forced `standing`, `kneeling`, or `prone` doctrine holds
//! that posture, uncrouched, whenever he is stopped. A gunner seated on an emplaced gun lays it through its
//! sights whatever his doctrine. Repositioning scores candidate cells in the fitted body he would
//! take there.
//!
//! Invariants:
//! - Reads only the unit's own perception memory and static terrain; never an unseen enemy.
//! - "Sees and can shoot" means the body's eye and muzzle rays to the target are open
//!   (`map::exposed_t` geometry) and spotting through vegetation costs no more than standing, so
//!   a lower posture is never chosen at the cost of seeing the threat less well. A crouch must
//!   also keep the muzzle on as much of the target's body as the uncrouched posture reaches
//!   (`map::shot_aim_t`), so it never costs the shot, and his line of fire clears the cover right
//!   in front of him by `MUZZLE_CLEARANCE_M`. He does not crouch so low that his rounds graze a
//!   crest farther ahead (`CREST_M`), but he does not take a higher posture for it either.
//! - A crouch never lowers the eye below the next lower posture's; the lowest posture is never
//!   crouched.
//! - Units without a prone spec only ever stand; a spec without kneeling chooses prone or
//!   standing. Pinned soldiers go prone through the morale latch, not through this module.
//! - Pure functions of unit state, terrain, and tick: no RNG.

use crate::{
    definitions::{UnitSpec, STEP},
    fit_memo::FitKey,
    map,
    morale::posture_def,
    terrain::Terrain,
    types::{Behavior, FirePosture, Point, Stance},
    unit::{Body, Unit},
};

/// Seconds between posture re-checks for a stopped soldier (staggered by unit ID).
const POSTURE_CHECK_SECONDS: f64 = 0.5;
/// Inside this range (or the doctrine's charge distance, if larger) an `auto` soldier fights
/// upright: he fires at once and stays ready for a rush instead of getting down first.
pub(crate) const POSTURE_CLOSE_RANGE_M: f64 = 25.0;
/// Room a man keeps between his line of fire and the top of the cover he crouches behind, so that a
/// round a little low clears it (provisional).
const MUZZLE_CLEARANCE_M: f64 = 0.025;
/// Cover this near is his own. Folds in the ground farther off do not decide his posture, only how
/// far he crouches in it.
const OWN_COVER_M: f64 = 5.0;
/// A crest or wall within this distance, on the near half of the line, is one his rounds may graze.
const CREST_M: f64 = 40.0;
/// Extra room over such a crest for every metre to it, about two standard deviations of a hurried
/// 1914 rifleman's aim (provisional).
const CREST_ROOM_PER_M: f64 = 0.005;
/// Halvings of the crouch search: under 1 cm on the 0.45 m between kneeling and standing eyes.
const FIT_STEPS: u32 = 6;

/// A posture and how far the soldier crouches in it (ADR 0027).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    pub stance: Stance,
    pub crouch: f64,
    /// Fitted over cover (a lower posture could not fire from here) or laying a gun: getting
    /// lower would put cover between him and his threat, so he may duck between shots.
    pub covered: bool,
}

impl Fit {
    pub(crate) const fn upright(stance: Stance) -> Self {
        Self {
            stance,
            crouch: 0.0,
            covered: false,
        }
    }

    /// The body this fit gives a soldier whose standing spec is `standing`.
    pub(crate) fn body(&self, standing: &'static UnitSpec) -> Body {
        Body {
            spec: posture_def(standing, self.stance),
            crouch: self.crouch,
        }
    }
}

/// Postures from lowest to highest that `standing` offers, with their body geometry.
pub(crate) fn postures(
    standing: &'static UnitSpec,
) -> impl Iterator<Item = (Stance, &'static UnitSpec)> {
    let prone = standing.prone;
    let low = prone.map(|p| (Stance::Prone, p.posture));
    let kneel = prone
        .and_then(|p| p.kneeling)
        .map(|k| (Stance::Kneeling, k));
    low.into_iter()
        .chain(kneel)
        .chain(std::iter::once((Stance::Standing, standing)))
}

/// The lowest posture at `at` with open eye and muzzle rays to a target at `target` that sees it
/// no worse than standing does (vegetation spotting cost), crouched as far as that still holds;
/// `None` when even standing has no open line. Detection range and concealment are left to
/// perception.
pub(crate) fn fitted_firing_body(
    terrain: Terrain<'_>,
    at: Point,
    standing: &'static UnitSpec,
    target: Point,
    target_body: Body,
) -> Option<Fit> {
    let key = FitKey {
        at,
        standing,
        target,
        body: target_body,
    };
    terrain.cache.fit_memo.recall(key, || fit(terrain, key))
}

/// `fitted_firing_body` worked out afresh. It may read only `key` and the ground (`fit_memo.rs`).
pub(crate) fn fit(terrain: Terrain<'_>, key: FitKey) -> Option<Fit> {
    let FitKey {
        at,
        standing,
        target,
        body: target_body,
    } = key;
    let mut standing_cost = None;
    let mut cost_limit = || {
        *standing_cost.get_or_insert_with(|| {
            map::spotting_cost_t(terrain, at, target, Body::upright(standing), target_body)
        }) + 1e-9
    };
    // Aim height on the target and the share of its body samples the muzzle reaches.
    let shot = |body: Body| map::shot_aim_t(terrain, at, target, body, target_body, true);
    let has_room = |body: Body| {
        shot(body).is_some_and(|(aim, _)| {
            clears_cover(terrain, at, body, target, aim, Room::OVER_OWN_COVER)
        })
    };
    let clears_crest = |body: Body| {
        shot(body).is_some_and(|(aim, _)| {
            let room = Room::over_crest(at.distance(target));
            clears_cover(terrain, at, body, target, aim, room)
        })
    };
    let mut lower: Option<&'static UnitSpec> = None;
    for (stance, def) in postures(standing) {
        let upright = Body::upright(def);
        let found = map::exposed_t(terrain, at, target, upright, target_body, true)
            && (stance == Stance::Standing
                || (map::spotting_cost_t(terrain, at, target, upright, target_body)
                    <= cost_limit()
                    && has_room(upright)));
        if !found {
            lower = Some(def);
            continue;
        }
        // The lower posture could not fire from here: crouch toward it while the line holds.
        let Some(lower) = lower else {
            return Some(Fit::upright(stance));
        };
        let max = (def.eye_height - lower.eye_height).max(0.0);
        let limit = cost_limit();
        let full_share = shot(upright).map_or(0.0, |(_, s)| s) - 1e-9;
        let sees = |body: Body| {
            shot(body).map_or(0.0, |(_, s)| s) >= full_share
                && has_room(body)
                && clears_crest(body)
                && map::spotting_cost_t(terrain, at, target, body, target_body) <= limit
        };
        let crouched = |crouch| Body { spec: def, crouch };
        let fit = |crouch| Fit {
            stance,
            crouch,
            covered: true,
        };
        if max <= 0.0 || sees(crouched(max)) {
            return Some(fit(max));
        }
        let (mut lo, mut hi) = (0.0, max);
        for _ in 0..FIT_STEPS {
            let mid = 0.5 * (lo + hi);
            if sees(crouched(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        return Some(fit(lo));
    }
    None
}

/// The stretch of a line of fire that needs room over the ground and walls below it:
/// `MUZZLE_CLEARANCE_M`, and `per_m` more for every metre from the firer.
struct Room {
    from: f64,
    to: f64,
    per_m: f64,
}

impl Room {
    const OVER_OWN_COVER: Room = Room {
        from: 0.0,
        to: OWN_COVER_M,
        per_m: 0.0,
    };

    /// Over a crest beyond his own cover, no farther than half way: what lies past that hides the
    /// target, and he cannot clear it.
    fn over_crest(distance: f64) -> Room {
        Room {
            from: OWN_COVER_M,
            to: CREST_M.min(0.5 * distance).max(OWN_COVER_M),
            per_m: CREST_ROOM_PER_M,
        }
    }
}

/// True when the line of fire from `body` at `at` to `aim` metres above the ground at `target` has
/// `room` over the ground and walls near him.
fn clears_cover(
    terrain: Terrain<'_>,
    at: Point,
    body: Body,
    target: Point,
    aim: f64,
    room: Room,
) -> bool {
    let ground = |p: Point| terrain.cache.ground_height(terrain.map, p);
    let distance = at.distance(target).max(1e-9);
    let (muzzle_z, aim_z) = (ground(at) + body.muzzle_height(), ground(target) + aim);
    // The point of the line `along` metres out, and its height above the ground less the room.
    let lowered = |along: f64| {
        let t = (along / distance).min(1.0);
        let p = map::point(at, target, t);
        let needed = MUZZLE_CLEARANCE_M + room.per_m * along;
        (p, muzzle_z + (aim_z - muzzle_z) * t - needed - ground(p))
    };
    let ((near, near_h), (far, far_h)) = (lowered(room.from), lowered(room.to));
    near_h >= 0.0 && map::visible_t(terrain, near, far, near_h, far_h)
}

/// The body `standing` would fire from at `at` under doctrine `policy`, or `None` when it has no
/// open line to `target`. `Auto` is `fitted_firing_body`; a forced posture is never crouched.
pub(crate) fn firing_body_at(
    terrain: Terrain<'_>,
    policy: FirePosture,
    at: Point,
    standing: &'static UnitSpec,
    target: Point,
    target_body: Body,
) -> Option<Fit> {
    let forced = match policy {
        FirePosture::Auto => return fitted_firing_body(terrain, at, standing, target, target_body),
        FirePosture::Standing => Stance::Standing,
        FirePosture::Kneeling => Stance::Kneeling,
        FirePosture::Prone => Stance::Prone,
    };
    let fit = Fit::upright(forced);
    map::exposed_t(terrain, at, target, fit.body(standing), target_body, true).then_some(fit)
}

/// The gun-laying body of a gunner whose gun's sights stand `sight` metres above the ground: the
/// lowest posture whose eye reaches the sight line, crouched down to it (ADR 0027 Phase 2).
pub(crate) fn gun_laying_fit(standing: &'static UnitSpec, sight: f64) -> Fit {
    postures(standing)
        .find(|(_, def)| def.eye_height >= sight)
        .map_or(Fit::upright(Stance::Standing), |(stance, def)| Fit {
            stance,
            crouch: def.eye_height - sight,
            covered: true,
        })
}

/// True while `u` has stopped with a fight to take up: not running, charging, or in close combat,
/// and holding no goal it has yet to reach. Shifting aside to shoot past a friend (ADR 0019 §4) he
/// is stopped still: he does it as low as he is.
fn stopped_to_fight(u: &Unit) -> bool {
    matches!(
        u.combat.behavior,
        Behavior::Engaging
            | Behavior::Defending
            | Behavior::Searching
            | Behavior::Advancing
            | Behavior::Pinned
    ) && !u.en_route()
}

/// Whether a threat at `at` is so near that `u` is on his feet: within `POSTURE_CLOSE_RANGE_M`, or
/// within his charge distance. A man who charges only once the enemy is down and his fire has
/// slackened stays down until then (ADR 0032 §1).
pub(crate) fn within_reach(u: &Unit, at: Point, tick: u32) -> bool {
    let distance = at.distance(u.nav.position);
    distance <= POSTURE_CLOSE_RANGE_M
        || (distance <= u.doctrine.charge_distance
            && (u.doctrine.charge_trigger == crate::types::ChargeTrigger::Distance
                || u.combat.behavior == Behavior::Charging
                || crate::decisions::fire_superiority(u, tick)))
}

/// The fitted fire posture `u` should hold this tick, given the one it is in or moving to
/// (`current`). A gunner at his gun lays it (`gun_laying_fit`) every tick. Under `auto`, stands
/// a soldier who is on his way somewhere, knows no threat, or has one
/// `within_reach`; otherwise re-fits his posture every
/// `POSTURE_CHECK_SECONDS` and keeps `current` in between.
pub(crate) fn fire_fit(u: &Unit, terrain: Terrain<'_>, tick: u32, current: Fit) -> Fit {
    const STAND: Fit = Fit::upright(Stance::Standing);
    if u.standing_def.prone.is_none() {
        return STAND;
    }
    // Within the seat radius a gunner shuffles onto the gun at its sight line, not upright.
    if let Some(sight) = u.combat.gun_sight {
        return gun_laying_fit(u.standing_def, sight);
    }
    if !stopped_to_fight(u) {
        return STAND;
    }
    match u.doctrine.fire_posture {
        FirePosture::Auto => {}
        FirePosture::Standing => return STAND,
        FirePosture::Kneeling => return Fit::upright(Stance::Kneeling),
        FirePosture::Prone => return Fit::upright(Stance::Prone),
    }
    let Some(threat) = u.perception.primary() else {
        return STAND;
    };
    if within_reach(u, threat.position, tick) {
        return STAND;
    }
    let period = (POSTURE_CHECK_SECONDS / STEP).round().max(1.0) as u32;
    if !tick.wrapping_add(u.placement.id).is_multiple_of(period) {
        return current;
    }
    fitted_firing_body(
        terrain,
        u.nav.position,
        u.standing_def,
        threat.position,
        threat.body,
    )
    // Ducked out of sight: he watches for him to show himself there again. Where no posture sees
    // even that, he gains nothing by getting up.
    .or_else(|| {
        let upright = Body::upright(u.standing_def);
        fitted_firing_body(
            terrain,
            u.nav.position,
            u.standing_def,
            threat.position,
            upright,
        )
    })
    .unwrap_or(current)
}

/// Starts a soldier whose doctrine forces `kneeling` or `prone` in that posture: he took up his
/// position before the battle opened, so he does not spend its first second getting down in view.
/// Units without a prone spec or morale keep standing; `auto` and `standing` are unchanged.
pub(crate) fn start_in_doctrine_posture(u: &mut Unit) {
    let stance = match u.doctrine.fire_posture {
        FirePosture::Prone => Stance::Prone,
        FirePosture::Kneeling => Stance::Kneeling,
        FirePosture::Auto | FirePosture::Standing => return,
    };
    let Some(prone) = u.standing_def.prone else {
        return;
    };
    let Some(m) = u.morale.as_mut() else {
        return;
    };
    m.stance = match stance {
        Stance::Kneeling if prone.kneeling.is_none() => return,
        other => other,
    };
    u.def = posture_def(u.standing_def, m.stance);
}
