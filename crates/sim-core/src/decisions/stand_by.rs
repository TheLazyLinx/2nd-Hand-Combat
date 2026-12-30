//! What the player's officer does while he has no order (ADR 0021 §4, amendment of 30 December
//! 2026): he stays where he is, takes cover close by and defends himself. Doctrine never sends him
//! forward, back, on patrol or into a charge; only the player does.
//!
//! Invariant: he goes no farther from the spot he was left at than a man on the Hold mission from
//! his post (`mission::near_post`).

use super::{hold_position, mission, reposition, Decision, DecisionContext};
use crate::navigation::SearchScratch;

pub(super) fn decide(ctx: &DecisionContext<'_>, scratch: &mut SearchScratch) -> Decision {
    reposition::propose(ctx, scratch)
        .filter(|decision| decision.goal.is_some() && mission::allows(ctx, decision))
        .unwrap_or_else(|| hold_position(ctx))
}

#[cfg(test)]
#[path = "stand_by_tests.rs"]
mod tests;
