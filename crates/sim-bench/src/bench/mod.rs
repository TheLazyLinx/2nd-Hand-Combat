//! Native simulation benchmarks with mean/p99/worst step latency and per-stage breakdown.
//! `mod.rs` holds the config, budgets, results, and benchmark runs; `setup.rs` the benchmark
//! maps and unit and group spawns; `table.rs` the Markdown results table.

use sim_core::*;
use std::collections::HashSet;
use std::time::Instant;

mod setup;
mod table;
use setup::*;
pub use table::*;

#[derive(Clone, Debug)]
pub struct BenchConfig {
    pub quick: bool,
    pub max_secs_per_scenario: u64,
    pub show_sweep_plan: bool,
}

/// ADR 0001 native release proxy budgets (half of browser acceptance targets).
pub const NATIVE_MEAN_BUDGET_MS: f64 = 2.5;
pub const NATIVE_P99_BUDGET_MS: f64 = 10.0;
pub const NATIVE_WORST_BUDGET_MS: f64 = 20.0;
/// ADR 0016 §7 project-owner gate for the 80-soldier 384×256 1914 fixture (accepted 29 Nov 2026).
pub const SCALE_1914_WORST_GATE_MS: f64 = 40.0;
/// PERF-1 project-owner gate for the *Vaux* Loose Skirmish row (accepted 6 Dec 2026): one wide
/// investigation search per tick still costs about 30 ms, above the 20 ms native proxy.
pub const VAUX_LOOSE_WORST_GATE_MS: f64 = 50.0;
/// ADR 0001 / ADR 0016 §7 Map Maker analysis budget.
pub const ANALYSIS_MEAN_BUDGET_MS: f64 = 100.0;

/// Budgeted row for the *Vaux-sur-Semois* preset under the Loose Skirmish variant (PERF-1).
pub const VAUX_LOOSE_ROW: &str = "1914-vaux-loose";

/// The *Vaux-sur-Semois* preset with the report's Loose Skirmish control variant, seed 1.
fn vaux_loose_scenario() -> Scenario {
    let mut scenario = crate::report1914::preset_scenario("encounter-1914");
    let variant = crate::report1914::encounter_variants()
        .into_iter()
        .find(|v| v.name.starts_with("Loose Skirmish control"))
        .expect("the Loose Skirmish control variant exists");
    (variant.apply)(&mut scenario);
    scenario.seed = 1;
    scenario
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetStatus {
    Pass,
    AcceptedException(String),
    Fail(String),
}

impl BudgetStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Pass => "PASS".into(),
            Self::AcceptedException(note) => format!("ACCEPTED EXCEPTION ({note})"),
            Self::Fail(reason) => format!("FAIL ({reason})"),
        }
    }

    pub fn is_fail(&self) -> bool {
        matches!(self, Self::Fail(_))
    }
}

/// Evaluates a single benchmark row against ADR 0001 native proxy targets and documented
/// ADR 0016 / SCALE.md exceptions.
pub fn evaluate_budget(r: &BenchResult) -> BudgetStatus {
    if r.name.starts_with("sweep-") || r.name.starts_with("company-") {
        return BudgetStatus::AcceptedException("scale trend sweep".into());
    }
    if r.name == "1914-fr48-vs-de32" {
        if r.worst_ms <= SCALE_1914_WORST_GATE_MS && r.over_50ms == 0 {
            return BudgetStatus::AcceptedException(format!(
                "ADR 0016 <= {:.0} ms worst gate",
                SCALE_1914_WORST_GATE_MS
            ));
        }
        return BudgetStatus::Fail(format!(
            "worst {:.2}>{:.0}ms",
            r.worst_ms, SCALE_1914_WORST_GATE_MS
        ));
    }
    if r.name == VAUX_LOOSE_ROW {
        if r.worst_ms <= VAUX_LOOSE_WORST_GATE_MS && r.over_50ms == 0 {
            return BudgetStatus::AcceptedException(format!(
                "PERF-1 <= {:.0} ms worst gate",
                VAUX_LOOSE_WORST_GATE_MS
            ));
        }
        return BudgetStatus::Fail(format!(
            "worst {:.2}>{:.0}ms",
            r.worst_ms, VAUX_LOOSE_WORST_GATE_MS
        ));
    }
    let mut misses = Vec::new();
    if r.mean_ms > NATIVE_MEAN_BUDGET_MS {
        misses.push(format!(
            "mean {:.3}>{:.1}ms",
            r.mean_ms, NATIVE_MEAN_BUDGET_MS
        ));
    }
    if r.p99_ms > NATIVE_P99_BUDGET_MS {
        misses.push(format!("p99 {:.2}>{:.0}ms", r.p99_ms, NATIVE_P99_BUDGET_MS));
    }
    if r.worst_ms > NATIVE_WORST_BUDGET_MS {
        misses.push(format!(
            "worst {:.2}>{:.0}ms",
            r.worst_ms, NATIVE_WORST_BUDGET_MS
        ));
    }
    if r.over_50ms > 0 {
        misses.push(format!(">50ms={}", r.over_50ms));
    }
    if misses.is_empty() {
        BudgetStatus::Pass
    } else {
        BudgetStatus::Fail(misses.join(", "))
    }
}

