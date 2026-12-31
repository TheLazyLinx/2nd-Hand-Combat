//! The fixed-step pipeline. `Battle::step_with` runs each tick as named stages in
//! a fixed order: sustainment, perception, decisions (`decide.rs`), movement, combat, conclusion.
//!
//! Invariants:
//! - The stage order, and the order of work inside each stage, decides every outcome and is
//!   pinned by the outcome fingerprints. Never reorder, merge, or skip work across stages.
//! - Each stage takes its own `Terrain` view. A view is two references, so re-deriving it costs
//!   nothing, and it lets every stage borrow battle fields freely.
//! - RNG draws happen only where they did before the split: wounds, sharing, morale, and combat.

use super::{Battle, StepTimer, IMPACT_RETENTION_TICKS, MAX_RECENT_IMPACTS};
use crate::{
    combat::CombatStage, morale, orders::OrderSubjects, perception, unit::Unit, world::WorldView,
};

impl Battle {
    pub(super) fn step_with<T: StepTimer>(&mut self, timer: &mut T) {
        if self.result.is_some() {
            return;
        }
        self.sustain();
        timer.mark_sustainment();
        self.perceive();
        self.sight_marks.changed().clear();
        timer.mark_perception();
        self.decide();
        timer.mark_decisions();
        self.move_units();
        timer.mark_movement();
        self.resolve_combat(timer);
        self.conclude();
        timer.mark_results();
    }

    /// Advances the tick, then sustainment, wounds, noise decay, and stance transitions.
    fn sustain(&mut self) {
        self.tick += 1;
        for u in &mut self.units {
            crate::sustainment::advance(u);
        }
        crate::wounds::step_tick(&mut self.units, self.tick, &mut self.rng);
        morale::noise::decay(&mut self.units);
        if self.morale.enabled() {
            // Stance changes land before perception so pre- and post-movement sight agree.
            morale::apply_stance_transitions(&mut self.units, self.tick);
        }
    }

    /// Binoculars up or down (from last tick's movement), sight, contact memory, contact sharing,
    /// morale, and the pre-decision steps of orders, mounts, and formations.
    fn perceive(&mut self) {
        crate::optics::update(&mut self.units, &self.moved, self.tick);
        self.command_areas.refresh(&mut self.units);
        let terrain = self.terrain.view(&self.scenario.map);
        self.spatial.rebuild(&self.units);
        // Sight is refreshed every tick for each living unit via the spatial grid; far pairs are
        // sampled on a staggered cadence and otherwise hold last tick's result (perception.rs).
        let world = WorldView {
            units: &self.units,
            spatial: &self.spatial,
            terrain,
            tick: self.tick,
        };
        perception::observe_everyone(
            world,
            &self.post_observations,
            &mut self.sight_marks,
            &mut self.pre_observations,
        );
        for (i, u) in self.units.iter_mut().enumerate() {
            u.perception.cue = self.sight_marks.cue(i);
        }
        // Members set their sights for the range their leader calls (ADR 0030 §3).
        crate::ranging::apply_called_ranges(
            &self.scenario.groups,
            &self.units,
            &mut self.pre_observations,
            &mut self.scratch.calls,
        );
        update_contact_memories(
            &mut self.units,
            &self.pre_observations,
            self.tick,
            &self.scenario.map,
            &mut self.scratch.contacts,
        );
        self.sharing
            .step(&mut self.units, terrain, self.tick, &mut self.rng);
        // Before the stage that breaks men, so that one who takes over this tick is spared as well.
        let officer = self.orders.commander_now(&self.scenario, &self.units);
        self.morale.set_player_officer(officer.map(|(id, _)| id));
        if self.morale.update(
            &mut self.units,
            &self.spatial,
            terrain,
            &self.scenario,
            self.tick,
            &self.moved,
            &self.pre_observations,
            &self.formations,
            &mut self.rng,
        ) {
            // A fled unit leaves the spatial grid immediately so same-tick ally/combat queries
            // never see it even if no unit moves this tick.
            self.spatial.rebuild(&self.units);
        }
        self.orders.step_pre_decisions(
            &self.scenario,
            terrain,
            &self.pre_observations,
            &self.objectives,
            &mut OrderSubjects {
                units: &mut self.units,
                formations: &mut self.formations,
                mounts: &mut self.mounts,
                tick: self.tick,
            },
        );
        self.mounts.step_pre_decisions(&mut self.units, self.tick);
        self.formations.step_pre_decisions(
            &mut self.units,
            &self.scenario,
            terrain,
            &self.pre_observations,
            |i, units| {
                let order = self.orders.directive(i, units, &self.scenario, terrain);
                order.map(|o| o.payload)
            },
            self.tick,
        );
    }

