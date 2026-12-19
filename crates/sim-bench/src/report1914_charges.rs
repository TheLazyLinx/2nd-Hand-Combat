//! Charge outcomes for the 1914 report: follows every soldier's charge from the step he
//! starts `Charging` to the step he stops, and records how it ended and how close he came.
//!
//! Harness-side measurement only: it reads the compact unit records the report already decodes and
//! may use ground truth (the true nearest live enemy), since nothing here feeds back into the
//! battle. A charge ends in exactly one way, checked in this order: `contact` (he is now in
//! `Melee`), `hit` (dead or incapacitated), `broke` (routing, fled, falling back, surrendered, or
//! his morale is Broken), `pinned` (pinned behaviour or morale), else `dropped` (any other
//! behaviour; the new behaviour is kept for the breakdown). Charges still running when the battle
//! ends are `unfinished`.

use sim_core::*;
use std::collections::BTreeMap;

/// One report step: `Battle::step` at 20 Hz.
const STEP_SECONDS: f64 = 0.05;

/// How the charges of one faction ended in one battle.
#[derive(Default, Clone)]
pub struct ChargeEnds {
    pub contact: u32,
    pub hit: u32,
    pub broke: u32,
    pub pinned: u32,
    /// Ended in another behaviour, by its name.
    pub dropped: BTreeMap<String, u32>,
    pub unfinished: u32,
    /// Sums over ended and unfinished charges, for means.
    pub start_m: f64,
    pub start_samples: u32,
    pub closest_m: f64,
    pub closest_samples: u32,
    pub seconds: f64,
    /// Sum of the distances to the nearest enemy at which `dropped` charges stopped.
    pub dropped_at_m: f64,
    pub dropped_samples: u32,
}

impl ChargeEnds {
    pub fn total(&self) -> u32 {
        self.contact + self.hit + self.broke + self.pinned + self.dropped_total() + self.unfinished
    }

    pub fn dropped_total(&self) -> u32 {
        self.dropped.values().sum()
    }

    fn record_charge(&mut self, open: Open) {
        if let Some(distance) = open.start_m {
            self.start_m += distance;
            self.start_samples += 1;
        }
        if let Some(distance) = open.closest_m {
            self.closest_m += distance;
            self.closest_samples += 1;
        }
        self.seconds += f64::from(open.steps) * STEP_SECONDS;
    }
}

struct Open {
    faction: u32,
    start_m: Option<f64>,
    closest_m: Option<f64>,
    steps: u32,
}

/// One soldier's record this step, decoded from the compact buffer.
struct Rec {
    id: u32,
    faction: u32,
    x: f64,
    y: f64,
    hp: f64,
    behavior: Behavior,
    morale: Option<MoraleStateKind>,
}

#[derive(Default)]
pub struct ChargeTracker {
    open: BTreeMap<u32, Open>,
    pub ends: BTreeMap<u32, ChargeEnds>,
}

impl ChargeTracker {
    /// Reads one step's compact unit records (`Battle::write_compact_units`).
    pub fn observe(&mut self, compact: &[u8]) {
        let recs: Vec<Rec> = compact
            .as_chunks::<COMPACT_UNIT_BYTES>()
            .0
            .iter()
            .map(|r| decode(r))
            .collect();
        let present: Vec<(u32, f64, f64)> = recs
            .iter()
            .filter(|r| r.hp > 0.0 && present_behavior(&r.behavior))
            .map(|r| (r.faction, r.x, r.y))
            .collect();
        let nearest_enemy = |r: &Rec| {
            present
                .iter()
                .filter(|(f, _, _)| *f != r.faction)
                .map(|(_, x, y)| (x - r.x).hypot(y - r.y))
                .filter(|d| d.is_finite())
                .reduce(f64::min)
        };
        for r in &recs {
            let charging = r.hp > 0.0 && r.behavior == Behavior::Charging;
            if charging {
                let d = nearest_enemy(r);
                let open = self.open.entry(r.id).or_insert(Open {
                    faction: r.faction,
                    start_m: d,
                    closest_m: d,
                    steps: 0,
                });
                if let Some(distance) = d {
                    open.closest_m = Some(open.closest_m.map_or(distance, |m| m.min(distance)));
                }
                open.steps += 1;
            } else if let Some(open) = self.open.remove(&r.id) {
                let ends = self.ends.entry(open.faction).or_default();
                ends.record_charge(open);
                let morale = r.morale;
                if r.behavior == Behavior::Melee {
                    ends.contact += 1;
                } else if r.hp <= 0.0
                    || matches!(r.behavior, Behavior::Dead | Behavior::Incapacitated)
                {
                    ends.hit += 1;
                } else if matches!(
                    r.behavior,
                    Behavior::Routing
                        | Behavior::Fled
                        | Behavior::FallingBack
                        | Behavior::Surrendered
                ) || matches!(
                    morale,
                    Some(MoraleStateKind::Broken | MoraleStateKind::Surrendered)
                ) {
                    ends.broke += 1;
                } else if r.behavior == Behavior::Pinned || morale == Some(MoraleStateKind::Pinned)
                {
                    ends.pinned += 1;
                } else {
                    *ends.dropped.entry(format!("{:?}", r.behavior)).or_default() += 1;
                    if let Some(distance) = nearest_enemy(r) {
                        ends.dropped_at_m += distance;
                        ends.dropped_samples += 1;
                    }
                }
            }
        }
    }

