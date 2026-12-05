//! Victory and battle termination evaluation across arbitrary faction counts.
//!
//! Invariant: a battle ends when no faction has a living unit (`simultaneous_elimination`), when
//! no two factions with living units remain hostile (`elimination`), when no two factions with
//! combat-effective units remain hostile (`rout`, ADR 0014), when one faction secures territorial
//! objectives (`objective`, ADR 0020), when `time_limit` is met (`timeout`), or when ended
//! explicitly by the player (`stopped`).
//!
//! Survivors are alive, present, and not surrendered; casualties are killed plus surrendered;
//! fled units are counted separately. Without morale every survivor is combat-effective, so
//! `rout` can never fire for legacy units.

use crate::{objectives::ObjectiveSystem, types::*, unit::Unit};

fn count(units: &[Unit], faction: u32, pred: impl Fn(&Unit) -> bool) -> usize {
    units
        .iter()
        .filter(|u| u.placement.faction == faction && pred(u))
        .count()
}

fn faction_results(scenario: &Scenario, units: &[Unit]) -> Vec<FactionResult> {
    scenario
        .factions
        .iter()
        .map(|f| {
            let survivors = count(units, f.id, Unit::can_act) as u32;
            let total = count(units, f.id, |_| true) as u32;
            let kia = count(units, f.id, Unit::is_dead) as u32;
            let wia = count(units, f.id, Unit::is_incapacitated) as u32;
            let walking_wounded =
                count(units, f.id, |u| u.can_act() && u.is_lightly_wounded()) as u32;
            let fled = count(units, f.id, |u| {
                !u.is_dead() && !u.is_incapacitated() && u.is_fled()
            }) as u32;
            let surrendered = count(units, f.id, |u| {
                !u.is_dead() && !u.is_incapacitated() && !u.is_fled() && u.is_surrendered()
            }) as u32;
            FactionResult {
                faction: f.id,
                survivors,
                casualties: total - survivors - fled,
                surrendered,
                fled,
                kia,
                wia,
                walking_wounded,
            }
        })
        .collect()
}

/// True when some pair of the given factions is mutually hostile.
fn hostile_pair(scenario: &Scenario, factions: &[u32]) -> bool {
    factions
        .iter()
        .enumerate()
        .any(|(i, &a)| factions[i + 1..].iter().any(|&b| scenario.is_hostile(a, b)))
}

pub(crate) fn evaluate(
    scenario: &Scenario,
    units: &[Unit],
    objectives: &ObjectiveSystem,
    tick: u32,
) -> Option<BattleResult> {
    let factions = faction_results(scenario, units);
    // Elimination counts every non-casualty living unit (including fled and surrendered, excluding
    // KIA and incapacitated WIA per ADR 0023 Q2), so a side that ran or gave up loses by `rout`,
    // while a side whose last soldiers are all KIA/WIA loses by `elimination`.
    let surviving_factions: Vec<u32> = scenario
        .factions
        .iter()
        .filter(|f| count(units, f.id, |u| !u.is_dead() && !u.is_incapacitated()) > 0)
        .map(|f| f.id)
        .collect();
    let effective_factions: Vec<u32> = scenario
        .factions
        .iter()
        .filter(|f| count(units, f.id, Unit::is_combat_effective) > 0)
        .map(|f| f.id)
        .collect();
    let elapsed = tick as f64 * crate::definitions::STEP;
    let (reason, explicit_winner) = if surviving_factions.is_empty() {
        (ResultReason::SimultaneousElimination, None)
    } else if !hostile_pair(scenario, &surviving_factions)
        && surviving_factions
            .iter()
            .any(|f| effective_factions.contains(f))
    {
        (ResultReason::Elimination, None)
    } else if !hostile_pair(scenario, &effective_factions) {
        (ResultReason::Rout, None)
    } else if let Some(winner) = objectives.immediate_winner() {
        (ResultReason::Objective, Some(winner))
    } else if scenario.time_limit.is_some_and(|limit| elapsed >= limit) {
        if let Some(winner) = objectives.timeout_winner(scenario) {
            (ResultReason::Objective, Some(winner))
        } else {
            (ResultReason::Timeout, None)
        }
    } else {
        return None;
    };
    let winner = if reason == ResultReason::Objective {
        explicit_winner
    } else {
        let deciding = if reason == ResultReason::Rout {
            &effective_factions
        } else {
            &surviving_factions
        };
        if deciding.len() == 1 {
            Some(deciding[0])
        } else {
            None
        }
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
    let factions = faction_results(scenario, units);
    BattleResult {
        winner: None,
        reason: ResultReason::Stopped,
        elapsed: tick as f64 * crate::definitions::STEP,
        factions,
    }
}
