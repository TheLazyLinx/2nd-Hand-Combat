//! Victory and battle termination evaluation across arbitrary faction counts.
//!
//! Invariant: a battle ends when no faction has a living unit (`simultaneous_elimination`), when
//! no two factions with living units remain hostile (`elimination`), when no two factions with
//! combat-effective units remain hostile (`rout`, ADR 0014), when `time_limit` is met
//! (`timeout`), or when ended explicitly by the player (`stopped`).
//!
//! Survivors are alive, present, and not surrendered; casualties are killed plus surrendered;
//! fled units are counted separately. Without morale every survivor is combat-effective, so
//! `rout` can never fire for legacy units.

use crate::{types::*, unit::Unit};

fn count(units: &[Unit], faction: u32, pred: impl Fn(&Unit) -> bool) -> usize {
    units
        .iter()
        .filter(|u| u.placement.faction == faction && pred(u))
        .count()
}

fn faction_results(scenario: &Scenario, units: &[Unit]) -> (Vec<usize>, Vec<FactionResult>) {
    let survivors: Vec<usize> = scenario
        .factions
        .iter()
        .map(|f| count(units, f.id, Unit::can_act))
        .collect();
    let results = scenario
        .factions
        .iter()
        .zip(survivors.iter())
        .map(|(f, &n)| {
            let total = count(units, f.id, |_| true) as u32;
            let fled = count(units, f.id, |u| u.vitals.hp > 0.0 && u.is_fled()) as u32;
            let surrendered = count(units, f.id, |u| {
                u.vitals.hp > 0.0 && !u.is_fled() && u.is_surrendered()
            }) as u32;
            FactionResult {
                faction: f.id,
                survivors: n as u32,
                casualties: total - n as u32 - fled,
                surrendered,
                fled,
            }
        })
        .collect();
    (survivors, results)
}

/// True when some pair of the given factions is mutually hostile.
fn hostile_pair(scenario: &Scenario, factions: &[u32]) -> bool {
    factions
        .iter()
        .enumerate()
        .any(|(i, &a)| factions[i + 1..].iter().any(|&b| scenario.is_hostile(a, b)))
}

pub(crate) fn evaluate(scenario: &Scenario, units: &[Unit], tick: u32) -> Option<BattleResult> {
    let (_, factions) = faction_results(scenario, units);
    // Elimination counts every living unit, including fled and surrendered ones, so a side that
    // ran or gave up loses by `rout`, not `elimination`. Without morale, living == effective.
    let surviving_factions: Vec<u32> = scenario
        .factions
        .iter()
        .filter(|f| count(units, f.id, |u| u.vitals.hp > 0.0) > 0)
        .map(|f| f.id)
        .collect();
    let effective_factions: Vec<u32> = scenario
        .factions
        .iter()
        .filter(|f| count(units, f.id, Unit::is_combat_effective) > 0)
        .map(|f| f.id)
        .collect();
    let elapsed = tick as f64 * crate::definitions::STEP;
    let reason = if surviving_factions.is_empty() {
        Some(ResultReason::SimultaneousElimination)
    } else if !hostile_pair(scenario, &surviving_factions) {
        Some(ResultReason::Elimination)
    } else if !hostile_pair(scenario, &effective_factions) {
        Some(ResultReason::Rout)
    } else if scenario.time_limit.is_some_and(|limit| elapsed >= limit) {
        Some(ResultReason::Timeout)
    } else {
        None
    };
    let reason = reason?;
    let deciding = if reason == ResultReason::Rout {
        &effective_factions
    } else {
        &surviving_factions
    };
    let winner = if deciding.len() == 1 {
        Some(deciding[0])
    } else {
        None
    };
    Some(BattleResult {
        winner,
        reason,
        elapsed,
        factions,
    })
}

/// Immediately concludes an active battle as a draw with `reason: ResultReason::Stopped`.
pub(crate) fn stopped(scenario: &Scenario, units: &[Unit], tick: u32) -> BattleResult {
    let (_, factions) = faction_results(scenario, units);
    BattleResult {
        winner: None,
        reason: ResultReason::Stopped,
        elapsed: tick as f64 * crate::definitions::STEP,
        factions,
    }
}