    /// Closes the charges still running when the battle ended.
    pub fn finish(mut self) -> BTreeMap<u32, ChargeEnds> {
        for open in std::mem::take(&mut self.open).into_values() {
            let ends = self.ends.entry(open.faction).or_default();
            ends.unfinished += 1;
            ends.record_charge(open);
        }
        self.ends
    }
}

fn present_behavior(b: &Behavior) -> bool {
    !matches!(
        b,
        Behavior::Dead | Behavior::Incapacitated | Behavior::Fled | Behavior::Surrendered
    )
}

fn decode(rec: &[u8]) -> Rec {
    let f64_at = |o: usize| f64::from_le_bytes(rec[o..o + 8].try_into().unwrap());
    let u32_at = |o: usize| u32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
    Rec {
        id: u32_at(COMPACT_OFFSET_ID),
        faction: u32_at(COMPACT_OFFSET_FACTION),
        x: f64_at(COMPACT_OFFSET_X),
        y: f64_at(COMPACT_OFFSET_Y),
        hp: f64_at(COMPACT_OFFSET_HP),
        behavior: BEHAVIOR_CODES[usize::from(rec[COMPACT_OFFSET_BEHAVIOR])].clone(),
        morale: MORALE_STATE_CODES
            .get(
                usize::from(rec[COMPACT_OFFSET_MORALE] & COMPACT_MORALE_STATE_MASK).wrapping_sub(1),
            )
            .copied(),
    }
}

/// The report line for one faction's charges, as means per battle over `runs`; `None` when no
/// soldier of that faction charged in any run.
pub fn charge_line(
    name: &str,
    runs: &[&BTreeMap<u32, ChargeEnds>],
    faction: u32,
) -> Option<String> {
    let n = runs.len().max(1) as f64;
    let all: Vec<&ChargeEnds> = runs.iter().filter_map(|r| r.get(&faction)).collect();
    let total: u32 = all.iter().map(|e| e.total()).sum();
    if total == 0 {
        return None;
    }
    let sum = |f: &dyn Fn(&ChargeEnds) -> u32| all.iter().map(|e| f(e)).sum::<u32>();
    let per = |v: u32| v as f64 / n;
    let mut dropped: BTreeMap<&str, u32> = BTreeMap::new();
    for e in &all {
        for (k, v) in &e.dropped {
            *dropped.entry(k.as_str()).or_default() += v;
        }
    }
    let dropped_n = sum(&|e| e.dropped_total());
    let dropped_list: Vec<String> = dropped
        .iter()
        .map(|(k, v)| format!("{k} {:.1}", per(*v)))
        .collect();
    let distance = |metres: fn(&ChargeEnds) -> f64, samples: fn(&ChargeEnds) -> u32, count: u32| {
        let observed = sum(&samples);
        if observed == 0 {
            return "unavailable".to_owned();
        }
        let mean = all.iter().map(|e| metres(e)).sum::<f64>() / f64::from(observed);
        if observed == count {
            format!("{mean:.0} m")
        } else {
            format!("{mean:.0} m ({observed}/{count} measured)")
        }
    };
    let start = distance(|e| e.start_m, |e| e.start_samples, total);
    let closest = distance(|e| e.closest_m, |e| e.closest_samples, total);
    let seconds = all.iter().map(|e| e.seconds).sum::<f64>() / f64::from(total);
    let mut distances = format!("Mean duration {seconds:.1} s. Mean distance to nearest enemy at start {start}, closest {closest}");
    if dropped_n > 0 {
        let stop = distance(|e| e.dropped_at_m, |e| e.dropped_samples, dropped_n);
        distances.push_str(&format!(", at drop {stop}"));
    }
    Some(format!(
        "- {name} charges (mean per battle): {:.1}. Contact {:.1}, hit {:.1}, broke {:.1}, pinned {:.1}, dropped {:.1}{}, unfinished {:.1}. {distances}.",
        per(total),
        per(sum(&|e| e.contact)),
        per(sum(&|e| e.hit)),
        per(sum(&|e| e.broke)),
        per(sum(&|e| e.pinned)),
        per(dropped_n),
        if dropped_list.is_empty() {
            String::new()
        } else {
            format!(" ({})", dropped_list.join(", "))
        },
        per(sum(&|e| e.unfinished)),
    ))
}
