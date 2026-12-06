//! Runtime unit state decomposed into cohesive components (`Vitals`, `NavigationState`,
//! `PerceptionMemory`, `CombatState`, `SustainmentState`, `Inventory`) plus per-slot `WeaponState`.
//!
//! Invariant: unit definitions and starting loadouts are resolved once at construction into
//! static `&'static UnitSpec`, compact `WeaponId` slots, and typed `Inventory` entries.
//! `PerceptionMemory` stores one canonical sorted `threats` list plus `primary_id`.

use crate::{
    definitions::{unit_spec, UnitSpec, WeaponId, TUNING},
    inventory::{Inventory, ItemId},
    melee::MeleeState,
    morale::MoraleState,
    navigation::Route,
    types::*,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreatInfo {
    pub position: Point,
    pub def: &'static UnitSpec,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreatMemory {
    pub id: u32,
    pub faction: u32,
    pub position: Point,
    pub def: &'static UnitSpec,
    /// Simulation tick when the original observer saw this enemy.
    pub tick: u32,
    pub source: ContactSource,
    pub hops: u32,
    pub error_radius: f64,
    pub investigated: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Vitals {
    /// For wound-enabled units (`wounds.is_some()`), `hp` IS Layer 1 `condition` (`0.0..=100.0`,
    /// ADR 0023 §2); for legacy test dummies (`wounds.is_none()`), flat HP.
    pub hp: f64,
    pub max_hp: f64,
    pub wounds: Option<crate::wounds::WoundState>,
}

#[derive(Clone)]
pub(crate) struct NavigationState {
    pub position: Point,
    pub goal: Option<Point>,
    pub patrol_index: usize,
    pub fallback_goal: Option<Point>,
    pub fallback_threat: Option<Point>,
    pub route: Route,
    /// Route preference an order set for the current goal, in place of doctrine (ADR 0021 §7).
    pub route_preference: Option<RoutePreference>,
    pub movement_multiplier: f64,
}

#[derive(Clone, Default)]
pub(crate) struct PerceptionMemory {
    pub target: Option<u32>,
    primary_id: Option<u32>,
    threats: Vec<ThreatMemory>,
    pub last_contact: u32,
}

impl PerceptionMemory {
    /// Updates remembered threats from current-tick observations, expires stale entries,
    /// and updates `target`, `primary_id`, and `last_contact`.
    /// Each contact carries its own `observed_tick`: held far-tier observations preserve their
    /// original sampled tick/position instead of refreshing memory with unseen movement (H1).
    /// Returns `true` when the primary visible target changed.
    pub(crate) fn update_observations(
        &mut self,
        tick: u32,
        contacts: &[(u32, u32, Point, &'static UnitSpec, u32)],
    ) -> bool {
        if let Some(freshest) = contacts.iter().map(|c| c.4).max() {
            self.last_contact = self.last_contact.max(freshest);
        }
        let previous_target = self.target;
        self.threats
            .retain(|memory| tick.saturating_sub(memory.tick) <= TUNING.memory_expiry_ticks);
        for &(id, faction, position, def, observed_tick) in contacts {
            if tick.saturating_sub(observed_tick) > TUNING.memory_expiry_ticks {
                continue;
            }
            if let Some(memory) = self.threats.iter_mut().find(|memory| memory.id == id) {
                if observed_tick > memory.tick
                    || (observed_tick == memory.tick && memory.source != ContactSource::Seen)
                {
                    memory.faction = faction;
                    memory.position = position;
                    memory.def = def;
                    memory.tick = observed_tick;
                    memory.source = ContactSource::Seen;
                    memory.hops = 0;
                    memory.error_radius = 0.0;
                    memory.investigated = false;
                }
            } else {
                self.threats.push(ThreatMemory {
                    id,
                    faction,
                    position,
                    def,
                    tick: observed_tick,
                    source: ContactSource::Seen,
                    hops: 0,
                    error_radius: 0.0,
                    investigated: false,
                });
            }
        }
        self.threats.sort_by_key(|memory| memory.id);
        if let Some(&(id, _, _, _, _)) = contacts.first() {
            self.target = Some(id);
            self.primary_id = Some(id);
            previous_target != Some(id)
        } else {
            self.target = None;
            if self
                .primary_id
                .is_some_and(|id| !self.threats.iter().any(|memory| memory.id == id))
            {
                self.primary_id = None;
            }
            previous_target.is_some()
        }
    }

    pub(crate) fn primary(&self) -> Option<&ThreatMemory> {
        let id = self.primary_id?;
        self.threats.iter().find(|memory| memory.id == id)
    }

    pub(crate) fn mark_primary_investigated(&mut self) {
        if let Some(id) = self.primary_id {
            if let Some(memory) = self.threats.iter_mut().find(|memory| memory.id == id) {
                memory.investigated = true;
            }
        }
    }

    pub(crate) fn fill_threats(&self, out: &mut Vec<ThreatInfo>) {
        out.clear();
        out.extend(self.threats.iter().map(|memory| ThreatInfo {
            position: memory.position,
            def: memory.def,
        }));
    }

    /// Incorporates a shared contact report (ADR 0011).
    /// - Expired reports (`current_tick - observed_tick > memory_expiry_ticks`) are discarded.
    /// - Own `Seen` sightings always supersede reports of the same or older `observed_tick`.
    /// - Among reports, strictly newer `observed_tick` wins, breaking ties by lower `hops`.
    /// - Returns `true` when the report should wake tactical decisions.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn receive_report(
        &mut self,
        current_tick: u32,
        enemy_id: u32,
        enemy_faction: u32,
        position: Point,
        def: &'static UnitSpec,
        observed_tick: u32,
        hops: u32,
        error_radius: f64,
    ) -> bool {
        if current_tick.saturating_sub(observed_tick) > TUNING.memory_expiry_ticks {
            return false;
        }
        if let Some(memory) = self.threats.iter_mut().find(|m| m.id == enemy_id) {
            if memory.source == ContactSource::Seen && memory.tick >= observed_tick {
                return false;
            }
            if memory.source == ContactSource::Reported
                && (memory.tick > observed_tick
                    || (memory.tick == observed_tick && memory.hops <= hops))
            {
                return false;
            }
            memory.faction = enemy_faction;
            memory.position = position;
            memory.def = def;
            memory.tick = observed_tick;
            memory.source = ContactSource::Reported;
            memory.hops = hops;
            memory.error_radius = error_radius;
            memory.investigated = false;
        } else {
            self.threats.push(ThreatMemory {
                id: enemy_id,
                faction: enemy_faction,
                position,
                def,
                tick: observed_tick,
                source: ContactSource::Reported,
                hops,
                error_radius,
                investigated: false,
            });
            self.threats.sort_by_key(|m| m.id);
        }
        if self.target.is_none() {
            let promote = match self.primary() {
                None => true,
                Some(p) => p.id == enemy_id || p.investigated || observed_tick > p.tick,
            };
            if promote {
                self.primary_id = Some(enemy_id);
                return true;
            }
        }
        false
    }

    pub(crate) fn contacts_snapshot(&self, current_tick: u32) -> Vec<ContactSnapshot> {
        self.threats
            .iter()
            .filter(|m| current_tick.saturating_sub(m.tick) <= TUNING.memory_expiry_ticks)
            .map(|m| ContactSnapshot {
                enemy_id: m.id,
                position: m.position,
                source: m.source,
                observed_tick: m.tick,
                age_seconds: current_tick.saturating_sub(m.tick) as f64 * crate::definitions::STEP,
                hops: m.hops,
                error_radius: m.error_radius,
            })
            .collect()
    }

    pub(crate) fn threats_slice(&self) -> &[ThreatMemory] {
        &self.threats
    }

    pub(crate) fn has_better_or_equal(&self, enemy_id: u32, observed_tick: u32, hops: u32) -> bool {
        self.threats.iter().any(|m| {
            m.id == enemy_id
                && (m.tick > observed_tick
                    || (m.tick == observed_tick
                        && (m.source == ContactSource::Seen || m.hops <= hops)))
        })
    }

    #[cfg(test)]
    pub(crate) fn threats(&self) -> &[ThreatMemory] {
        &self.threats
    }

    #[cfg(test)]
    pub(crate) fn remember_for_test(&mut self, position: Point, tick: u32) {
        const SYNTHETIC_ID: u32 = u32::MAX;
        let def = crate::definitions::default_unit_spec();
        if let Some(memory) = self
            .threats
            .iter_mut()
            .find(|memory| memory.id == SYNTHETIC_ID)
        {
            memory.position = position;
            memory.def = def;
            memory.tick = tick;
            memory.source = ContactSource::Seen;
            memory.hops = 0;
            memory.error_radius = 0.0;
            memory.investigated = false;
        } else {
            self.threats.push(ThreatMemory {
                id: SYNTHETIC_ID,
                faction: 1,
                position,
                def,
                tick,
                source: ContactSource::Seen,
                hops: 0,
                error_radius: 0.0,
                investigated: false,
            });
        }
        self.primary_id = Some(SYNTHETIC_ID);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WeaponState {
    pub entry_id: u32,
    pub weapon: WeaponId,
    pub cooldown: u32,
    /// Bayonet fixed (or being fixed) on this weapon (ADR 0015).
    pub bayonet: Option<ItemId>,
    /// Tick from which the fixed bayonet is ready.
    pub bayonet_ready: u32,
    /// Rounds in the magazine (ADR 0016 §3); unused for magazine-less weapons.
    pub loaded: u32,
    /// A per-round reload with setup (revolver cylinder open) is in progress: the weapon cannot
    /// fire until it is full or carried rounds run out (ADR 0017 §4).
    pub reload_in_progress: bool,
    /// Tick when the active reload timed action finishes (for live UI readout).
    pub reload_until: u32,
}

#[derive(Clone)]
pub(crate) struct CombatState {
    pub behavior: Behavior,
    pub shots: u32,
    pub weapons: Vec<WeaponState>,
    pub action_cooldown: u32,
    pub revealed_until: u32,
    pub last_medical: Option<u32>,
    /// Drawn blade and the tick it is fully drawn (ADR 0017 §2); `None` = firearm in use.
    pub blade: Option<(ItemId, u32)>,
    /// Blade currently being sheathed and the tick sheathing finishes (presentation status, L2).
    pub sheathing_blade: Option<(ItemId, u32)>,
    /// Unit ID of the last target fired at and the tick of that shot (`maxShootersPerTarget`).
    pub fire_target: Option<(u32, u32)>,
    /// Active explicit beaten-zone fire order `(center, radius)` (ADR 0019, ADR 0021).
    pub beaten_zone_order: Option<(Point, f64)>,
}

impl CombatState {
    pub(crate) fn from_inventory(inventory: &Inventory) -> Self {
        let weapons = inventory
            .weapon_entries()
            .into_iter()
            .map(|(entry_id, weapon)| WeaponState {
                entry_id,
                weapon,
                cooldown: 0,
                bayonet: None,
                bayonet_ready: 0,
                loaded: 0,
                reload_in_progress: false,
                reload_until: 0,
            })
            .collect();
        Self {
            behavior: Behavior::Searching,
            shots: 0,
            weapons,
            action_cooldown: 0,
            revealed_until: 0,
            last_medical: None,
            blade: None,
            sheathing_blade: None,
            fire_target: None,
            beaten_zone_order: None,
        }
    }

    #[inline]
    pub(crate) fn attack_ready(&self) -> bool {
        self.action_cooldown == 0
    }

    pub(crate) fn weapon_ready(&self, entry_id: u32) -> bool {
        self.action_cooldown == 0
            && self
                .weapons
                .iter()
                .find(|w| w.entry_id == entry_id)
                .is_none_or(|w| w.cooldown == 0)
    }

    pub(crate) fn set_attack_cooldown(&mut self, ticks: u32) {
        self.action_cooldown = self.action_cooldown.max(ticks);
    }

    pub(crate) fn set_weapon_cooldown(&mut self, entry_id: u32, ticks: u32) {
        self.action_cooldown = self.action_cooldown.max(ticks);
        if let Some(state) = self.weapons.iter_mut().find(|w| w.entry_id == entry_id) {
            state.cooldown = state.cooldown.max(ticks);
        }
    }

    pub(crate) fn tick_cooldowns(&mut self) {
        if self.action_cooldown > 0 {
            self.action_cooldown -= 1;
        }
        for state in &mut self.weapons {
            if state.cooldown > 0 {
                state.cooldown -= 1;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SustainmentState {
    pub nutrition: f64,
    pub hydration: f64,
}

#[derive(Clone)]
pub(crate) struct Unit {
    pub placement: UnitPlacement,
    /// Flat resolved doctrine (game default -> faction -> ancestor groups -> unit), computed once at battle start.
    pub doctrine: Doctrine,
    /// Current body/posture spec used by every sight, shot, and movement query. Equals
    /// `standing_def` unless the unit is prone (ADR 0014 §8).
    pub def: &'static UnitSpec,
    /// The unit type's standing spec (resolved from `placement.definition_id`).
    pub standing_def: &'static UnitSpec,
    pub vitals: Vitals,
    pub nav: NavigationState,
    pub perception: PerceptionMemory,
    pub combat: CombatState,
    pub sustainment: SustainmentState,
    pub inventory: Inventory,
    pub needs_decision: bool,
    /// Morale state (ADR 0014); `None` when the unit type has no `MoraleSpec`.
    pub morale: Option<MoraleState>,
    /// Close-combat state (ADR 0015); stays default for units that never strike.
    pub melee: MeleeState,
    /// Transient local physical combat noise (`0.0..=100.0`) attenuating voice range (ADR 0021).
    pub local_noise: f64,
}

impl Unit {
    #[inline]
    pub(crate) fn is_dead(&self) -> bool {
        self.vitals.hp <= 0.0
            || self
                .vitals
                .wounds
                .as_ref()
                .is_some_and(|w| w.injury == InjuryState::Killed)
    }

    #[inline]
    pub(crate) fn is_incapacitated(&self) -> bool {
        !self.is_dead()
            && self
                .vitals
                .wounds
                .as_ref()
                .is_some_and(|w| w.injury == InjuryState::Incapacitated)
    }

    #[inline]
    pub(crate) fn is_lightly_wounded(&self) -> bool {
        !self.is_dead()
            && self
                .vitals
                .wounds
                .as_ref()
                .is_some_and(|w| w.injury == InjuryState::LightlyWounded)
    }

    #[inline]
    pub(crate) fn is_bleeding(&self) -> bool {
        !self.is_dead()
            && self
                .vitals
                .wounds
                .as_ref()
                .is_some_and(|w| w.bleeding_rate > 0.0)
    }

    #[inline]
    pub(crate) fn injury(&self) -> InjuryState {
        if self.is_dead() {
            InjuryState::Killed
        } else {
            self.vitals
                .wounds
                .as_ref()
                .map_or(InjuryState::Healthy, |w| w.injury)
        }
    }

    #[inline]
    pub(crate) fn wound_snapshot(&self) -> Option<WoundSnapshot> {
        self.vitals
            .wounds
            .as_ref()
            .map(|w| w.snapshot(self.vitals.hp))
    }

    /// Alive, on feet (not KIA or incapacitated WIA), and still on the battlefield (not fled).
    #[inline]
    pub(crate) fn is_present(&self) -> bool {
        !self.is_dead() && !self.is_incapacitated() && self.morale.as_ref().is_none_or(|m| !m.fled)
    }

    /// Alive, present, on feet, and not surrendered: may perceive, decide, move, and act.
    #[inline]
    pub(crate) fn can_act(&self) -> bool {
        self.is_present() && self.morale.as_ref().is_none_or(|m| !m.surrendered)
    }

    #[inline]
    pub(crate) fn is_surrendered(&self) -> bool {
        self.morale.as_ref().is_some_and(|m| m.surrendered)
    }

    #[inline]
    pub(crate) fn is_fled(&self) -> bool {
        self.morale.as_ref().is_some_and(|m| m.fled)
    }

    #[inline]
    pub(crate) fn is_broken(&self) -> bool {
        self.morale
            .as_ref()
            .is_some_and(|m| m.band == crate::morale::Band::Broken)
    }

    /// Combat-effective for victory evaluation: can act and is not Broken (ADR 0014 §11).
    #[inline]
    pub(crate) fn is_combat_effective(&self) -> bool {
        self.can_act() && !self.is_broken()
    }

    /// True when this soldier has `proficiency` from either its unit definition default or an
    /// explicit per-unit scenario override (ADR 0022 §4).
    #[inline]
    pub(crate) fn has_proficiency(&self, proficiency: WeaponProficiency) -> bool {
        self.standing_def
            .default_proficiencies
            .contains(&proficiency)
            || self
                .placement
                .proficiencies
                .as_deref()
                .is_some_and(|list| list.contains(&proficiency))
    }

    #[inline]
    pub(crate) fn is_low_hp(&self) -> bool {
        self.vitals.hp <= self.vitals.max_hp * self.doctrine.fallback_hp / 100.0
    }

    #[inline]
    pub(crate) fn needs_factor(&self) -> f64 {
        crate::sustainment::factor(self.sustainment.nutrition, self.sustainment.hydration)
    }

    /// True when the unit's currently equipped weapon has zero ammunition remaining
    /// (loaded plus carried; equals the carried count for magazine-less weapons).
    pub(crate) fn is_out_of_ammo(&self) -> bool {
        self.inventory.held_weapon_spec().is_some() && crate::magazine::rounds_available(self) == 0
    }

    /// True when the unit's currently equipped weapon still has ammunition available.
    pub(crate) fn has_weapon_ammo(&self) -> bool {
        self.inventory.held_weapon_spec().is_some() && crate::magazine::rounds_available(self) > 0
    }

    /// Effective engagement distance capped by the currently held weapon's range.
    #[inline]
    pub(crate) fn effective_engagement_distance(&self) -> f64 {
        let desired = self.doctrine.engagement_distance;
        self.inventory
            .held_weapon_spec()
            .map_or(desired, |weapon| desired.min(weapon.range))
    }

    pub(crate) fn withdrawing(&self) -> bool {
        self.is_low_hp()
            || (self.is_out_of_ammo()
                && self.doctrine.out_of_ammo_behavior == OutOfAmmoBehavior::Withdraw)
    }

    /// Live weapon, magazine, reload, bayonet, and blade readout for snapshots (Phase 18).
    pub(crate) fn weapon_status_snapshot(&self, tick: u32) -> Option<WeaponStatusSnapshot> {
        let held = self.inventory.held_weapon_entry();
        let active_sheathe = self
            .combat
            .sheathing_blade
            .filter(|&(_, until)| tick < until);
        if held.is_none() && self.combat.blade.is_none() && active_sheathe.is_none() {
            return None;
        }
        let (blade_drawn, ready_item_id, blade_switching, sheathing) =
            if let Some((blade_item, ready_tick)) = self.combat.blade {
                (
                    true,
                    Some(crate::inventory::item_spec(blade_item).id.to_owned()),
                    tick < ready_tick,
                    false,
                )
            } else if let Some((blade_item, _)) = active_sheathe {
                (
                    false,
                    Some(crate::inventory::item_spec(blade_item).id.to_owned()),
                    true,
                    true,
                )
            } else {
                (
                    false,
                    held.and_then(|(_, wid)| {
                        crate::inventory::weapon_item(wid).map(|s| s.id.to_owned())
                    }),
                    false,
                    false,
                )
            };
        let (magazine_loaded, magazine_capacity, reloading, fixed_bayonet, bayonet_switching) =
            if let Some((entry_id, weapon_id)) = held {
                let mag = crate::definitions::weapon_spec(weapon_id).magazine;
                let state = self.combat.weapons.iter().find(|w| w.entry_id == entry_id);
                let loaded = mag.and_then(|_| state.map(|s| s.loaded));
                let capacity = mag.map(|m| m.capacity);
                let reloading = mag.is_some()
                    && !blade_drawn
                    && !sheathing
                    && state.is_some_and(|s| s.reload_in_progress || tick < s.reload_until);
                let bayonet = state.and_then(|s| {
                    s.bayonet
                        .map(|b| crate::inventory::item_spec(b).id.to_owned())
                });
                let fixing = state.is_some_and(|s| s.bayonet.is_some() && tick < s.bayonet_ready);
                (loaded, capacity, reloading, bayonet, fixing)
            } else {
                (None, None, false, None, false)
            };
        Some(WeaponStatusSnapshot {
            ready_item_id,
            blade_drawn,
            magazine_loaded,
            magazine_capacity,
            reloading,
            fixed_bayonet,
            switching: blade_switching || bayonet_switching,
            sheathing,
        })
    }

    pub(crate) fn from_placement(
        placement: UnitPlacement,
        doctrine: Doctrine,
        loadouts: &[NamedLoadout],
    ) -> Result<Self, String> {
        let def = unit_spec(&placement.definition_id)
            .ok_or_else(|| format!("Unknown unit definition `{}`.", placement.definition_id))?;
        let inventory = match &placement.loadout {
            None => Inventory::from_static_loadout(
                def.default_loadout,
                def.max_weight_grams,
                def.max_stowed_volume_ml,
            )
            .map_err(|e| format!("Invalid default loadout: {e:?}"))?,
            Some(UnitLoadout::Named { name }) => {
                let named = loadouts
                    .iter()
                    .find(|l| l.name == *name)
                    .ok_or_else(|| format!("Unknown scenario loadout `{name}`."))?;
                Inventory::from_loadout(
                    &named.entries,
                    def.max_weight_grams,
                    def.max_stowed_volume_ml,
                )
                .map_err(|e| format!("Invalid scenario loadout `{name}`: {e:?}"))?
            }
            Some(UnitLoadout::Inline { entries }) => {
                Inventory::from_loadout(entries, def.max_weight_grams, def.max_stowed_volume_ml)
                    .map_err(|e| format!("Invalid inline loadout: {e:?}"))?
            }
        };
        let combat = CombatState::from_inventory(&inventory);
        let (wounds, start_hp) = match def.wounds {
            Some(spec) => {
                let (state, ceiling) =
                    crate::wounds::WoundState::new(spec, placement.non_battle_condition);
                let initial = placement
                    .starting_condition
                    .unwrap_or(ceiling)
                    .clamp(1.0, ceiling.min(def.max_hp));
                (Some(state), initial)
            }
            None => (
                None,
                placement
                    .starting_condition
                    .unwrap_or(def.max_hp)
                    .clamp(1.0, def.max_hp),
            ),
        };
        let mut unit = Self {
            vitals: Vitals {
                hp: start_hp,
                max_hp: def.max_hp,
                wounds,
            },
            nav: NavigationState {
                position: placement.position,
                goal: None,
                patrol_index: 0,
                fallback_goal: None,
                fallback_threat: None,
                route: Route::default(),
                route_preference: None,
                movement_multiplier: 0.0,
            },
            perception: PerceptionMemory::default(),
            combat,
            sustainment: SustainmentState {
                nutrition: 100.0,
                hydration: 100.0,
            },
            inventory,
            def,
            standing_def: def,
            doctrine,
            placement,
            needs_decision: true,
            morale: def.morale.map(MoraleState::new),
            melee: MeleeState::default(),
            local_noise: 0.0,
        };
        crate::magazine::fill_at_start(&mut unit);
        Ok(unit)
    }

    #[cfg(test)]
    pub(crate) fn new(placement: UnitPlacement) -> Self {
        let mut doctrine = crate::definitions::catalog().default_doctrine;
        doctrine.apply_overrides(&placement.doctrine);
        Self::from_placement(placement, doctrine, &[]).expect("valid test unit placement")
    }
}
