//! Game-wide catalog definitions for crew-served heavy machine guns & mounts (ADR 0022 §1).
//!
//! Invariant: all ballistic, cooling, jam, and handling constants live here as data-driven
//! `MountSpec` tables; scenarios only reference mounts by static string ID.

use crate::{
    ballistics::{Ballistics, Sights},
    definitions::ww1::{BALLE_D_DRAG_PER_M, ITEM_792_MAUSER, ITEM_8MM_LEBEL, S_PATRONE_DRAG_PER_M},
    inventory::{item_spec, ItemId},
    types::EmplacedWeaponDefinition,
};

/// Static specification of one crew-served emplaced weapon and its physical mount (ADR 0022 §1).
#[derive(Debug)]
pub(crate) struct MountSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub mount_name: &'static str,
    pub mass_kg: f64,
    pub ammo_item: ItemId,
    pub feed_capacity: u32,
    pub damage: f64,
    pub range: f64,
    pub max_range: f64,
    pub burst_rounds: u32,
    /// Shortest time from one burst's start to the next's (× untrained and morale multipliers).
    pub cycle_seconds: f64,
    /// Cyclic rate in rounds per minute: the cadence of rounds within a burst (ADR 0029).
    pub cyclic_rpm: u32,
    pub dispersion_moa: f64,
    pub muzzle_height: f64,
    pub traverse_half_arc_deg: f64,
    pub reload_solo_seconds: f64,
    pub reload_with_loader_seconds: f64,
    pub water_cooled: bool,
    pub heat_per_burst: f64,
    pub cool_per_second: f64,
    /// Air-cooled overheat forced pause (ADR 0022 Q2: `Some(95.0)` for St-Étienne, `None` for MG 08).
    pub overheat_threshold: Option<f64>,
    pub overheat_pause_seconds: f64,
    pub jam_chance_cool: f64,
    pub jam_chance_hot: f64,
    pub hot_heat_threshold: f64,
    pub clear_jam_seconds: f64,
    pub setup_seconds: f64,
    pub pack_seconds: f64,
    pub pivot_seconds: f64,
    pub drag_speed_solo: f64,
    pub drag_speed_crew: f64,
    /// Exterior ballistics; the sights are laid for the ranged aim point (ADR 0030).
    pub ballistics: Ballistics,
}

/// The gunner's eye sits this far above the bore when laying the gun through its sights
/// (ADR 0027 Phase 2).
pub(crate) const GUN_SIGHT_ABOVE_BORE_M: f64 = 0.10;

/// Shortest time to shift a field gun's trail, however small the change (s, provisional).
const TRAIL_SHIFT_MIN_S: f64 = 2.0;

impl MountSpec {
    pub(crate) fn field_gun(&self) -> bool {
        matches!(self.id, "canon-75" | "fk-77")
    }
    pub(crate) fn proficiency(&self) -> crate::types::WeaponProficiency {
        use crate::types::WeaponProficiency;
        if self.field_gun() {
            WeaponProficiency::FieldArtillery
        } else {
            WeaponProficiency::HeavyMg
        }
    }

    /// Seconds a trained crew takes to turn the mount by `angle_rad` (not negative). A field gun's
    /// trail is shifted a little for a small change and carried round for a large one, which takes
    /// the full `pivot_seconds` from a quarter turn on; a machine gun is lifted and set down
    /// again whatever the angle.
    pub(crate) fn turn_seconds(&self, angle_rad: f64) -> f64 {
        if !self.field_gun() {
            return self.pivot_seconds;
        }
        let share = (angle_rad / std::f64::consts::FRAC_PI_2).min(1.0);
        TRAIL_SHIFT_MIN_S + (self.pivot_seconds - TRAIL_SHIFT_MIN_S) * share
    }

    /// Height of the gun's sights above the ground: where its gunner's eye must be to lay it.
    #[inline]
    pub(crate) fn sight_height(&self) -> f64 {
        self.muzzle_height + GUN_SIGHT_ABOVE_BORE_M
    }

    #[inline]
    pub(crate) fn traverse_half_arc_rad(&self) -> f64 {
        self.traverse_half_arc_deg.to_radians()
    }
}

// Provisional gameplay calibration matching ADR 0022 §1 and approved Open Question 2.
pub(crate) const MG_08: MountSpec = MountSpec {
    id: "mg-08",
    name: "MG 08",
    mount_name: "Schlitten 08 sled",
    mass_kg: 62.0,
    ammo_item: ITEM_792_MAUSER,
    feed_capacity: 250,
    damage: 55.0,
    range: 800.0,
    max_range: 1200.0,
    burst_rounds: 6,
    cycle_seconds: 0.70,
    // Provisional (ADR 0029): within the sourced 450–600 rpm.
    cyclic_rpm: 480,
    dispersion_moa: 3.5,
    muzzle_height: 0.45,
    traverse_half_arc_deg: 25.0,
    reload_solo_seconds: 7.5,
    reload_with_loader_seconds: 4.5,
    water_cooled: true,
    heat_per_burst: 2.5,
    cool_per_second: 3.0,
    overheat_threshold: None,
    overheat_pause_seconds: 0.0,
    jam_chance_cool: 0.002,
    jam_chance_hot: 0.012,
    hot_heat_threshold: 70.0,
    clear_jam_seconds: 3.5,
    // Provisional (ADR 0029): lifting and bedding a 62 kg sled is a deliberate commitment; the
    // sector pivot stays quick.
    setup_seconds: 30.0,
    pack_seconds: 25.0,
    pivot_seconds: 4.0,
    drag_speed_solo: 0.35,
    drag_speed_crew: 0.65,
    // S-Patrone; muzzle velocity as from the Gewehr 98's 740 mm barrel (provisional for the
    // MG 08's 721 mm barrel).
    ballistics: Ballistics {
        muzzle_velocity: 878.0,
        drag_per_metre: S_PATRONE_DRAG_PER_M,
        sights: Sights::Ranged,
    },
};

