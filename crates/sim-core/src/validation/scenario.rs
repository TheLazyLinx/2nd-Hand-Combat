//! Draft and start validation of a scenario under `ModeRules`: located errors that block a start
//! and warnings that do not.

use super::*;

/// Validates a scenario against engine rules plus optional mode-level limits.
pub fn validate_scenario_with_rules(
    s: &Scenario,
    for_start: bool,
    rules: &ModeRules,
) -> Validation {
    if let Some((code, message)) = structural_problem(s) {
        return Validation {
            valid: false,
            issues: vec![ValidationIssue {
                code,
                message: message.into(),
                unit_id: None,
            }],
        };
    }
    let mut issues = Vec::new();
    let mut add = |code: IssueCode, message: String, unit_id| {
        issues.push(ValidationIssue {
            code,
            message,
            unit_id,
        });
    };
    if s.factions.len() < 2 {
        add(
            IssueCode::TooFewFactions,
            "At least two distinct factions are required.".into(),
            None,
        );
    }
    let mut faction_ids = HashSet::new();
    for faction in &s.factions {
        if !faction_ids.insert(faction.id) {
            add(
                IssueCode::DuplicateFactionId,
                "Faction IDs must be unique.".into(),
                None,
            );
        }
        if faction.name.trim().is_empty() || faction.name.len() > 64 {
            add(
                IssueCode::InvalidFactionName,
                "Faction names must be non-empty and at most 64 characters.".into(),
                None,
            );
        }
        if faction.color > 0x00FF_FFFF {
            add(
                IssueCode::InvalidFactionColor,
                "Faction colors must be valid 24-bit RGB values.".into(),
                None,
            );
        }
    }
    if let Some(limit) = s.time_limit {
        if !limit.is_finite() || !(1.0..=3600.0).contains(&limit) {
            add(
                IssueCode::InvalidTimeLimit,
                "Time limit must be between 1 and 3600 seconds.".into(),
                None,
            );
        }
    }
    let mut loadout_names = HashSet::new();
    for loadout in &s.loadouts {
        if loadout.name.trim().is_empty() || loadout.name.len() > 64 {
            add(
                IssueCode::InvalidLoadoutName,
                "Loadout names must be non-empty and at most 64 characters.".into(),
                None,
            );
        } else if !loadout_names.insert(loadout.name.as_str()) {
            add(
                IssueCode::DuplicateLoadoutName,
                "Loadout names must be unique.".into(),
                None,
            );
        }
        let mut seen_items = HashSet::new();
        for entry in &loadout.entries {
            match item_id_by_str(&entry.item_id) {
                Ok(id) => {
                    if !seen_items.insert(id) {
                        add(
                            IssueCode::InvalidLoadout,
                            "Loadout contains duplicate item entries.".into(),
                            None,
                        );
                    }
                }
                Err(err) => add(
                    IssueCode::InvalidLoadout,
                    loadout_error_message(err).into(),
                    None,
                ),
            }
            if entry.quantity == 0 {
                add(
                    IssueCode::InvalidLoadout,
                    "Loadout item quantities must be positive.".into(),
                    None,
                );
            }
        }
    }
    let mut occupied = vec![false; (s.map.width * s.map.height) as usize];
    for o in s.map.obstacles.iter().chain(s.map.room_walls().iter()) {
        let mut overlap = false;
        for y in o.y..o.y + o.height {
            for x in o.x..o.x + o.width {
                let index = (y * s.map.width + x) as usize;
                overlap |= occupied[index];
                occupied[index] = true;
            }
        }
        if overlap {
            add(
                IssueCode::OverlappingObstacle,
                "Obstacles must not overlap.".into(),
                None,
            );
        }
    }
    for p in &s.map.patrol {
        if grid_blocked(&s.map, &occupied, *p) {
            add(
                IssueCode::BlockedPatrolPoint,
                "Patrol points must be on open ground.".into(),
                None,
            );
        }
    }
    let mut ids = HashSet::new();
    for (i, u) in s.units.iter().enumerate() {
        if !ids.insert(u.id) {
            add(
                IssueCode::DuplicateUnitId,
                "Unit IDs must be unique.".into(),
                Some(u.id),
            );
        }
        if !faction_ids.contains(&u.faction) {
            add(
                IssueCode::UnknownUnitFaction,
                "Unit faction is not in the scenario.".into(),
                Some(u.id),
            );
        }
        let spec = unit_spec(&u.definition_id);
        if spec.is_none() {
            add(
                IssueCode::UnknownUnitDefinition,
                "Unknown unit definition.".into(),
                Some(u.id),
            );
        }
        if grid_blocked(&s.map, &occupied, u.position) {
            add(
                IssueCode::BlockedUnitPlacement,
                "Unit must be placed on open ground inside the map.".into(),
                Some(u.id),
            );
        }
        if s.units[..i]
            .iter()
            .any(|other| other.position.distance(u.position) < 0.5)
        {
            add(
                IssueCode::OverlappingUnitPlacement,
                "Unit placements overlap.".into(),
                Some(u.id),
            );
        }
        if u.starting_condition
            .is_some_and(|c| !c.is_finite() || !(1.0..=100.0).contains(&c))
        {
            add(
                IssueCode::InvalidDoctrine,
                "Unit starting condition must be between 1 and 100.".into(),
                Some(u.id),
            );
        }
        validate_doctrine_overrides(&u.doctrine, Some(u.id), &mut add);
        if let (Some(spec), Some(loadout)) = (spec, &u.loadout) {
            match loadout {
                UnitLoadout::Named { name } => {
                    if let Some(named) = s.loadouts.iter().find(|l| l.name == *name) {
                        if let Err(err) = Inventory::from_loadout(
                            &named.entries,
                            spec.max_weight_grams,
                            spec.max_stowed_volume_ml,
                        ) {
                            add(
                                IssueCode::InvalidLoadout,
                                loadout_error_message(err).into(),
                                Some(u.id),
                            );
                        }
                    } else {
                        add(
                            IssueCode::UnknownUnitLoadout,
                            "Unit references an unknown scenario loadout.".into(),
                            Some(u.id),
                        );
                    }
                }
                UnitLoadout::Inline { entries } => {
                    if let Err(err) = Inventory::from_loadout(
                        entries,
                        spec.max_weight_grams,
                        spec.max_stowed_volume_ml,
                    ) {
                        add(
                            IssueCode::InvalidLoadout,
                            loadout_error_message(err).into(),
                            Some(u.id),
                        );
                    }
                }
            }
        }
    }
    crate::groups::validate_groups(s, &faction_ids, &validate_doctrine_overrides, &mut add);
    crate::objectives::validate_objectives(s, &faction_ids, &occupied, &mut add);
    crate::mounts::validation::validate_emplaced_weapons(s, &occupied, &mut add);
    crate::orders::validate_officer_mode(s, &faction_ids, &mut add);
    crate::orders::validate_standing_plans(s, &mut add);
    for faction in &s.factions {
        let count = s.units.iter().filter(|u| u.faction == faction.id).count();
        if let Some(max) = rules.max_per_faction {
            if count > max as usize {
                let message = if max == 8 {
                    "A faction can have at most eight units.".into()
                } else {
                    format!("A faction can have at most {max} units.")
                };
                add(IssueCode::FactionUnitLimitExceeded, message, None);
            }
        }
        if for_start && count == 0 {
            add(
                IssueCode::EmptyFaction,
                "Each faction needs at least one unit to start.".into(),
                None,
            );
        }
    }
    Validation {
        valid: issues.is_empty(),
        issues,
    }
}

