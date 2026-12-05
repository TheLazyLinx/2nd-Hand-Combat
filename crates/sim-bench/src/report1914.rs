//! Sprint D–F 1914 scenario report: runs the built-in 1914 presets (*Bois-le-Comte*,
//! *Vaux-sur-Semois Encounter*, *La Ferté Ridge*, *Château-Bois Counterattack*) over multiple
//! seeds and the variants in `report1914_variants`, reporting outcomes (including territorial
//! `Objective` victories), casualties, time per morale state, charges, melee, heavy-MG fire and
//! captures, Plan B / Plan C activations, and native step timings. Separate from the standard doctrine suite so legacy
//! fingerprints never include them.

use sim_core::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const STEP_SECONDS: f64 = 0.05;

pub use crate::report1914_variants::{
    bois_le_comte_variants, encounter_variants, preset_scenario, sections, ReportTarget, Variant,
};

#[derive(Default)]
pub struct RunStats {
    pub reason: String,
    pub winner: Option<u32>,
    pub elapsed: f64,
    /// Per faction: (casualties, kia, wia, walking_wounded, surrendered, fled).
    pub losses: BTreeMap<u32, (u32, u32, u32, u32, u32, u32)>,
    /// Per faction and morale state: soldier-seconds.
    pub morale_seconds: BTreeMap<(u32, String), f64>,
    /// Per faction: soldiers seen charging / in melee at least once.
    pub chargers: BTreeMap<u32, usize>,
    pub in_melee: BTreeMap<u32, usize>,
    pub melee_strikes: usize,
    pub worst_step_ms: f64,
    pub mean_step_ms: f64,
    /// Mean milliseconds per step spent in each simulation phase (`Battle::step_profiled`).
    pub phase_ms: PhaseMs,
    /// Rounds fired per heavy-MG catalog definition.
    pub mg_rounds: BTreeMap<String, u32>,
    /// Heavy MGs held by a different faction at the end than at the start.
    pub mgs_changed_hands: u32,
    /// Contingency branch activations by label.
    pub contingencies: BTreeMap<String, u32>,
}

/// Mean per-step phase times in milliseconds.
#[derive(Default, Clone, Copy)]
pub struct PhaseMs {
    pub perception: f64,
    pub decisions: f64,
    pub movement: f64,
    pub combat: f64,
    pub item_actions: f64,
    /// Sustainment and battle-result checks.
    pub other: f64,
}

pub fn run(mut scenario: Scenario, seed: u32, variant: &Variant) -> RunStats {
    scenario.seed = seed;
    (variant.apply)(&mut scenario);
    let initial_mg_factions: Vec<(u32, Option<u32>)> = scenario
        .emplaced_weapons
        .iter()
        .map(|m| (m.id, m.initial_faction))
        .collect();
    let mut battle = Battle::new(scenario).expect("preset starts");
    let mut stats = RunStats::default();
    let mut charged: BTreeMap<u32, (u32, bool, bool)> = BTreeMap::new();
    let mut compact_buf: Vec<u8> = Vec::new();
    let behavior_fled = encode_behavior(&Behavior::Fled);
    let behavior_incap = encode_behavior(&Behavior::Incapacitated);
    let behavior_charging = encode_behavior(&Behavior::Charging);
    let behavior_melee = encode_behavior(&Behavior::Melee);
    let (mut total, mut steps) = (0.0, 0u32);
    while battle.result().is_none() {
        let before = battle.tick();
        let t0 = Instant::now();
        let timings = battle.step_profiled();
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        total += ms;
        let ns_ms = |ns: u64| ns as f64 / 1e6;
        stats.phase_ms.perception += ns_ms(timings.perception_ns + timings.post_perception_ns);
        stats.phase_ms.decisions += ns_ms(timings.decisions_ns);
        stats.phase_ms.movement += ns_ms(timings.movement_ns);
        stats.phase_ms.combat += ns_ms(timings.combat_ns);
        stats.phase_ms.item_actions += ns_ms(timings.item_actions_ns);
        stats.phase_ms.other += ns_ms(timings.sustainment_ns + timings.results_ns);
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
            if behavior != behavior_fled && behavior != behavior_incap {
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
    for mount in battle.snapshot().emplaced_weapons {
        *stats.mg_rounds.entry(mount.definition_id).or_default() += mount.shots_fired;
        let initial = initial_mg_factions.iter().find(|(id, _)| *id == mount.id);
        if initial.is_some_and(|&(_, f)| mount.faction.is_some() && mount.faction != f) {
            stats.mgs_changed_hands += 1;
        }
    }
    for event in battle.recent_contingencies() {
        *stats.contingencies.entry(event.label.clone()).or_default() += 1;
    }
    let result = battle.result().unwrap().clone();
    stats.reason = format!("{:?}", result.reason);
    stats.winner = result.winner;
    stats.elapsed = result.elapsed;
    for f in &result.factions {
        stats.losses.insert(
            f.faction,
            (
                f.casualties,
                f.kia,
                f.wia,
                f.walking_wounded,
                f.surrendered,
                f.fled,
            ),
        );
    }
    for (faction, c, m) in charged.values() {
        *stats.chargers.entry(*faction).or_default() += *c as usize;
        *stats.in_melee.entry(*faction).or_default() += *m as usize;
    }
    stats.mean_step_ms = total / steps.max(1) as f64;
    let per_step = 1.0 / steps.max(1) as f64;
    let p = &mut stats.phase_ms;
    for v in [
        &mut p.perception,
        &mut p.decisions,
        &mut p.movement,
        &mut p.combat,
        &mut p.item_actions,
        &mut p.other,
    ] {
        *v *= per_step;
    }
    stats
}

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
