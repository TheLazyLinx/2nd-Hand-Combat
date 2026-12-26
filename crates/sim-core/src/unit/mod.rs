//! Runtime unit state decomposed into cohesive components (`Vitals`, `NavigationState`,
//! `PerceptionMemory`, `CombatState`, `SustainmentState`, `Inventory`) and the `Unit` that
//! owns them, with its presence and withdrawal queries. Contact memory lives in
//! `perception_memory.rs`; weapon and action state in `combat_state.rs`.
//!
//! Invariant: unit definitions and starting loadouts are resolved once at construction into
//! static `&'static UnitSpec`, compact `WeaponId` slots, and typed `Inventory` entries.

mod body;
mod combat_state;
mod perception_memory;

pub(crate) use body::Body;
pub(crate) use combat_state::CombatState;
pub(crate) use perception_memory::{ContactReport, PerceptionMemory, ThreatInfo, ThreatMemory};

use crate::{
    definitions::{unit_spec, UnitSpec},
    inventory::Inventory,
    melee::MeleeState,
    morale::MoraleState,
    navigation::Route,
    types::*,
};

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
    /// Where he is stepping, if he stands, to shoot past a friend (ADR 0019 §4).
    pub side_step: Option<Point>,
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
    /// Current posture spec. Equals `standing_def` unless the unit is prone (ADR 0014 §8) or
    /// kneeling (ADR 0025). Sight, shot, and hit geometry read `body()`, which lowers it by
    /// `crouch` (ADR 0027).
    pub def: &'static UnitSpec,
    /// The unit type's standing spec (resolved from `placement.definition_id`).
    pub standing_def: &'static UnitSpec,
    /// Metres the body is lowered from `def` to fit cover or lay a gun (ADR 0027); see `body()`.
    pub crouch: f64,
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

    /// May use his hands on his own wound: any man who can act, and a prisoner.
    #[inline]
    pub(crate) fn can_dress_himself(&self) -> bool {
        self.is_present() && (self.is_surrendered() || !self.is_broken())
    }

    /// On his way somewhere: he has a goal and is farther from it than `advance_arrive_distance`.
    /// A man who has reached his goal keeps it until his next decision (#129); from the tick he
    /// arrives he no longer counts as moving.
    #[inline]
    pub(crate) fn en_route(&self) -> bool {
        self.nav.goal.is_some_and(|g| {
            g.distance(self.nav.position) > crate::definitions::TUNING.advance_arrive_distance
        })
    }

    /// Where he is going, when that is farther than a shift to cover nearby.
    pub(crate) fn marching_to(&self) -> Option<Point> {
        self.nav
            .goal
            .filter(|g| g.distance(self.nav.position) > self.def.tactics.reposition_radius)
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

    /// Broken, but stopping beside a leader who steadies him (ADR 0014 §6).
    #[inline]
    pub(crate) fn heeds_leader(&self) -> bool {
        self.morale.as_ref().is_some_and(|m| m.heeds_leader)
    }

    #[inline]
    pub(crate) fn is_shaken(&self) -> bool {
        self.morale
            .as_ref()
            .is_some_and(|m| m.band == crate::morale::Band::Shaken)
    }

    /// Rallied after breaking, and still Shaken: he stays where he was steadied (ADR 0014 §6).
    #[inline]
    pub(crate) fn is_shaken_since_rallying(&self) -> bool {
        self.is_shaken() && self.morale.as_ref().is_some_and(|m| m.rallied.is_some())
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
        self.placement
            .proficiencies
            .as_deref()
            .unwrap_or(self.standing_def.default_proficiencies)
            .contains(&proficiency)
    }

    /// The body every sight, shot, and hit query reads: the posture `def` lowered by `crouch`.
    #[inline]
    pub(crate) fn body(&self) -> Body {
        Body {
            spec: self.def,
            crouch: self.crouch,
        }
    }

    /// How far he spots a conspicuity-1.0 target: his posture's naked-eye range, or his
    /// binoculars' while he has them up (ADR 0028). Observer-side only: kept out of `Body`, which
    /// per-target sight queries build for every pair, so they never touch `perception`.
    #[inline]
    pub(crate) fn spotting_range(&self) -> f64 {
        self.def.spotting_range.max(self.perception.optics_range)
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

    /// Live weapon, magazine, reload, bayonet, and blade readout for snapshots.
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
                side_step: None,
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
            crouch: 0.0,
            doctrine,
            placement,
            needs_decision: true,
            morale: def.morale.map(MoraleState::new),
            melee: MeleeState::default(),
            local_noise: 0.0,
        };
        crate::morale::posture::start_in_doctrine_posture(&mut unit);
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
