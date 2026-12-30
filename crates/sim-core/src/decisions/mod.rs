//! Tactical doctrine evaluation coordinator: gathers typed proposals from per-behaviour modules
//! (`fallback`, `engage`, `reposition`, `investigate`, `patrol`) without mutating world state.
//!
//! Invariant: decisions read only immutable unit perception/memory/doctrine, faction patrol
//! direction, and terrain queries; `battle.rs` applies the returned `Decision` intention.

mod charge;
mod engage;
pub(crate) mod fallback;
mod investigate;
mod mission;
mod patrol;
mod reposition;
mod settled;
mod stand_by;

pub(crate) use charge::fire_superiority;

use crate::{
    navigation::{Route, SearchParams, SearchScratch},
    terrain::Terrain,
    types::*,
    unit::{ThreatInfo, Unit},
};

pub(crate) struct DecisionInput<'a> {
    pub unit: &'a Unit,
    pub visible_enemy: Option<ThreatInfo>,
    pub allies: &'a [Point],
    pub tick: u32,
    pub visible_enemy_revealed: bool,
    /// Tick since which he has had `visible_enemy` in view without a break.
    pub visible_enemy_since: u32,
    /// Optional 1914 squad formation / initiative directive (ADR 0018); `None` for `Loose`/ungrouped.
    pub formation: Option<crate::formations::FormationDirective>,
    /// Optional delivered Officer Mode order directive (ADR 0021 Part B); `None` outside Officer Mode.
    pub order: Option<crate::orders::OrderDirective>,
    /// Optional crew-served emplaced weapon directive (ADR 0022); `None` when not crewing a mount.
    pub mount: Option<crate::mounts::MountDirective>,
    /// Whether this soldier holds one of this tick's wide investigation searches.
    pub investigation_search_allowed: bool,
}

/// How a decision used this tick's wide investigation search budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InvestigationSearch {
    /// No wide investigation search was needed.
    #[default]
    NotNeeded,
    /// A wide search ran and spent one unit of the budget.
    Ran,
    /// A wide search was needed but not allowed; the soldier retries next tick.
    Deferred,
}

/// A gated-or-not proposal with any active disobedience it carries (ADR 0024 §4).
pub(crate) struct DecisionOutcome {
    pub decision: Decision,
    pub disobedience: Option<ComplianceEventKind>,
    /// A pinned soldier carrying out an order he settled to obey: `battle.rs` skips the morale
    /// gate's pin hold for this proposal.
    pub pin_overridden: bool,
    pub investigation: InvestigationSearch,
}

impl DecisionOutcome {
    fn gated(decision: Decision, disobedience: Option<ComplianceEventKind>) -> Self {
        Self {
            decision,
            disobedience,
            pin_overridden: false,
            investigation: InvestigationSearch::NotNeeded,
        }
    }
}

pub(crate) struct Decision {
    pub behavior: Behavior,
    pub goal: Option<Point>,
    pub fallback_goal: Option<Point>,
    pub patrol_index: usize,
    pub route: Option<Route>,
    /// Order route preference movement plans with instead of doctrine (`orders/directive.rs`).
    pub route_preference: Option<RoutePreference>,
    /// Set only when investigation found the primary contact unreachable (`InvestigateOutcome`).
    pub mark_investigated: bool,
    /// Set only when he already sees the primary contact's spot from where he stands.
    pub looked: bool,
}

impl Decision {
    pub(crate) fn hold(
        behavior: Behavior,
        fallback_goal: Option<Point>,
        patrol_index: usize,
    ) -> Self {
        Self {
            behavior,
            goal: None,
            fallback_goal,
            patrol_index,
            route: None,
            route_preference: None,
            mark_investigated: false,
            looked: false,
        }
    }

    pub(crate) fn move_to(
        behavior: Behavior,
        goal: Point,
        fallback_goal: Option<Point>,
        patrol_index: usize,
        route: Option<Route>,
    ) -> Self {
        Self {
            behavior,
            goal: Some(goal),
            fallback_goal,
            patrol_index,
            route,
            route_preference: None,
            mark_investigated: false,
            looked: false,
        }
    }
}

pub(crate) struct DecisionContext<'a> {
    pub input: &'a DecisionInput<'a>,
    pub terrain: Terrain<'a>,
    pub patrol_direction: PatrolDirection,
    pub threat: Option<ThreatInfo>,
    pub threats: &'a [ThreatInfo],
    pub preference: RoutePreference,
    pub revealed: bool,
}

impl<'a> DecisionContext<'a> {
    pub(crate) fn search_params(&self) -> SearchParams<'a> {
        SearchParams {
            start: self.input.unit.nav.position,
            unit_def: self.input.unit.def,
            threats: self.threats,
            preference: self.preference,
            revealed: self.revealed,
            coarse_risk: false,
        }
    }
}

