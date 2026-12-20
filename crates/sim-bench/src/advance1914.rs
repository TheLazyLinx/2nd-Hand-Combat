//! A controlled advance fixture, for suppression under supporting fire. A French section of eight, 250 m from six Germans
//! lying in the open, holds for 30 s and then advances 100 m. Six French rifles about 305 m from
//! the defenders, beyond their engagement distance, cover the advance with rapid fire on the
//! defenders' position: not at all, until 15 s into the advance, or throughout. The scenario data
//! is in `advance1914_scenario`.
//!
//! Each trial lasts 150 s and measures, per condition: support rounds and those landing within
//! 5 m of a defender; the defenders' rounds before and during the advance; how long they spend
//! suppressed or pinned; how soon after the last support round they fire again and their
//! suppression clears; ground the attackers gain; and losses on both sides.
//!
//! Invariant: scenario data and read-only observation; nothing here changes how a soldier
//! decides, aims or shoots.

use crate::advance1914_scenario::{attackers_start_x, defender_positions, scenario};
use crate::fire1914::unit_states;
use sim_core::*;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const FIRST_ATTACKER: u32 = 1;
pub const ATTACKERS: u32 = 8;
pub const FIRST_DEFENDER: u32 = 20;
pub const DEFENDERS: u32 = 6;
pub const FIRST_SUPPORT: u32 = 40;
pub const SUPPORTERS: u32 = 6;
pub const ADVANCE_AT_S: f64 = 30.0;
/// When early-ending support ceases fire: 15 s into the advance.
pub const SUPPORT_STOPS_AT_S: f64 = 45.0;
const PERIOD_S: f64 = 150.0;
const TICK_S: f64 = 0.05;
/// Polling interval for morale state, in ticks (0.5 s).
const POLL_TICKS: u32 = 10;
/// Suppression at or above this counts as suppressed; below `CLEAR` as cleared.
const SUPPRESSED: f64 = 20.0;
const CLEAR: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Absent,
    EndsEarly,
    Active,
}

impl Support {
    pub fn label(self) -> &'static str {
        match self {
            Support::Absent => "no support",
            Support::EndsEarly => "support stops 15 s into the advance",
            Support::Active => "support throughout",
        }
    }
}

/// Whether men can be wounded. With `NoWounds` every attacker and defender is kept unhurt but
/// feels fire, so only incoming rounds act on morale and the section's casualty shock never
/// fires; hits are still counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Live,
    NoWounds,
}

/// One trial's result.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trial {
    pub support_rounds: u32,
    /// Support rounds landing within 5 m of a defender's position.
    pub support_close: u32,
    pub defender_rounds_before: u32,
    pub defender_rounds_during: u32,
    pub attacker_rounds: u32,
    /// Rounds that struck an attacker, and a defender.
    pub attacker_hits: u32,
    pub defender_hits: u32,
    /// Defender-seconds with suppression at or above `SUPPRESSED`, and in a pinned or broken state.
    pub suppressed_s: f64,
    pub pinned_s: f64,
    pub last_support_s: Option<f64>,
    /// First defender round after the last support round.
    pub refire_s: Option<f64>,
    /// When every living defender's suppression first fell below `CLEAR` after the last support
    /// round.
    pub cleared_s: Option<f64>,
    /// Mean metres gained by attackers still up at the end, and how many reached the goal line.
    pub gained_m: f64,
    pub arrived: u32,
    pub attackers_down: u32,
    pub attackers_fled: u32,
    pub defenders_down: u32,
    /// When the battle ended before the period, and whether the defenders lost it.
    pub ended_s: Option<f64>,
    pub defenders_routed: bool,
}

fn is_attacker(id: u32) -> bool {
    (FIRST_ATTACKER..FIRST_ATTACKER + ATTACKERS).contains(&id)
}
fn is_defender(id: u32) -> bool {
    (FIRST_DEFENDER..FIRST_DEFENDER + DEFENDERS).contains(&id)
}
fn is_support(id: u32) -> bool {
    (FIRST_SUPPORT..FIRST_SUPPORT + SUPPORTERS).contains(&id)
}

