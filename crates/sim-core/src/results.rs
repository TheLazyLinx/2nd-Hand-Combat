//! Victory and battle termination evaluation across arbitrary faction counts.
//!
//! Invariant: a battle ends when no faction has a living unit (`simultaneous_elimination`), when
//! no two factions with living units remain hostile (`elimination`), when no two factions with
//! combat-effective units remain hostile (`rout`, ADR 0014; a side left with hardly anyone but
//! shaken men counts as routed too, see `beaten`), when one faction secures territorial
//! objectives (`objective`, ADR 0020; `objective_held` when a time-limit winner only kept zones
//! it owned from the start), when `time_limit` is met (`timeout`), when nothing has happened for
//! long enough (`stalemate`, `battle/stalemate.rs`; whoever holds more objectives wins), or when
//! ended explicitly by the player (`stopped`).
//!
//! Each man counts once, in the first that applies, as `battle/record.rs` ranks his fate: killed,
//! incapacitated, fled, surrendered, then a survivor. Survivors are alive, present, and not
//! surrendered, the Broken among them; casualties are killed, incapacitated and surrendered; fled
//! units are counted separately. Without morale every survivor is combat-effective, so `rout` can
//! never fire for legacy units.
//!
//! Shot telemetry is read-only: `shots_fired` sums each soldier's fired
//! rounds, and `ShotTally` counts shot hits from each tick's impact events once, before the
//! impact log is trimmed. Neither draws randomness nor feeds back into the battle.

use crate::{objectives::ObjectiveSystem, types::*, unit::Unit};

/// Shot hits one side has landed, indexed like `Scenario::factions`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShotTally {
    pub hits_landed: u32,
    pub friendly_fire_hits: u32,
}

/// Adds tick `tick`'s shot hits from `impacts` to each shooter's side. The log keeps events for
/// several ticks, so only this tick's (appended last) are counted, each once. Melee strikes and
/// blasts are not shots, and a friendly-fire flag without a struck soldier is not a hit.
pub(crate) fn tally_shots(
    tally: &mut [ShotTally],
    scenario: &Scenario,
    units: &[Unit],
    impacts: &[ImpactEvent],
    tick: u32,
) {
    for event in impacts.iter().rev().take_while(|e| e.tick == tick) {
        if event.source != ImpactSource::Shot || event.hit_unit_id.is_none() {
            continue;
        }
        let Ok(shooter) = units.binary_search_by_key(&event.shooter_id, |u| u.placement.id) else {
            continue;
        };
        let faction = units[shooter].placement.faction;
        let Some(side) = scenario.factions.iter().position(|f| f.id == faction) else {
            continue;
        };
        if event.friendly_fire {
            tally[side].friendly_fire_hits += 1;
        } else {
            tally[side].hits_landed += 1;
        }
    }
}

fn count(units: &[Unit], faction: u32, pred: impl Fn(&Unit) -> bool) -> usize {
    units
        .iter()
        .filter(|u| u.placement.faction == faction && pred(u))
        .count()
}

/// Share of a side's starting strength that, standing beside shaken men alone, no longer keeps it
/// in the battle (ADR 0014, amendment of 24 December 2026; provisional).
const REMNANT_SHARE: f64 = 0.05;

/// How long a side of Shaken men, none of them rallied, must have been left in peace before its
/// battle is lost (provisional): long enough for those who can recover to do so.
const LEFT_IN_PEACE_SECONDS: f64 = 60.0;

/// What decides whether a battle is over, beyond the scenario, its men and its objectives.
pub(crate) struct Circumstances<'a> {
    /// Nothing has happened, or no man been lost, for long enough (`battle/stalemate.rs`).
    pub stalemate: bool,
    /// The side whose officer the player is, while he can give orders.
    pub commanded: Option<u32>,
    /// Whether the soldier at this index serves a gun that will not fire again.
    pub gun_lost: &'a dyn Fn(usize) -> bool,
}

/// A side with Shaken men and hardly anyone else: they defend themselves, but its battle is lost.
/// Steady men left only with a gun that will not fire again do not count as anyone else.
/// At once if some of them have broken and rallied; otherwise only when none of its men has seen
/// an enemy or a comrade fall for `LEFT_IN_PEACE_SECONDS`, and none is suppressed.
fn beaten(units: &[Unit], faction: u32, tick: u32, gun_lost: &dyn Fn(usize) -> bool) -> bool {
    let effective = |u: &Unit| u.placement.faction == faction && u.is_combat_effective();
    let men = units
        .iter()
        .enumerate()
        .filter(|&(i, u)| effective(u) && (u.is_shaken() || !gun_lost(i)))
        .count();
    let strength = count(units, faction, |_| true);
    let nobody_but =
        |shaken: usize| shaken > 0 && (men - shaken) as f64 <= REMNANT_SHARE * strength as f64;
    let peace = (LEFT_IN_PEACE_SECONDS / crate::definitions::STEP).round() as u32;
    let left_in_peace = |u: &Unit| {
        tick.saturating_sub(u.perception.last_contact) >= peace
            && u.morale.as_ref().is_none_or(|m| {
                m.suppression <= 0.0 && tick.saturating_sub(m.last_loss_tick) >= peace
            })
    };
    nobody_but(count(units, faction, |u| {
        u.is_combat_effective() && u.is_shaken_since_rallying()
    })) || (nobody_but(count(units, faction, |u| {
        u.is_combat_effective() && u.is_shaken()
    })) && units.iter().filter(|u| effective(u)).all(left_in_peace))
}

