//! Centralized simulation tuning constants (`TUNING`).

/// Wide investigation searches (A* or the bounded Dijkstra) allowed per tick, granted round-robin
/// to soldiers who were deferred. One wide search costs about 30 ms at 1914 scale.
pub(crate) const INVESTIGATION_SEARCHES_PER_TICK: u32 = 1;

/// Map cells that route searches may expand in one tick's movement before the men still without a
/// route wait for the next one (`navigation::RouteBudget`). About 10 ms of searching; provisional.
pub(crate) const ROUTE_CELLS_PER_TICK: usize = 50_000;

/// Centralized simulation tuning constants for decision cadence, tactical radii, sustainment,
/// and consumables. Keeps gameplay parameters in one place rather than scattered literals.
pub(crate) struct Tuning {
    pub decision_interval_ticks: u32,
    /// Hostiles within this distance are sight-checked every pass (ADR 0016 §7 amendment).
    pub sight_near_radius: f64,
    /// Farther hostiles are sight-checked fresh every this many ticks, staggered by observer ID.
    pub sight_far_refresh_ticks: u32,
    pub sharing_interval_ticks: u32,
    pub memory_expiry_ticks: u32,
    pub contact_report_error_per_hop: f64,
    pub max_contact_hops: u32,
    pub score_tolerance: f64,
    pub advance_arrive_distance: f64,
    pub fallback_arrive_distance: f64,
    pub fallback_distance_margin: f64,
    pub patrol_arrive_distance: f64,
    pub nutrition_drain_per_second: f64,
    pub hydration_drain_per_second: f64,
    pub shortage_threshold: f64,
    pub nutrition_shortage_penalty: f64,
    pub hydration_shortage_penalty: f64,
    pub blast_radius: f64,
    pub grenade_blast_height: f64,
    pub grenade_damage: f64,
    pub grenade_cooldown_seconds: f64,
    pub grenade_throw_dispersion_moa: f64,
    pub medical_heal: f64,
    pub need_use_threshold: f64,
    pub need_restore: f64,
    /// How long a soldier's last shot marks its target as engaged (`maxShootersPerTarget`).
    pub fire_target_memory_seconds: f64,
    pub search: DecisionSearch,
    pub orders: OrderTolerances,
}

/// Search budgets for tactical decisions: how far, and at what multiple of straight-line travel
/// time, each bounded search may go. A `*_protected_risk` value scales the budget on `Protected`
/// routes, whose risk-weighted costs run higher; `Fastest` routes use 1.0.
pub(crate) struct DecisionSearch {
    pub engage_protected_risk: f64,
    /// Shortest approach (m) an engage search budgets for.
    pub engage_min_approach_m: f64,
    /// Engage budget: this multiple of the straight-line approach time.
    pub engage_cost_multiple: f64,
    pub fallback_protected_risk: f64,
    /// Fallback budget: this multiple of the straight-line time across the fallback radius.
    pub fallback_cost_multiple: f64,
    /// How far (m) beyond the fallback radius the search may expand.
    pub fallback_radius_margin_m: f64,
    /// Retry when the first fallback search finds nothing: a tighter budget, risk cap, and margin.
    pub fallback_retry_cost_multiple: f64,
    pub fallback_retry_risk_cap: f64,
    pub fallback_retry_radius_margin_m: f64,
    pub reposition_protected_risk: f64,
    /// Reposition budget: this multiple of the straight-line time across the reposition radius.
    pub reposition_cost_multiple: f64,
    pub reposition_radius_margin_m: f64,
    /// Bounded investigation: this multiple of the straight-line time across the hold radius.
    pub investigate_hold_cost_multiple: f64,
    /// Caps on a `Protected` investigation's cost and radius (m).
    pub investigate_protected_max_cost: f64,
    pub investigate_protected_max_radius_m: f64,
    /// A contact report within this distance (m) of a spot an investigation already found
    /// unreachable does not re-arm the investigation, so repeated reports
    /// of an unreachable contact cannot start a new wide search each time.
    pub unreachable_rearm_m: f64,
}