#[derive(Clone, Debug)]
pub struct BenchResult {
    pub name: String,
    pub steps: usize,
    pub mean_ms: f64,
    pub p99_ms: f64,
    pub worst_ms: f64,
    pub worst_tick: usize,
    pub worst_percept_ms: f64,
    pub worst_decide_ms: f64,
    pub worst_move_ms: f64,
    pub over_50ms: usize,
    pub result_reason: String,
    pub sustainment_ms: f64,
    pub perception_ms: f64,
    pub decisions_ms: f64,
    pub movement_ms: f64,
    pub post_perception_ms: f64,
    pub item_actions_ms: f64,
    pub combat_ms: f64,
    pub snapshot_json_ms: f64,
    pub snapshot_bin_ms: f64,
}

fn run_one(
    name: &str,
    map: ArenaMap,
    units: Vec<UnitPlacement>,
    max_steps: usize,
    max_secs: u64,
) -> BenchResult {
    run_one_with_groups(name, map, vec![], units, max_steps, max_secs)
}

pub(crate) fn run_one_with_groups(
    name: &str,
    map: ArenaMap,
    groups: Vec<GroupDefinition>,
    units: Vec<UnitPlacement>,
    max_steps: usize,
    max_secs: u64,
) -> BenchResult {
    let scenario = Scenario {
        units,
        map,
        seed: 1,
        factions: default_factions(),
        groups,
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(180.0),
    };
    run_scenario(name, scenario, max_steps, max_secs)
}

/// Runs one complete scenario for at most `max_steps` steps or `max_secs` wall seconds.
pub(crate) fn run_scenario(
    name: &str,
    scenario: Scenario,
    max_steps: usize,
    max_secs: u64,
) -> BenchResult {
    let mut battle = Battle::new(scenario).expect("valid benchmark scenario");
    let mut step_ms = Vec::with_capacity(max_steps.min(3600));
    let mut sustainment_ns = 0u64;
    let mut perception_ns = 0u64;
    let mut decisions_ns = 0u64;
    let mut movement_ns = 0u64;
    let mut post_perception_ns = 0u64;
    let mut item_actions_ns = 0u64;
    let mut combat_ns = 0u64;
    let mut snapshot_json_ns = 0u64;
    let mut snapshot_bin_ns = 0u64;
    let mut snapshot_samples = 0usize;
    let mut bin_buf = Vec::new();
    let mut last_inv_version = 0u32;
    let mut worst_ns = 0u64;
    let mut worst_tick = 0usize;
    let mut worst_percept_ns = 0u64;
    let mut worst_decide_ns = 0u64;
    let mut worst_move_ns = 0u64;

    let wall_start = Instant::now();
    while !battle.is_finished()
        && step_ms.len() < max_steps
        && wall_start.elapsed().as_secs() < max_secs
    {
        let timings = battle.step_profiled();
        let total = timings.total_ns();
        if total >= worst_ns {
            worst_ns = total;
            worst_tick = step_ms.len() + 1;
            worst_percept_ns = timings.perception_ns;
            worst_decide_ns = timings.decisions_ns;
            worst_move_ns = timings.movement_ns;
        }
        sustainment_ns += timings.sustainment_ns;
        perception_ns += timings.perception_ns;
        decisions_ns += timings.decisions_ns;
        movement_ns += timings.movement_ns;
        post_perception_ns += timings.post_perception_ns;
        item_actions_ns += timings.item_actions_ns;
        combat_ns += timings.combat_ns;
        step_ms.push(total as f64 / 1e6);

        // Mirror the Worker's 10 Hz snapshot publication rate (every second 20 Hz step).
        if step_ms.len() % 2 == 0 {
            let t0 = Instant::now();
            let snap = battle.snapshot();
            let json = serde_json::to_string(&snap).expect("serialize snapshot");
            std::hint::black_box(json.len());
            snapshot_json_ns += t0.elapsed().as_nanos() as u64;

            let t1 = Instant::now();
            battle.write_compact_units(&mut bin_buf);
            if let Some((ver, inv)) = battle.unit_inventory_if_changed(1, last_inv_version) {
                last_inv_version = ver;
                let inv_json = serde_json::to_string(&inv).expect("serialize inspected inventory");
                std::hint::black_box(inv_json.len());
            }
            std::hint::black_box(bin_buf.len());
            snapshot_bin_ns += t1.elapsed().as_nanos() as u64;

            snapshot_samples += 1;
        }
    }

    let steps = step_ms.len().max(1);
    let mean_ms = step_ms.iter().sum::<f64>() / steps as f64;
    let over_50ms = step_ms.iter().filter(|&&t| t > 50.0).count();
    step_ms.sort_by(|a, b| a.total_cmp(b));
    let p99_idx = ((step_ms.len().saturating_sub(1)) as f64 * 0.99).ceil() as usize;
    let p99_ms = step_ms
        .get(p99_idx)
        .copied()
        .or_else(|| step_ms.last().copied())
        .unwrap_or(0.0);
    let worst_ms = step_ms.last().copied().unwrap_or(0.0);

    let reason = battle
        .snapshot()
        .result
        .map(|r| r.reason.as_str().to_owned())
        .unwrap_or_else(|| "unfinished".into());
    let to_mean_ms = |ns: u64, count: usize| ns as f64 / 1e6 / count.max(1) as f64;

    BenchResult {
        name: name.into(),
        steps: step_ms.len(),
        mean_ms,
        p99_ms,
        worst_ms,
        worst_tick,
        worst_percept_ms: worst_percept_ns as f64 / 1e6,
        worst_decide_ms: worst_decide_ns as f64 / 1e6,
        worst_move_ms: worst_move_ns as f64 / 1e6,
        over_50ms,
        result_reason: reason,
        sustainment_ms: to_mean_ms(sustainment_ns, steps),
        perception_ms: to_mean_ms(perception_ns, steps),
        decisions_ms: to_mean_ms(decisions_ns, steps),
        movement_ms: to_mean_ms(movement_ns, steps),
        post_perception_ms: to_mean_ms(post_perception_ns, steps),
        item_actions_ms: to_mean_ms(item_actions_ns, steps),
        combat_ms: to_mean_ms(combat_ns, steps),
        snapshot_json_ms: to_mean_ms(snapshot_json_ns, snapshot_samples),
        snapshot_bin_ms: to_mean_ms(snapshot_bin_ns, snapshot_samples),
    }
}

