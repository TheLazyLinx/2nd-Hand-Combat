//! `sim-bench fire1914`: runs the `report1914` sections' variants over the seeds on worker
//! threads with the fire collector (`fire1914`) and prints, per variant, outcomes and three
//! tables: fire by weapon and aim, rounds by range to the aim point, and identification.
//!
//! Invariant: each battle runs single-threaded on its own seed and results are re-ordered by job
//! index before formatting, so the output does not depend on thread scheduling.

use crate::fire1914::{run_fire, FireStats, FireTally, RANGE_BANDS};
use crate::report1914_variants::{preset_scenario, sections, ReportTarget, Variant};
use sim_core::ShotAim;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

fn side(id: u32) -> &'static str {
    if id == 0 {
        "France"
    } else {
        "Germany"
    }
}

fn aim_label(aim: ShotAim) -> &'static str {
    match aim {
        ShotAim::Direct => "direct",
        ShotAim::OrderedArea => "area (ordered)",
        ShotAim::SuspectedArea => "area (suspected)",
    }
}

fn pct(n: u32, d: u32) -> String {
    if d == 0 {
        "–".into()
    } else {
        format!("{:.1}%", 100.0 * f64::from(n) / f64::from(d))
    }
}

fn band_label(i: usize) -> String {
    let lo = if i == 0 { 0.0 } else { RANGE_BANDS[i - 1] };
    match RANGE_BANDS.get(i) {
        Some(hi) => format!("{lo:.0}–{hi:.0} m"),
        None => format!("≥ {lo:.0} m"),
    }
}

fn run_all(
    scenario_id: &str,
    variants: &[Variant],
    seeds: &[u32],
    threads: usize,
) -> Vec<Vec<FireStats>> {
    let base = preset_scenario(scenario_id);
    let jobs: Vec<(usize, usize)> = (0..variants.len())
        .flat_map(|v| (0..seeds.len()).map(move |s| (v, s)))
        .collect();
    let (next, jobs_ref, base_ref) = (&AtomicUsize::new(0), &jobs, &base);
    let mut done: Vec<(usize, FireStats)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut finished = Vec::new();
                    while let Some(&(v, s)) = jobs_ref.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let stats = run_fire(base_ref.clone(), seeds[s], &variants[v]);
                        eprintln!(
                            "{scenario_id} / {} / seed {} done",
                            variants[v].name, seeds[s]
                        );
                        finished.push((v * seeds.len() + s, stats));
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
    let mut out: Vec<Vec<FireStats>> = (0..variants.len()).map(|_| Vec::new()).collect();
    for (k, stats) in done {
        out[k / seeds.len()].push(stats);
    }
    out
}