/// Validates a scenario using core engine rules (no Skirmish per-faction cap).
pub fn validate_scenario(s: &Scenario, for_start: bool) -> Validation {
    validate_scenario_with_rules(s, for_start, &ModeRules::engine())
}

/// Validates a scenario using Skirmish mode rules (enforces `SKIRMISH_MAX_PER_FACTION` units per faction).
pub fn validate_skirmish_scenario(s: &Scenario, for_start: bool) -> Validation {
    validate_scenario_with_rules(s, for_start, &ModeRules::skirmish())
}

pub(super) fn resolved_unit_inventory(
    u: &UnitPlacement,
    loadouts: &[NamedLoadout],
) -> Option<Inventory> {
    let spec = unit_spec(&u.definition_id)?;
    match &u.loadout {
        None => Inventory::from_static_loadout(
            spec.default_loadout,
            spec.max_weight_grams,
            spec.max_stowed_volume_ml,
        )
        .ok(),
        Some(UnitLoadout::Named { name }) => {
            let named = loadouts.iter().find(|l| l.name == *name)?;
            Inventory::from_loadout(
                &named.entries,
                spec.max_weight_grams,
                spec.max_stowed_volume_ml,
            )
            .ok()
        }
        Some(UnitLoadout::Inline { entries }) => {
            Inventory::from_loadout(entries, spec.max_weight_grams, spec.max_stowed_volume_ml).ok()
        }
    }
}
