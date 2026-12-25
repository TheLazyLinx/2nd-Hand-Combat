//! Fixed-stride little-endian binary snapshot encoder for high-frequency unit state. The record
//! layout, flags, and enum codes live in `compact_layout.rs`.
//!
//! Invariants: `write_units` writes the fields in `COMPACT_FIELDS` order, so the layout's
//! compile-time tiling check also covers this writer. It does no terrain or line-of-sight work:
//! that is computed only for the inspected unit (`snapshot::unit_inspection`). A visible enemy's
//! record carries `COMPACT_FLAG_SUPPLY_WITHHELD`, and `COMPACT_FLAG_HP_WITHHELD` with zero HP
//! when exact enemy health is off; `COMPACT_FLAG_STATE_WITHHELD` marks a soldier whose own state
//! the viewer is not told. A soldier known only from a report is written as reported, with
//! the earlier `known_tick` it describes.

use crate::{compact_layout::*, fog::ViewerVisibility, types::*, unit::Unit};

#[inline]
pub(crate) fn find_living_unit_by_id(units: &[Unit], id: u32) -> Option<&Unit> {
    if let Ok(idx) = units.binary_search_by_key(&id, |u| u.placement.id) {
        let u = &units[idx];
        return u.is_present().then_some(u);
    }
    units
        .iter()
        .find(|other| other.placement.id == id && other.is_present())
}

pub(crate) fn write_units(
    units: &[Unit],
    vis: &ViewerVisibility,
    mounts: Option<&crate::mounts::MountSystem>,
    tick: u32,
    out: &mut Vec<u8>,
) -> usize {
    out.clear();
    out.reserve(vis.shown_count(units.len()) * COMPACT_UNIT_BYTES);
    let mut written = 0usize;
    for idx in 0..units.len() {
        let Some((u, known_tick)) = vis.shown(units, idx, tick) else {
            continue;
        };
        written += 1;
        let hide_private = !vis.is_viewer_unit(idx);
        let target_opt = if hide_private {
            None
        } else {
            u.perception.target
        };
        let mut flags = 0u8;
        let hp = if vis.shows_hp(idx) {
            u.vitals.hp
        } else {
            flags |= COMPACT_FLAG_HP_WITHHELD;
            0.0
        };
        if !vis.shows_supply(idx) {
            flags |= COMPACT_FLAG_SUPPLY_WITHHELD;
        }
        if hide_private {
            flags |= COMPACT_FLAG_STATE_WITHHELD;
        }
        if target_opt.is_some() {
            flags |= COMPACT_FLAG_HAS_TARGET;
        }
        if !hide_private
            && u.morale
                .as_ref()
                .is_some_and(|m| m.stance == Stance::Kneeling)
        {
            flags |= COMPACT_FLAG_KNEELING;
        }
        if !hide_private && u.crouch > 0.0 {
            flags |= if u.combat.duck.ducked {
                COMPACT_FLAG_DUCKED
            } else {
                COMPACT_FLAG_CROUCHED
            };
        }
        let target_id = target_opt.unwrap_or(0);

        out.extend_from_slice(&u.nav.position.x.to_le_bytes());
        out.extend_from_slice(&u.nav.position.y.to_le_bytes());
        out.extend_from_slice(&hp.to_le_bytes());
        out.extend_from_slice(&u.placement.id.to_le_bytes());
        out.extend_from_slice(&u.placement.faction.to_le_bytes());
        out.extend_from_slice(&u.combat.shots.to_le_bytes());
        out.extend_from_slice(&target_id.to_le_bytes());
        out.push(encode_behavior(&u.combat.behavior));
        out.push(flags);
        let morale_state = u.morale.as_ref().map(|m| m.kind());
        let morale_byte = if hide_private {
            encode_morale(morale_state.filter(|_| vis.shows_morale(idx)), false)
        } else {
            let base = u.morale.as_ref().map_or(0, |m| {
                encode_morale(morale_state, m.stance == Stance::Prone)
            });
            let injury_bits = encode_injury(u.injury()) << COMPACT_INJURY_SHIFT;
            let bleed_bit = if u.is_bleeding() {
                COMPACT_WOUND_BLEEDING
            } else {
                0
            };
            let crew_bit = if mounts.is_some_and(|ms| ms.is_crewing(idx)) {
                COMPACT_CREWING_MOUNT
            } else {
                0
            };
            base | injury_bits | bleed_bit | crew_bit
        };
        out.push(morale_byte);
        out.extend_from_slice(&[0; COMPACT_RESERVED_BYTES]);
        out.extend_from_slice(&known_tick.to_le_bytes());
    }
    written
}

#[cfg(test)]
#[path = "compact_snapshot_tests.rs"]
mod tests;
