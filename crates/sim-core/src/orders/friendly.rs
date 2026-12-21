//! What the commander knows of his own soldiers, squads, guns and their orders (ADR 0021 §8, "Friendly fog"):
//! live while he can see them himself, otherwise as last seen or last reported.
//!
//! Every squad sends word of its strength, places, guns and orders every
//! `COMMANDER_REPORT_INTERVAL_SECONDS`, and at once on heavy loss or on turning to a contingency plan, with the same voice or runner delay as its contact reports. A squad
//! with nobody left to send word stays as last heard of until he sees it or an order finds it.
//!
//! Invariants:
//! - Presentation only: reads battle state, draws no RNG, and nothing in the simulation reads it.
//! - A report carries the state at dispatch, never at arrival, and never replaces newer knowledge.

use super::{
    compliance::report_deliver_tick,
    friendly_scene::{FriendlyScene, StatusReport},
    intel::COMMANDER_REPORT_INTERVAL_SECONDS,
    known_orders::KnownOrders,
    OrderSubjects, OrderSystem,
};
use crate::{definitions::STEP, map, terrain::Terrain, types::*, unit::Unit};
use std::collections::{BTreeMap, BTreeSet};

/// How often the commander's own view of his men is refreshed (0.25 s).
const LOOK_INTERVAL_TICKS: u32 = 5;

/// `state` as it was at `tick`.
struct Known<T> {
    state: T,
    tick: u32,
}

/// One squad's soldiers, or every soldier in no squad (`group_id` `None`).
struct Squad {
    group_id: Option<u32>,
    members: Vec<usize>,
    next_report_tick: u32,
    reported_effective: usize,
}

#[derive(Default)]
pub(crate) struct FriendlyReports {
    squads: Vec<Squad>,
    /// By unit index; `None` for other factions' soldiers.
    soldiers: Vec<Option<Known<Unit>>>,
    in_sight: Vec<bool>,
    cues: BTreeMap<u32, Known<GroupSnapshot>>,
    guns: BTreeMap<u32, Known<Option<EmplacedWeaponSnapshot>>>,
    orders: KnownOrders,
    pending: Vec<StatusReport>,
    next_look_tick: u32,
    watching: Option<usize>,
}

impl FriendlyReports {
    /// False before the first tick, when everything still stands where the commander deployed it.
    pub(crate) fn started(&self) -> bool {
        !self.soldiers.is_empty()
    }

    /// True while the commander himself sees soldier `idx`.
    pub(crate) fn in_sight(&self, idx: usize) -> bool {
        self.in_sight.get(idx).copied().unwrap_or(false)
    }

    /// Soldier `idx` as last seen or reported, and when that was.
    pub(crate) fn soldier(&self, idx: usize) -> Option<(&Unit, u32)> {
        let known = self.soldiers.get(idx)?.as_ref()?;
        Some((&known.state, known.tick))
    }

    pub(crate) fn cue(&self, group_id: u32) -> Option<&GroupSnapshot> {
        self.cues.get(&group_id).map(|k| &k.state)
    }

    /// Gun `id` as last seen or reported in his own side's hands.
    pub(crate) fn gun(&self, id: u32) -> Option<&EmplacedWeaponSnapshot> {
        self.guns.get(&id)?.state.as_ref()
    }

    /// Every group's orders as he gave them, or last saw or heard of them.
    pub(super) fn orders(&self) -> impl Iterator<Item = &ActiveGroupOrderSnapshot> {
        self.orders.shown()
    }

    /// `order` to `group_id` should have reached it at `tick` (`KnownOrders::sent`).
    pub(super) fn order_sent(
        &mut self,
        order: &CommandOrder,
        group_id: u32,
        subtree: &BTreeSet<u32>,
        tick: u32,
    ) {
        self.orders.sent(order, group_id, subtree, tick);
    }

    /// The squads of `groups` have turned to another plan and send word of it at once.
    pub(super) fn send_word(&mut self, groups: &BTreeSet<u32>) {
        for squad in &mut self.squads {
            if squad.group_id.is_some_and(|g| groups.contains(&g)) {
                squad.next_report_tick = 0;
            }
        }
    }

