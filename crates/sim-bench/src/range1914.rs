//! BAL-1 step 1: a controlled range fixture. One prone 1914 rifleman holding with aimed fire
//! shoots at unarmed enemies; the fixture counts his first ten rounds within a fixed observation
//! period. The scenario data is in `range1914_scenario`.
//!
//! - Targets and rifleman are kept unhurt each tick (`Battle::bench_keep_unhurt`), so a hit
//!   neither knocks a target down nor ends the rifleman's trial. The targets are also kept calm,
//!   so they stay where they are; the rifleman is not, so he feels incoming fire. Everything else
//!   is simulated as in battle.
//! - Exposure: one man standing in the open, lying prone in the open, or standing behind a 1.2 m
//!   wall; five men standing 2 m apart in a line; or one man stepping out once from behind a
//!   2.5 m wall for 3 s or 8 s, straight ahead or 60° off to the flank (in this build sight has
//!   no facing, so the flank is not yet unexpected).
//! - Condition: unopposed (the same as known range until BAL-1 step 2 adds range estimation);
//!   intermittent area fire 4 m in front of the rifleman from one rifle at deliberate tempo; or
//!   sustained area fire from six rifles at rapid tempo on an unarmed comrade lying 3 m beside
//!   him, who may be hit and go down. The firers stand about 400 m off, beyond his engagement
//!   distance, on a standing beaten-zone order, so he cannot answer them and is never aimed at.
//!
//! Invariant: scenario data and the bench hook only; nothing here changes how a soldier decides,
//! aims or shoots.

use crate::fire1914::unit_states;
use crate::range1914_scenario::{scenario, target_positions, SHOOTER_AT};
use sim_core::*;

pub const SHOOTER: u32 = 1;
pub const COMRADE: u32 = 3;
pub const FIRST_FIRER: u32 = 10;
/// Targets are numbered from here; a lone target has this id.
pub const FIRST_TARGET: u32 = 20;
const ROUNDS: u32 = 10;
const TICK_SECONDS: f64 = 0.05;
/// Fixed observation period per trial.
pub const PERIOD_SECONDS: f64 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Arm {
    Lebel,
    Gewehr,
}

