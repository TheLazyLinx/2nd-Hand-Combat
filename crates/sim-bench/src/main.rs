//! CLI entry point for `sim-bench` (`bench`, `report`, `report1914`, `fire1914`, `range1914`, `advance1914`, and `hitchman1951` subcommands).

use sim_bench::{
    bench::{
        evaluate_budget, format_bench_table, run_benchmarks, BenchConfig, ANALYSIS_MEAN_BUDGET_MS,
    },
    doctrine_suite::{
        fingerprints_from_reports, format_markdown_report, run_standard_suite, save_fingerprints,
        DEFAULT_SEEDS,
    },
};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("bench");

    match mode {
        "bench" => {
            let quick = args.iter().any(|a| a == "--quick");
            let show_sweep_plan = args.iter().any(|a| a == "--sweep");
            let check_budgets = args.iter().any(|a| a == "--check-budgets");
            let max_secs_per_scenario = args
                .windows(2)
                .find(|w| w[0] == "--max-secs")
                .and_then(|w| w[1].parse::<u64>().ok())
                .unwrap_or(if quick { 15 } else { 40 });
            let config = BenchConfig {
                quick,
                max_secs_per_scenario,
                show_sweep_plan,
            };
            let results = run_benchmarks(&config);
            print!("{}", format_bench_table(&results, show_sweep_plan));
            let (mean, worst) = sim_bench::scale1914::analysis_timing(if quick { 3 } else { 10 });
            let analysis_pass = mean <= ANALYSIS_MEAN_BUDGET_MS;
            let analysis_status = if analysis_pass {
                "PASS"
            } else {
                "FAIL (>100 ms mean)"
            };
            println!(
                "\nMap Maker analysis, 384x256 1914 fixture: mean {mean:.1} ms, worst {worst:.1} ms [{analysis_status}]"
            );
            let failures: Vec<_> = results
                .iter()
                .filter_map(|r| match evaluate_budget(r) {
                    sim_bench::bench::BudgetStatus::Fail(reason) => {
                        Some(format!("{} ({reason})", r.name))
                    }
                    _ => None,
                })
                .collect();
            if check_budgets && (!failures.is_empty() || !analysis_pass) {
                eprintln!(
                    "Budget check failed: {} scenario miss(es){}",
                    failures.len(),
                    if analysis_pass {
                        String::new()
                    } else {
                        format!(", Map Maker analysis mean {mean:.1} ms > {ANALYSIS_MEAN_BUDGET_MS:.0} ms")
                    }
                );
                for f in failures {
                    eprintln!("  - {f}");
                }
                std::process::exit(1);
            }
        }
        "report" => {
            let seed_count = args
                .windows(2)
                .find(|w| w[0] == "--seeds")
                .and_then(|w| w[1].parse::<u32>().ok());
            let seeds: Vec<u32> = match seed_count {
                Some(n) if n > 0 => (1..=n).collect(),
                _ => DEFAULT_SEEDS.to_vec(),
            };
            let update_fp = args.iter().any(|a| a == "--update-fingerprints");
            let reports = run_standard_suite(&seeds);
            print!("{}", format_markdown_report(&reports));
            if update_fp {
                let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fingerprints.json");
                let file = fingerprints_from_reports(&reports, &seeds);
                save_fingerprints(&path, &file).expect("write fingerprints.json");
                eprintln!("Updated {}", path.display());
            }
        }
        "report1914" => {
            let (seeds, threads, target, variant) = scenario_report_args(&args);
            print!(
                "{}",
                sim_bench::report1914::format_report(&seeds, threads, target, variant)
            );
        }
        "range1914" => {
            let (seeds, threads, _, _) = scenario_report_args(&args);
            print!(
                "{}",
                sim_bench::range1914_format::format_range_report(&seeds, threads)
            );
        }
        "advance1914" => {
            let (seeds, threads, _, _) = scenario_report_args(&args);
            print!(
                "{}",
                sim_bench::advance1914::format_advance_report(&seeds, threads)
            );
        }
        "hitchman1951" => {
            let (seeds, _, _, _) = scenario_report_args(&args);
            print!("{}", sim_bench::hitchman1951::format_report(&seeds));
        }
        "fire1914" => {
            let (seeds, threads, target, variant) = scenario_report_args(&args);
            print!(
                "{}",
                sim_bench::fire1914_format::format_fire_report(&seeds, threads, target, variant)
            );
        }
        other => {
            eprintln!(
                "Unknown subcommand `{other}`. Usage:\n  sim-bench bench [--quick] [--max-secs N] [--sweep] [--check-budgets]\n  sim-bench report [--seeds N] [--update-fingerprints]\n  sim-bench report1914 [--seeds N] [--threads N] [--scenario bois-le-comte|encounter|la-ferte|chateau-bois|hamlet|all] [--variant TEXT]\n  sim-bench fire1914 (same options as report1914)\n  sim-bench range1914 [--seeds N] [--threads N]\n  sim-bench advance1914 [--seeds N] [--threads N]\n  sim-bench hitchman1951 [--seeds N]"
            );
            std::process::exit(2);
        }
    }
}

/// `report1914` / `fire1914` options: seeds 1..=N (default 10), worker threads (`--threads 1`
/// runs one battle at a time for unloaded step timings), section and variant filter.
fn scenario_report_args(
    args: &[String],
) -> (
    Vec<u32>,
    Option<usize>,
    sim_bench::report1914::ReportTarget,
    Option<&str>,
) {
    let value = |flag: &str| {
        args.windows(2)
            .find(|w| w[0] == flag)
            .map(|w| w[1].as_str())
    };
    let seed_count = value("--seeds")
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(10);
    let threads = value("--threads")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0);
    use sim_bench::report1914::ReportTarget;
    let target = match value("--scenario") {
        Some("bois-le-comte") => ReportTarget::BoisLeComte,
        Some("encounter") => ReportTarget::Encounter,
        Some("la-ferte") => ReportTarget::LaFerte,
        Some("chateau-bois") => ReportTarget::ChateauBois,
        Some("hamlet") => ReportTarget::Hamlet,
        _ => ReportTarget::All,
    };
    (
        (1..=seed_count).collect(),
        threads,
        target,
        value("--variant"),
    )
}