pub(crate) const ST_ETIENNE_1907: MountSpec = MountSpec {
    id: "st-etienne-1907",
    name: "St-Étienne Mle 1907",
    mount_name: "Mle 1907 tripod",
    mass_kg: 51.0,
    ammo_item: ITEM_8MM_LEBEL,
    feed_capacity: 24,
    damage: 55.0,
    range: 700.0,
    max_range: 1100.0,
    burst_rounds: 5,
    cycle_seconds: 0.80,
    // Provisional (ADR 0029): a service setting of the hydraulic regulator (about 8 to 600–650
    // rpm), not a fixed property of the gun.
    cyclic_rpm: 400,
    dispersion_moa: 4.5,
    muzzle_height: 0.70,
    traverse_half_arc_deg: 30.0,
    reload_solo_seconds: 3.5,
    reload_with_loader_seconds: 2.0,
    water_cooled: false,
    // Owner decision (#179): heated so that it waits to cool about half as long as at 10.0.
    heat_per_burst: 6.5,
    cool_per_second: 1.8,
    overheat_threshold: Some(95.0),
    overheat_pause_seconds: 4.0,
    jam_chance_cool: 0.015,
    jam_chance_hot: 0.080,
    hot_heat_threshold: 70.0,
    clear_jam_seconds: 6.0,
    // Provisional (ADR 0029): the 51 kg tripod, as for the MG 08 sled.
    setup_seconds: 25.0,
    pack_seconds: 20.0,
    pivot_seconds: 3.5,
    drag_speed_solo: 0.40,
    drag_speed_crew: 0.72,
    // Balle D at the rifle's 700 m/s (provisional for the gun's barrel).
    ballistics: Ballistics {
        muzzle_velocity: 700.0,
        drag_per_metre: BALLE_D_DRAG_PER_M,
        sights: Sights::Ranged,
    },
};

// Single-shot mounts use their own finite shell reserve. No belt feeds or MG heat cycle.
const CANON: MountSpec = MountSpec {
    id: "canon-75",
    name: "Canon de 75",
    mount_name: "Field carriage",
    mass_kg: 1140.,
    feed_capacity: 1,
    damage: 100.,
    range: 1000.,
    max_range: 1500.,
    burst_rounds: 1,
    cycle_seconds: 4.,
    cyclic_rpm: 15,
    muzzle_height: 1.05,
    traverse_half_arc_deg: 3.,
    reload_solo_seconds: 10.,
    reload_with_loader_seconds: 4.,
    heat_per_burst: 0.,
    jam_chance_cool: 0.,
    jam_chance_hot: 0.,
    water_cooled: false,
    setup_seconds: 30.,
    pack_seconds: 30.,
    pivot_seconds: 6.,
    drag_speed_crew: 0.35,
    drag_speed_solo: 0.05,
    ballistics: Ballistics {
        muzzle_velocity: 500.,
        drag_per_metre: 0.00015,
        sights: Sights::Ranged,
    },
    ..MG_08
};
const FK: MountSpec = MountSpec {
    id: "fk-77",
    name: "7.7 cm FK 96 n.A.",
    mass_kg: 1020.,
    cycle_seconds: 5.,
    reload_with_loader_seconds: 5.,
    traverse_half_arc_deg: 4.,
    ..CANON
};
pub(crate) const MOUNT_SPECS: [&MountSpec; 4] = [&MG_08, &ST_ETIENNE_1907, &CANON, &FK];

/// Untrained soldier penalty multipliers on heavy MGs (ADR 0022 §4).
pub(crate) const UNTRAINED_CYCLE_MULT: f64 = 2.0;
pub(crate) const UNTRAINED_RELOAD_MULT: f64 = 2.0;
pub(crate) const UNTRAINED_DISPERSION_MULT: f64 = 1.6;
pub(crate) const UNTRAINED_HANDLING_MULT: f64 = 1.8;

pub(crate) fn mount_spec(id: &str) -> Option<&'static MountSpec> {
    MOUNT_SPECS.iter().copied().find(|s| s.id == id)
}

pub(crate) fn emplaced_weapon_definitions() -> Vec<EmplacedWeaponDefinition> {
    MOUNT_SPECS
        .iter()
        .map(|m| EmplacedWeaponDefinition {
            id: m.id.into(),
            name: m.name.into(),
            mount_name: m.mount_name.into(),
            mass_kg: m.mass_kg,
            ammo_item_id: if m.field_gun() {
                format!("{}-shell", m.id)
            } else {
                item_spec(m.ammo_item).id.into()
            },
            feed_capacity: m.feed_capacity,
            range: m.range,
            max_range: m.max_range,
            burst_rounds: m.burst_rounds,
            cycle_seconds: m.cycle_seconds,
            dispersion_moa: m.dispersion_moa,
            muzzle_height: m.muzzle_height,
            traverse_half_arc_deg: m.traverse_half_arc_deg,
            water_cooled: m.water_cooled,
            setup_seconds: m.setup_seconds,
            pack_seconds: m.pack_seconds,
            pivot_seconds: m.pivot_seconds,
            drag_speed_solo: m.drag_speed_solo,
            drag_speed_crew: m.drag_speed_crew,
            nation: None,
        })
        .collect()
}
