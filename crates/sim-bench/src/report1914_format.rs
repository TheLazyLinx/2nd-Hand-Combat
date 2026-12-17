//! Sprint D–F 1914 scenario report tables: runs every variant of a report section over the seeds
//! on worker threads (`run_all`) and formats outcomes, casualties, morale time, melee, heavy-MG,
//! contingency and timing tables (`format_report`).
//!
//! Invariant: each battle runs single-threaded on its own seed; results are re-ordered by job
//! index before formatting, so the report does not depend on thread scheduling.

use crate::report1914::{run, RunStats};
use crate::report1914_charges::charge_line;
use crate::report1914_variants::{preset_scenario, sections, ReportTarget, Variant};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn faction_name(id: u32) -> &'static str {
    if id == 0 {
        "France"
    } else {
        "Germany"
    }
}

fn run_all(
    scenario_id: &str,
    variants: &[Variant],
    seeds: &[u32],
    threads: usize,
) -> Vec<Vec<RunStats>> {
    let base = preset_scenario(scenario_id);
    let jobs: Vec<(usize, usize)> = (0..variants.len())
        .flat_map(|v| (0..seeds.len()).map(move |s| (v, s)))
        .collect();
    let (next, jobs_ref, base_ref, started) = (&AtomicUsize::new(0), &jobs, &base, Instant::now());
    let mut done: Vec<(usize, RunStats)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut finished = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(v, s)) = jobs_ref.get(k) else {
                            break;
                        };
                        let t0 = Instant::now();
                        let stats = run(base_ref.clone(), seeds[s], &variants[v]);
                        eprintln!(
                            "[{:>6.0} s] {scenario_id} / {} / seed {}: {} by {} after {:.0} s ({:.1} s wall)",
                            started.elapsed().as_secs_f64(),
                            variants[v].name,
                            seeds[s],
                            stats.winner.map_or("draw", faction_name),
                            stats.reason,
                            stats.elapsed,
                            t0.elapsed().as_secs_f64()
                        );
                        finished.push((k, stats));
                    }
                    finished
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("report worker"))
            .collect()
    });
    done.sort_by_key(|(k, _)| *k);
    let mut grouped: Vec<Vec<RunStats>> = (0..variants.len()).map(|_| Vec::new()).collect();
    for (k, stats) in done {
        grouped[jobs[k].0].push(stats);
    }
    grouped
}

