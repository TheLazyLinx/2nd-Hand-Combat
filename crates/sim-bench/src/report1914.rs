//! Sprint D–F 1914 scenario report: runs the built-in 1914 presets (*Bois-le-Comte*,
//! *Vaux-sur-Semois Encounter*, *La Ferté Ridge*, *Château-Bois Counterattack*) over multiple
//! seeds and the variants in `report1914_variants`, reporting outcomes (including territorial
//! `Objective` victories), casualties, time per morale state, charges and how they ended, melee, heavy-MG fire and
//! captures, Plan B / Plan C activations, and native step timings. Separate from the standard doctrine suite so legacy
//! fingerprints never include them.
//!
//! This module runs one battle and collects its `RunStats`; the parallel seed runner and the
//! report tables live in `report1914_format.rs`.

use crate::report1914_charges::{ChargeEnds, ChargeTracker};
use sim_core::*;
use std::collections::BTreeMap;
use std::time::Instant;

const STEP_SECONDS: f64 = 0.05;

pub use crate::report1914_format::format_report;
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
    /// Per faction: how each charge ended (`report1914_charges`).
    pub charges: BTreeMap<u32, ChargeEnds>,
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
    let mut charge_tracker = ChargeTracker::default();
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
        charge_tracker.observe(&compact_buf);
        let count = compact_buf.len() / COMPACT_UNIT_BYTES;
        for i in 0..count {
            let rec = &compact_buf[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
            let hp = f64::from_le_bytes(
                rec[COMPACT_OFFSET_HP..COMPACT_OFFSET_HP + 8]
                    .try_into()
                    .unwrap(),
            );
            if hp <= 0.0 {
                continue;
            }
            let id = u32::from_le_bytes(
                rec[COMPACT_OFFSET_ID..COMPACT_OFFSET_ID + 4]
                    .try_into()
                    .unwrap(),
            );
            let faction = u32::from_le_bytes(
                rec[COMPACT_OFFSET_FACTION..COMPACT_OFFSET_FACTION + 4]
                    .try_into()
                    .unwrap(),
            );
            let behavior = rec[COMPACT_OFFSET_BEHAVIOR];
            if behavior != behavior_fled && behavior != behavior_incap {
                if let Some(state) = MORALE_STATE_CODES.get(
                    usize::from(rec[COMPACT_OFFSET_MORALE] & COMPACT_MORALE_STATE_MASK)
                        .wrapping_sub(1),
                ) {
                    *stats
                        .morale_seconds
                        .entry((faction, format!("{state:?}")))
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
    stats.reason = reason_label(result.reason).to_owned();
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
    stats.charges = charge_tracker.finish();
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

/// Report wording for a result reason; objective wins say whether the winner captured its zones
/// or held the ones it started with.
fn reason_label(reason: sim_core::ResultReason) -> &'static str {
    use sim_core::ResultReason::*;
    match reason {
        Elimination => "Elimination",
        SimultaneousElimination => "SimultaneousElimination",
        Timeout => "Timeout",
        Stopped => "Stopped",
        Rout => "Rout",
        Objective => "Objective captured",
        ObjectiveHeld => "Objective held",
        Stalemate => "Stalemate",
        BrokeOff => "Broke off",
    }
}
