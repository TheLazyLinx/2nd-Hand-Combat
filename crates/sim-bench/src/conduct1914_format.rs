//! `sim-bench conduct1914`: fights the built-in 1914 battles as authored on worker threads with the
//! conduct collector (`conduct1914`) and prints, per battle, one table of counts, the commonest
//! changes of mind, and places to look at.
//!
//! Invariant: results are ordered by battle and seed before formatting and hold no timings, so two
//! runs of the same code print the same text and a diff between two branches shows only behaviour.

use crate::conduct1914::{
    fight, Conduct, DressingTally, Fault, Fought, CHANGE_OF_MIND_SECONDS, CONTACT_SECONDS,
    EXAMPLES, GUN_NEAR_M, RISE_UNDONE_SECONDS, SHORT_MOVE_M, TURN_BACK_SECONDS,
};
use crate::conduct1914_rounds::{LULL_SECONDS, SHORT_ROUND_M};
use crate::report1914_variants::{preset_scenario, sections, ReportTarget};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Enough to see a habit rather than one battle's luck.
pub const DEFAULT_SEEDS: u32 = 3;
/// Changes of mind listed per battle.
const PAIRS_SHOWN: usize = 6;

type Sides = BTreeMap<u32, Conduct>;

fn side_name(id: u32) -> &'static str {
    if id == 0 {
        "France"
    } else {
        "Germany"
    }
}

fn minutes(ticks: u64) -> f64 {
    ticks as f64 * 0.05 / 60.0
}

fn share(n: u64, of: u64) -> String {
    if of == 0 {
        "–".into()
    } else {
        format!("{n} of {of} ({:.0}%)", 100.0 * n as f64 / of as f64)
    }
}

fn time_share(n: u64, of: u64) -> String {
    if of == 0 {
        "–".into()
    } else {
        format!(
            "{:.1} min ({:.0}%)",
            minutes(n),
            100.0 * n as f64 / of as f64
        )
    }
}

/// `n`, and how often that is for a man in `ticks` of what was watched: contact, walking, or all the
/// time he was able to act.
fn rate(n: u32, ticks: u64) -> String {
    if ticks == 0 {
        n.to_string()
    } else {
        format!("{n} ({:.2}/min)", f64::from(n) / minutes(ticks))
    }
}

type Row = (&'static str, fn(&Conduct) -> String);

fn finished(t: &DressingTally) -> String {
    share(t.finished.into(), t.begun.into())
}

const ROWS: [Row; 22] = [
    ("Man-minutes able to act", |c| {
        format!("{:.0}", minutes(c.able_ticks))
    }),
    ("— in contact", |c| {
        time_share(c.contact_ticks, c.able_ticks)
    }),
    ("Moves begun in contact", |c| rate(c.moves, c.contact_ticks)),
    ("— shuffles", |c| {
        share(c.short_moves.into(), c.moves.into())
    }),
    ("Changes of mind", |c| {
        rate(c.changes_of_mind.values().sum(), c.able_ticks)
    }),
    ("Rises in contact, standing still", |c| {
        rate(c.rises, c.contact_ticks)
    }),
    ("— undone at once", |c| {
        share(c.rises_undone.into(), c.rises.into())
    }),
    ("Sharp turns back while walking", |c| {
        rate(c.turns_back, c.walk_ticks)
    }),
    ("Aimed rounds that stopped short", |c| {
        share(c.rounds.aimed_short.into(), c.rounds.aimed.into())
    }),
    ("Rounds at a zone or suspected spot that did", |c| {
        share(c.rounds.area_short.into(), c.rounds.area.into())
    }),
    ("Most blind rounds in a row by one man", |c| {
        c.rounds.most_blind.to_string()
    }),
    ("Digging", |c| format!("{:.1} min", minutes(c.dig_ticks))),
    ("— with busy hands", |c| {
        time_share(c.dig_busy_ticks, c.dig_ticks)
    }),
    ("Own wound: dressings finished", |c| {
        finished(&c.own_dressings)
    }),
    ("— begun by a broken man", |c| {
        c.own_dressings.begun_broken.to_string()
    }),
    ("Comrade: dressings finished", |c| {
        finished(&c.comrade_dressings)
    }),
    ("— begun in contact", |c| {
        c.comrade_dressings.begun_in_contact.to_string()
    }),
    ("Guns ready to fire", |c| {
        time_share(c.guns.ready, c.guns.total())
    }),
    ("— with rounds but unmanned", |c| {
        time_share(c.guns.unmanned, c.guns.total())
    }),
    ("— of that, with a sound man near", |c| {
        time_share(c.guns.neglected, c.guns.unmanned)
    }),
    ("— packed, setting up or turning", |c| {
        time_share(c.guns.not_set_up, c.guns.total())
    }),
    ("— jammed, too hot / out of rounds", |c| {
        format!(
            "{} / {}",
            time_share(c.guns.stopped, c.guns.total()),
            time_share(c.guns.dry, c.guns.total())
        )
    }),
];

fn fault_label(fault: Fault) -> &'static str {
    match fault {
        Fault::ShortMove => "Shuffle",
        Fault::ChangeOfMind => "Change of mind",
        Fault::RiseUndone => "Rise undone",
        Fault::TurnedBack => "Turned back",
        Fault::RoundStoppedShort => "Round stopped short",
        Fault::BlindRounds => "Many blind rounds",
        Fault::DigsWithBusyHands => "Digs with busy hands",
        Fault::DressesWhileBroken => "Broken man begins a dressing",
        Fault::DressingDropped => "Dressing dropped",
        Fault::DressesComradeInContact => "Dresses a comrade in contact",
        Fault::GunNeglected => "Gun neglected",
    }
}