/// Each side's figures as its men stand now.
pub(crate) fn faction_results(
    scenario: &Scenario,
    units: &[Unit],
    tally: &[ShotTally],
) -> Vec<FactionResult> {
    scenario
        .factions
        .iter()
        .zip(tally)
        .map(|(f, hits)| {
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
            let morale = |pred: fn(&crate::morale::MoraleState) -> bool| {
                count(units, f.id, |u| u.morale.as_ref().is_some_and(pred)) as u32
            };
            let shaken = count(units, f.id, |u| u.is_combat_effective() && u.is_shaken());
            let rallied = count(units, f.id, |u| {
                u.is_combat_effective() && u.is_shaken_since_rallying()
            });
            let shots_fired = units
                .iter()
                .filter(|u| u.placement.faction == f.id)
                .map(|u| u.combat.shots)
                .sum();
            FactionResult {
                faction: f.id,
                survivors,
                casualties: total - survivors - fled,
                surrendered,
                fled,
                kia,
                wia,
                walking_wounded,
                shots_fired,
                hits_landed: hits.hits_landed,
                friendly_fire_hits: hits.friendly_fire_hits,
                broken: count(units, f.id, |u| u.can_act() && u.is_broken()) as u32,
                shaken: shaken as u32,
                rallied: rallied as u32,
                broke_during: morale(|m| m.broke_once),
                rallied_during: morale(|m| m.rallied_once),
            }
        })
        .collect()
}

/// Whether `faction` has at most one man left who can fight: an officer with nobody to command.
pub(crate) fn last_man_standing(units: &[Unit], faction: u32) -> bool {
    count(units, faction, Unit::is_combat_effective) <= 1
}

/// `commanded` is the side whose officer can still give the player's orders: the battle is his to
/// end, and his rallied men obey new orders, so his side is never `beaten`. A `stalemate` then
/// never ends it against him: his enemy breaks off, or stays if it owns more zones than he does.
/// Once he is the last man of his side, though, it ends the battle as it would any other.
pub(crate) fn evaluate(
    scenario: &Scenario,
    units: &[Unit],
    objectives: &ObjectiveSystem,
    tally: &[ShotTally],
    tick: u32,
    circumstances: &Circumstances<'_>,
) -> Option<BattleResult> {
    let &Circumstances {
        stalemate,
        commanded,
        gun_lost,
    } = circumstances;
    let factions = faction_results(scenario, units, tally);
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
    // Two beaten sides fight on until one gives way.
    let mut holding = effective_factions.clone();
    holding.retain(|&f| commanded == Some(f) || !beaten(units, f, tick, gun_lost));
    if holding.is_empty() {
        holding = effective_factions.clone();
    }
    let elapsed = tick as f64 * crate::definitions::STEP;
    let (reason, explicit_winner) = if surviving_factions.is_empty() {
        (ResultReason::SimultaneousElimination, None)
    } else if !any_hostile_pair(&surviving_factions)
        && surviving_factions
            .iter()
            .any(|f| effective_factions.contains(f))
    {
        (ResultReason::Elimination, None)
    } else if !any_hostile_pair(&holding) {
        (ResultReason::Rout, None)
    } else if let Some(winner) = objectives.immediate_winner() {
        (ResultReason::Objective, Some(winner))
    } else if scenario.time_limit.is_some_and(|limit| elapsed >= limit) {
        if let Some(winner) = objectives.timeout_winner(scenario, &effective_factions) {
            let reason = if objectives.held_from_start(winner) {
                ResultReason::ObjectiveHeld
            } else {
                ResultReason::Objective
            };
            (reason, Some(winner))
        } else {
            (ResultReason::Timeout, None)
        }
    } else if let (true, Some(player)) = (
        stalemate,
        commanded.filter(|&f| !last_man_standing(units, f)),
    ) {
        if objectives.enemy_ahead(player, &effective_factions) {
            return None;
        }
        (ResultReason::BrokeOff, Some(player))
    } else if stalemate {
        (
            ResultReason::Stalemate,
            objectives.timeout_winner(scenario, &effective_factions),
        )
    } else {
        return None;
    };
    let winner = if matches!(
        reason,
        ResultReason::Objective
            | ResultReason::ObjectiveHeld
            | ResultReason::Stalemate
            | ResultReason::BrokeOff
    ) {
        explicit_winner
    } else {
        let deciding = if reason == ResultReason::Rout {
            &holding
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
pub(crate) fn stopped(
    scenario: &Scenario,
    units: &[Unit],
    tally: &[ShotTally],
    tick: u32,
) -> BattleResult {
    let factions = faction_results(scenario, units, tally);
    BattleResult {
        winner: None,
        reason: ResultReason::Stopped,
        elapsed: tick as f64 * crate::definitions::STEP,
        factions,
    }
}

#[cfg(test)]
#[path = "results_tests.rs"]
mod tests;
