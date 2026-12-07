//! A soldier's weapon slots and per-tick combat state: cooldowns, reveal, drawn blade, fire target,
//! any beaten-zone order, and his aim in progress.
//!
//! Invariant: one `WeaponState` per carried weapon entry, built once from the inventory.

use crate::{
    aim::timing::AimState,
    definitions::WeaponId,
    inventory::{Inventory, ItemId},
    types::*,
};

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
    /// Line-up and aim in progress (ADR 0026 §1); unused by soldiers without an aiming skill.
    pub aim: AimState,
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
            aim: AimState::default(),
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
