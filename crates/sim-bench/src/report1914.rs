//! Sprint D Phase 17 scenario report: runs *Bois-le-Comte, 22 August 1914* over several seeds
//! and doctrine variants, and reports outcomes, casualties, time per morale state, charges, and
//! melee. Separate from the standard doctrine suite so legacy fingerprints never include it.
//! Runs are spread across the available cores (each battle stays single-threaded and seeded, so
//! outcomes are unchanged); step timings are therefore measured under load and read high.

use sim_core::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const STEP_SECONDS: f64 = 0.05;

pub struct Variant {
    pub name: &'static str,
    pub apply: fn(&mut Scenario),
}

fn french(s: &mut Scenario) -> &mut DoctrineOverrides {
    &mut s.factions.iter_mut().find(|f| f.id == 0).unwrap().doctrine
}

pub fn variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "as authored (charge 70 m, fastest)",
            apply: |_| {},
        },
        Variant {
            name: "French charge 80 m",
            apply: |s| french(s).charge_distance = Some(80.0),
        },
        Variant {
            name: "French charge 30 m",
            apply: |s| french(s).charge_distance = Some(30.0),
        },
        Variant {
            name: "no fire spreading (both sides)",
            apply: |s| {
                for f in &mut s.factions {
                    f.doctrine.max_shooters_per_target = Some(0);
                }
            },
        },
        Variant {
            name: "no fire base (all French advance firing)",
            apply: |s| {
                french(s).fire_while_moving = Some(true);
                for g in s.groups.iter_mut().filter(|g| g.faction == 0) {
                    g.doctrine = DoctrineOverrides::default();
                }
            },
        },
        // A French `Protected` route variant is left out: on this map each soldier's first
        // protected search toward the 310 m-distant patrol point costs about 10–20 s natively
        // (29 November 2026), so one battle takes hours. Re-add it after long-ray cost is fixed.
    ]
}

pub fn bois_le_comte() -> Scenario {
    catalog()
        .scenarios
        .into_iter()
        .find(|p| p.id == "bois-le-comte-1914")
        .expect("Bois-le-Comte preset")
        .scenario
}

#[derive(Default)]
pub struct RunStats {
    pub reason: String,
    pub winner: Option<u32>,
    pub elapsed: f64,
    /// Per faction: (casualties, surrendered, fled).
    pub losses: BTreeMap<u32, (u32, u32, u32)>,
    /// Per faction and morale state: soldier-seconds.
    pub morale_seconds: BTreeMap<(u32, String), f64>,
    /// Per faction: soldiers seen charging / in melee at least once.
    pub chargers: BTreeMap<u32, usize>,
    pub in_melee: BTreeMap<u32, usize>,
    pub melee_strikes: usize,
    pub worst_step_ms: f64,
    pub mean_step_ms: f64,
}

pub fn run(mut scenario: Scenario, seed: u32, variant: &Variant) -> RunStats {
    scenario.seed = seed;
    (variant.apply)(&mut scenario);
    let mut battle = Battle::new(scenario).expect("preset starts");
    let mut stats = RunStats::default();
    let mut charged: BTreeMap<u32, (u32, bool, bool)> = BTreeMap::new();
    let mut compact_buf: Vec<u8> = Vec::new();
    let behavior_fled = encode_behavior(&Behavior::Fled);
    let behavior_charging = encode_behavior(&Behavior::Charging);
    let behavior_melee = encode_behavior(&Behavior::Melee);
    let (mut total, mut steps) = (0.0, 0u32);
    while battle.result().is_none() {
        let before = battle.tick();
        let t0 = Instant::now();
        battle.step();
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        total += ms;
        steps += 1;
        stats.worst_step_ms = stats.worst_step_ms.max(ms);
        stats.melee_strikes += battle
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
        battle.write_compact_units(&mut compact_buf);
        let count = compact_buf.len() / COMPACT_UNIT_BYTES;
        for i in 0..count {
            let rec = &compact_buf[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
            let hp = f64::from_le_bytes(rec[16..24].try_into().unwrap());
            if hp <= 0.0 {
                continue;
            }
            let id = u32::from_le_bytes(rec[24..28].try_into().unwrap());
            let faction = u32::from_le_bytes(rec[28..32].try_into().unwrap());
            let behavior = rec[68];
            if behavior != behavior_fled {
                if let Some(state_name) = match rec[71] & 0x07 {
                    1 => Some("Steady"),
                    2 => Some("Shaken"),
                    3 => Some("Pinned"),
                    4 => Some("Broken"),
                    5 => Some("Surrendered"),
                    _ => None,
                } {
                    *stats
                        .morale_seconds
                        .entry((faction, state_name.to_string()))
                        .or_default() += STEP_SECONDS;
                }
            }
            let e = charged.entry(id).or_insert((faction, false, false));
            e.1 |= behavior == behavior_charging;
            e.2 |= behavior == behavior_melee;
        }
    }
    let result = battle.result().unwrap().clone();
    stats.reason = format!("{:?}", result.reason);
    stats.winner = result.winner;
    stats.elapsed = result.elapsed;
    for f in &result.factions {
        stats
            .losses
            .insert(f.faction, (f.casualties, f.surrendered, f.fled));
    }
    for (faction, c, m) in charged.values() {
        *stats.chargers.entry(*faction).or_default() += *c as usize;
        *stats.in_melee.entry(*faction).or_default() += *m as usize;
    }
    stats.mean_step_ms = total / steps.max(1) as f64;
    stats
}

fn faction_name(id: u32) -> &'static str {
    if id == 0 {
        "France"
    } else {
        "Germany"
    }
}