fn totals(runs: &[&Sides]) -> Sides {
    let mut sum = Sides::new();
    for run in runs {
        for (&side, conduct) in *run {
            sum.entry(side).or_default().add(conduct);
        }
    }
    sum
}

fn write_table(out: &mut String, sum: &Sides) {
    out.push_str("| |");
    for &side in sum.keys() {
        let _ = write!(out, " {} |", side_name(side));
    }
    let _ = writeln!(out, "\n| --- |{}", " ---: |".repeat(sum.len()));
    for (label, cell) in ROWS {
        let _ = write!(out, "| {label} |");
        for conduct in sum.values() {
            let _ = write!(out, " {} |", cell(conduct));
        }
        out.push('\n');
    }
}

fn write_longest_without_loss(out: &mut String, seeds: &[u32], fought: &[(usize, Fought)]) {
    let longest: Vec<String> = seeds
        .iter()
        .zip(fought)
        .map(|(seed, (_, f))| format!("{:.0} s (seed {seed})", f.longest_without_loss))
        .collect();
    let _ = writeln!(
        out,
        "\nLongest fighting without a loss on either side: {}.",
        longest.join(", ")
    );
}

fn write_changes_of_mind(out: &mut String, sum: &Sides) {
    let mut pairs: Vec<_> = sum
        .iter()
        .flat_map(|(&side, c)| c.changes_of_mind.iter().map(move |(k, &n)| (n, side, k)))
        .collect();
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2)));
    if pairs.is_empty() {
        return;
    }
    out.push_str("\nCommonest changes of mind:\n\n");
    for (n, side, (kept, tried)) in pairs.into_iter().take(PAIRS_SHOWN) {
        let _ = writeln!(
            out,
            "- {}: {kept} → {tried} → {kept}, {n} times",
            side_name(side)
        );
    }
}

fn write_examples(out: &mut String, seeds: &[u32], runs: &[&Sides]) {
    let faults: BTreeSet<Fault> = runs
        .iter()
        .flat_map(|run| run.values().flat_map(|c| c.examples.keys().copied()))
        .collect();
    if faults.is_empty() {
        return;
    }
    out.push_str("\nWhere to look:\n\n");
    for fault in faults {
        let _ = write!(out, "- {}:", fault_label(fault));
        // One from each battle and side first, so that the list is not all one squad's minute.
        let mut cases = Vec::new();
        for (&seed, run) in seeds.iter().zip(runs) {
            for (&side, conduct) in *run {
                let kept = conduct.examples.get(&fault).into_iter().flatten();
                cases.extend(kept.enumerate().map(|(nth, e)| (nth, seed, side, e)));
            }
        }
        cases.sort_by_key(|&(nth, seed, side, _)| (nth, seed, side));
        for (i, (_, seed, side, e)) in cases.into_iter().take(EXAMPLES).enumerate() {
            let _ = write!(
                out,
                "{} seed {seed}, {:.1} s, {} {} at ({:.0}, {:.0})",
                if i == 0 { "" } else { ";" },
                e.seconds,
                if fault == Fault::GunNeglected {
                    "gun".into()
                } else {
                    format!("{} soldier", side_name(side))
                },
                e.id,
                e.position.x,
                e.position.y
            );
        }
        out.push('\n');
    }
}

