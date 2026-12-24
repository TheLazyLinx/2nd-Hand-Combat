//! CLI entry point for `sim-bench` (`bench`, `report`, `report1914`, `fire1914`, `conduct1914`, `range1914`, `advance1914`, and `hitchman1951` subcommands).

use sim_bench::{
    bench::{
        evaluate_budget, format_bench_table, run_benchmarks, BenchConfig, ANALYSIS_MEAN_BUDGET_MS,
    },
    cli,
    doctrine_suite::{
        fingerprints_from_reports, format_markdown_report, run_standard_suite, save_fingerprints,
        DEFAULT_SEEDS,
    },
};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("bench");

    or_exit(cli::check_arguments(
        mode,
        args.get(1..).unwrap_or_default(),
    ));

    match mode {
        "bench" => {
            let quick = args.iter().any(|a| a == "--quick");
            let show_sweep_plan = args.iter().any(|a| a == "--sweep");
            let check_budgets = args.iter().any(|a| a == "--check-budgets");
            let max_secs_per_scenario =
                or_exit(cli::positive(&args, "--max-secs")).unwrap_or(if quick { 15 } else { 40 });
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
            let seeds: Vec<u32> = match or_exit(cli::positive(&args, "--seeds")) {
                Some(n) => (1..=n).collect(),
                None => DEFAULT_SEEDS.to_vec(),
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
        "conduct1914" => {
            let seed_count = or_exit(cli::positive(&args, "--seeds"))
                .unwrap_or(sim_bench::conduct1914_format::DEFAULT_SEEDS);
            let seeds: Vec<u32> = (1..=seed_count).collect();
            print!(
                "{}",
                sim_bench::conduct1914_format::format_conduct_report(
                    &seeds,
                    or_exit(cli::positive(&args, "--threads")),
                    or_exit(cli::scenario(&args)),
                )
            );
        }
        _ => unreachable!("cli::check_arguments accepts only the subcommands above"),
    }
}

/// The value of a parsed option, or an error message and exit code 2: a mistyped command must not
/// run something else.
fn or_exit<T>(parsed: Result<T, String>) -> T {
    parsed.unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(2);
    })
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
    let seed_count = or_exit(cli::positive(args, "--seeds")).unwrap_or(10);
    (
        (1..=seed_count).collect(),
        or_exit(cli::positive(args, "--threads")),
        or_exit(cli::scenario(args)),
        or_exit(cli::value(args, "--variant")),
    )
}