/// The threats a position or withdrawal candidate is scored against: all known, or the nearest
/// `reposition_threat_limit` (ADR 0016 §7 Option P).
pub(super) fn scored_threats<'a>(ctx: &DecisionContext<'a>) -> std::borrow::Cow<'a, [ThreatInfo]> {
    let me = ctx.input.unit;
    let limit = me.def.tactics.reposition_threat_limit;
    if limit == 0 || ctx.threats.len() <= limit {
        return std::borrow::Cow::Borrowed(ctx.threats);
    }
    let pos = me.nav.position;
    let mut nearest = ctx.threats.to_vec();
    // Stable: ties keep memory order (by enemy ID).
    nearest.sort_by(|a, b| {
        a.position
            .distance(pos)
            .total_cmp(&b.position.distance(pos))
    });
    nearest.truncate(limit);
    std::borrow::Cow::Owned(nearest)
}

/// Clamped integer cell bounds `[x0..=x1] × [y0..=y1]` covering all cell centers within `radius`.
pub(crate) fn grid_window(map: &ArenaMap, center: Point, radius: f64) -> (u32, u32, u32, u32) {
    let x0 = (center.x - radius).floor().max(0.0) as u32;
    let x1 = (center.x + radius)
        .floor()
        .clamp(0.0, (map.width - 1) as f64) as u32;
    let y0 = (center.y - radius).floor().max(0.0) as u32;
    let y1 = (center.y + radius)
        .floor()
        .clamp(0.0, (map.height - 1) as f64) as u32;
    (x0, x1, y0, y1)
}

pub(crate) fn decide_with_compliance(
    input: &DecisionInput<'_>,
    terrain: Terrain<'_>,
    scratch: &mut SearchScratch,
    threats_buf: &mut Vec<ThreatInfo>,
    patrol_direction: PatrolDirection,
) -> DecisionOutcome {
    let me = input.unit;
    let threat = input.visible_enemy.or_else(|| {
        me.perception.primary().map(|m| ThreatInfo {
            position: m.position,
            body: m.body,
        })
    });
    me.perception.fill_threats(threats_buf);
    let fallback_threat = threat;
    let threats = if threats_buf.is_empty() {
        fallback_threat.as_slice()
    } else {
        threats_buf.as_slice()
    };
    let ctx = DecisionContext {
        input,
        terrain,
        patrol_direction,
        threat,
        threats,
        preference: me.doctrine.route_preference,
        revealed: input.tick < me.combat.revealed_until,
    };

    // Explicit FallBackRally order overrides doctrine fallback and disengages cleanly (ADR 0021 §4).
    if let Some(order) = input.order {
        if matches!(order.payload, OrderPayload::FallBackRally { .. }) {
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome::gated(decision, prop.disobedience);
            }
        }
    }
    // Direct CommanderSelf movement overrides wounded auto-fallback unless locked in melee.
    if let Some(order) = input.order {
        if order.is_commander_self && !order.stands_by && !me.melee.contact {
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome::gated(decision, prop.disobedience);
            }
        }
    }
    let stands_by = input.order.is_some_and(|o| o.stands_by);
    if !stands_by {
        if let Some(decision) = fallback::propose(&ctx, scratch) {
            return DecisionOutcome::gated(decision, None);
        }
    }
    // Soldiers in close-combat contact stand and fight unless withdrawing (ADR 0015 §3).
    if me.melee.contact {
        return DecisionOutcome::gated(
            Decision::hold(Behavior::Melee, None, me.nav.patrol_index),
            None,
        );
    }
    // Crewmen assigned to an emplaced heavy MG stay on their mount or drag it when relocating (ADR 0022).
    if let Some(md) = input.mount {
        if let Some(dest) = md.move_to {
            return DecisionOutcome::gated(
                Decision::move_to(Behavior::Advancing, dest, None, me.nav.patrol_index, None),
                None,
            );
        }
        if md.hold {
            let beh = if input.visible_enemy.is_some() {
                Behavior::Engaging
            } else {
                Behavior::Defending
            };
            return DecisionOutcome::gated(Decision::hold(beh, None, me.nav.patrol_index), None);
        }
    }
    if stands_by {
        return DecisionOutcome::gated(stand_by::decide(&ctx, scratch), None);
    }
    // Delivered squad/voice maneuver orders inject before formation/doctrine proposals and before
    // `morale::gate` in `battle.rs` (ADR 0021 §7, ADR 0024 §4). A pinned soldier who settled to
    // obey carries the order out (including formation slot tracking) past the gate's pin hold.
    let mut pin_overridden = false;
    if let Some(order) = input.order {
        if !order.is_commander_self && !matches!(order.payload, OrderPayload::FallBackRally { .. })
        {
            pin_overridden = crate::orders::order_lifts_pin(me, order, ctx.threat, terrain);
            let prop = crate::orders::propose_order_decision(&ctx, order, scratch);
            if let Some(decision) = prop.decision {
                return DecisionOutcome {
                    decision,
                    disobedience: prop.disobedience,
                    pin_overridden,
                    investigation: InvestigationSearch::NotNeeded,
                };
            }
        }
    }
    let mut investigation = InvestigationSearch::NotNeeded;
    DecisionOutcome {
        decision: decide_doctrine(&ctx, scratch, &mut investigation),
        disobedience: None,
        pin_overridden,
        investigation,
    }
}