    /// Takes in the reports that have arrived, what the commander sees, and sends due reports.
    pub(crate) fn step(&mut self, scene: FriendlyScene<'_>, faction: u32, cmd: Option<usize>) {
        if !self.started() {
            self.brief(scene, faction);
        }
        self.deliver(scene.tick);
        let Some(cmd) = cmd.filter(|&i| scene.units[i].can_act()) else {
            self.in_sight.fill(false);
            self.watching = None;
            return;
        };
        if scene.tick >= self.next_look_tick || self.watching != Some(cmd) {
            self.next_look_tick = scene.tick + LOOK_INTERVAL_TICKS;
            self.watching = Some(cmd);
            self.look(scene, faction, cmd);
        }
        self.send_due(scene, faction, cmd);
    }

    /// The commander knows how his force stands when the battle opens.
    fn brief(&mut self, scene: FriendlyScene<'_>, faction: u32) {
        let FriendlyScene { units, tick, .. } = scene;
        let own = |u: &Unit| u.placement.faction == faction;
        self.in_sight = vec![false; units.len()];
        self.soldiers = units
            .iter()
            .map(|u| {
                own(u).then(|| Known {
                    state: u.clone(),
                    tick,
                })
            })
            .collect();
        let mut squads: BTreeMap<Option<u32>, Vec<usize>> = BTreeMap::new();
        for (idx, u) in units.iter().enumerate().filter(|(_, u)| own(u)) {
            squads.entry(u.placement.group).or_default().push(idx);
        }
        let interval = (COMMANDER_REPORT_INTERVAL_SECONDS / STEP).round() as u32;
        for (group_id, members) in squads {
            self.squads.push(Squad {
                reported_effective: effective(units, &members),
                group_id,
                members,
                next_report_tick: tick + interval,
            });
        }
        for gun in scene.mounts.guns_of(faction, units, tick) {
            put(&mut self.guns, gun.id, Some(gun), tick);
        }
        for g in scene
            .scenario
            .groups
            .iter()
            .filter(|g| g.faction == faction)
        {
            if let Some(cue) = scene.formations.cue(g.id, units, tick) {
                put(&mut self.cues, g.id, cue, tick);
            }
            self.learn_orders(scene.orders([g.id]), tick);
        }
    }

    fn learn_orders(&mut self, orders: Vec<(u32, Option<ActiveGroupOrderSnapshot>)>, tick: u32) {
        for (group_id, orders) in orders {
            self.orders.learn(group_id, orders, tick);
        }
    }