pub fn run_trial(support: Support, mode: Mode, seed: u32) -> Trial {
    let mut battle = Battle::new(scenario(support, seed)).expect("advance fixture starts");
    battle.record_shots(true);
    let defenders = defender_positions();
    let codes = (
        encode_behavior(&Behavior::Incapacitated),
        encode_behavior(&Behavior::Fled),
    );
    let (mut buf, mut t) = (Vec::new(), Trial::default());
    let poll_s = f64::from(POLL_TICKS) * TICK_S;
    for _ in 0..(PERIOD_S / TICK_S) as u32 {
        if mode == Mode::NoWounds {
            for id in (FIRST_ATTACKER..FIRST_ATTACKER + ATTACKERS)
                .chain(FIRST_DEFENDER..FIRST_DEFENDER + DEFENDERS)
            {
                battle.bench_keep_unhurt(id, false);
            }
        }
        battle.step();
        let now = f64::from(battle.tick()) * TICK_S;
        for r in battle.take_shot_records() {
            t.attacker_hits += u32::from(r.hit_unit_id.is_some_and(is_attacker));
            t.defender_hits += u32::from(r.hit_unit_id.is_some_and(is_defender));
            if is_support(r.shooter_id) {
                t.support_rounds += 1;
                t.last_support_s = Some(now);
                t.refire_s = None;
                t.cleared_s = None;
                let close = defenders
                    .iter()
                    .any(|d| (r.impact.x - d.x).hypot(r.impact.y - d.y) <= 5.0);
                t.support_close += u32::from(close);
            } else if is_defender(r.shooter_id) {
                if now < ADVANCE_AT_S {
                    t.defender_rounds_before += 1;
                } else {
                    t.defender_rounds_during += 1;
                }
                if t.last_support_s.is_some() {
                    t.refire_s.get_or_insert(now);
                }
            } else if is_attacker(r.shooter_id) {
                t.attacker_rounds += 1;
            }
        }
        // A finished battle no longer advances its tick: stop here.
        if let Some(r) = battle.result() {
            t.ended_s = Some(now);
            t.defenders_routed = r.winner == Some(0);
            break;
        }
        if !battle.tick().is_multiple_of(POLL_TICKS) {
            continue;
        }
        let snap = battle.snapshot();
        let mut all_clear = true;
        for u in snap.units.iter().filter(|u| is_defender(u.id)) {
            let Some(m) = &u.morale else { continue };
            if u.hp.is_some_and(|hp| hp <= 0.0) {
                continue;
            }
            t.suppressed_s += if m.suppression >= SUPPRESSED {
                poll_s
            } else {
                0.0
            };
            let pinned = matches!(m.state, MoraleStateKind::Pinned | MoraleStateKind::Broken);
            t.pinned_s += if pinned { poll_s } else { 0.0 };
            all_clear &= m.suppression < CLEAR;
        }
        if all_clear && t.last_support_s.is_some() {
            t.cleared_s.get_or_insert(now);
        }
    }
    let states = unit_states(&battle, &mut buf, codes);
    let snap = battle.snapshot();
    let start_x = attackers_start_x();
    let mut up = 0u32;
    for u in snap.units.iter().filter(|u| is_attacker(u.id)) {
        let (_, down, fled) = states.get(&u.id).copied().unwrap_or_default();
        t.attackers_down += u32::from(down);
        t.attackers_fled += u32::from(fled);
        if !down && !fled {
            up += 1;
            let gained = u.position.x - start_x;
            t.gained_m += gained;
            t.arrived += u32::from(gained >= crate::advance1914_scenario::ADVANCE_M - 5.0);
        }
    }
    t.gained_m /= f64::from(up.max(1));
    t.defenders_down = states
        .iter()
        .filter(|(id, s)| is_defender(**id) && s.1)
        .count() as u32;
    // Recovery is measured from a last support round well before the end of the trial only.
    let end = t.ended_s.unwrap_or(PERIOD_S);
    if t.last_support_s.is_some_and(|s| s > end - 10.0) {
        t.refire_s = None;
        t.cleared_s = None;
    }
    t
}