/// Hold in place: `Engaging` with a visible enemy inside engagement distance, `Defending` with
/// a known threat, otherwise `Searching`.
fn hold_position(ctx: &DecisionContext<'_>) -> Decision {
    let me = ctx.input.unit;
    let behavior =
        if ctx.input.visible_enemy.is_some_and(|e| {
            me.nav.position.distance(e.position) <= me.effective_engagement_distance()
        }) {
            Behavior::Engaging
        } else if ctx.threat.is_some() {
            Behavior::Defending
        } else {
            Behavior::Searching
        };
    Decision::hold(behavior, None, me.nav.patrol_index)
}

/// Move to formation slot `slot`: `Advancing` with a known threat, otherwise `Searching`.
fn move_to_slot(ctx: &DecisionContext<'_>, slot: Point) -> Decision {
    let behavior = if ctx.threat.is_some() {
        Behavior::Advancing
    } else {
        Behavior::Searching
    };
    Decision::move_to(behavior, slot, None, ctx.input.unit.nav.patrol_index, None)
}

/// Doctrine proposals in priority order. `investigation` reports any use of the wide
/// investigation search budget.
fn decide_doctrine(
    ctx: &DecisionContext<'_>,
    scratch: &mut SearchScratch,
    investigation: &mut InvestigationSearch,
) -> Decision {
    let input = ctx.input;
    let me = input.unit;
    if let Some(form) = input.formation {
        // Low-initiative leaderless/out-of-voice/succession stall: hold ground, self-defence only (ADR 0018 §5).
        if form.hold_in_place {
            return hold_position(ctx);
        }
        // Low-initiative followers only initiate a charge when their leader is charging/in melee.
        if !form.wait_on_leader || form.leader_charging {
            if let Some(decision) = charge::propose(ctx) {
                return decision;
            }
        }
        // Non-Loose follower anchored to its leader's formation slot (ADR 0018 §2–§3).
        if let Some(slot) = form.slot {
            let slot_dist = me.nav.position.distance(slot);
            let out_of_place =
                slot_dist > crate::definitions::TUNING.orders.formation_slot_tolerance_m;
            let keeps_shelter = out_of_place && settled::keeps_shelter(ctx, &form, slot_dist);
            if form.leader_moving {
                if out_of_place && settled::worth_starting(me, slot_dist) {
                    return move_to_slot(ctx, slot);
                }
                return hold_position(ctx);
            }
            let stationary_tol = if form.formation_over_cover {
                crate::formations::FORMATION_OVER_COVER_RADIUS_M
            } else {
                me.def
                    .tactics
                    .reposition_radius
                    .min(crate::formations::FORMATION_LOCAL_COVER_RADIUS_M)
            };
            if slot_dist > stationary_tol && !keeps_shelter {
                return move_to_slot(ctx, slot);
            }
            if let Some(decision) = reposition::propose(ctx, scratch) {
                if mission::allows(ctx, &decision) {
                    return decision;
                }
            }
            if let Some(decision) = settled::sees_it_through(ctx, slot, stationary_tol) {
                return decision;
            }
            if out_of_place && input.visible_enemy.is_none() && !keeps_shelter {
                return move_to_slot(ctx, slot);
            }
            return hold_position(ctx);
        }
    } else if let Some(decision) = charge::propose(ctx) {
        return decision;
    }
    // Mission filter (schema v5): `patrol` accepts everything; `hold` rejects goals that leave
    // the placement radius and falls through to the next proposer.
    if let Some(decision) = engage::propose(ctx, scratch) {
        if mission::allows(ctx, &decision) {
            return decision;
        }
    }
    if let Some(decision) = reposition::propose(ctx, scratch) {
        if mission::allows(ctx, &decision) {
            return decision;
        }
    }
    if settled::watches(ctx) {
        return hold_position(ctx);
    }
    let (mut mark_investigated, mut looked) = (false, false);
    // The morale gate turns any investigation by a Pinned soldier into a Pinned hold and drops
    // `mark_investigated`, so the (costly) search is skipped: outcomes are unchanged.
    let pinned = me
        .morale
        .as_ref()
        .is_some_and(|m| m.kind() == MoraleStateKind::Pinned);
    let proposal = if pinned || settled::holds_pit(ctx) {
        investigate::InvestigateOutcome::None
    } else {
        investigate::propose(ctx, scratch, investigation)
    };
    match proposal {
        investigate::InvestigateOutcome::Decision(decision) => {
            if mission::allows(ctx, &decision) {
                return decision;
            }
        }
        investigate::InvestigateOutcome::Unreachable => mark_investigated = true,
        investigate::InvestigateOutcome::Looked => looked = true,
        investigate::InvestigateOutcome::None => {}
    }
    let mut decision = mission::hold_position(ctx).unwrap_or_else(|| patrol::propose(ctx));
    decision.mark_investigated = mark_investigated;
    decision.looked = looked;
    decision
}

#[cfg(test)]
mod acceptance_tests;
#[cfg(test)]
mod charge_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::*;
