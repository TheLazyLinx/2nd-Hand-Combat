//! `Battle`'s working memory: the buffers the pipeline stages
//! reuse from tick to tick so the hot path does not allocate, and the per-tick search
//! budgets with their round-robin cursors.
//!
//! Invariants:
//! - Every buffer is cleared or overwritten before it is read in a tick, so its contents never
//!   carry information from one tick to the next.
//! - The budgets are the exception: their cursors, and the investigation budget's waiting list,
//!   persist across ticks on purpose so refused soldiers are served in turn. They are part of
//!   every outcome. The route budget (`navigation::RouteBudget`) is kept in `search`.
//! - State that a later tick reads (`moved`, the observation lists, `SightMarks`) is battle
//!   state, not scratch, and stays on `Battle`.

use super::{decide::InvestigationBudget, step::ContactObservation};
use crate::{
    combat::CombatScratch, decisions::Decision, navigation::SearchScratch, types::*,
    unit::ThreatInfo,
};

pub(super) struct BattleScratch {
    /// Pathfinding buffers shared by decisions, routing, and movement.
    pub(super) search: SearchScratch,
    /// Threat list handed to decisions, routing, and movement for route scoring.
    pub(super) threats: Vec<ThreatInfo>,
    /// Allies found near a withdrawing soldier, with their unit index for ordering.
    pub(super) allies_found: Vec<(usize, Point)>,
    /// Those allies' positions in unit-index order, as the fallback decision reads them.
    pub(super) allies: Vec<Point>,
    /// Disobedience and compliance events of the current stage, drained at its end.
    pub(super) compliance: Vec<(usize, ComplianceEventKind)>,
    /// This tick's decisions, one per unit, applied after every soldier has decided.
    pub(super) decisions: Vec<Option<Decision>>,
    /// One soldier's sightings in the form contact memory records them.
    pub(super) contacts: Vec<ContactObservation>,
    /// The leader range calls of one group (`ranging.rs`).
    pub(super) calls: Vec<crate::ranging::Call>,
    /// The combat stage's buffers.
    pub(super) combat: CombatScratch,
    /// Protected routing searches.
    pub(super) routing: RoutingBudget,
    /// Wide investigation searches.
    pub(super) investigation: InvestigationBudget,
}

impl BattleScratch {
    pub(super) fn new(map_width: usize, map_height: usize) -> Self {
        Self {
            search: SearchScratch::new(map_width, map_height),
            threats: Vec::new(),
            allies_found: Vec::new(),
            allies: Vec::new(),
            compliance: Vec::new(),
            decisions: Vec::new(),
            contacts: Vec::new(),
            calls: Vec::new(),
            combat: Default::default(),
            routing: Default::default(),
            investigation: Default::default(),
        }
    }
}

/// The protected routing-search budget: at most `ROUTING_SEARCHES_PER_TICK` full plans a
/// tick, granted round-robin from `cursor`, which persists across ticks.
#[derive(Default)]
pub(super) struct RoutingBudget {
    /// Per unit: holds one of this tick's searches.
    pub(super) granted: Vec<bool>,
    /// Per unit: received a full routing plan (protected stage or capped fallback) this tick.
    pub(super) planned: Vec<bool>,
    /// Per unit: held in place waiting for a budgeted protected routing search.
    pub(super) awaiting: Vec<bool>,
    /// The unit index the next grant starts from.
    pub(super) cursor: usize,
    /// Protected routing planner invocations on the most recent step (for instrumentation).
    pub(super) last_step_searches: usize,
}