fn run_all(conditions: &[(Support, Mode)], seeds: &[u32], threads: usize) -> Vec<Vec<Trial>> {
    let jobs: Vec<(usize, usize)> = (0..conditions.len())
        .flat_map(|c| (0..seeds.len()).map(move |s| (c, s)))
        .collect();
    let (next, jobs_ref) = (&AtomicUsize::new(0), &jobs);
    let mut done: Vec<(usize, Trial)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut finished = Vec::new();
                    while let Some(&(c, s)) = jobs_ref.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let (support, mode) = conditions[c];
                        finished.push((c * seeds.len() + s, run_trial(support, mode, seeds[s])));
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
    let mut out: Vec<Vec<Trial>> = (0..conditions.len()).map(|_| Vec::new()).collect();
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

fn row(out: &mut String, (support, mode): (Support, Mode), trials: &[Trial]) {
    let n = trials.len() as f64;
    let mean = |f: &dyn Fn(&Trial) -> f64| trials.iter().map(f).sum::<f64>() / n;
    let per_defender = |f: &dyn Fn(&Trial) -> f64| mean(f) / f64::from(DEFENDERS);
    let since_last = |f: &dyn Fn(&Trial) -> Option<f64>| {
        median(
            trials
                .iter()
                .filter_map(|t| Some(f(t)? - t.last_support_s?))
                .collect(),
        )
    };
    let _ = writeln!(
        out,
        "| {}{} | {} | {} / {} | {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.1} / {:.1} | {:.1} | {:.1} | {} | {} | {:.0} | {:.1} | {:.1} / {:.1} | {:.1} |",
        support.label(),
        if mode == Mode::NoWounds { ", no wounds" } else { "" },
        trials.len(),
        trials.iter().filter(|t| t.ended_s.is_some()).count(),
        median(trials.iter().filter_map(|t| t.ended_s).collect()),
        trials.iter().filter(|t| t.defenders_routed).count(),
        mean(&|t| f64::from(t.support_rounds)),
        mean(&|t| f64::from(t.support_close)),
        mean(&|t| f64::from(t.defender_rounds_before)),
        mean(&|t| f64::from(t.defender_rounds_during)),
        mean(&|t| f64::from(t.attacker_rounds)),
        mean(&|t| f64::from(t.defender_hits)),
        mean(&|t| f64::from(t.attacker_hits)),
        per_defender(&|t| t.suppressed_s),
        per_defender(&|t| t.pinned_s),
        since_last(&|t| t.refire_s),
        since_last(&|t| t.cleared_s),
        mean(&|t| t.gained_m),
        mean(&|t| f64::from(t.arrived)),
        mean(&|t| f64::from(t.attackers_down)),
        mean(&|t| f64::from(t.attackers_fled)),
        mean(&|t| f64::from(t.defenders_down)),
    );
}

/// The markdown report: one row per support condition, means over `seeds`.
pub fn format_advance_report(seeds: &[u32], threads: Option<usize>) -> String {
    let conditions: Vec<(Support, Mode)> = [Mode::Live, Mode::NoWounds]
        .into_iter()
        .flat_map(|m| {
            [Support::Absent, Support::EndsEarly, Support::Active]
                .into_iter()
                .map(move |s| (s, m))
        })
        .collect();
    let threads = threads.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    let results = run_all(&conditions, seeds, threads);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Advance fixture: a French section advancing 100 m on six Germans lying in the open\n\n\
         Seeds {}–{}; each trial lasts {PERIOD_S:.0} s. The attackers hold for {ADVANCE_AT_S:.0} s, then advance from 250 m to 150 m. \
         Six French rifles about 305 m from the defenders fire at rapid tempo on an {}-m beaten zone over their line. \
         Values are means per trial. *Close* counts support rounds landing within 5 m of a defender. *Suppressed* and *pinned* are seconds per defender with suppression ≥ {SUPPRESSED:.0}, or in a pinned or broken state. \
         *Refire* and *clear* are medians, in seconds after the last support round, to the defenders' next round and to every living defender's suppression falling below {CLEAR:.0}; they are shown only when support stopped at least 10 s before the end. \
         *Gained* is the mean advance of attackers still up; *arrived* counts those within 5 m of the goal line. \
         *Ended early* counts trials the battle ended before the period (a side eliminated, or every man of it broken), with the median end time; measurement stops there. *Defenders lost* counts trials the Germans lost. \
         *No wounds* keeps every attacker and defender unhurt while he still feels fire, so casualties and their shock play no part; hits are still counted.\n",
        seeds.first().copied().unwrap_or(0),
        seeds.last().copied().unwrap_or(0),
        8,
    );
    let _ = writeln!(
        out,
        "| Condition | Trials | Ended early / median s | Defenders lost | Support rounds | Close | Defender rounds before | During advance | Attacker rounds | Hits on defenders / attackers | Suppressed s | Pinned s | Refire s | Clear s | Gained m | Arrived | Attackers down / fled | Defenders down |\n\
         | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for (condition, trials) in conditions.iter().zip(&results) {
        row(&mut out, *condition, trials);
    }
    out
}
