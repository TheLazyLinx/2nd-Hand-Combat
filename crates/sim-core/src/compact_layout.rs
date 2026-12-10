//! The compact unit record's layout: field offsets, flag and state bits, and the enum codes that
//! `compact_snapshot::write_units` writes and the browser decodes.
//!
//! Layout (`COMPACT_UNIT_BYTES = 72` bytes per unit, little-endian, naturally aligned), in write
//! order: `x`, `y`, `hp` (`f64`); `id`, `faction`, `shots_fired`, `target_id` (`u32`, target `0`
//! when `None`; see `COMPACT_FLAG_HAS_TARGET`); `elevation`, `movement_multiplier`, `protection`
//! (`0.0` when `None`; see `COMPACT_FLAG_HAS_PROTECTION`), `mobility_factor`, `nutrition`,
//! `hydration`, `needs_factor` (`f32`); then the `behavior`, `surface`, `flags`, and `morale`
//! bytes. Byte 71 (`morale`) packs the morale state code (bits 0-2, `0` = none or private), the
//! prone bit, the injury state (bits 4-5), the bleeding bit, and the crewing-a-mount bit.
//!
//! Invariant: this file is the only definition of the layout. `gen:types` emits it to TypeScript
//! as `COMPACT_LAYOUT`, so `check:types-sync` catches drift. Changing it changes the wire format.

use crate::types::*;

pub const COMPACT_UNIT_BYTES: usize = 72;

pub const COMPACT_OFFSET_X: usize = 0;
pub const COMPACT_OFFSET_Y: usize = 8;
pub const COMPACT_OFFSET_HP: usize = 16;
pub const COMPACT_OFFSET_ID: usize = 24;
pub const COMPACT_OFFSET_FACTION: usize = 28;
pub const COMPACT_OFFSET_SHOTS_FIRED: usize = 32;
pub const COMPACT_OFFSET_TARGET_ID: usize = 36;
pub const COMPACT_OFFSET_ELEVATION: usize = 40;
pub const COMPACT_OFFSET_MOVEMENT_MULTIPLIER: usize = 44;
pub const COMPACT_OFFSET_PROTECTION: usize = 48;
pub const COMPACT_OFFSET_MOBILITY_FACTOR: usize = 52;
pub const COMPACT_OFFSET_NUTRITION: usize = 56;
pub const COMPACT_OFFSET_HYDRATION: usize = 60;
pub const COMPACT_OFFSET_NEEDS_FACTOR: usize = 64;
pub const COMPACT_OFFSET_BEHAVIOR: usize = 68;
pub const COMPACT_OFFSET_SURFACE: usize = 69;
pub const COMPACT_OFFSET_FLAGS: usize = 70;
pub const COMPACT_OFFSET_MORALE: usize = 71;

/// Every field as `(wire name, offset, bytes)`, in write order.
pub const COMPACT_FIELDS: [(&str, usize, usize); 18] = [
    ("x", COMPACT_OFFSET_X, 8),
    ("y", COMPACT_OFFSET_Y, 8),
    ("hp", COMPACT_OFFSET_HP, 8),
    ("id", COMPACT_OFFSET_ID, 4),
    ("faction", COMPACT_OFFSET_FACTION, 4),
    ("shotsFired", COMPACT_OFFSET_SHOTS_FIRED, 4),
    ("targetId", COMPACT_OFFSET_TARGET_ID, 4),
    ("elevation", COMPACT_OFFSET_ELEVATION, 4),
    ("movementMultiplier", COMPACT_OFFSET_MOVEMENT_MULTIPLIER, 4),
    ("protection", COMPACT_OFFSET_PROTECTION, 4),
    ("mobilityFactor", COMPACT_OFFSET_MOBILITY_FACTOR, 4),
    ("nutrition", COMPACT_OFFSET_NUTRITION, 4),
    ("hydration", COMPACT_OFFSET_HYDRATION, 4),
    ("needsFactor", COMPACT_OFFSET_NEEDS_FACTOR, 4),
    ("behavior", COMPACT_OFFSET_BEHAVIOR, 1),
    ("surface", COMPACT_OFFSET_SURFACE, 1),
    ("flags", COMPACT_OFFSET_FLAGS, 1),
    ("morale", COMPACT_OFFSET_MORALE, 1),
];

// The fields tile the record in write order, each naturally aligned, with nothing left over.
const _: () = {
    let mut next = 0;
    let mut i = 0;
    while i < COMPACT_FIELDS.len() {
        let (_, offset, bytes) = COMPACT_FIELDS[i];
        assert!(
            offset == next,
            "compact fields must be contiguous in write order"
        );
        assert!(
            offset % bytes == 0,
            "compact fields must be naturally aligned"
        );
        next = offset + bytes;
        i += 1;
    }
    assert!(
        next == COMPACT_UNIT_BYTES,
        "compact fields must fill the record"
    );
};

pub const COMPACT_FLAG_REVEALED: u8 = 1 << 0;
pub const COMPACT_FLAG_HAS_PROTECTION: u8 = 1 << 1;
pub const COMPACT_FLAG_NUTRITION_SHORTAGE: u8 = 1 << 2;
pub const COMPACT_FLAG_HYDRATION_SHORTAGE: u8 = 1 << 3;
pub const COMPACT_FLAG_HAS_TARGET: u8 = 1 << 4;
/// Kneeling fire posture (ADR 0025); private like the prone bit in byte 71.
pub const COMPACT_FLAG_KNEELING: u8 = 1 << 5;
/// The unit is hostile to the viewer: `mobility_factor`, `nutrition`, `hydration`, and
/// `needs_factor` are written as `0.0` and the shortage flags are clear (fog of war).
pub const COMPACT_FLAG_SUPPLY_WITHHELD: u8 = 1 << 6;
/// The unit is a visible enemy and the player turned "Exact enemy health" off: `hp` is written
/// as `0.0`.
pub const COMPACT_FLAG_HP_WITHHELD: u8 = 1 << 7;

