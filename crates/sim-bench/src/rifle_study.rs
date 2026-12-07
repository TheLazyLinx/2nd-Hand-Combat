//! Sprint E Phase 20 controlled platoon rifle study: Lebel Mle 1886 (8-round tube magazine loaded
//! one cartridge at a time) vs. Gewehr 98 (5-round stripper clip).
//!
//! Invariants:
//! - Both platoons use `de-infantry-1914` (identical conspicuity `1.0`, morale, marksmanship,
//!   doctrine, squad structure, and terrain) — only rifle, ammo, and bayonet loadouts differ.
//! - Odd and even seeds alternate west/east placement and faction IDs to eliminate directional bias.
//! - Each battle runs single-threaded on its own seed, preserving deterministic outcomes.
//!
//! The duel scenario itself is built in `rifle_study_scenario.rs`.

use sim_core::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crate::rifle_study_scenario::build_scenario;

const STEP_SECONDS: f64 = 0.05;

#[derive(Clone, Copy)]
pub struct RangeProfile {
    pub name: &'static str,
    pub distance_m: f64,
    pub low_wall_cover: bool,
}

const fn profile(name: &'static str, distance_m: f64, low_wall_cover: bool) -> RangeProfile {
    RangeProfile {
        name,
        distance_m,
        low_wall_cover,
    }
}