fn format_section(
    out: &mut String,
    title: &str,
    scenario_id: &str,
    variants: &[Variant],
    seeds: &[u32],
    threads: Option<usize>,
) {
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
        .min((variants.len() * seeds.len()).max(1));
    let _ = writeln!(
        out,
        "## {title} ({} seeds per variant)\n\nRuns on {threads} thread(s); with more than one, step timings are measured under load and read high.\n",
        seeds.len()
    );
    for (variant, runs) in variants
        .iter()
        .zip(run_all(scenario_id, variants, seeds, threads))
    {
        let n = runs.len().max(1) as f64;
        let _ = writeln!(out, "### {}\n", variant.name);
        let mut outcomes: BTreeMap<String, u32> = BTreeMap::new();
        for r in &runs {
            let who = r.winner.map_or("draw", faction_name);
            *outcomes
                .entry(format!("{who} by {}", r.reason))
                .or_default() += 1;
        }
        let summary: Vec<String> = outcomes.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        let mean = |f: &dyn Fn(&RunStats) -> f64| runs.iter().map(f).sum::<f64>() / n;
        let mut scenario = preset_scenario(scenario_id);
        (variant.apply)(&mut scenario);
        let force = |f: u32| scenario.units.iter().filter(|u| u.faction == f).count();
        let _ = writeln!(
            out,
            "- Forces {} {} vs {} {}. Outcomes: {}. Mean length {:.0} s.",
            faction_name(0),
            force(0),
            faction_name(1),
            force(1),
            summary.join(", "),
            mean(&|r| r.elapsed)
        );
        for faction in [0, 1] {
            let loss = |k: usize| {
                mean(&|r| {
                    let l = r.losses.get(&faction).copied().unwrap_or_default();
                    [l.0, l.1, l.2, l.3, l.4, l.5][k] as f64
                })
            };
            let states: Vec<String> = ["Steady", "Shaken", "Pinned", "Broken", "Surrendered"]
                .iter()
                .map(|s| {
                    let secs = mean(&|r| {
                        r.morale_seconds
                            .get(&(faction, s.to_string()))
                            .copied()
                            .unwrap_or(0.0)
                    });
                    format!("{s} {secs:.0}")
                })
                .collect();
            let _ = writeln!(
                out,
                "- {}: casualties {:.1} (KIA {:.1}, WIA {:.1}, surrendered {:.1}), walking wounded {:.1}, fled {:.1}; charged {:.1}, in melee {:.1}; soldier-seconds {}.",
                faction_name(faction),
                loss(0),
                loss(1),
                loss(2),
                loss(4),
                loss(3),
                loss(5),
                mean(&|r| *r.chargers.get(&faction).unwrap_or(&0) as f64),
                mean(&|r| *r.in_melee.get(&faction).unwrap_or(&0) as f64),
                states.join(", ")
            );
            let charge_runs: Vec<_> = runs.iter().map(|r| &r.charges).collect();
            if let Some(line) = charge_line(faction_name(faction), &charge_runs, faction) {
                let _ = writeln!(out, "{line}");
            }
        }
        let mut keys: Vec<&String> = runs.iter().flat_map(|r| r.mg_rounds.keys()).collect();
        keys.sort();
        keys.dedup();
        if !keys.is_empty() {
            let rounds: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{k} {:.0}",
                        mean(&|r| *r.mg_rounds.get(*k).unwrap_or(&0) as f64)
                    )
                })
                .collect();
            let _ = writeln!(
                out,
                "- Heavy MG rounds fired: {}; guns changed hands {:.1}.",
                rounds.join(", "),
                mean(&|r| r.mgs_changed_hands as f64)
            );
        }
        let mut labels: Vec<&String> = runs.iter().flat_map(|r| r.contingencies.keys()).collect();
        labels.sort();
        labels.dedup();
        if !labels.is_empty() {
            let fired: Vec<String> = labels
                .iter()
                .map(|k| {
                    format!(
                        "{k} {:.1}",
                        mean(&|r| *r.contingencies.get(*k).unwrap_or(&0) as f64)
                    )
                })
                .collect();
            let _ = writeln!(
                out,
                "- Contingencies activated (mean per battle): {}.",
                fired.join(", ")
            );
        }
        let _ = writeln!(
            out,
            "- Melee strikes {:.1}. Native step mean {:.2} ms, worst {:.2} ms (phase means: perception {:.2}, decisions {:.2}, movement {:.2}, combat {:.2}, item actions {:.2}, other {:.2} ms).\n",
            mean(&|r| r.melee_strikes as f64),
            mean(&|r| r.mean_step_ms),
            runs.iter().map(|r| r.worst_step_ms).fold(0.0, f64::max),
            mean(&|r| r.phase_ms.perception),
            mean(&|r| r.phase_ms.decisions),
            mean(&|r| r.phase_ms.movement),
            mean(&|r| r.phase_ms.combat),
            mean(&|r| r.phase_ms.item_actions),
            mean(&|r| r.phase_ms.other)
        );
    }
}

/// `threads`: worker count; `None` uses every available core. `variant_filter` keeps only
/// variants whose name contains it (case-insensitive), for profiling one variant.
pub fn format_report(
    seeds: &[u32],
    threads: Option<usize>,
    target: ReportTarget,
    variant_filter: Option<&str>,
) -> String {
    let keep = |variants: Vec<Variant>| -> Vec<Variant> {
        match variant_filter {
            Some(f) => {
                let f = f.to_lowercase();
                variants
                    .into_iter()
                    .filter(|v| v.name.to_lowercase().contains(&f))
                    .collect()
            }
            None => variants,
        }
    };
    let mut out = String::new();
    for section in sections() {
        if target == ReportTarget::All || target == section.target {
            format_section(
                &mut out,
                section.title,
                section.scenario_id,
                &keep(section.variants),
                seeds,
                threads,
            );
        }
    }
    out
}
