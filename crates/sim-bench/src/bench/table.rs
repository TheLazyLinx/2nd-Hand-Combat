//! Markdown table of benchmark results against the native budgets.

use super::*;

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
