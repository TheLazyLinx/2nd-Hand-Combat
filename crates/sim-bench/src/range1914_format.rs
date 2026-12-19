//! `sim-bench range1914`: runs the range fixture (`range1914`) over its cases and seeds on
//! worker threads and prints one table per rifle.
//!
//! Invariant: each trial runs single-threaded on its own seed and results are re-ordered by job
//! index before formatting, so the output does not depend on thread scheduling.

use crate::range1914::{run_trial, Arm, Case, Condition, Exposure, Trial, PERIOD_SECONDS};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Every case: at 200 m each exposure under each condition; at 100 and 300 m, as checks, the
/// lone standing man in the open under each condition.
pub fn cases() -> Vec<Case> {
    let conditions = [
        Condition::Unopposed,
        Condition::Intermittent,
        Condition::SustainedWithCasualty,
    ];
    let mut out = Vec::new();
    for arm in [Arm::Lebel, Arm::Gewehr] {
        for (range_m, exposures) in [
            (100, &[Exposure::Open][..]),
            (
                200,
                &[
                    Exposure::Open,
                    Exposure::Prone,
                    Exposure::BehindWall,
                    Exposure::Line,
                    Exposure::Fleeting { seconds: 3 },
                    Exposure::Fleeting { seconds: 8 },
                    Exposure::FleetingFlank { seconds: 8 },
                ][..],
            ),
            (300, &[Exposure::Open][..]),
        ] {
            for &exposure in exposures {
                for &condition in &conditions {
                    out.push(Case {
                        arm,
                        range_m,
                        exposure,
                        condition,
                    });
                }
            }
        }
    }
    out
}

fn run_all(cases: &[Case], seeds: &[u32], threads: usize) -> Vec<Vec<Trial>> {
    let jobs: Vec<(usize, usize)> = (0..cases.len())
        .flat_map(|c| (0..seeds.len()).map(move |s| (c, s)))
        .collect();
    let (next, jobs_ref) = (&AtomicUsize::new(0), &jobs);
    let mut done: Vec<(usize, Trial)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut finished = Vec::new();
                    while let Some(&(c, s)) = jobs_ref.get(next.fetch_add(1, Ordering::Relaxed)) {
                        finished.push((c * seeds.len() + s, run_trial(cases[c], seeds[s])));
                    }
                    finished
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    done.sort_by_key(|(k, _)| *k);
    let mut out: Vec<Vec<Trial>> = (0..cases.len()).map(|_| Vec::new()).collect();
    for (k, trial) in done {
        out[k / seeds.len()].push(trial);
    }
    out
}

fn median(mut v: Vec<f64>) -> String {
    if v.is_empty() {
        return "–".into();
    }
    v.sort_by(f64::total_cmp);
    format!("{:.1}", v[v.len() / 2])
}

fn row(out: &mut String, case: &Case, trials: &[Trial]) {
    let n = trials.len() as f64;
    let rounds: u32 = trials.iter().map(|t| t.rounds).sum();
    let hits: u32 = trials.iter().map(|t| t.hits).sum();
    let other: u32 = trials.iter().map(|t| t.other_target_hits).sum();
    let minutes: f64 = trials.iter().map(|t| t.duration_s).sum::<f64>() / 60.0;
    let seen: f64 = trials.iter().map(|t| t.target_seen_s).sum();
    let seconds: f64 = trials.iter().map(|t| t.duration_s).sum();
    let ten: Vec<f64> = trials
        .iter()
        .filter(|t| t.rounds == 10)
        .filter_map(|t| t.last_shot_s)
        .collect();
    let comrade: Vec<f64> = trials.iter().filter_map(|t| t.comrade_down_s).collect();
    let _ = writeln!(
        out,
        "| {} m | {} | {} | {} | {:.1} | {} | {} | {other} | {:.2} | {} | {} | {:.0}% | {} | {:.0} | {:.1} | {} / {} | {} |",
        case.range_m,
        case.exposure.label(),
        case.condition.label(),
        trials.len(),
        f64::from(rounds) / n,
        trials.len() as u32 * 10 - rounds,
        if rounds == 0 {
            "–".into()
        } else {
            format!("{:.2}", 10.0 * f64::from(hits) / f64::from(rounds))
        },
        if minutes > 0.0 {
            f64::from(hits) / minutes
        } else {
            0.0
        },
        median(trials.iter().filter_map(|t| t.first_shot_s).collect()),
        median(ten),
        if seconds > 0.0 {
            100.0 * seen / seconds
        } else {
            0.0
        },
        trials.iter().map(|t| t.off_target).sum::<u32>(),
        f64::from(trials.iter().map(|t| t.incoming_rounds).sum::<u32>()) / n,
        f64::from(trials.iter().map(|t| t.close_rounds).sum::<u32>()) / n,
        trials.iter().map(|t| t.shooter_hits).sum::<u32>(),
        trials.iter().filter(|t| t.shooter_fled).count(),
        if comrade.is_empty() {
            "–".into()
        } else {
            format!("{} (median {} s)", comrade.len(), median(comrade))
        },
    );
}

/// `threads`: worker count; `None` uses every available core.
pub fn format_range_report(seeds: &[u32], threads: Option<usize>) -> String {
    let threads = threads.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    let cases = cases();
    let results = run_all(&cases, seeds, threads);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Range fixture: a prone rifleman's first ten aimed rounds at unarmed enemies\n\nSeeds 1–{}; each trial lasts until his tenth round, his flight, or {PERIOD_SECONDS:.0} s. The fleeting target shows himself once, so it measures a single brief opportunity; sight has no facing in this build, so the flanking one is not yet unexpected. Targets are kept unhurt and calm, so a hit does not knock one down. The rifleman is kept unhurt but not calm: *struck* counts enemy rounds that hit him, which he feels without being hurt. *Hits / 10* counts hits on any target per ten rounds actually fired; *on another* counts hits on a target other than the one aimed at; *hits / min* divides hits by the minutes the trials lasted; *unfired* is rounds short of ten across all trials. *First shot* and *tenth round* are medians in seconds from the start. *In sight* is the share of the trial time he held a fresh sighting of a target. *Off target* counts counted rounds aimed at anything but a target. Incoming fire is area fire from riflemen beyond his engagement distance; *incoming* is enemy rounds fired per trial and *within 5 m* those landing that close to him; at about 400 m a flat trajectory spreads impacts far along the line of fire.",
        seeds.len()
    );
    let mut arm = None;
    for (case, trials) in cases.iter().zip(&results) {
        if arm != Some(case.arm) {
            arm = Some(case.arm);
            let _ = writeln!(out, "\n## {}\n", case.arm.label());
            let _ = writeln!(out, "| Range | Target | Condition | Trials | Rounds fired | Unfired | Hits / 10 | On another | Hits / min | First shot | Tenth round | In sight | Off target | Incoming | Within 5 m | Rifleman struck / fled | Comrade down |");
            let _ = writeln!(out, "| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |");
        }
        row(&mut out, case, trials);
    }
    out
}
