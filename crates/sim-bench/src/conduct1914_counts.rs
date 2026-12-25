//! What the conduct report counts (`conduct1914`): one side's totals, and the places to look at.

use sim_core::Point;
use std::collections::BTreeMap;

/// Places kept per side and fault.
pub const EXAMPLES: usize = 3;

/// A kind of conduct worth looking at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    ShortMove,
    ChangeOfMind,
    RiseUndone,
    TurnedBack,
    RoundStoppedShort,
    BlindRounds,
    DigsWithBusyHands,
    DressesWhileBroken,
    DressingDropped,
    DressesComradeInContact,
    GunNeglected,
}

/// Where and when to look at one case.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    pub seconds: f64,
    /// Soldier ID, or gun ID for `Fault::GunNeglected`.
    pub id: u32,
    pub position: Point,
}

/// One side's conduct in one battle, or summed over several (`add`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conduct {
    /// Ticks of men able to act, and those of them in contact.
    pub able_ticks: u64,
    pub contact_ticks: u64,
    /// Moves begun in contact and finished on his feet, and those under `SHORT_MOVE_M`.
    pub moves: u32,
    pub short_moves: u32,
    /// Changes of mind, by (behaviour left and returned to, behaviour tried).
    pub changes_of_mind: BTreeMap<(String, String), u32>,
    /// Rises in contact by a man standing still, and those undone within `RISE_UNDONE_SECONDS`.
    pub rises: u32,
    pub rises_undone: u32,
    /// Ticks he walked, and the times he turned back sharply while walking.
    pub walk_ticks: u64,
    pub turns_back: u32,
    pub rounds: Rounds,
    pub dig_ticks: u64,
    pub dig_busy_ticks: u64,
    pub own_dressings: DressingTally,
    pub comrade_dressings: DressingTally,
    pub guns: GunTime,
    pub examples: BTreeMap<Fault, Vec<Example>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DressingTally {
    pub begun: u32,
    pub finished: u32,
    pub begun_broken: u32,
    pub begun_in_contact: u32,
}

/// Rounds from hand weapons, and those that stopped short (`conduct1914_rounds`): in the ground or
/// a wall near the man who fired them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rounds {
    pub aimed: u32,
    pub aimed_short: u32,
    /// At an ordered zone or a suspected spot.
    pub area: u32,
    pub area_short: u32,
    /// The most rounds one man fired at suspected spots without an aimed shot between them.
    pub most_blind: u32,
}

/// Ticks of guns still in one piece, by the first of these that holds (`neglected` is a part of
/// `unmanned`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GunTime {
    /// No rounds left.
    pub dry: u64,
    /// Rounds left but nobody at the gun.
    pub unmanned: u64,
    /// Those of `unmanned` with a sound man of its side within `GUN_NEAR_M`.
    pub neglected: u64,
    /// Packed, or being packed, set up or turned.
    pub not_set_up: u64,
    /// Jammed or too hot to fire.
    pub stopped: u64,
    pub ready: u64,
}

impl GunTime {
    pub fn total(&self) -> u64 {
        self.dry + self.unmanned + self.not_set_up + self.stopped + self.ready
    }
}

impl DressingTally {
    fn add(&mut self, other: &Self) {
        self.begun += other.begun;
        self.finished += other.finished;
        self.begun_broken += other.begun_broken;
        self.begun_in_contact += other.begun_in_contact;
    }
}

impl Rounds {
    fn add(&mut self, other: &Self) {
        self.aimed += other.aimed;
        self.aimed_short += other.aimed_short;
        self.area += other.area;
        self.area_short += other.area_short;
        self.most_blind = self.most_blind.max(other.most_blind);
    }
}

impl Conduct {
    /// Adds another battle's counts. Examples stay with the battle they came from.
    pub fn add(&mut self, other: &Self) {
        self.able_ticks += other.able_ticks;
        self.contact_ticks += other.contact_ticks;
        self.moves += other.moves;
        self.short_moves += other.short_moves;
        for (key, n) in &other.changes_of_mind {
            *self.changes_of_mind.entry(key.clone()).or_default() += n;
        }
        self.rises += other.rises;
        self.rises_undone += other.rises_undone;
        self.walk_ticks += other.walk_ticks;
        self.turns_back += other.turns_back;
        self.rounds.add(&other.rounds);
        self.dig_ticks += other.dig_ticks;
        self.dig_busy_ticks += other.dig_busy_ticks;
        self.own_dressings.add(&other.own_dressings);
        self.comrade_dressings.add(&other.comrade_dressings);
        self.guns.dry += other.guns.dry;
        self.guns.unmanned += other.guns.unmanned;
        self.guns.neglected += other.guns.neglected;
        self.guns.not_set_up += other.guns.not_set_up;
        self.guns.stopped += other.guns.stopped;
        self.guns.ready += other.guns.ready;
    }

    pub(crate) fn note(&mut self, fault: Fault, tick: u32, id: u32, position: Point) {
        let kept = self.examples.entry(fault).or_default();
        if kept.len() < EXAMPLES {
            kept.push(Example {
                seconds: f64::from(tick) * crate::conduct1914::TICK_SECONDS,
                id,
                position,
            });
        }
    }
}