    fn deliver(&mut self, tick: u32) {
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].deliver_tick <= tick {
                let report = self.pending.remove(i);
                self.accept(report);
            } else {
                i += 1;
            }
        }
    }

    fn accept(&mut self, report: StatusReport) {
        let tick = report.observed_tick;
        for (idx, state) in report.soldiers {
            let slot = &mut self.soldiers[idx];
            if slot.as_ref().is_none_or(|k| tick > k.tick) {
                *slot = Some(Known { state, tick });
            }
        }
        if let Some(cue) = report.cue {
            put(&mut self.cues, cue.group_id, cue, tick);
        }
        for (id, gun) in report.guns {
            put(&mut self.guns, id, gun, tick);
        }
        self.learn_orders(report.orders, tick);
    }

    /// Refreshes everything the commander himself can see.
    fn look(&mut self, scene: FriendlyScene<'_>, faction: u32, cmd: usize) {
        let FriendlyScene {
            units,
            terrain,
            tick,
            ..
        } = scene;
        let commander = &units[cmd];
        for (idx, u) in units.iter().enumerate() {
            if u.placement.faction != faction {
                continue;
            }
            self.in_sight[idx] = idx == cmd
                || map::detectable_t(
                    terrain,
                    commander.nav.position,
                    u.nav.position,
                    commander.body(),
                    commander.spotting_range(),
                    u.body(),
                    tick < u.combat.revealed_until,
                );
            if self.in_sight[idx] {
                self.soldiers[idx] = Some(Known {
                    state: u.clone(),
                    tick,
                });
            }
        }
        for squad in self.squads.iter().filter_map(|s| s.group_id) {
            if let Some(cue) = scene.formations.cue(squad, units, tick) {
                if scene.leader_in_sight(&cue, &self.in_sight) {
                    put(&mut self.cues, squad, cue, tick);
                }
            }
        }
        let led_in_sight = scene.groups_in_sight(faction, &self.in_sight);
        self.learn_orders(scene.orders(led_in_sight), tick);
        let seen = |i: usize| self.in_sight[i];
        let watched = scene
            .mounts
            .guns_seen_by(commander, &seen, faction, units, terrain, tick);
        for (id, gun) in watched {
            put(&mut self.guns, id, gun, tick);
        }
    }

    /// Sends each squad's routine report, and one at once when it has lost a quarter of its men.
    fn send_due(&mut self, scene: FriendlyScene<'_>, faction: u32, cmd: usize) {
        let FriendlyScene { units, tick, .. } = scene;
        let interval = (COMMANDER_REPORT_INTERVAL_SECONDS / STEP).round() as u32;
        for squad in &mut self.squads {
            let now = effective(units, &squad.members);
            let heavy_loss =
                squad.reported_effective >= 2 && now * 4 <= squad.reported_effective * 3;
            if tick < squad.next_report_tick && !heavy_loss {
                continue;
            }
            let Some(sender) = scene.sender(squad.group_id, &squad.members, cmd) else {
                continue;
            };
            squad.next_report_tick = tick + interval;
            squad.reported_effective = now;
            if squad.members.iter().all(|&i| self.in_sight[i]) {
                continue;
            }
            let arrives =
                report_deliver_tick(Some(&units[sender]), Some(&units[cmd]), scene.terrain, tick);
            self.pending.push(StatusReport {
                orders: scene.orders(scene.chain(squad.group_id)),
                ..scene.report(squad.group_id, &squad.members, faction, arrives, &|id| {
                    held(&self.guns, id, squad.group_id)
                })
            });
        }
    }

    /// Whoever carried an order to `groups` and found nobody fit there also tells, on his return
    /// at `deliver_tick`, how he found those squads.
    pub(crate) fn found_nobody(
        &mut self,
        scene: FriendlyScene<'_>,
        faction: u32,
        groups: &BTreeSet<u32>,
        deliver_tick: u32,
    ) {
        if !self.started() {
            return;
        }
        for squad in &self.squads {
            if squad.group_id.is_some_and(|g| groups.contains(&g)) {
                self.pending.push(StatusReport {
                    orders: scene.orders(groups.iter().copied()),
                    ..scene.report(
                        squad.group_id,
                        &squad.members,
                        faction,
                        deliver_tick,
                        &|id| held(&self.guns, id, squad.group_id),
                    )
                });
            }
        }
    }
}

impl OrderSystem {
    /// What the commander knows of his own side, for his own view once the battle has started;
    /// `None` for every other viewer.
    pub(crate) fn friendly_reports(
        &self,
        viewer: &Viewer,
        units: &[Unit],
    ) -> Option<&FriendlyReports> {
        let Viewer::Commander { unit_id } = viewer else {
            return None;
        };
        let faction = self.config.as_ref()?.player_faction;
        let own = units
            .binary_search_by_key(unit_id, |u| u.placement.id)
            .is_ok_and(|i| units[i].placement.faction == faction);
        Some(&self.intel.friendly).filter(|f| own && f.started())
    }

    pub(super) fn step_friendly_reports(
        &mut self,
        scenario: &Scenario,
        subj: &OrderSubjects<'_>,
        terrain: Terrain<'_>,
    ) {
        let Some(faction) = self.config.as_ref().map(|c| c.player_faction) else {
            return;
        };
        let cmd = self.active_commander_idx(subj.units);
        let scene = FriendlyScene::of(scenario, subj, &self.group_orders, terrain);
        self.intel.friendly.step(scene, faction, cmd);
    }
}

/// Stores `state` unless something at least as new is known.
fn put<T>(known: &mut BTreeMap<u32, Known<T>>, id: u32, state: T, tick: u32) {
    if known.get(&id).is_none_or(|k| tick > k.tick) {
        known.insert(id, Known { state, tick });
    }
}

/// True when gun `id` was last known in the hands of squad `group_id`.
fn held(
    guns: &BTreeMap<u32, Known<Option<EmplacedWeaponSnapshot>>>,
    id: u32,
    group_id: Option<u32>,
) -> bool {
    guns.get(&id)
        .and_then(|k| k.state.as_ref())
        .is_some_and(|g| g.assigned_group == group_id)
}

fn effective(units: &[Unit], members: &[usize]) -> usize {
    members
        .iter()
        .filter(|&&i| units[i].is_combat_effective())
        .count()
}