fn format_variant(out: &mut String, name: &str, seeds: &[u32], runs: &[FireStats]) {
    let n = runs.len() as f64;
    let _ = writeln!(out, "\n### {name}\n");
    for (seed, r) in seeds.iter().zip(runs) {
        let _ = write!(
            out,
            "- Seed {seed}: {} by {} after {:.0} s.",
            r.winner.map_or("draw", side),
            r.reason,
            r.elapsed
        );
        let s = r.support;
        if s.gun_crew > 0 {
            let _ = match s.last_gun_round_s {
                Some(t) => write!(out, " French guns last fired at {t:.0} s;"),
                None => write!(out, " French guns never fired;"),
            };
        }
        let _ = match s.first_charge_s {
            Some(t) if s.gun_crew > 0 => writeln!(
                out,
                " first French charge at {t:.0} s, {} of {} gun crew down.",
                s.crew_down_at_charge, s.gun_crew
            ),
            Some(t) => writeln!(out, " First French charge at {t:.0} s."),
            None if s.gun_crew > 0 => writeln!(out, " no French charge."),
            None => writeln!(out, " No French charge."),
        };
        for f in &r.factions {
            let _ = writeln!(
                out,
                "  - {}: {} KIA, {} WIA, {} fled, {} surrendered, {} present (including broken).",
                side(f.faction),
                f.kia,
                f.wia,
                f.fled,
                f.surrendered,
                f.survivors
            );
            for ((_, id), g) in r.groups.iter().filter(|((s, _), _)| *s == f.faction) {
                let _ = write!(out, "    - {} ({}): {} KIA, {} WIA, {} fled, {} surrendered, {} broken, {} effective ({} pinned).",
                    g.name, id.unwrap_or_default(), g.kia, g.wia, g.fled, g.surrendered, g.broken, g.effective, g.pinned);
                if !g.before_last_down.is_empty() {
                    let _ = write!(
                        out,
                        " Before last loss at tick {}: {:?}.",
                        g.last_down_tick, g.before_last_down
                    );
                }
                out.push('\n');
            }
        }
    }
    let mut fire: BTreeMap<_, FireTally> = BTreeMap::new();
    let mut range: BTreeMap<_, (u32, u32, u32)> = BTreeMap::new();
    let mut shooters: BTreeMap<u32, u32> = BTreeMap::new();
    for r in runs {
        for (k, t) in &r.by_fire {
            let a = fire.entry(*k).or_default();
            a.shots += t.shots;
            a.intended_hits += t.intended_hits;
            a.other_enemy_hits += t.other_enemy_hits;
            a.friendly_hits += t.friendly_hits;
            a.hits_on_downed += t.hits_on_downed;
            a.casualties += t.casualties;
            a.friendly_casualties += t.friendly_casualties;
        }
        for (k, b) in &r.by_range {
            let a = range.entry(*k).or_default();
            a.0 += b.shots;
            a.1 += b.enemy_hits;
            a.2 += b.intended_hits;
        }
        for (s, c) in &r.shooters {
            *shooters.entry(*s).or_default() += c;
        }
    }
    let _ = writeln!(
        out,
        "\n**Fire by weapon and aim** (totals over {} battles; MG = emplaced heavy MG). Enemy hits split into the man aimed at and another enemy; hits on men already down and friendly hits are apart. Casualties count each man once, credited to the first round that struck him on the tick he went down.\n",
        runs.len()
    );
    let _ = writeln!(out, "| Side | Weapon | Aim | Rounds | Enemy hits | On intended man | On another enemy | On men already down | Friendly hits | Enemy casualties | Friendly casualties | Enemy hits / round |");
    let _ = writeln!(
        out,
        "| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for ((s, weapon, mounted, aim), t) in &fire {
        let enemy = t.intended_hits + t.other_enemy_hits;
        let _ = writeln!(
            out,
            "| {} | {}{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            side(*s),
            if *mounted { "MG " } else { "" },
            weapon,
            aim_label(*aim),
            t.shots,
            enemy,
            t.intended_hits,
            t.other_enemy_hits,
            t.hits_on_downed,
            t.friendly_hits,
            t.casualties,
            t.friendly_casualties,
            pct(enemy, t.shots)
        );
    }
    let _ = writeln!(
        out,
        "\n**Rounds by range to the aim point** (every round, misses included).\n"
    );
    let _ = writeln!(
        out,
        "| Side | Fire | Range | Rounds | Enemy hits | On intended man | Enemy hits / round |"
    );
    let _ = writeln!(out, "| --- | --- | --- | ---: | ---: | ---: | ---: |");
    for ((s, mounted, b), (shots, hits, intended)) in &range {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {shots} | {hits} | {intended} | {} |",
            side(*s),
            if *mounted { "MG" } else { "hand weapons" },
            band_label(*b),
            pct(*hits, *shots)
        );
    }
    let _ = writeln!(
        out,
        "\n**Identification** (contacts polled every 0.5 s). *Eyes on* is the mean share of able men holding a fresh sighting of at least one enemy. *Fired on* counts distinct pairs of a soldier and an enemy firing directly at him, and how long the soldier took to sight that enemy.\n"
    );
    let _ = writeln!(out, "| Side | Men who fired (per battle) | Eyes on | Enemies sighted (pairs per battle) | Fired on (pairs) | Already sighted | Sighted later | Median delay | Never sighted |");
    let _ = writeln!(
        out,
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for s in [0u32, 1] {
        let (mut seen, mut polls, mut pairs_sighted) = (0u64, 0u64, 0u32);
        let (mut pairs, mut already, mut never) = (0u32, 0u32, 0u32);
        let mut delays: Vec<f64> = Vec::new();
        for r in runs {
            if let Some(e) = r.eyes.get(&s) {
                seen += e.0;
                polls += e.1;
            }
            pairs_sighted += r.pairs_sighted.get(&s).copied().unwrap_or(0);
            if let Some(id) = r.ident.get(&s) {
                pairs += id.pairs;
                already += id.already_identified;
                never += id.never_identified;
                delays.extend(&id.delays);
            }
        }
        delays.sort_by(f64::total_cmp);
        let median = delays
            .get(delays.len() / 2)
            .map_or("–".into(), |d| format!("{d:.1} s"));
        let _ = writeln!(
            out,
            "| {} | {:.1} | {} | {:.1} | {pairs} | {already} | {} | {median} | {never} |",
            side(s),
            f64::from(shooters.get(&s).copied().unwrap_or(0)) / n,
            if polls == 0 {
                "–".into()
            } else {
                format!("{:.1}%", 100.0 * seen as f64 / polls as f64)
            },
            f64::from(pairs_sighted) / n,
            delays.len()
        );
    }
}

/// `threads`: worker count; `None` uses every available core. `variant_filter` keeps variants
/// whose name contains it (case-insensitive).
pub fn format_fire_report(
    seeds: &[u32],
    threads: Option<usize>,
    target: ReportTarget,
    variant_filter: Option<&str>,
) -> String {
    let threads = threads.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    let filter = variant_filter.map(str::to_lowercase);
    let mut out = String::new();
    for section in sections() {
        if target != ReportTarget::All && target != section.target {
            continue;
        }
        let variants: Vec<Variant> = section
            .variants
            .into_iter()
            .filter(|v| {
                filter
                    .as_ref()
                    .is_none_or(|f| v.name.to_lowercase().contains(f))
            })
            .collect();
        if variants.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n## {} — exchange of fire\n", section.title);
        let results = run_all(section.scenario_id, &variants, seeds, threads);
        for (v, runs) in variants.iter().zip(&results) {
            format_variant(&mut out, v.name, seeds, runs);
        }
    }
    out
}