pub const PROFILES: &[RangeProfile] = &[
    profile("100 m open", 100.0, false),
    profile("200 m open", 200.0, false),
    profile("275 m open", 275.0, false),
    profile("200 m low-wall cover", 200.0, true),
    profile("275 m low-wall cover", 275.0, true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RifleSide {
    Lebel,
    Gewehr,
}

#[derive(Default, Clone)]
pub struct SideStats {
    pub shots_fired: u32,
    pub casualties: u32,
    pub surrendered: u32,
    pub fled: u32,
    pub steady_s: f64,
    pub shaken_s: f64,
    pub pinned_s: f64,
    pub broken_s: f64,
}

impl SideStats {
    pub fn effective_seconds(&self) -> f64 {
        self.steady_s + self.shaken_s + self.pinned_s
    }
}

#[derive(Default, Clone)]
pub struct StudyRun {
    pub winner: Option<RifleSide>,
    pub reason: String,
    pub elapsed: f64,
    pub lebel: SideStats,
    pub gewehr: SideStats,
}

pub fn run_one(profile: RangeProfile, seed: u32, discipline: FireDiscipline) -> StudyRun {
    let (scenario, lebel_faction, gewehr_faction) = build_scenario(profile, seed, discipline);
    let mut battle = Battle::new(scenario).expect("rifle-study scenario validates");
    let mut run = StudyRun::default();
    let mut compact_buf = Vec::new();
    let behavior_fled = encode_behavior(&Behavior::Fled);

    while battle.result().is_none() {
        battle.step();
        battle.write_compact_units(&mut compact_buf);
        for rec in compact_buf.as_chunks::<COMPACT_UNIT_BYTES>().0 {
            let hp = f64::from_le_bytes(
                rec[COMPACT_OFFSET_HP..COMPACT_OFFSET_HP + 8]
                    .try_into()
                    .unwrap(),
            );
            if hp <= 0.0 || rec[COMPACT_OFFSET_BEHAVIOR] == behavior_fled {
                continue;
            }
            let faction = u32::from_le_bytes(
                rec[COMPACT_OFFSET_FACTION..COMPACT_OFFSET_FACTION + 4]
                    .try_into()
                    .unwrap(),
            );
            let side = if faction == lebel_faction {
                &mut run.lebel
            } else {
                &mut run.gewehr
            };
            match MORALE_STATE_CODES.get(
                usize::from(rec[COMPACT_OFFSET_MORALE] & COMPACT_MORALE_STATE_MASK).wrapping_sub(1),
            ) {
                Some(MoraleStateKind::Steady) => side.steady_s += STEP_SECONDS,
                Some(MoraleStateKind::Shaken) => side.shaken_s += STEP_SECONDS,
                Some(MoraleStateKind::Pinned) => side.pinned_s += STEP_SECONDS,
                Some(MoraleStateKind::Broken) => side.broken_s += STEP_SECONDS,
                _ => {}
            }
        }
    }

    let snap = battle.snapshot();
    for u in &snap.units {
        let side = if u.faction == lebel_faction {
            &mut run.lebel
        } else {
            &mut run.gewehr
        };
        side.shots_fired += u.shots_fired;
    }
    let result = snap.result.expect("battle finished");
    run.reason = format!("{:?}", result.reason);
    run.elapsed = result.elapsed;
    run.winner = result.winner.map(|w| {
        if w == lebel_faction {
            RifleSide::Lebel
        } else {
            debug_assert_eq!(w, gewehr_faction);
            RifleSide::Gewehr
        }
    });
    for f in &result.factions {
        let side = if f.faction == lebel_faction {
            &mut run.lebel
        } else {
            &mut run.gewehr
        };
        side.casualties = f.casualties;
        side.surrendered = f.surrendered;
        side.fled = f.fled;
    }
    run
}

fn summarize_side(runs: &[StudyRun], pick: fn(&StudyRun) -> &SideStats) -> (f64, f64, f64, f64) {
    let n = runs.len().max(1) as f64;
    let shots_total: f64 = runs.iter().map(|r| pick(r).shots_fired as f64).sum();
    let eff_min: f64 = runs
        .iter()
        .map(|r| pick(r).effective_seconds())
        .sum::<f64>()
        / 60.0;
    let cas: f64 = runs.iter().map(|r| pick(r).casualties as f64).sum::<f64>() / n;
    let pin: f64 = runs.iter().map(|r| pick(r).pinned_s).sum::<f64>() / n;
    (shots_total / n, shots_total / eff_min.max(1e-6), cas, pin)
}

pub fn format_study(seeds: &[u32], threads: Option<usize>, discipline: FireDiscipline) -> String {
    let jobs: Vec<(usize, usize)> = (0..PROFILES.len())
        .flat_map(|p| (0..seeds.len()).map(move |s| (p, s)))
        .collect();
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
        .min(jobs.len().max(1));

    let (next, jobs_ref, started) = (AtomicUsize::new(0), &jobs, Instant::now());
    let mut done: Vec<(usize, StudyRun)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    while let Some(&(p, s)) = jobs_ref.get(next.fetch_add(1, Ordering::Relaxed)) {
                        out.push((
                            p * seeds.len() + s,
                            run_one(PROFILES[p], seeds[s], discipline),
                        ));
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("rifle-study worker"))
            .collect()
    });
    done.sort_by_key(|(k, _)| *k);
    let mut grouped: Vec<Vec<StudyRun>> = (0..PROFILES.len()).map(|_| Vec::new()).collect();
    for (k, r) in done {
        grouped[jobs[k].0].push(r);
    }

    let disc_label = match discipline {
        FireDiscipline::AtWill => "AtWill",
        FireDiscipline::Volley => "Volley",
        FireDiscipline::HoldFire => "HoldFire",
    };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "## Controlled Platoon Rifle Study ({disc_label}): Lebel Mle 1886 vs. Gewehr 98 ({} seeds per range, 24 v 24, identical conspicuity & morale)\n",
        seeds.len()
    );
    let _ = writeln!(
        out,
        "Completed {} battles on {threads} thread(s) in {:.1} s.\n",
        jobs.len(),
        started.elapsed().as_secs_f64()
    );
    let _ = writeln!(
        out,
        "| Profile | Lebel / G98 / Draw | Mean len (s) | Shots Lebel / G98 | RPM/eff Lebel / G98 | Casualties Lebel / G98 | Pinned-s Lebel / G98 | Reasons |\n| --- | --- | ---: | --- | --- | --- | --- | --- |"
    );

    for (profile, runs) in PROFILES.iter().zip(grouped.iter()) {
        let n = runs.len().max(1) as f64;
        let lw = runs
            .iter()
            .filter(|r| r.winner == Some(RifleSide::Lebel))
            .count();
        let gw = runs
            .iter()
            .filter(|r| r.winner == Some(RifleSide::Gewehr))
            .count();
        let dr = runs.iter().filter(|r| r.winner.is_none()).count();
        let len = runs.iter().map(|r| r.elapsed).sum::<f64>() / n;
        let (sl, rl, cl, pl) = summarize_side(runs, |r| &r.lebel);
        let (sg, rg, cg, pg) = summarize_side(runs, |r| &r.gewehr);
        let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
        for r in runs {
            *reasons.entry(r.reason.as_str()).or_default() += 1;
        }
        let reason_str: Vec<String> = reasons.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        let _ = writeln!(
            out,
            "| {} | {lw} / {gw} / {dr} | {len:.1} | {sl:.1} / {sg:.1} | {rl:.2} / {rg:.2} | {cl:.1} / {cg:.1} | {pl:.0} / {pg:.0} | {} |",
            profile.name,
            reason_str.join(", ")
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rifle_study_profiles_validate_and_alternate_sides_deterministically() {
        for &profile in PROFILES {
            let (odd, lf_odd, gf_odd) = build_scenario(profile, 1, FireDiscipline::AtWill);
            let (even, lf_even, gf_even) = build_scenario(profile, 2, FireDiscipline::Volley);
            assert!(validate_scenario(&odd, true).valid, "{}", profile.name);
            assert!(validate_scenario(&even, true).valid, "{}", profile.name);
            assert_eq!((lf_odd, gf_odd), (0, 1));
            assert_eq!((lf_even, gf_even), (1, 0));
            assert_eq!(odd.units.len(), 48);
        }
        let a = run_one(PROFILES[0], 7, FireDiscipline::AtWill);
        let b = run_one(PROFILES[0], 7, FireDiscipline::AtWill);
        let v = run_one(PROFILES[0], 7, FireDiscipline::Volley);
        assert_eq!(a.winner, b.winner);
        assert_eq!(a.lebel.shots_fired, b.lebel.shots_fired);
        assert_eq!(a.gewehr.shots_fired, b.gewehr.shots_fired);
        assert!(a.lebel.shots_fired > 0 && a.gewehr.shots_fired > 0);
        assert!(v.lebel.shots_fired > 0 && v.gewehr.shots_fired > 0);
    }
}
