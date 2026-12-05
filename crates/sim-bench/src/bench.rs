//! Native simulation benchmarks with mean/p99/worst step latency and per-stage breakdown.

use sim_core::*;
use std::collections::HashSet;
use std::time::Instant;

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
/// ADR 0016 Â§7 project-owner gate for the 80-soldier 384Ã—256 1914 fixture (accepted 29 Nov 2026).
pub const SCALE_1914_WORST_GATE_MS: f64 = 40.0;
/// ADR 0001 / ADR 0016 Â§7 Map Maker analysis budget.
pub const ANALYSIS_MEAN_BUDGET_MS: f64 = 100.0;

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

fn spawn_sides(per_side: u32, map: &ArenaMap, route_pref: RoutePreference) -> Vec<UnitPlacement> {
    let mut out = Vec::new();
    let mut id = 1;
    let w = map.width as f64;
    let h = map.height as f64;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Cover;
    doctrine.route_preference = route_pref;

    for faction in 0..2u32 {
        let mut placed = 0;
        let mut y = 1.5;
        let step_y = ((h - 2.0) / per_side as f64).max(1.0);
        while placed < per_side && y < h - 0.5 {
            let x = if faction == 0 { 2.5 } else { w - 2.5 };
            let blocked = map.obstacles.iter().any(|o| {
                x >= o.x as f64 - 0.5
                    && x <= (o.x + o.width) as f64 + 0.5
                    && y >= o.y as f64 - 0.5
                    && y <= (o.y + o.height) as f64 + 0.5
            });
            if !blocked {
                out.push(UnitPlacement {
                    id,
                    faction,
                    definition_id: "infantry".into(),
                    position: Point { x, y },
                    doctrine: doctrine.clone().into(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                });
                id += 1;
                placed += 1;
            }
            y += step_y;
        }
    }
    out
}

fn large_map(obstacles_count: usize) -> ArenaMap {
    let mut m = ArenaMap::flat(128, 128);
    let mut rng = 12345u64;
    let mut placed = HashSet::new();
    while placed.len() < obstacles_count {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let x = 6 + (rng % 116) as u32;
        let y = 1 + ((rng >> 20) % 126) as u32;
        if placed.insert((x, y)) {
            m.obstacles.push(Obstacle {
                x,
                y,
                width: 1,
                height: 1,
                height_metres: if rng.is_multiple_of(3) { 2.4 } else { 0.9 },
            });
        }
    }
    m.patrol = vec![Point { x: 40.5, y: 64.5 }, Point { x: 88.5, y: 64.5 }];
    m.obstacles
        .retain(|o| !((o.x == 40 || o.x == 88) && o.y == 64));
    m
}

fn spawn_grid(per_side: u32, map: &ArenaMap, route_pref: RoutePreference) -> Vec<UnitPlacement> {
    let mut out = Vec::with_capacity((per_side * 2) as usize);
    let mut id = 1;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Cover;
    doctrine.route_preference = route_pref;
    let rows = (map.height - 2).max(1);
    for faction in 0..2u32 {
        for idx in 0..per_side {
            let col = idx / rows;
            let row = idx % rows;
            let x = if faction == 0 {
                2.5 + col as f64
            } else {
                map.width as f64 - 2.5 - col as f64
            };
            let y = 1.5 + row as f64;
            out.push(UnitPlacement {
                id,
                faction,
                definition_id: "infantry".into(),
                position: Point { x, y },
                doctrine: doctrine.clone().into(),
                group: None,
                loadout: None,
                ..Default::default()
            });
            id += 1;
        }
    }
    out
}

fn spawn_contact_grid(
    per_side: u32,
    map: &ArenaMap,
    route_pref: RoutePreference,
) -> Vec<UnitPlacement> {
    let mut out = Vec::with_capacity((per_side * 2) as usize);
    let mut id = 1;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Balanced;
    doctrine.route_preference = route_pref;
    let rows = (map.height - 2).max(1);
    let mid = map.width as f64 / 2.0;
    for faction in 0..2u32 {
        for idx in 0..per_side {
            let col = idx / rows;
            let row = idx % rows;
            let x = if faction == 0 {
                mid - 4.5 - col as f64
            } else {
                mid + 4.5 + col as f64
            };
            let y = 1.5 + row as f64;
            out.push(UnitPlacement {
                id,
                faction,
                definition_id: "infantry".into(),
                position: Point { x, y },
                doctrine: doctrine.clone().into(),
                group: None,
                loadout: None,
                ..Default::default()
            });
            id += 1;
        }
    }
    out
}

fn spawn_company_tree(map: &ArenaMap) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    // 120 soldiers per side (240 total) in a 3-level tree:
    // Company HQ (3) -> 3 Platoon HQs (3 each = 9) -> 3 Sections/Platoon (12 each = 108).
    let mut groups = Vec::with_capacity(26);
    let mut units = Vec::with_capacity(240);
    let mut next_group_id = 1_u32;
    let mut next_unit_id = 1_u32;
    let mid_x = map.width as f64 / 2.0;
    let mid_y = map.height as f64 / 2.0;

    let mut push_unit = |faction: u32, x: f64, y: f64, group_id: u32| -> u32 {
        let id = next_unit_id;
        next_unit_id += 1;
        units.push(UnitPlacement {
            id,
            faction,
            definition_id: "infantry".into(),
            position: Point { x, y },
            doctrine: DoctrineOverrides::default(),
            group: Some(group_id),
            loadout: None,
            ..Default::default()
        });
        id
    };

    for faction in 0..2_u32 {
        let dir = if faction == 0 { -1.0 } else { 1.0 };
        let company_id = next_group_id;
        next_group_id += 1;
        let co_x = mid_x + dir * 24.5;
        let co_leader = push_unit(faction, co_x, mid_y, company_id);
        push_unit(faction, co_x, mid_y - 1.0, company_id);
        push_unit(faction, co_x, mid_y + 1.0, company_id);
        groups.push(GroupDefinition {
            id: company_id,
            name: format!("F{faction} Company"),
            faction,
            parent: None,
            leader: Some(co_leader),
            doctrine: DoctrineOverrides {
                position_preference: Some(PositionPreference::Balanced),
                route_preference: Some(RoutePreference::Fastest),
                ..DoctrineOverrides::default()
            },
            standing_plan: None,
        });

        for p_idx in 0..3_usize {
            let platoon_y = mid_y + (p_idx as f64 - 1.0) * 20.0;
            let platoon_x = mid_x + dir * 14.5;
            let platoon_id = next_group_id;
            next_group_id += 1;
            let plt_leader = push_unit(faction, platoon_x, platoon_y, platoon_id);
            push_unit(faction, platoon_x, platoon_y - 1.0, platoon_id);
            push_unit(faction, platoon_x, platoon_y + 1.0, platoon_id);
            groups.push(GroupDefinition {
                id: platoon_id,
                name: format!("F{faction} Platoon {}", p_idx + 1),
                faction,
                parent: Some(company_id),
                leader: Some(plt_leader),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            });

            for s_idx in 0..3_usize {
                let sec_center_y = platoon_y + (s_idx as f64 - 1.0) * 6.0;
                let sec_id = next_group_id;
                next_group_id += 1;
                let mut sec_leader = None;
                for m_idx in 0..12_usize {
                    let rank = m_idx / 6; // 2 ranks of 6
                    let file = m_idx % 6;
                    let x = mid_x + dir * (6.5 + rank as f64 * 1.5);
                    let y = sec_center_y + (file as f64 - 2.5) * 0.9;
                    let uid = push_unit(faction, x, y, sec_id);
                    if sec_leader.is_none() {
                        sec_leader = Some(uid);
                    }
                }
                groups.push(GroupDefinition {
                    id: sec_id,
                    name: format!("F{faction} P{} S{}", p_idx + 1, s_idx + 1),
                    faction,
                    parent: Some(platoon_id),
                    leader: sec_leader,
                    doctrine: DoctrineOverrides::default(),
                    standing_plan: None,
                });
            }
        }
    }
    (groups, units)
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

    // Sprint D Phase 16 scale gates (ADR 0016 Â§7).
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

pub fn format_bench_table(results: &[BenchResult], show_sweep_note: bool) -> String {
    let mut out = String::new();
    out.push_str(
        "| Scenario | Steps | Mean (ms) | p99 (ms) | Worst (ms) | >50ms | Result | Budget (ADR 0001: <=2.5 / <=10 / <=20 ms) |\n",
    );
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |\n");
    for r in results {
        let status = evaluate_budget(r);
        out.push_str(&format!(
            "| {} | {} | {:.3} | {:.2} | {:.2} | {} | {} | {} |\n",
            r.name,
            r.steps,
            r.mean_ms,
            r.p99_ms,
            r.worst_ms,
            r.over_50ms,
            r.result_reason,
            status.label()
        ));
    }
    let failed: Vec<&BenchResult> = results
        .iter()
        .filter(|r| evaluate_budget(r).is_fail())
        .collect();
    if !failed.is_empty() {
        out.push_str("\n### Budget misses (worst-step stage breakdown)\n\n");
        for r in failed {
            out.push_str(&format!(
                "- `{}` worst {:.2} ms at tick {} (Percept {:.2} ms, Decide {:.2} ms, Move {:.2} ms)\n",
                r.name, r.worst_ms, r.worst_tick, r.worst_percept_ms, r.worst_decide_ms, r.worst_move_ms
            ));
        }
    }
    out.push_str(
        "\n### Mean stage breakdown (ms / step; SnapJSON & SnapBin are per published snapshot)\n\n",
    );
    out.push_str(
        "| Scenario | Sust | Percept | Decide | Move | PostPerc | ItemAct | Combat | SnapJSON | SnapBin |\n",
    );
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for r in results {
        out.push_str(&format!(
            "| {} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} |\n",
            r.name,
            r.sustainment_ms,
            r.perception_ms,
            r.decisions_ms,
            r.movement_ms,
            r.post_perception_ms,
            r.item_actions_ms,
            r.combat_ms,
            r.snapshot_json_ms,
            r.snapshot_bin_ms
        ));
    }
    if show_sweep_note {
        out.push_str(
            "\nNote: 100 / 1,000 / 5,000 entity sweeps run against core engine validation (decoupled from Skirmish's 100-per-faction limit) and are reported as scale trend measurements without ADR 0001 budgets.\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(
        name: &str,
        mean_ms: f64,
        p99_ms: f64,
        worst_ms: f64,
        over_50ms: usize,
    ) -> BenchResult {
        BenchResult {
            name: name.into(),
            steps: 100,
            mean_ms,
            p99_ms,
            worst_ms,
            worst_tick: 1,
            worst_percept_ms: 0.0,
            worst_decide_ms: 0.0,
            worst_move_ms: 0.0,
            over_50ms,
            result_reason: "rout".into(),
            sustainment_ms: 0.0,
            perception_ms: 0.0,
            decisions_ms: 0.0,
            movement_ms: 0.0,
            post_perception_ms: 0.0,
            item_actions_ms: 0.0,
            combat_ms: 0.0,
            snapshot_json_ms: 0.0,
            snapshot_bin_ms: 0.0,
        }
    }

    #[test]
    fn budget_evaluator_distinguishes_pass_fail_and_accepted_exceptions() {
        assert_eq!(
            evaluate_budget(&sample("training-protected", 1.0, 5.0, 12.0, 0)),
            BudgetStatus::Pass
        );
        assert!(evaluate_budget(&sample("training-protected", 1.0, 12.0, 25.0, 0)).is_fail());
        assert!(evaluate_budget(&sample("128x128-obs1500-protected", 3.0, 8.0, 15.0, 0)).is_fail());
        assert!(matches!(
            evaluate_budget(&sample("1914-fr48-vs-de32", 4.0, 8.0, 35.0, 0)),
            BudgetStatus::AcceptedException(_)
        ));
        assert!(evaluate_budget(&sample("1914-fr48-vs-de32", 4.0, 8.0, 45.0, 0)).is_fail());
        assert!(matches!(
            evaluate_budget(&sample("sweep-1000-open128", 250.0, 320.0, 320.0, 40)),
            BudgetStatus::AcceptedException(_)
        ));
    }
}