/// Runs every (variant, seed) pair across `threads` workers, printing one progress line per
/// finished run to stderr. Returns the runs grouped by variant, in seed order.
fn run_all(variants: &[Variant], seeds: &[u32], threads: usize) -> Vec<Vec<RunStats>> {
    let jobs: Vec<(usize, usize)> = (0..variants.len())
        .flat_map(|v| (0..seeds.len()).map(move |s| (v, s)))
        .collect();
    let (next, jobs_ref, started) = (&AtomicUsize::new(0), &jobs, Instant::now());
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
                        let stats = run(bois_le_comte(), seeds[s], &variants[v]);
                        eprintln!(
                            "[{:>6.0} s] {} / seed {}: {} by {} after {:.0} s ({:.0} s wall)",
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
    // Jobs are numbered variant-major, so sorting by job restores variant and seed order.
    done.sort_by_key(|(k, _)| *k);
    let mut grouped: Vec<Vec<RunStats>> = (0..variants.len()).map(|_| Vec::new()).collect();
    for (k, stats) in done {
        grouped[jobs[k].0].push(stats);
    }
    grouped
}

/// `threads`: worker count; `None` uses every available core.
pub fn format_report(seeds: &[u32], threads: Option<usize>) -> String {
    let mut out = String::new();
    let variants = variants();
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
        .min((variants.len() * seeds.len()).max(1));
    let _ = writeln!(
        out,
        "## Bois-le-Comte, 22 August 1914 ({} seeds per variant)\n\nRuns on {threads} thread(s); with more than one, step timings are measured under load and read high.\n",
        seeds.len()
    );
    for (variant, runs) in variants.iter().zip(run_all(&variants, seeds, threads)) {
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
        let _ = writeln!(
            out,
            "- Outcomes: {}. Mean length {:.0} s.",
            summary.join(", "),
            mean(&|r| r.elapsed)
        );
        for faction in [0, 1] {
            let loss = |k: usize| {
                mean(&|r| {
                    let l = r.losses.get(&faction).copied().unwrap_or_default();
                    [l.0, l.1, l.2][k] as f64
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
                "- {}: casualties {:.1} (surrendered {:.1}), fled {:.1}; charged {:.1}, in melee {:.1}; soldier-seconds {}.",
                faction_name(faction),
                loss(0),
                loss(1),
                loss(2),
                mean(&|r| *r.chargers.get(&faction).unwrap_or(&0) as f64),
                mean(&|r| *r.in_melee.get(&faction).unwrap_or(&0) as f64),
                states.join(", ")
            );
        }
        let _ = writeln!(
            out,
            "- Melee strikes {:.1}. Native step mean {:.1} ms, worst {:.1} ms.\n",
            mean(&|r| r.melee_strikes as f64),
            mean(&|r| r.mean_step_ms),
            runs.iter().map(|r| r.worst_step_ms).fold(0.0, f64::max)
        );
    }
    out
}
