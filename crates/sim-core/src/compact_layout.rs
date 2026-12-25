//! The compact unit record's layout: field offsets, flag and state bits, and the enum codes that
//! `compact_snapshot::write_units` writes and the browser decodes.
//!
//! Layout (`COMPACT_UNIT_BYTES = 48` bytes per unit, little-endian, naturally aligned), in write
//! order: `x`, `y`, `hp` (`f64`); `id`, `faction`, `shots_fired`, `target_id` (`u32`, target `0`
//! when `None`; see `COMPACT_FLAG_HAS_TARGET`); then the `behavior`, `flags`, and `morale` bytes
//! 1 reserved zero byte, and `known_tick` (`u32`: the tick the record describes, earlier than the
//! frame's for a soldier shown as last reported to the Officer Mode commander). The `morale` byte packs the morale state code (bits 0-2, `0` = none
//! or private), the prone bit, the injury state (bits 4-5), the bleeding bit, and the
//! crewing-a-mount bit. The `flags` byte packs has-target, kneeling, supply-withheld,
//! HP-withheld, and the crouched and ducked body bits (ADR 0027).
//!
//! The record holds what the renderer and roster need every frame. What only the inspector
//! panel shows (terrain, protection, sustainment, mobility) travels in the inspected unit's
//! `UnitContactsUpdate` instead, so it is computed for one unit rather than every unit every frame.
//!
//! Invariant: this file is the only definition of the layout. `gen:types` emits it to TypeScript
//! as `COMPACT_LAYOUT`, so `check:types-sync` catches drift. Changing it changes the wire format.

use crate::types::*;

pub const COMPACT_UNIT_BYTES: usize = 48;

pub const COMPACT_OFFSET_X: usize = 0;
pub const COMPACT_OFFSET_Y: usize = 8;
pub const COMPACT_OFFSET_HP: usize = 16;
pub const COMPACT_OFFSET_ID: usize = 24;
pub const COMPACT_OFFSET_FACTION: usize = 28;
pub const COMPACT_OFFSET_SHOTS_FIRED: usize = 32;
pub const COMPACT_OFFSET_TARGET_ID: usize = 36;
pub const COMPACT_OFFSET_BEHAVIOR: usize = 40;
pub const COMPACT_OFFSET_FLAGS: usize = 41;
pub const COMPACT_OFFSET_MORALE: usize = 42;
/// A zero byte that keeps `known_tick` aligned; free for a future per-frame field.
pub const COMPACT_OFFSET_RESERVED: usize = 43;
pub const COMPACT_RESERVED_BYTES: usize = 1;
pub const COMPACT_OFFSET_KNOWN_TICK: usize = 44;

/// Every field as `(wire name, offset, bytes)`, in write order.
pub const COMPACT_FIELDS: [(&str, usize, usize); 12] = [
    ("x", COMPACT_OFFSET_X, 8),
    ("y", COMPACT_OFFSET_Y, 8),
    ("hp", COMPACT_OFFSET_HP, 8),
    ("id", COMPACT_OFFSET_ID, 4),
    ("faction", COMPACT_OFFSET_FACTION, 4),
    ("shotsFired", COMPACT_OFFSET_SHOTS_FIRED, 4),
    ("targetId", COMPACT_OFFSET_TARGET_ID, 4),
    ("behavior", COMPACT_OFFSET_BEHAVIOR, 1),
    ("flags", COMPACT_OFFSET_FLAGS, 1),
    ("morale", COMPACT_OFFSET_MORALE, 1),
    ("reserved", COMPACT_OFFSET_RESERVED, COMPACT_RESERVED_BYTES),
    ("knownTick", COMPACT_OFFSET_KNOWN_TICK, 4),
];

// The fields tile the record in write order, each value naturally aligned (the reserved bytes
// are not a value), with nothing left over.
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
            !bytes.is_power_of_two() || offset.is_multiple_of(bytes),
            "compact fields must be naturally aligned"
        );
        next = offset + bytes;
        i += 1;
    }
    assert!(
        next == COMPACT_UNIT_BYTES,
        "compact fields must fill the record"
    );
    assert!(
        COMPACT_UNIT_BYTES.is_multiple_of(8),
        "records must keep the next record's f64s aligned"
    );
};

/// The unit has a target the viewer may see; `target_id` is meaningful.
pub const COMPACT_FLAG_HAS_TARGET: u8 = 1 << 0;
/// Kneeling fire posture (ADR 0025); private like the prone bit in the `morale` byte.
pub const COMPACT_FLAG_KNEELING: u8 = 1 << 1;
/// The unit is hostile to the viewer: its inventory, sustainment, and mobility are withheld, so
/// the inspector shows them as hidden rather than pending (fog of war).
pub const COMPACT_FLAG_SUPPLY_WITHHELD: u8 = 1 << 2;
/// The unit is a visible enemy and the player turned "Exact enemy health" off: `hp` is written
/// as `0.0`.
pub const COMPACT_FLAG_HP_WITHHELD: u8 = 1 << 3;
/// Crouched below his posture to fit his cover, or to a gun's sights (ADR 0027); private like
/// the posture bits. Never set together with `COMPACT_FLAG_DUCKED`.
pub const COMPACT_FLAG_CROUCHED: u8 = 1 << 4;
/// Ducked below his cover between shots (ADR 0027 Phase 3); private like the posture bits.
pub const COMPACT_FLAG_DUCKED: u8 = 1 << 5;
/// The viewer is not told the unit's own state (posture, wounds, contacts, weapon, target): zeros in
/// those fields mean "not known", never "none". Its morale state is not known either unless the
/// `morale` byte gives one, as it does for the Officer Mode commander's own side.
pub const COMPACT_FLAG_STATE_WITHHELD: u8 = 1 << 6;

/// The `morale` byte: the morale state code occupies the low three bits.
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
pub const MORALE_STATE_CODES: [MoraleStateKind; 6] = [
    MoraleStateKind::Steady,
    MoraleStateKind::Shaken,
    MoraleStateKind::Pinned,
    MoraleStateKind::Broken,
    MoraleStateKind::Surrendered,
    MoraleStateKind::Wary,
];

pub const INJURY_CODES: [InjuryState; 4] = [
    InjuryState::Healthy,
    InjuryState::LightlyWounded,
    InjuryState::Incapacitated,
    InjuryState::Killed,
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

/// Encodes byte 71: `0` without a morale model, else `1..=6` for the morale state plus the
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
        Some(MoraleStateKind::Wary) => 6,
    };
    if prone {
        code | COMPACT_MORALE_PRONE
    } else {
        code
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
    }

    #[test]
    fn morale_byte_bit_fields_do_not_overlap() {
        let fields = [
            COMPACT_MORALE_STATE_MASK,
            COMPACT_MORALE_PRONE,
            COMPACT_INJURY_MASK,
            COMPACT_WOUND_BLEEDING,
            COMPACT_CREWING_MOUNT,
        ];
        let mut seen = 0u8;
        for bits in fields {
            assert_eq!(seen & bits, 0, "overlapping morale-byte field {bits:#010b}");
            seen |= bits;
        }
        assert_eq!(seen, u8::MAX, "the morale byte is fully allocated");
        let max_state = encode_morale(Some(MoraleStateKind::Wary), false);
        assert_eq!(max_state & !COMPACT_MORALE_STATE_MASK, 0);
    }
}
