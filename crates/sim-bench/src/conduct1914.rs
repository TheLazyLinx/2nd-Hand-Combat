//! What soldiers and gun crews do with their time in one 1914 battle: short moves, changes of
//! mind, needless rising, turning back on the march, work done with busy hands, bandaging under
//! fire, neglected guns, and rounds and fights that achieve nothing (`conduct1914_rounds`).
//! These are the faults that no test catches because each step of them is legal; they show only
//! when every man is watched for a whole battle.
//!
//! `Collector` takes one tick of records at a time (`Battle::conduct`), so its counts are tested
//! on written-out ticks. It keeps up to `EXAMPLES` places to look at for each fault.
//!
//! Invariants:
//! - Only reads the battle, which plays out exactly as it does unwatched.
//! - Defines "in contact" itself (`CONTACT_SECONDS`) instead of asking the simulation, so a wrong
//!   rule in the simulation shows up here.

pub use crate::conduct1914_counts::*;
use crate::conduct1914_rounds::{RoundsCollector, StandOff};
use sim_core::*;
use std::collections::BTreeMap;

pub(crate) const TICK_SECONDS: f64 = 0.05;
/// A man is in contact until this long after he last saw or was hit by an enemy, or fired; and
/// whenever he feels incoming fire.
pub const CONTACT_SECONDS: f64 = 10.0;
/// A move shorter than this is a shuffle.
pub const SHORT_MOVE_M: f64 = 1.5;
/// Going back to the previous behaviour within this time is a change of mind.
pub const CHANGE_OF_MIND_SECONDS: f64 = 1.0;
/// Going down again within this time after rising undoes the rise.
pub const RISE_UNDONE_SECONDS: f64 = 3.0;
/// Turning by more than 120° within this time of walking the other way is turning back.
pub const TURN_BACK_SECONDS: f64 = 2.0;
const TURN_BACK_COS: f64 = -0.5;
/// A gun nobody serves counts as neglected while a sound man of its side is this close.
pub const GUN_NEAR_M: f64 = 30.0;
/// What the collector remembers of one soldier between ticks.
struct Watched {
    last: ConductRecord,
    last_shot: Option<u32>,
    /// The move he is making, if he began it in contact: where it began, its tick, metres so far.
    step: Option<(Point, u32, f64)>,
    /// The behaviour he had before this one, and the tick he took up this one.
    before: Option<(Behavior, u32)>,
    /// Tick of his last rise while standing still in contact.
    rose: Option<u32>,
    /// Which way he last walked, and when.
    heading: Option<((f64, f64), u32)>,
}

#[derive(Default)]
pub struct Collector {
    men: BTreeMap<u32, Watched>,
    /// Guns already noted as neglected, so each gives one example.
    neglected: Vec<u32>,
    pub sides: BTreeMap<u32, Conduct>,
}

fn height(stance: Stance) -> u8 {
    match stance {
        Stance::Prone => 0,
        Stance::Kneeling => 1,
        Stance::Standing => 2,
    }
}

pub(crate) fn within(since: u32, tick: u32, seconds: f64) -> bool {
    f64::from(tick.saturating_sub(since)) * TICK_SECONDS <= seconds + 1e-9
}

impl Collector {
    /// Counts the soldiers' tick `tick`. Ticks must come in order, none left out.
    pub fn men(&mut self, tick: u32, records: &[ConductRecord]) {
        for now in records {
            let side = self.sides.entry(now.faction).or_default();
            let Some(man) = self.men.get_mut(&now.unit_id) else {
                self.men.insert(
                    now.unit_id,
                    Watched {
                        last: now.clone(),
                        last_shot: None,
                        step: None,
                        before: None,
                        rose: None,
                        heading: None,
                    },
                );
                continue;
            };
            if now.shots > man.last.shots {
                man.last_shot = Some(tick);
            }
            let contact = now.suppressed
                || (now.last_contact > 0 && within(now.last_contact, tick, CONTACT_SECONDS))
                || man
                    .last_shot
                    .is_some_and(|t| within(t, tick, CONTACT_SECONDS));
            if now.able {
                side.able_ticks += 1;
                side.contact_ticks += u64::from(contact);
                man.count_move(side, now, tick, contact);
                man.count_turn(side, now, tick);
                man.count_change_of_mind(side, now, tick);
                man.count_rise(side, now, tick, contact);
            } else {
                (man.step, man.before, man.rose) = (None, None, None);
                man.heading = None;
            }
            man.count_digging(side, now, tick);
            man.count_dressing(side, now, tick, contact);
            man.last = now.clone();
        }
    }