/// `threads`: worker count; `None` uses every available core.
pub fn format_conduct_report(
    seeds: &[u32],
    threads: Option<usize>,
    target: ReportTarget,
) -> String {
    let threads = threads.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    // Several sections may study one battle; as authored it is fought once.
    let mut fought = BTreeSet::new();
    let battles: Vec<_> = sections()
        .into_iter()
        .filter(|s| target == ReportTarget::All || target == s.target)
        .filter(|s| fought.insert(s.scenario_id))
        .collect();
    let jobs: Vec<(&str, u32)> = battles
        .iter()
        .flat_map(|b| seeds.iter().map(|&seed| (b.scenario_id, seed)))
        .collect();
    let (next, jobs_ref) = (&AtomicUsize::new(0), &jobs);
    let mut done: Vec<(usize, Fought)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut finished = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(id, seed)) = jobs_ref.get(k) else {
                            return finished;
                        };
                        finished.push((k, fight(preset_scenario(id), seed)));
                        eprintln!("{id} / seed {seed} done");
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    done.sort_by_key(|(k, _)| *k);
    let runs: Vec<&Sides> = done.iter().map(|(_, fought)| &fought.sides).collect();

    let mut out = format!(
        "# Conduct of soldiers and gun crews\n\n\
         Totals over {} seed(s) per battle, as authored. In contact: within {CONTACT_SECONDS:.0} s of \
         seeing, being hit by or firing at an enemy, or under fire. Shuffle: a move under \
         {SHORT_MOVE_M} m. Change of mind: back to the old behaviour within \
         {CHANGE_OF_MIND_SECONDS:.0} s. Undone at once: down again within {RISE_UNDONE_SECONDS:.0} s. A \
         sound man near: able, not broken, within {GUN_NEAR_M:.0} m. Turn back: by more than 120° \
         within {TURN_BACK_SECONDS:.0} s. Stopped short: a hand weapon's round in the ground or a \
         wall within {SHORT_ROUND_M:.0} m of its firer, on the near half of its way. Blind rounds: at \
         a suspected spot, with no aimed shot between them. Fighting: up to {LULL_SECONDS:.0} s after \
         a shot.\n\n\
         A high count is a place to look, not proof of a fault. Compare with the same command and \
         seeds on `main`.\n",
        seeds.len()
    );
    let fought = done.chunks(seeds.len());
    for ((battle, runs), fought) in battles.iter().zip(runs.chunks(seeds.len())).zip(fought) {
        let sum = totals(runs);
        let _ = writeln!(out, "\n## {}\n", battle.title);
        write_table(&mut out, &sum);
        write_longest_without_loss(&mut out, seeds, fought);
        write_changes_of_mind(&mut out, &sum);
        write_examples(&mut out, seeds, runs);
    }
    if battles.len() > 1 {
        out.push_str("\n## All battles\n\n");
        write_table(&mut out, &totals(&runs));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_of_mind_are_rated_over_all_the_time_they_were_counted() {
        let conduct = Conduct {
            able_ticks: 4 * 1200,
            contact_ticks: 1200,
            changes_of_mind: BTreeMap::from([(("Defending".into(), "Engaging".into()), 8)]),
            ..Default::default()
        };
        let (_, cell) = ROWS
            .iter()
            .find(|(label, _)| *label == "Changes of mind")
            .expect("the row");
        assert_eq!(cell(&conduct), "8 (2.00/min)");
    }
}