/// Arrival tolerances and target radii (m) for order directives and formation slots.
pub(crate) struct OrderTolerances {
    pub commander_arrive_m: f64,
    pub follow_arrive_m: f64,
    /// A commander's follow target that moves farther than this prompts a fresh decision.
    pub follow_retarget_m: f64,
    pub advance_leader_arrive_m: f64,
    pub advance_member_arrive_m: f64,
    /// A holding soldier farther than this from the hold position walks back to it.
    pub hold_return_m: f64,
    /// An assault charge takes a known enemy within this distance of the target point, or of the
    /// charging soldier.
    pub charge_target_near_point_m: f64,
    pub charge_target_near_self_m: f64,
    pub charge_arrive_m: f64,
    pub rally_arrive_m: f64,
    /// How far rearward an unauthorized fallback steps when no protected position is found.
    pub rear_fallback_offset_m: f64,
    /// A formation follower farther than this from its slot moves back to it.
    pub formation_slot_tolerance_m: f64,
}

pub(crate) const TUNING: Tuning = Tuning {
    decision_interval_ticks: 10,
    // Provisional: beyond 50 m a 0.5 s sight sample (option S, was 0.25 s) is a small delay;
    // legacy spotting is 14 m.
    sight_near_radius: 50.0,
    sight_far_refresh_ticks: 10,
    sharing_interval_ticks: 10,
    memory_expiry_ticks: 200,
    contact_report_error_per_hop: 1.5,
    max_contact_hops: 8,
    score_tolerance: 0.01,
    advance_arrive_distance: 0.2,
    fallback_arrive_distance: 0.3,
    fallback_distance_margin: 0.25,
    patrol_arrive_distance: 0.4,
    // Real-time combat rates (ADR 0013 §4 resting rates × 2.5 for combat): a 30-minute battle
    // costs about 3 food and 5 water points. The old skirmish-compressed 0.5 / 1.0 per second
    // emptied a soldier within minutes and, through the ADR 0023 shortage drain, wore every
    // soldier down to the sustainment floor mid-battle.
    nutrition_drain_per_second: 0.00145,
    hydration_drain_per_second: 0.0029,
    shortage_threshold: 25.0,
    nutrition_shortage_penalty: 0.15,
    hydration_shortage_penalty: 0.25,
    blast_radius: 1.5,
    grenade_blast_height: 0.3,
    grenade_damage: 40.0,
    grenade_cooldown_seconds: 3.0,
    // Provisional throw dispersion term (50%-circle diameter in MOA), combined in quadrature with shooter marksmanship.
    grenade_throw_dispersion_moa: 360.0,
    medical_heal: 25.0,
    need_use_threshold: 50.0,
    need_restore: 40.0,
    // Provisional: about two bolt-action cycles.
    fire_target_memory_seconds: 5.0,
    search: DecisionSearch {
        engage_protected_risk: 2.5,
        engage_min_approach_m: 16.0,
        engage_cost_multiple: 2.0,
        fallback_protected_risk: 3.0,
        fallback_cost_multiple: 1.5,
        fallback_radius_margin_m: 12.0,
        fallback_retry_cost_multiple: 1.15,
        fallback_retry_risk_cap: 1.5,
        fallback_retry_radius_margin_m: 4.0,
        reposition_protected_risk: 3.0,
        reposition_cost_multiple: 2.5,
        reposition_radius_margin_m: 12.0,
        investigate_hold_cost_multiple: 3.0,
        investigate_protected_max_cost: 30.0,
        investigate_protected_max_radius_m: 28.0,
        unreachable_rearm_m: 10.0,
    },
    orders: OrderTolerances {
        commander_arrive_m: 0.6,
        follow_arrive_m: 1.2,
        follow_retarget_m: 0.75,
        advance_leader_arrive_m: 1.2,
        advance_member_arrive_m: 2.0,
        hold_return_m: 1.5,
        charge_target_near_point_m: 25.0,
        charge_target_near_self_m: 15.0,
        charge_arrive_m: 1.2,
        rally_arrive_m: 2.0,
        rear_fallback_offset_m: 12.0,
        formation_slot_tolerance_m: 0.6,
    },
};
