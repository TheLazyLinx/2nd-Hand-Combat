//! CLI entry point for `sim-bench` (`bench`, `report`, `report1914`, `rifle-study`, and `mg-study`
//! subcommands).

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
            let seed_count = args
                .windows(2)
                .find(|w| w[0] == "--seeds")
                .and_then(|w| w[1].parse::<u32>().ok())
                .filter(|&n| n > 0)
                .unwrap_or(10);
            let seeds: Vec<u32> = (1..=seed_count).collect();
            // `--threads 1` runs one battle at a time for unloaded step timings.
            let threads = args
                .windows(2)
                .find(|w| w[0] == "--threads")
                .and_then(|w| w[1].parse::<usize>().ok())
                .filter(|&n| n > 0);
            let target = match args
                .windows(2)
                .find(|w| w[0] == "--scenario")
                .map(|w| w[1].as_str())
            {
                Some("bois-le-comte") => sim_bench::report1914::ReportTarget::BoisLeComte,
                Some("encounter") => sim_bench::report1914::ReportTarget::Encounter,
                Some("la-ferte") => sim_bench::report1914::ReportTarget::LaFerte,
                Some("chateau-bois") => sim_bench::report1914::ReportTarget::ChateauBois,
                _ => sim_bench::report1914::ReportTarget::All,
            };
            let variant = args
                .windows(2)
                .find(|w| w[0] == "--variant")
                .map(|w| w[1].as_str());
            print!(
                "{}",
                sim_bench::report1914::format_report(&seeds, threads, target, variant)
            );
        }
        "rifle-study" => {
            let seed_count = args
                .windows(2)
                .find(|w| w[0] == "--seeds")
                .and_then(|w| w[1].parse::<u32>().ok())
                .filter(|&n| n > 0)
                .unwrap_or(100);
            let seeds: Vec<u32> = (1..=seed_count).collect();
            let threads = args
                .windows(2)
                .find(|w| w[0] == "--threads")
                .and_then(|w| w[1].parse::<usize>().ok())
                .filter(|&n| n > 0);
            let discipline = if args.iter().any(|a| a == "--volley") {
                sim_core::FireDiscipline::Volley
            } else {
                sim_core::FireDiscipline::AtWill
            };
            print!(
                "{}",
                sim_bench::rifle_study::format_study(&seeds, threads, discipline)
            );
        }
        "mg-study" => {
            let seed_count = args
                .windows(2)
                .find(|w| w[0] == "--seeds")
                .and_then(|w| w[1].parse::<u32>().ok())
                .filter(|&n| n > 0)
                .unwrap_or(20);
            let seeds: Vec<u32> = (1..=seed_count).collect();
            let threads = args
                .windows(2)
                .find(|w| w[0] == "--threads")
                .and_then(|w| w[1].parse::<usize>().ok())
                .filter(|&n| n > 0);
            print!("{}", sim_bench::mg_study::format_study(&seeds, threads));
        }
        other => {
            eprintln!(
                "Unknown subcommand `{other}`. Usage:\n  sim-bench bench [--quick] [--max-secs N] [--sweep] [--check-budgets]\n  sim-bench report [--seeds N] [--update-fingerprints]\n  sim-bench report1914 [--seeds N] [--threads N] [--scenario bois-le-comte|encounter|la-ferte|chateau-bois|all] [--variant TEXT]\n  sim-bench rifle-study [--seeds N] [--threads N] [--volley]\n  sim-bench mg-study [--seeds N] [--threads N]"
            );
            std::process::exit(2);
        }
    }
}
