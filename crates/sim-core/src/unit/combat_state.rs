//! A soldier's weapon slots and per-tick combat state: cooldowns, reveal, drawn blade, fire target,
//! any beaten-zone order, his aim in progress, and the gun he lays and his ducking (ADR 0027).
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

/// Ducking behind cover between shots (ADR 0027 Phase 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DuckState {
    /// Down behind his cover: hidden from his threat, not looking, not firing.
    pub ducked: bool,
    /// Tick he is back on his weapon after rising from a duck.
    pub risen_tick: u32,
    /// Seated gunners only, written by the mount system each tick: the gun has something to
    /// fire at (an enemy he knows in range or a beaten-zone order) and is not holding fire.
    pub gun_wants_up: bool,
    /// Seated gunners only: the gun holds fire under `HoldFire` discipline, unreleased; its crew
    /// lies concealed and the gunner keeps no watch over the parapet.
    pub gun_holding_fire: bool,
    /// Seated gunners only: tick the gun can fire again (reload, jam, cooling, burst pause).
    pub gun_busy_until: u32,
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
    /// Rounds fired at a suspected spot since his last aimed shot (`aim/blind.rs`).
    pub blind_fire: Option<crate::aim::BlindFire>,
    /// Line-up and aim in progress (ADR 0026 §1); unused by soldiers without an aiming skill.
    pub aim: AimState,
    /// Height of the sights of the emplaced gun this soldier is seated at as gunner, refreshed
    /// each tick by the mount system (ADR 0027 Phase 2); `None` when not laying a gun.
    pub gun_sight: Option<f64>,
    /// The steel shield of the field gun he is beside, refreshed each tick by the mount system
    /// (ADR 0034): it stops rounds from the front before they reach him.
    pub gun_shield: Option<crate::mounts::Plate>,
    /// Crewing a gun on the move: the ID of the gunner dragging it and how he is moving, which the
    /// crew match so that they stay with him; refreshed each tick by the mount system (ADR 0022 §7).
    pub drags_with: Option<(u32, crate::morale::approach::Approach)>,
    /// He keeps his place in a formation whatever the cover (`formationOverCover`), so he marches
    /// upright; refreshed each tick by the formation system, never set in Loose (ADR 0018 §3).
    pub close_order: bool,
    /// The ground his voice covers as a leader; a circle for everyone else (`command.rs`).
    pub command_area: crate::command::CommandArea,
    pub duck: DuckState,
    /// Field dressing in progress (ADR 0031 §2): no other action until it is done.
    pub dressing: Option<crate::wounds::dressing::Dressing>,
    /// The bleeding comrade he is on his way to, by unit index; chosen each tick (`battle::aid`).
    pub aiding: Option<usize>,
    /// The finished rifle-pit scrape he is in, refreshed after movement (ADR 0031 §5).
    pub scrape: Option<crate::earthworks::ScrapeCover>,
    /// Share of his cell's scrape done, on a tick he dug it (ADR 0031 §5); `None` otherwise.
    pub digging: Option<f64>,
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
            blind_fire: None,
            aim: AimState::default(),
            gun_sight: None,
            gun_shield: None,
            drags_with: None,
            close_order: false,
            command_area: Default::default(),
            duck: DuckState::default(),
            dressing: None,
            aiding: None,
            scrape: None,
            digging: None,
        }
    }

    #[inline]
    pub(crate) fn attack_ready(&self) -> bool {
        self.action_cooldown == 0
    }

    /// Busy with nothing but working a weapon's action after a shot, which he can leave off to
    /// strike (ADR 0015 §4); a reload, a bayonet or a dressing keeps his hands.
    pub(crate) fn only_cycling(&self) -> bool {
        self.action_cooldown > 0
            && self
                .weapons
                .iter()
                .any(|w| w.cooldown >= self.action_cooldown)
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