    /// Hands this stage's disobedience and compliance events to the order system, in order.
    pub(super) fn record_compliance(&mut self) {
        let terrain = self.terrain.view(&self.scenario.map);
        for (u_idx, kind) in self.scratch.compliance.drain(..) {
            self.orders.record_compliance(
                u_idx,
                kind,
                &self.scenario,
                &self.units,
                terrain,
                self.tick,
            );
        }
    }

    /// Movement at formation and mount speed, then the mounts follow their crews.
    fn move_units(&mut self) {
        let terrain = self.terrain.view(&self.scenario.map);
        let speed_mults = self
            .mounts
            .combine_speed_multipliers(self.formations.speed_multipliers());
        crate::movement::execute_with(
            &mut self.units,
            terrain,
            &mut self.scratch.search,
            &mut self.scratch.threats,
            self.tick,
            speed_mults,
            &mut self.moved,
        );
        self.mounts.sync_after_movement(&self.units);
        self.earthworks.refresh_cover(&mut self.units, terrain);
    }

    /// Post-movement sight, item actions, fire, and close combat; then compliance events, rifle-pit
    /// digging by those who took no action, and the bounded impact log.
    fn resolve_combat<T: StepTimer>(&mut self, timer: &mut T) {
        let tick = self.tick;
        crate::artillery::schedule(
            &mut self.scenario.map,
            &self.terrain,
            &self.units,
            tick,
            &mut self.rng,
            &mut self.scratch.combat.shells,
        );
        let terrain = self.terrain.view(&self.scenario.map);
        self.recent_impacts
            .retain(|event| event.tick.saturating_add(IMPACT_RETENTION_TICKS) > tick);
        let pads = self.morale.pads();
        let formations = self.formations.enabled().then_some(&mut self.formations);
        let mounts = self.mounts.enabled().then_some(&mut self.mounts);
        crate::combat::execute_with_context(
            CombatStage {
                units: &mut self.units,
                spatial: &mut self.spatial,
                terrain,
                rng: &mut self.rng,
                tick: self.tick,
                pre_observations: &self.pre_observations,
                moved: &self.moved,
                observations: &mut self.post_observations,
                sight_marks: &mut self.sight_marks,
                impacts: &mut self.recent_impacts,
                shot_log: self.shot_log.as_mut(),
                pads,
                melee_radius: self.melee_radius,
                morale: Some(&mut self.morale),
                formations,
                mounts,
                compliance_out: &mut self.scratch.compliance,
                scratch: &mut self.scratch.combat,
            },
            timer,
        );
        if !self.scratch.combat.shells.is_empty() {
            for shot in &self.scratch.combat.shells {
                self.mounts.damage_at(shot);
            }
            if crate::artillery::deform(
                &mut self.scenario.map,
                &mut self.delta,
                &self.scratch.combat.shells,
                self.sight_marks.changed(),
            ) {
                self.terrain
                    .refresh(&self.scenario.map, &self.scratch.combat.shells);
                crate::artillery::update_readouts(
                    &mut self.delta,
                    self.terrain.view(&self.scenario.map),
                    &self.scratch.combat.shells,
                    tick,
                );
                crate::changed_ground::wake(&mut self.units, self.sight_marks.changed());
            }
        }
        self.record_compliance();
        let terrain = self.terrain.view(&self.scenario.map);
        let morale = &self.morale;
        self.earthworks
            .dig(&mut self.units, self.scratch.combat.idle(), terrain, |u| {
                crate::earthworks::facing_toward_threat(u, morale.front(u.placement.faction))
            });
        // Before the cap trims the log, so a busy tick still counts every hit.
        crate::results::tally_shots(
            &mut self.shot_tally,
            &self.scenario,
            &self.units,
            &self.recent_impacts,
            tick,
        );
        if self.recent_impacts.len() > MAX_RECENT_IMPACTS {
            let excess = self.recent_impacts.len() - MAX_RECENT_IMPACTS;
            self.recent_impacts.drain(..excess);
        }
    }