impl Arm {
    pub fn label(self) -> &'static str {
        match self {
            Arm::Lebel => "Lebel (French rifleman)",
            Arm::Gewehr => "Gewehr 98 (German rifleman)",
        }
    }
    /// (rifleman's side, targets' side)
    pub fn factions(self) -> (u32, u32) {
        match self {
            Arm::Lebel => (0, 1),
            Arm::Gewehr => (1, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exposure {
    Open,
    Prone,
    BehindWall,
    Line,
    /// Steps out once, straight ahead, for this many seconds.
    Fleeting {
        seconds: u32,
    },
    /// The same, 60° off the line to the others.
    FleetingFlank {
        seconds: u32,
    },
}

impl Exposure {
    pub fn label(self) -> String {
        match self {
            Exposure::Open => "one man standing in the open".into(),
            Exposure::Prone => "one man lying in the open".into(),
            Exposure::BehindWall => "one man standing behind a 1.2 m wall".into(),
            Exposure::Line => "five men standing 2 m apart".into(),
            Exposure::Fleeting { seconds } => format!("fleeting: once {seconds} s out, ahead"),
            Exposure::FleetingFlank { seconds } => {
                format!("fleeting: once {seconds} s out, 60° to the flank")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Unopposed,
    Intermittent,
    SustainedWithCasualty,
}

impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Condition::Unopposed => "unopposed (= known range)",
            Condition::Intermittent => "intermittent fire: 1 rifle, deliberate",
            Condition::SustainedWithCasualty => {
                "sustained fire: 6 rifles, rapid, on a comrade 3 m away"
            }
        }
    }
    pub fn firers(self) -> u32 {
        match self {
            Condition::Unopposed => 0,
            Condition::Intermittent => 1,
            Condition::SustainedWithCasualty => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Case {
    pub arm: Arm,
    pub range_m: u32,
    pub exposure: Exposure,
    pub condition: Condition,
}

/// One trial's result.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trial {
    /// Rounds fired, at most ten.
    pub rounds: u32,
    /// Of those, rounds that struck a target.
    pub hits: u32,
    /// Of those hits, rounds that struck a target other than the one aimed at.
    pub other_target_hits: u32,
    /// Rounds aimed at something other than a target (area fire, or another enemy).
    pub off_target: u32,
    /// Seconds to his first and to his last counted round.
    pub first_shot_s: Option<f64>,
    pub last_shot_s: Option<f64>,
    /// Seconds he held a fresh sighting of at least one target (polled every 0.5 s).
    pub target_seen_s: f64,
    /// Enemy rounds fired, and those landing within 5 m of him.
    pub incoming_rounds: u32,
    pub close_rounds: u32,
    /// Enemy rounds that struck him (he is kept unhurt, but feels them).
    pub shooter_hits: u32,
    pub shooter_fled: bool,
    pub comrade_down_s: Option<f64>,
    /// Seconds the trial lasted: to his tenth round, his flight, or the end of the period.
    pub duration_s: f64,
}

pub fn run_trial(case: Case, seed: u32) -> Trial {
    let mut battle = Battle::new(scenario(case, seed)).expect("range fixture starts");
    battle.record_shots(true);
    let targets: Vec<u32> = (0..target_positions(case).len() as u32)
        .map(|k| FIRST_TARGET + k)
        .collect();
    let codes = (
        encode_behavior(&Behavior::Incapacitated),
        encode_behavior(&Behavior::Fled),
    );
    let mut buf = Vec::new();
    let mut trial = Trial::default();
    let ticks = (PERIOD_SECONDS / TICK_SECONDS) as u32;
    for _ in 0..ticks {
        for &t in &targets {
            battle.bench_keep_unhurt(t, true);
        }
        battle.bench_keep_unhurt(SHOOTER, false);
        battle.step();
        let now = f64::from(battle.tick()) * TICK_SECONDS;
        trial.duration_s = now;
        for r in battle.take_shot_records() {
            if r.shooter_id == SHOOTER {
                if trial.rounds == ROUNDS {
                    continue;
                }
                trial.rounds += 1;
                trial.first_shot_s.get_or_insert(now);
                trial.last_shot_s = Some(now);
                let aimed_at_target = r.intended_target_id.is_some_and(|t| targets.contains(&t));
                trial.off_target += u32::from(!aimed_at_target);
                if r.hit_unit_id.is_some_and(|h| targets.contains(&h)) {
                    trial.hits += 1;
                    trial.other_target_hits += u32::from(r.hit_unit_id != r.intended_target_id);
                }
            } else if r.shooter_id >= FIRST_FIRER && r.shooter_id < FIRST_TARGET {
                trial.incoming_rounds += 1;
                let d = (r.impact.x - SHOOTER_AT.x).hypot(r.impact.y - SHOOTER_AT.y);
                trial.close_rounds += u32::from(d <= 5.0);
                trial.shooter_hits += u32::from(r.hit_unit_id == Some(SHOOTER));
            }
        }
        let states = unit_states(&battle, &mut buf, codes);
        if states.get(&COMRADE).is_some_and(|s| s.1) {
            trial.comrade_down_s.get_or_insert(now);
        }
        trial.shooter_fled = states.get(&SHOOTER).is_some_and(|s| s.2);
        if trial.shooter_fled {
            break;
        }
        if battle.tick().is_multiple_of(10) {
            let sees = battle.unit_contacts(SHOOTER).is_some_and(|cs| {
                cs.iter().any(|c| {
                    targets.contains(&c.enemy_id)
                        && c.source == ContactSource::Seen
                        && c.age_seconds <= 0.5 + 1e-6
                })
            });
            trial.target_seen_s += if sees { 0.5 } else { 0.0 };
        }
        if trial.rounds == ROUNDS || battle.result().is_some() {
            break;
        }
    }
    trial
}
