//! Fixed-stride little-endian binary snapshot encoder for high-frequency unit state. The record
//! layout, flags, and enum codes live in `compact_layout.rs`.
//!
//! Invariants: `write_units` writes the fields in `COMPACT_FIELDS` order, so the layout's
//! compile-time tiling check also covers this writer. A visible enemy's record carries
//! `COMPACT_FLAG_SUPPLY_WITHHELD` with zeroed mobility and sustainment and no shortage flags,
//! and `COMPACT_FLAG_HP_WITHHELD` with zero HP when exact enemy health is off.

use crate::{
    compact_layout::*, fog::ViewerVisibility, map, terrain::Terrain, types::*, unit::Unit,
};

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
    terrain: Terrain<'_>,
    tick: u32,
    vis: &ViewerVisibility,
    mounts: Option<&crate::mounts::MountSystem>,
    out: &mut Vec<u8>,
) -> usize {
    out.clear();
    out.reserve(vis.visible_count(units.len()) * COMPACT_UNIT_BYTES);
    let mut written = 0usize;
    for (idx, u) in units.iter().enumerate() {
        if !vis.is_index_visible(idx) {
            continue;
        }
        written += 1;
        let hide_private = !vis.is_viewer_unit(idx);
        let show_supply = vis.shows_supply(idx);
        let (needs_factor, mobility_factor, nutrition, hydration) = if show_supply {
            let needs = u.needs_factor();
            (
                needs,
                u.inventory.load_factor() * needs,
                u.sustainment.nutrition,
                u.sustainment.hydration,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        let surface = map::surface(terrain.map, u.nav.position);
        let elevation = terrain.cache.ground_height(terrain.map, u.nav.position);
        let revealed = tick < u.combat.revealed_until;
        let protection = if hide_private {
            None
        } else {
            u.perception
                .target
                .and_then(|id| find_living_unit_by_id(units, id))
                .map(|other| {
                    1.0 - map::shot_fraction_t(
                        terrain,
                        other.nav.position,
                        u.nav.position,
                        other.def,
                        u.def,
                    )
                })
        };
        let target_opt = if hide_private {
            None
        } else {
            u.perception.target
        };
        let mut flags = 0u8;
        if revealed {
            flags |= COMPACT_FLAG_REVEALED;
        }
        if protection.is_some() {
            flags |= COMPACT_FLAG_HAS_PROTECTION;
        }
        let hp = if vis.shows_hp(idx) {
            u.vitals.hp
        } else {
            flags |= COMPACT_FLAG_HP_WITHHELD;
            0.0
        };
        if !show_supply {
            flags |= COMPACT_FLAG_SUPPLY_WITHHELD;
        } else {
            if crate::sustainment::shortage(nutrition) {
                flags |= COMPACT_FLAG_NUTRITION_SHORTAGE;
            }
            if crate::sustainment::shortage(hydration) {
                flags |= COMPACT_FLAG_HYDRATION_SHORTAGE;
            }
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
        let target_id = target_opt.unwrap_or(0);

        out.extend_from_slice(&u.nav.position.x.to_le_bytes());
        out.extend_from_slice(&u.nav.position.y.to_le_bytes());
        out.extend_from_slice(&hp.to_le_bytes());
        out.extend_from_slice(&u.placement.id.to_le_bytes());
        out.extend_from_slice(&u.placement.faction.to_le_bytes());
        out.extend_from_slice(&u.combat.shots.to_le_bytes());
        out.extend_from_slice(&target_id.to_le_bytes());
        out.extend_from_slice(&(elevation as f32).to_le_bytes());
        out.extend_from_slice(&(u.nav.movement_multiplier as f32).to_le_bytes());
        out.extend_from_slice(&(protection.unwrap_or(0.0) as f32).to_le_bytes());
        out.extend_from_slice(&(mobility_factor as f32).to_le_bytes());
        out.extend_from_slice(&(nutrition as f32).to_le_bytes());
        out.extend_from_slice(&(hydration as f32).to_le_bytes());
        out.extend_from_slice(&(needs_factor as f32).to_le_bytes());
        out.push(encode_behavior(&u.combat.behavior));
        out.push(encode_surface(surface));
        out.push(flags);
        let morale_byte = if hide_private {
            0
        } else {
            let base = u.morale.as_ref().map_or(0, |m| {
                encode_morale(Some(m.kind()), m.stance == Stance::Prone)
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
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{definitions::default_factions, Battle};

    fn read_f64(buf: &[u8], off: usize) -> f64 {
        f64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
    }
    fn read_f32(buf: &[u8], off: usize) -> f32 {
        f32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
    }
    fn read_u32(buf: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
    }
    fn read_target_id(rec: &[u8]) -> Option<u32> {
        (rec[70] & COMPACT_FLAG_HAS_TARGET != 0).then(|| read_u32(rec, 36))
    }

    #[test]
    fn compact_binary_encoding_matches_full_snapshot_and_tracks_inventory_changes() {
        let mut map = ArenaMap::flat(16, 8);
        map.surfaces[2 * 16 + 3] = Surface::Mud;
        map.surfaces[2 * 16 + 7] = Surface::Woodland;
        let mut doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
        // Keep unit 1 engaging even if hit first so this test observes post-combat inventory changes.
        doctrine.fallback_hp = Some(0.0);
        let scenario = Scenario {
            map,
            seed: 7,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(60.0),
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "infantry".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "infantry".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        };
        let mut battle = Battle::new(scenario).unwrap();
        let initial_inv = battle.unit_inventory_if_changed(1, 0).expect("initial inv");
        // Inventory starts at version 1 and loads 8 rifle rounds into the tube magazine at start.
        assert_eq!(initial_inv.0, 9);
        assert!(battle.unit_inventory_if_changed(1, initial_inv.0).is_none());
        assert_eq!(
            battle.unit_inventory_if_changed(2, 0).map(|(v, _)| v),
            Some(initial_inv.0)
        );

        for _ in 0..25 {
            battle.step();
        }
        let full = battle.snapshot();
        let mut bytes = Vec::new();
        battle.write_compact_units(&mut bytes);
        assert_eq!(bytes.len(), full.units.len() * COMPACT_UNIT_BYTES);

        for (i, u) in full.units.iter().enumerate() {
            let rec = &bytes[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
            assert_eq!(read_f64(rec, 0), u.position.x);
            assert_eq!(read_f64(rec, 8), u.position.y);
            assert_eq!(read_f64(rec, 16), u.hp.unwrap());
            assert_eq!(read_u32(rec, 24), u.id);
            assert_eq!(read_u32(rec, 28), u.faction);
            assert_eq!(read_u32(rec, 32), u.shots_fired);
            assert_eq!(read_target_id(rec), u.target_id);
            assert!((read_f32(rec, 40) as f64 - u.terrain.elevation).abs() < 1e-5);
            assert!((read_f32(rec, 44) as f64 - u.terrain.movement_multiplier).abs() < 1e-5);
            let flags = rec[70];
            assert_eq!(flags & COMPACT_FLAG_REVEALED != 0, u.terrain.revealed);
            assert_eq!(
                flags & COMPACT_FLAG_HAS_PROTECTION != 0,
                u.terrain.protection.is_some()
            );
            if let Some(prot) = u.terrain.protection {
                assert!((read_f32(rec, 48) as f64 - prot).abs() < 1e-5);
            }
            let sustainment = u.sustainment.as_ref().expect("all-seeing sustainment");
            let mobility = u.mobility_factor.expect("all-seeing mobility");
            assert!((read_f32(rec, 52) as f64 - mobility).abs() < 1e-5);
            assert!((read_f32(rec, 56) as f64 - sustainment.nutrition).abs() < 1e-4);
            assert!((read_f32(rec, 60) as f64 - sustainment.hydration).abs() < 1e-4);
            assert!((read_f32(rec, 64) as f64 - sustainment.needs_factor).abs() < 1e-5);
            assert_eq!(rec[68], encode_behavior(&u.behavior));
            assert_eq!(rec[69], encode_surface(u.terrain.surface));
            assert_eq!(flags & COMPACT_FLAG_SUPPLY_WITHHELD, 0);
            assert_eq!(
                flags & COMPACT_FLAG_NUTRITION_SHORTAGE != 0,
                sustainment.nutrition_shortage
            );
            assert_eq!(
                flags & COMPACT_FLAG_HYDRATION_SHORTAGE != 0,
                sustainment.hydration_shortage
            );
        }

        // After firing shots, every firing unit's inventory version must advance from its
        // battle-start version (all units start identically at 9) and match the snapshot.
        let mut shooters = 0;
        for shooter in full.units.iter().filter(|u| u.shots_fired > 0) {
            shooters += 1;
            let updated = battle
                .unit_inventory_if_changed(shooter.id, initial_inv.0)
                .expect("a firing unit's inventory changes");
            assert!(updated.0 > initial_inv.0);
            assert_eq!(Some(updated.1), shooter.inventory);
            assert!(battle
                .unit_inventory_if_changed(shooter.id, updated.0)
                .is_none());
        }
        assert!(shooters > 0, "at least one unit fired during combat");
    }

    #[test]
    fn compact_encoding_covers_extended_behaviors_morale_stance_and_fog_privacy() {
        assert_eq!(encode_behavior(&Behavior::Pinned), 7);
        assert_eq!(encode_behavior(&Behavior::Routing), 8);
        assert_eq!(encode_behavior(&Behavior::Surrendered), 9);
        assert_eq!(encode_behavior(&Behavior::Fled), 10);
        assert_eq!(encode_behavior(&Behavior::Charging), 11);
        assert_eq!(encode_behavior(&Behavior::Melee), 12);
        assert_eq!(encode_behavior(&Behavior::Incapacitated), 13);
        assert_eq!(encode_injury(InjuryState::Healthy), 0);
        assert_eq!(encode_injury(InjuryState::LightlyWounded), 1);
        assert_eq!(encode_injury(InjuryState::Incapacitated), 2);
        assert_eq!(encode_injury(InjuryState::Killed), 3);

        assert_eq!(encode_morale(None, false), 0);
        assert_eq!(encode_morale(Some(MoraleStateKind::Steady), false), 1);
        assert_eq!(encode_morale(Some(MoraleStateKind::Shaken), false), 2);
        assert_eq!(
            encode_morale(Some(MoraleStateKind::Pinned), true),
            3 | COMPACT_MORALE_PRONE
        );
        assert_eq!(encode_morale(Some(MoraleStateKind::Broken), false), 4);
        assert_eq!(encode_morale(Some(MoraleStateKind::Surrendered), false), 5);

        let doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
        let scenario = Scenario {
            map: ArenaMap::flat(16, 8),
            seed: 3,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(60.0),
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "fr-infantry-1914".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "de-infantry-1914".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        };
        let mut battle = Battle::new(scenario).unwrap();
        // Step once so post_observations is populated and faction 0 sees unit 2.
        battle.step();
        // Force unit 1 into Pinned + Prone to exercise both state bits and prone bit.
        {
            let m = battle.units_mut_for_test()[0]
                .morale
                .as_mut()
                .expect("1914 unit has morale");
            m.pinned = true;
            m.stance = Stance::Prone;
        }
        let mut all_bytes = Vec::new();
        battle.write_compact_units(&mut all_bytes);
        assert_eq!(all_bytes[71], 3 | COMPACT_MORALE_PRONE);
        assert_eq!(all_bytes[COMPACT_UNIT_BYTES + 71], 1);

        // Faction 0 viewer sees its own morale/stance/wound byte, but enemy byte 71 is zeroed.
        {
            let w = battle.units_mut_for_test()[0]
                .vitals
                .wounds
                .as_mut()
                .expect("1914 unit has wounds");
            w.injury = InjuryState::LightlyWounded;
            w.bleeding_rate = 0.5;
        }
        let mut viewer_bytes = Vec::new();
        let written = battle
            .write_compact_units_for_viewer(&Viewer::Faction { faction_id: 0 }, &mut viewer_bytes);
        assert_eq!(written, 2);
        let expected_own =
            3 | COMPACT_MORALE_PRONE | (1 << COMPACT_INJURY_SHIFT) | COMPACT_WOUND_BLEEDING;
        assert_eq!(viewer_bytes[71], expected_own);
        assert_eq!(viewer_bytes[COMPACT_UNIT_BYTES + 71], 0);
    }

    #[test]
    fn compact_encoding_sets_crewing_mount_bit_and_hides_it_from_hostiles() {
        let mut doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
        doctrine.mission = Some(Mission::Hold);
        let scenario = Scenario {
            map: ArenaMap::flat(16, 8),
            seed: 9,
            factions: default_factions(),
            groups: vec![],
            loadouts: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![EmplacedWeaponPlacement {
                id: 1,
                definition_id: "mg-08".into(),
                position: Point { x: 3.5, y: 2.5 },
                facing_rad: 0.0,
                initial_state: MountStateKind::Emplaced,
                initial_faction: Some(0),
                ammo_rounds: 0,
                assigned_group: None,
                ranged_in: None,
            }],
            officer_mode: None,
            time_limit: Some(60.0),
            units: vec![
                UnitPlacement {
                    id: 1,
                    faction: 0,
                    definition_id: "de-mg-crew-1914".into(),
                    position: Point { x: 3.5, y: 2.5 },
                    doctrine: doctrine.clone(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
                UnitPlacement {
                    id: 2,
                    faction: 1,
                    definition_id: "fr-infantry-1914".into(),
                    position: Point { x: 7.5, y: 2.5 },
                    doctrine,
                    group: None,
                    loadout: None,
                    ..Default::default()
                },
            ],
        };
        let mut battle = Battle::new(scenario).unwrap();
        battle.step();
        let mut all_bytes = Vec::new();
        battle.write_compact_units(&mut all_bytes);
        assert_ne!(
            all_bytes[71] & COMPACT_CREWING_MOUNT,
            0,
            "omniscient compact byte must mark seated gunner with COMPACT_CREWING_MOUNT"
        );
        let mut own_bytes = Vec::new();
        battle.write_compact_units_for_viewer(&Viewer::Faction { faction_id: 0 }, &mut own_bytes);
        assert_ne!(own_bytes[71] & COMPACT_CREWING_MOUNT, 0);
        let mut hostile_bytes = Vec::new();
        let written = battle
            .write_compact_units_for_viewer(&Viewer::Faction { faction_id: 1 }, &mut hostile_bytes);
        assert_eq!(written, 2);
        // Unit 1 is hostile to viewer faction 1 -> private byte 71 must be zeroed.
        assert_eq!(hostile_bytes[71], 0);
    }

    #[test]
    fn compact_encoding_preserves_full_unsigned_32bit_target_ids() {
        let doctrine: DoctrineOverrides = crate::catalog().default_doctrine.into();
        for (a_id, b_id) in [(0u32, 0x8000_0002u32), (1u32, u32::MAX)] {
            let scenario = Scenario {
                map: ArenaMap::flat(16, 8),
                seed: 5,
                factions: default_factions(),
                groups: vec![],
                loadouts: vec![],
                objective_zones: vec![],
                emplaced_weapons: vec![],
                officer_mode: None,
                time_limit: Some(60.0),
                units: vec![
                    UnitPlacement {
                        id: a_id,
                        faction: 0,
                        definition_id: "infantry".into(),
                        position: Point { x: 3.5, y: 2.5 },
                        doctrine: doctrine.clone(),
                        group: None,
                        loadout: None,
                        ..Default::default()
                    },
                    UnitPlacement {
                        id: b_id,
                        faction: 1,
                        definition_id: "infantry".into(),
                        position: Point { x: 7.5, y: 2.5 },
                        doctrine: doctrine.clone(),
                        group: None,
                        loadout: None,
                        ..Default::default()
                    },
                ],
            };
            let mut battle = Battle::new(scenario).unwrap();
            battle.step();
            let full = battle.snapshot();
            let mut bytes = Vec::new();
            battle.write_compact_units(&mut bytes);
            assert_eq!(bytes.len(), 2 * COMPACT_UNIT_BYTES);
            for (i, u) in full.units.iter().enumerate() {
                let rec = &bytes[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
                assert_eq!(read_u32(rec, 24), u.id);
                assert_eq!(read_target_id(rec), u.target_id);
                assert!(
                    u.target_id.is_some(),
                    "expected live target for unit {}",
                    u.id
                );
            }
        }
    }
}