pub fn run_benchmarks(config: &BenchConfig) -> Vec<BenchResult> {
    let max_steps = if config.quick { 300 } else { 3600 };
    let mut results = Vec::new();

    for preset in catalog().maps {
        for pref in [RoutePreference::Fastest, RoutePreference::Protected] {
            let label = format!("{}-{pref:?}", preset.id).to_lowercase();
            let units = spawn_sides(8, &preset.map, pref);
            results.push(run_one(
                &label,
                preset.map.clone(),
                units,
                max_steps,
                config.max_secs_per_scenario,
            ));
        }
    }

    let open128 = large_map(0);
    for pref in [RoutePreference::Fastest, RoutePreference::Protected] {
        let label = format!("128x128-open-{pref:?}").to_lowercase();
        let units = spawn_sides(8, &open128, pref);
        results.push(run_one(
            &label,
            open128.clone(),
            units,
            if config.quick { 80 } else { max_steps },
            config.max_secs_per_scenario,
        ));
    }

    // Sprint D Phase 16 scale gates (ADR 0016 §7).
    let open384 = crate::scale1914::open_map();
    for pref in [RoutePreference::Fastest, RoutePreference::Protected] {
        let label = format!("384x256-open-{pref:?}").to_lowercase();
        let units = spawn_sides(8, &open384, pref);
        results.push(run_one(
            &label,
            open384.clone(),
            units,
            if config.quick { 80 } else { 600 },
            config.max_secs_per_scenario,
        ));
    }
    let (map1914, groups1914, units1914) = crate::scale1914::fixture_1914();
    results.push(run_one_with_groups(
        "1914-fr48-vs-de32",
        map1914,
        groups1914,
        units1914,
        if config.quick { 300 } else { 3600 },
        config.max_secs_per_scenario,
    ));
    // PERF-1: the player-reachable Loose Skirmish doctrine on Vaux, where squads that never see
    // the enemy investigate shared reports from about tick 600 (the wide-search budget's case).
    results.push(run_scenario(
        VAUX_LOOSE_ROW,
        vaux_loose_scenario(),
        if config.quick { 300 } else { 1200 },
        config.max_secs_per_scenario,
    ));

    if !config.quick {
        let dense128 = large_map(1500);
        for pref in [RoutePreference::Fastest, RoutePreference::Protected] {
            let label = format!("128x128-obs1500-{pref:?}").to_lowercase();
            let units = spawn_sides(8, &dense128, pref);
            results.push(run_one(
                &label,
                dense128.clone(),
                units,
                max_steps,
                config.max_secs_per_scenario,
            ));
        }
    }

    if config.show_sweep_plan {
        for total in [100u32, 1000, 5000] {
            let per_side = total / 2;
            let units = spawn_grid(per_side, &open128, RoutePreference::Fastest);
            let label = format!("sweep-{total}-open128");
            results.push(run_one(
                &label,
                open128.clone(),
                units,
                if config.quick { 10 } else { 40 },
                config.max_secs_per_scenario,
            ));
        }
        let contact_units = spawn_contact_grid(500, &open128, RoutePreference::Fastest);
        results.push(run_one(
            "sweep-1000-contact",
            open128.clone(),
            contact_units,
            if config.quick { 10 } else { 40 },
            config.max_secs_per_scenario,
        ));
        let (company_groups, company_units) = spawn_company_tree(&open128);
        results.push(run_one_with_groups(
            "company-120v120-grouped",
            open128.clone(),
            company_groups,
            company_units,
            if config.quick { 20 } else { 120 },
            config.max_secs_per_scenario,
        ));
    }

    results
}

#[cfg(test)]
mod tests;