    /// Counts tick `tick` of the guns, after `men` has counted the same tick.
    pub fn guns(&mut self, tick: u32, guns: &[EmplacedWeaponSnapshot]) {
        for gun in guns.iter().filter(|g| !g.destroyed) {
            let Some(side) = gun.faction.and_then(|f| self.sides.get_mut(&f)) else {
                continue;
            };
            let rounds = gun.loaded_rounds.unwrap_or(0) + gun.reserve_rounds.unwrap_or(0);
            let time = &mut side.guns;
            if rounds == 0 {
                time.dry += 1;
            } else if gun.gunner_id.is_none() {
                time.unmanned += 1;
                let near = self.men.values().any(|man| {
                    let m = &man.last;
                    let (dx, dy) = (m.position.x - gun.position.x, m.position.y - gun.position.y);
                    m.able
                        && !m.broken
                        && Some(m.faction) == gun.faction
                        && dx.hypot(dy) <= GUN_NEAR_M
                });
                time.neglected += u64::from(near);
                if near && !self.neglected.contains(&gun.id) {
                    self.neglected.push(gun.id);
                    side.note(Fault::GunNeglected, tick, gun.id, gun.position);
                }
            } else if gun.state != MountStateKind::Emplaced {
                time.not_set_up += 1;
            } else if gun.jammed || gun.overheated || gun.clearing_jam {
                time.stopped += 1;
            } else {
                time.ready += 1;
            }
        }
    }
}

impl Watched {
    fn count_move(&mut self, side: &mut Conduct, now: &ConductRecord, tick: u32, contact: bool) {
        let (from, to) = (self.last.position, now.position);
        let metres = (to.x - from.x).hypot(to.y - from.y);
        if now.moved {
            match &mut self.step {
                Some((_, _, walked)) => *walked += metres,
                None if contact && !self.last.moved => {
                    self.step = Some((self.last.position, tick, metres));
                }
                None => {}
            }
        } else if let Some((from, began, walked)) = self.step.take() {
            side.moves += 1;
            if walked < SHORT_MOVE_M {
                side.short_moves += 1;
                side.note(Fault::ShortMove, began, now.unit_id, from);
            }
        }
    }

    fn count_turn(&mut self, side: &mut Conduct, now: &ConductRecord, tick: u32) {
        let (from, to) = (self.last.position, now.position);
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let metres = dx.hypot(dy);
        if !now.moved || metres < 1e-6 {
            return;
        }
        side.walk_ticks += 1;
        let heading = (dx / metres, dy / metres);
        if let Some(((x, y), last)) = self.heading.replace((heading, tick)) {
            if x * heading.0 + y * heading.1 < TURN_BACK_COS
                && within(last, tick, TURN_BACK_SECONDS)
            {
                side.turns_back += 1;
                side.note(Fault::TurnedBack, tick, now.unit_id, from);
            }
        }
    }

    fn count_change_of_mind(&mut self, side: &mut Conduct, now: &ConductRecord, tick: u32) {
        if now.behavior == self.last.behavior {
            return;
        }
        match self.before.take() {
            // The return closes the pair: going there again is a new change of mind.
            Some((behavior, since))
                if behavior == now.behavior && within(since, tick, CHANGE_OF_MIND_SECONDS) =>
            {
                let tried = format!("{:?}", self.last.behavior);
                let key = (format!("{behavior:?}"), tried);
                *side.changes_of_mind.entry(key).or_default() += 1;
                side.note(Fault::ChangeOfMind, since, now.unit_id, now.position);
            }
            _ => self.before = Some((self.last.behavior.clone(), tick)),
        }
    }

