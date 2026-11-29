//! Sprint D Phase 17 scenario report: runs *Bois-le-Comte, 22 August 1914* over several seeds
//! and doctrine variants, and reports outcomes, casualties, time per morale state, charges, and
//! melee. Separate from the standard doctrine suite so legacy fingerprints never include it.

use sim_core::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

/// Snapshot sampling period (ticks) for morale-state time and behaviour counts.
const SAMPLE_TICKS: u32 = 5;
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
            name: "French protected routes",
            apply: |s| french(s).route_preference = Some(RoutePreference::Protected),
        },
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
        if battle.tick().is_multiple_of(SAMPLE_TICKS) {
            for u in battle.snapshot().units.iter().filter(|u| u.hp > 0.0) {
                if let Some(m) = &u.morale {
                    *stats
                        .morale_seconds
                        .entry((u.faction, format!("{:?}", m.state)))
                        .or_default() += SAMPLE_TICKS as f64 * STEP_SECONDS;
                }
                let e = charged.entry(u.id).or_insert((u.faction, false, false));
                e.1 |= u.behavior == Behavior::Charging;
                e.2 |= u.behavior == Behavior::Melee;
            }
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

pub fn format_report(seeds: &[u32]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "## Bois-le-Comte, 22 August 1914 ({} seeds per variant)\n",
        seeds.len()
    );
    for variant in variants() {
        let runs: Vec<RunStats> = seeds
            .iter()
            .map(|&seed| run(bois_le_comte(), seed, &variant))
            .collect();
        let n = runs.len() as f64;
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