    /// Objective control from post-movement sight, then victory evaluation.
    fn conclude(&mut self) {
        let terrain = self.terrain.view(&self.scenario.map);
        self.objectives
            .step(&self.units, terrain, &self.post_observations, self.tick);
        let stalemate = self.watch_for_stalemate();
        let commanded = self
            .orders
            .active_commander_id()
            .and_then(|_| self.orders.config())
            .map(|config| config.player_faction);
        self.result = crate::results::evaluate(
            &self.scenario,
            &self.units,
            &self.objectives,
            &self.shot_tally,
            self.tick,
            &crate::results::Circumstances {
                stalemate,
                commanded,
                gun_lost: &|i| self.mounts.serves_lost_gun(i, &self.units),
            },
        );
        self.flee_at_the_end();
        self.leaders.note(self.formations.leaders(&self.units));
    }

    /// Once the battle has ended: broken men who reached their edge in its last movement have left
    /// the map, and its figures count them so (#313). Reason and winner stand: a broken man counts
    /// neither as fighting nor, gone or not, against a side's survival.
    pub(super) fn flee_at_the_end(&mut self) {
        let Some(result) = self.result.as_mut() else {
            return;
        };
        if self
            .morale
            .flee_at_the_end(&mut self.units, &self.scenario.map)
        {
            result.factions =
                crate::results::faction_results(&self.scenario, &self.units, &self.shot_tally);
        }
    }
}

/// Folds this tick's sightings into each acting soldier's contact memory and flags a new
/// decision when the picture changed.
/// One sighting as contact memory records it: unit ID, faction, position, spec, observed tick.
pub(super) type ContactObservation = (u32, u32, crate::types::Point, crate::unit::Body, u32);

fn update_contact_memories(
    units: &mut [Unit],
    pre_observations: &[Vec<perception::Sighting>],
    tick: u32,
    map: &crate::types::ArenaMap,
    contacts: &mut Vec<ContactObservation>,
) {
    let (w, h) = (f64::from(map.width), f64::from(map.height));
    for (i, seen) in pre_observations.iter().enumerate() {
        if !units[i].can_act() {
            continue;
        }
        contacts.clear();
        let me = units[i].nav.position;
        contacts.extend(seen.iter().map(|s| {
            let u = &units[s.index];
            (
                u.placement.id,
                u.placement.faction,
                s.position,
                s.body,
                s.observed_tick,
            )
        }));
        let had_target = units[i].perception.target.is_some();
        let changed = units[i].perception.update_observations(tick, contacts);
        // He also notes where he judges each man: along his line of sight at his estimated range
        // (`recognition.rs`, ADR 0030 §3). His area fire and reports use that point; his morale
        // and cover read where he saw the man.
        for s in seen.iter().filter(|s| s.range_error != 0.0) {
            let k = 1.0 + s.range_error;
            let judged = crate::types::Point {
                x: (me.x + (s.position.x - me.x) * k).clamp(0.5, w - 0.5),
                y: (me.y + (s.position.y - me.y) * k).clamp(0.5, h - 0.5),
            };
            let id = units[s.index].placement.id;
            units[i].perception.judge(id, s.observed_tick, judged);
        }
        // Option R: tactics may ignore a switch between visible targets (cadence decides).
        let retarget = had_target && !contacts.is_empty();
        if changed && (units[i].def.tactics.decide_on_retarget || !retarget) {
            units[i].needs_decision = true;
        }
    }
}