    fn count_rise(&mut self, side: &mut Conduct, now: &ConductRecord, tick: u32, contact: bool) {
        let (was, is) = (height(self.last.stance), height(now.stance));
        if is > was && contact && !now.moved && !self.last.moved {
            side.rises += 1;
            self.rose = Some(tick);
        } else if is < was {
            if let Some(rose) = self.rose.take() {
                if within(rose, tick, RISE_UNDONE_SECONDS) {
                    side.rises_undone += 1;
                    side.note(Fault::RiseUndone, rose, now.unit_id, now.position);
                }
            }
        }
    }

    fn count_digging(&self, side: &mut Conduct, now: &ConductRecord, tick: u32) {
        if !now.digging {
            return;
        }
        side.dig_ticks += 1;
        if now.hands_busy {
            side.dig_busy_ticks += 1;
            if !(self.last.digging && self.last.hands_busy) {
                side.note(Fault::DigsWithBusyHands, tick, now.unit_id, now.position);
            }
        }
    }

    fn count_dressing(&self, side: &mut Conduct, now: &ConductRecord, tick: u32, contact: bool) {
        let (was, is) = (self.last.dressing, now.dressing);
        if was == is {
            return;
        }
        if let Some(done) = was {
            if tick >= done.done_tick {
                let tally = if done.comrade {
                    &mut side.comrade_dressings
                } else {
                    &mut side.own_dressings
                };
                tally.finished += 1;
            } else {
                side.note(Fault::DressingDropped, tick, now.unit_id, now.position);
            }
        }
        if let Some(new) = is {
            let tally = if new.comrade {
                &mut side.comrade_dressings
            } else {
                &mut side.own_dressings
            };
            tally.begun += 1;
            // A prisoner stays broken, but he has nothing left to run from.
            let running = now.broken && now.able;
            tally.begun_broken += u32::from(running);
            tally.begun_in_contact += u32::from(contact);
            if running {
                side.note(Fault::DressesWhileBroken, tick, now.unit_id, now.position);
            }
            if new.comrade && contact {
                side.note(
                    Fault::DressesComradeInContact,
                    tick,
                    now.unit_id,
                    now.position,
                );
            }
        }
    }
}

/// One battle's conduct.
#[derive(Clone, Debug, PartialEq)]
pub struct Fought {
    pub sides: BTreeMap<u32, Conduct>,
    /// The longest fighting in which neither side lost a man, in seconds.
    pub longest_without_loss: f64,
}

/// Fights `scenario` to its end on `seed` and returns each side's conduct.
pub fn run_conduct(scenario: Scenario, seed: u32) -> BTreeMap<u32, Conduct> {
    fight(scenario, seed).sides
}

/// Fights `scenario` to its end on `seed`, watching everybody.
pub fn fight(mut scenario: Scenario, seed: u32) -> Fought {
    scenario.seed = seed;
    let has_guns = !scenario.emplaced_weapons.is_empty();
    let mut battle = Battle::new(scenario).expect("preset starts");
    battle.record_shots(true);
    let mut collector = Collector::default();
    let (mut rounds, mut stand_off) = (RoundsCollector::default(), StandOff::default());
    let mut records = Vec::new();
    while battle.result().is_none() {
        battle.step();
        battle.conduct(&mut records);
        collector.men(battle.tick(), &records);
        let shots = battle.take_shot_records();
        rounds.count(&mut collector.sides, &records, &shots);
        let sound = records.iter().filter(|r| r.able && !r.broken).count();
        stand_off.count(battle.tick(), !shots.is_empty(), sound);
        if has_guns {
            collector.guns(battle.tick(), &battle.mounts_for_viewer(&Viewer::AllSeeing));
        }
    }
    Fought {
        sides: collector.sides,
        longest_without_loss: stand_off.longest_seconds(),
    }
}