/// Byte 71: the morale state code occupies the low three bits.
pub const COMPACT_MORALE_STATE_MASK: u8 = 0b111;
pub const COMPACT_MORALE_PRONE: u8 = 1 << 3;
pub const COMPACT_INJURY_SHIFT: u8 = 4;
pub const COMPACT_INJURY_MASK: u8 = 0b11 << COMPACT_INJURY_SHIFT;
pub const COMPACT_WOUND_BLEEDING: u8 = 1 << 6;
pub const COMPACT_CREWING_MOUNT: u8 = 1 << 7;

/// Behaviors in code order: `BEHAVIOR_CODES[encode_behavior(b)] == b`.
pub const BEHAVIOR_CODES: [Behavior; 14] = [
    Behavior::Searching,
    Behavior::Investigating,
    Behavior::Advancing,
    Behavior::Engaging,
    Behavior::FallingBack,
    Behavior::Defending,
    Behavior::Dead,
    Behavior::Pinned,
    Behavior::Routing,
    Behavior::Surrendered,
    Behavior::Fled,
    Behavior::Charging,
    Behavior::Melee,
    Behavior::Incapacitated,
];

/// Morale states in code order after `0` (no morale model, or private).
pub const MORALE_STATE_CODES: [MoraleStateKind; 5] = [
    MoraleStateKind::Steady,
    MoraleStateKind::Shaken,
    MoraleStateKind::Pinned,
    MoraleStateKind::Broken,
    MoraleStateKind::Surrendered,
];

pub const INJURY_CODES: [InjuryState; 4] = [
    InjuryState::Healthy,
    InjuryState::LightlyWounded,
    InjuryState::Incapacitated,
    InjuryState::Killed,
];

pub const SURFACE_CODES: [Surface; 5] = [
    Surface::Open,
    Surface::Road,
    Surface::Mud,
    Surface::Brush,
    Surface::Woodland,
];

#[inline]
pub const fn encode_behavior(behavior: &Behavior) -> u8 {
    match behavior {
        Behavior::Searching => 0,
        Behavior::Investigating => 1,
        Behavior::Advancing => 2,
        Behavior::Engaging => 3,
        Behavior::FallingBack => 4,
        Behavior::Defending => 5,
        Behavior::Dead => 6,
        Behavior::Pinned => 7,
        Behavior::Routing => 8,
        Behavior::Surrendered => 9,
        Behavior::Fled => 10,
        Behavior::Charging => 11,
        Behavior::Melee => 12,
        Behavior::Incapacitated => 13,
    }
}

#[inline]
pub const fn encode_injury(injury: InjuryState) -> u8 {
    match injury {
        InjuryState::Healthy => 0,
        InjuryState::LightlyWounded => 1,
        InjuryState::Incapacitated => 2,
        InjuryState::Killed => 3,
    }
}

/// Encodes byte 71: `0` without a morale model, else `1..=5` for the morale state plus the
/// prone bit.
#[inline]
pub const fn encode_morale(state: Option<MoraleStateKind>, prone: bool) -> u8 {
    let code = match state {
        None => 0,
        Some(MoraleStateKind::Steady) => 1,
        Some(MoraleStateKind::Shaken) => 2,
        Some(MoraleStateKind::Pinned) => 3,
        Some(MoraleStateKind::Broken) => 4,
        Some(MoraleStateKind::Surrendered) => 5,
    };
    if prone {
        code | COMPACT_MORALE_PRONE
    } else {
        code
    }
}

#[inline]
pub const fn encode_surface(surface: Surface) -> u8 {
    match surface {
        Surface::Open => 0,
        Surface::Road => 1,
        Surface::Mud => 2,
        Surface::Brush => 3,
        Surface::Woodland => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_tables_match_the_encoders() {
        for (code, behavior) in BEHAVIOR_CODES.iter().enumerate() {
            assert_eq!(encode_behavior(behavior) as usize, code);
        }
        for (i, &state) in MORALE_STATE_CODES.iter().enumerate() {
            assert_eq!(encode_morale(Some(state), false) as usize, i + 1);
        }
        assert_eq!(encode_morale(None, false), 0);
        for (code, &injury) in INJURY_CODES.iter().enumerate() {
            assert_eq!(encode_injury(injury) as usize, code);
        }
        for (code, &surface) in SURFACE_CODES.iter().enumerate() {
            assert_eq!(encode_surface(surface) as usize, code);
        }
    }

    #[test]
    fn byte_71_bit_fields_do_not_overlap() {
        let fields = [
            COMPACT_MORALE_STATE_MASK,
            COMPACT_MORALE_PRONE,
            COMPACT_INJURY_MASK,
            COMPACT_WOUND_BLEEDING,
            COMPACT_CREWING_MOUNT,
        ];
        let mut seen = 0u8;
        for bits in fields {
            assert_eq!(seen & bits, 0, "overlapping byte-71 field {bits:#010b}");
            seen |= bits;
        }
        assert_eq!(seen, u8::MAX, "byte 71 is fully allocated");
        let max_state = encode_morale(Some(MoraleStateKind::Surrendered), false);
        assert_eq!(max_state & !COMPACT_MORALE_STATE_MASK, 0);
    }
}
