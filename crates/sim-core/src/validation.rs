//! Scenario structural safety gate, gameplay validation, and editor terrain analysis.
//!
//! Invariant: engine structural limits (`ENGINE_MAX_*`) are separated from mode rules (`ModeRules`,
//! e.g., Skirmish's per-faction cap) so larger modes and benchmarks can exceed Skirmish limits.

use crate::{
    definitions::unit_spec,
    inventory::{item_id_by_str, Inventory, InventoryError},
    map,
    types::*,
};
use std::collections::HashSet;

pub const ENGINE_MAX_UNITS: usize = 10_000;
pub const ENGINE_MAX_FACTIONS: usize = 256;
pub const ENGINE_MAX_LOADOUTS: usize = 256;
pub const ENGINE_MAX_LOADOUT_ENTRIES: usize = 64;
// Raised from 8 to 100 by the project owner on 29 November 2026 so built-in scenarios such as
// Bois-le-Comte (49 vs 33) can start in the browser.
pub const SKIRMISH_MAX_PER_FACTION: u32 = 100;

/// Mode-level validation limits decoupled from core engine structural safety bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeRules {
    pub max_per_faction: Option<u32>,
}

impl ModeRules {
    pub const fn engine() -> Self {
        Self {
            max_per_faction: None,
        }
    }

    pub const fn skirmish() -> Self {
        Self {
            max_per_faction: Some(SKIRMISH_MAX_PER_FACTION),
        }
    }
}

fn rule_valid(v: f64, r: &Rule) -> bool {
    v.is_finite()
        && (r.min..=r.max).contains(&v)
        && (((v - r.min) / r.step).round() - (v - r.min) / r.step).abs() < 1e-8
}

fn grenade_doctrine_valid(g: &GrenadeDoctrine) -> bool {
    let r = crate::definitions::doctrine_rules();
    rule_valid(g.max_distance, &r.grenade_max_distance)
        && rule_valid(g.min_enemies as f64, &r.grenade_min_enemies)
        && rule_valid(g.safety_margin, &r.grenade_safety_margin)
        && g.max_distance > crate::consumables::BLAST_RADIUS + g.safety_margin
}

fn medical_doctrine_valid(m: &MedicalDoctrine) -> bool {
    let r = crate::definitions::doctrine_rules();
    rule_valid(m.hp_threshold, &r.medical_hp_threshold)
        && rule_valid(m.safe_seconds, &r.medical_safe_seconds)
        && rule_valid(m.cooldown_seconds, &r.medical_cooldown_seconds)
}

fn validate_doctrine_overrides(
    overrides: &DoctrineOverrides,
    unit_id: Option<u32>,
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    let rules = crate::definitions::doctrine_rules();
    let bad_basic = overrides
        .engagement_distance
        // Range only: fractional distances were always accepted, so no step check.
        .is_some_and(|v| {
            !v.is_finite()
                || !(rules.engagement_distance.min..=rules.engagement_distance.max).contains(&v)
        })
        || overrides
            .fallback_hp
            .is_some_and(|v| !v.is_finite() || !(0.0..=100.0).contains(&v))
        || overrides
            .charge_distance
            .is_some_and(|v| !rule_valid(v, &rules.charge_distance))
        || overrides
            .max_shooters_per_target
            .is_some_and(|v| !rule_valid(v as f64, &rules.max_shooters_per_target))
        || overrides
            .formation_spacing
            .is_some_and(|v| !rule_valid(v, &rules.formation_spacing))
        || overrides
            .deployment_inertia
            .is_some_and(|v| !rule_valid(v, &rules.deployment_inertia));
    if bad_basic {
        add(
            IssueCode::InvalidDoctrine,
            "Doctrine values are outside the supported range.".into(),
            unit_id,
        );
    }
    let bad_inventory = overrides
        .grenades
        .as_ref()
        .is_some_and(|g| !grenade_doctrine_valid(g))
        || overrides
            .medical
            .as_ref()
            .is_some_and(|m| !medical_doctrine_valid(m));
    if bad_inventory {
        add(
            IssueCode::InvalidInventoryDoctrine,
            "Inventory doctrine values are outside supported ranges or inconsistent.".into(),
            unit_id,
        );
    }
}

fn loadout_error_message(error: InventoryError) -> &'static str {
    match error {
        InventoryError::UnknownItem => "Loadout references an unknown catalog item.",
        InventoryError::InvalidQuantity => "Loadout item quantities must be positive.",
        InventoryError::DuplicateItem => "Loadout contains duplicate item entries.",
        InventoryError::Capacity => "Loadout exceeds unit weight or stowed volume capacity.",
        InventoryError::InvalidHands => "Loadout violates equipment hand-slot rules.",
        InventoryError::Overflow => "Loadout quantities overflow capacity calculations.",
        InventoryError::InvalidEntry
        | InventoryError::NotConsumable
        | InventoryError::Unavailable => "Loadout contains an invalid equipment entry.",
    }
}

fn structural_problem(s: &Scenario) -> Option<(IssueCode, &'static str)> {
    let r = crate::definitions::editor_rules();
    let m = &s.map;
    if !(r.min_dimension..=r.max_width).contains(&m.width)
        || !(r.min_dimension..=r.max_height).contains(&m.height)
    {
        return Some((
            IssueCode::InvalidMapDimensions,
            "Map width must be between 1 and 384 and height between 1 and 256.",
        ));
    }
    let area = (m.width * m.height) as usize;
    if m.surfaces.len() != area
        || m.elevations.len() != ((m.width + 1) * (m.height + 1)) as usize
        || !m
            .elevations
            .iter()
            .all(|h| h.is_finite() && *h >= r.min_elevation && *h <= r.max_elevation)
    {
        return Some((
            IssueCode::InvalidTerrainArrays,
            "Terrain arrays must match map dimensions and contain finite elevations between -100 and 100.",
        ));
    }
    if s.units.len() > ENGINE_MAX_UNITS
        || s.factions.len() > ENGINE_MAX_FACTIONS
        || s.loadouts.len() > ENGINE_MAX_LOADOUTS
        || m.patrol.len() > area
        || m.obstacles.len() > area
    {
        return Some((
            IssueCode::ExcessiveScenarioElements,
            "The draft contains too many factions, units, loadouts, patrol points, or obstacles.",
        ));
    }
    if s.loadouts
        .iter()
        .any(|l| l.entries.len() > ENGINE_MAX_LOADOUT_ENTRIES)
        || s.units.iter().any(|u| {
            matches!(
                &u.loadout,
                Some(UnitLoadout::Inline { entries }) if entries.len() > ENGINE_MAX_LOADOUT_ENTRIES
            )
        })
    {
        return Some((
            IssueCode::ExcessiveLoadoutEntries,
            "A custom loadout contains too many item entries.",
        ));
    }
    let mut footprint = 0usize;
    for o in &m.obstacles {
        if o.width == 0
            || o.height == 0
            || !o.x.checked_add(o.width).is_some_and(|x| x <= m.width)
            || !o.y.checked_add(o.height).is_some_and(|y| y <= m.height)
            || !o.height_metres.is_finite()
            || o.height_metres <= 0.0
            || o.height_metres > r.max_obstacle_height
        {
            return Some((
                IssueCode::InvalidObstacle,
                "Obstacles must have positive dimensions and height and fit inside the map.",
            ));
        }
        footprint += (o.width * o.height) as usize;
        if footprint > area * 4 {
            return Some((
                IssueCode::ExcessiveObstacleFootprint,
                "The combined obstacle footprint is too large.",
            ));
        }
    }
    if s.time_limit.is_some_and(|limit| !limit.is_finite())
        || s.units
            .iter()
            .any(|u| u.starting_condition.is_some_and(|c| !c.is_finite()))
        || m.patrol
            .iter()
            .chain(s.units.iter().map(|u| &u.position))
            .any(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return Some((
            IssueCode::NonFiniteValue,
            "Scenario coordinates and numeric values must be finite.",
        ));
    }
    if let Some(problem) = crate::groups::structural_group_problem(s) {
        return Some(problem);
    }
    if let Some(problem) = crate::objectives::structural_objective_problem(s) {
        return Some(problem);
    }
    let mut faction_ids = HashSet::with_capacity(s.factions.len());
    for f in &s.factions {
        if !faction_ids.insert(f.id) {
            return Some((IssueCode::DuplicateFactionId, "Faction IDs must be unique."));
        }
    }
    let mut unit_ids = HashSet::with_capacity(s.units.len());
    for u in &s.units {
        if !unit_ids.insert(u.id) {
            return Some((IssueCode::DuplicateUnitId, "Unit IDs must be unique."));
        }
    }
    None
}

fn grid_blocked(m: &ArenaMap, occupied: &[bool], p: Point) -> bool {
    if !map::inside(m, p) {
        return true;
    }
    let x = p.x.floor() as i32;
    let y = p.y.floor() as i32;
    for cy in (y - 1).max(0)..=(y + 1).min(m.height as i32 - 1) {
        for cx in (x - 1).max(0)..=(x + 1).min(m.width as i32 - 1) {
            if occupied[cy as usize * m.width as usize + cx as usize] {
                let dx = p.x - p.x.clamp(cx as f64, cx as f64 + 1.0);
                let dy = p.y - p.y.clamp(cy as f64, cy as f64 + 1.0);
                if dx * dx + dy * dy < 0.25_f64.powi(2) - 1e-9 {
                    return true;
                }
            }
        }
    }
    false
}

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
    for o in &s.map.obstacles {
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

fn resolved_unit_inventory(u: &UnitPlacement, loadouts: &[NamedLoadout]) -> Option<Inventory> {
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

/// Analyze an editable draft without querying malformed terrain, using explicit mode rules.
pub fn analyze_scenario_with_rules(s: &Scenario, rules: &ModeRules) -> ScenarioAnalysis {
    let m = &s.map;
    if let Some((code, message)) = structural_problem(s) {
        return ScenarioAnalysis {
            structural_valid: false,
            can_start: false,
            issues: vec![AnalysisIssue {
                code,
                severity: IssueSeverity::Error,
                message: message.into(),
                unit_id: None,
                position: None,
            }],
            cells: vec![],
            steep_edges: vec![],
            unit_doctrines: vec![],
            group_doctrines: vec![],
            unit_inventories: vec![],
        };
    }
    let structural_valid = true;
    let validation = validate_scenario_with_rules(s, true, rules);
    let cache = crate::terrain::TerrainCache::without_neighbors(m);
    let terrain = cache.view(m);
    let mut patrol_errors = m
        .patrol
        .iter()
        .copied()
        .filter(|p| map::blocked_t(terrain, *p));
    let mut issues: Vec<AnalysisIssue> = validation
        .issues
        .into_iter()
        .map(|issue| {
            let position = issue
                .unit_id
                .and_then(|id| s.units.iter().find(|u| u.id == id).map(|u| u.position))
                .or_else(|| {
                    if issue.code == IssueCode::BlockedPatrolPoint {
                        patrol_errors.next()
                    } else {
                        None
                    }
                });
            AnalysisIssue {
                code: issue.code,
                severity: IssueSeverity::Error,
                message: issue.message,
                unit_id: issue.unit_id,
                position,
            }
        })
        .collect();
    if m.patrol.is_empty() {
        issues.push(AnalysisIssue {
            code: IssueCode::NoPatrolPoints,
            severity: IssueSeverity::Warning,
            message: "The map has no patrol points.".into(),
            unit_id: None,
            position: None,
        });
    }
    let unit_doctrines = crate::groups::resolve_all_unit_doctrines(s);
    let group_doctrines = crate::groups::resolve_all_group_doctrines(s);
    issues.extend(crate::groups::group_warnings(s));
    let mut unit_inventories = Vec::with_capacity(s.units.len());
    for (u, resolved) in s.units.iter().zip(&unit_doctrines) {
        let inv = resolved_unit_inventory(u, &s.loadouts);
        let held_weapon_range = inv
            .as_ref()
            .and_then(|i| i.held_weapon_spec())
            .map(|w| w.range);
        if let Some(range) = held_weapon_range {
            if resolved.effective.engagement_distance > range {
                issues.push(AnalysisIssue {
                    code: IssueCode::EngagementDistanceExceedsWeaponRange,
                    severity: IssueSeverity::Warning,
                    message: format!(
                        "Engagement distance ({:.1} m) exceeds equipped weapon range ({:.1} m); unit will close to weapon range.",
                        resolved.effective.engagement_distance, range
                    ),
                    unit_id: Some(u.id),
                    position: Some(u.position),
                });
            }
        }
        unit_inventories.push(ResolvedUnitInventory {
            unit_id: u.id,
            inventory: inv.map(|i| i.snapshot()),
            held_weapon_range,
        });
    }
    let w = cache.width;
    let h = cache.height;
    let occupied = &cache.occupied;
    let point = |i: usize| Point {
        x: (i % w) as f64 + 0.5,
        y: (i / w) as f64 + 0.5,
    };
    let cells: Vec<_> = (0..w * h)
        .map(|i| {
            let p = point(i);
            TerrainCellInfo {
                surface: map::surface(m, p),
                elevation: cache.ground_height(m, p),
                movement_multiplier: cache.cell_surfaces[i].move_mult,
                traversable: !occupied[i],
            }
        })
        .collect();
    // Flat 8-direction adjacency bitmask matching `terrain::DIRS` (avoids w*h heap Vec allocations).
    const HALF_DIRS: [(isize, isize, u8, u8); 4] = [
        (1, 0, 1 << 0, 1 << 2),
        (0, 1, 1 << 1, 1 << 3),
        (1, 1, 1 << 4, 1 << 6),
        (-1, 1, 1 << 5, 1 << 7),
    ];
    let mut adj = vec![0_u8; w * h];
    let mut steep_edges = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let a = y * w + x;
            if occupied[a] {
                continue;
            }
            for (dx, dy, bit_a, bit_b) in HALF_DIRS {
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx < 0 || nx >= w as isize || ny >= h as isize {
                    continue;
                }
                let b = ny as usize * w + nx as usize;
                if occupied[b]
                    || (dx != 0
                        && dy != 0
                        && (occupied[y * w + nx as usize] || occupied[ny as usize * w + x]))
                {
                    continue;
                }
                if cache.is_flat || map::ground_traversable(m, point(a), point(b)) {
                    adj[a] |= bit_a;
                    adj[b] |= bit_b;
                } else {
                    let pa = point(a);
                    let pb = point(b);
                    steep_edges.push(Point {
                        x: (pa.x + pb.x) / 2.0,
                        y: (pa.y + pb.y) / 2.0,
                    });
                }
            }
        }
    }
    if !steep_edges.is_empty() {
        issues.push(AnalysisIssue {
            code: IssueCode::SteepTransitions,
            severity: IssueSeverity::Warning,
            message: "Steep terrain blocks some transitions.".into(),
            unit_id: None,
            position: steep_edges.first().copied(),
        });
    }
    let dir_offsets = cache.dir_offsets;
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    let mut regions = 0;
    for i in 0..w * h {
        if occupied[i] || seen[i] {
            continue;
        }
        regions += 1;
        seen[i] = true;
        stack.push(i);
        while let Some(a) = stack.pop() {
            let mut mask = adj[a];
            while mask != 0 {
                let dir = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let b = (a as isize + dir_offsets[dir]) as usize;
                if !seen[b] {
                    seen[b] = true;
                    stack.push(b);
                }
            }
        }
    }
    if regions > 1 {
        issues.push(AnalysisIssue {
            code: IssueCode::DisconnectedRegions,
            severity: IssueSeverity::Warning,
            message: "Open terrain contains disconnected regions.".into(),
            unit_id: None,
            position: None,
        });
    }
    ScenarioAnalysis {
        structural_valid,
        can_start: validation.valid,
        issues,
        cells,
        steep_edges,
        unit_doctrines,
        group_doctrines,
        unit_inventories,
    }
}

/// Analyze an editable draft using core engine rules.
pub fn analyze_scenario(s: &Scenario) -> ScenarioAnalysis {
    analyze_scenario_with_rules(s, &ModeRules::engine())
}

/// Analyze an editable draft using Skirmish mode rules.
pub fn analyze_skirmish_scenario(s: &Scenario) -> ScenarioAnalysis {
    analyze_scenario_with_rules(s, &ModeRules::skirmish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario() -> Scenario {
        Scenario {
            map: crate::catalog().maps[0].map.clone(),
            seed: 1,
            factions: vec![
                FactionDefinition {
                    id: 1,
                    name: "North".into(),
                    color: 0x315f62,
                    patrol_direction: PatrolDirection::Forward,
                    doctrine: DoctrineOverrides::default(),
                },
                FactionDefinition {
                    id: 2,
                    name: "South".into(),
                    color: 0xa24f32,
                    patrol_direction: PatrolDirection::Reverse,
                    doctrine: DoctrineOverrides::default(),
                },
            ],
            groups: vec![],
            units: vec![],
            loadouts: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(180.0),
        }
    }

    #[test]
    fn structural_gate_rejects_nonfinite_values_and_excessive_inputs() {
        let mut s = scenario();
        s.time_limit = Some(f64::NAN);
        assert!(!analyze_scenario(&s).structural_valid);
        assert!(!validate_scenario(&s, true).valid);
        s.time_limit = None;
        assert!(analyze_scenario(&s).structural_valid);
        assert!(validate_scenario(&s, false).valid);
        s.time_limit = Some(180.0);
        s.map = ArenaMap::flat(2, 2);
        s.map.patrol = vec![Point { x: 0.5, y: 0.5 }; 5];
        assert!(!analyze_scenario(&s).structural_valid);
        s.map.patrol.clear();
        s.map.obstacles = vec![
            Obstacle {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
                height_metres: 1.0
            };
            4
        ];
        assert!(analyze_scenario(&s).structural_valid);
        s.map.obstacles.push(s.map.obstacles[0].clone());
        assert!(!analyze_scenario(&s).structural_valid);
        s.map.obstacles.clear();
        let unit = UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 0.5, y: 0.5 },
            doctrine: crate::catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        };
        s.units = vec![unit; ENGINE_MAX_UNITS + 1];
        assert!(!analyze_scenario(&s).structural_valid);
        s.units.truncate(1);
        s.units[0].doctrine.fallback_hp = Some(f64::INFINITY);
        assert!(!analyze_scenario(&s).structural_valid);
    }

    #[test]
    fn analysis_reports_each_blocked_patrol_location() {
        let mut s = scenario();
        s.map = ArenaMap::flat(3, 2);
        s.map.obstacles.push(Obstacle {
            x: 1,
            y: 0,
            width: 1,
            height: 2,
            height_metres: 1.0,
        });
        s.map.patrol = vec![Point { x: 1.5, y: 0.5 }, Point { x: 1.5, y: 1.5 }];
        let result = analyze_scenario(&s);
        let positions: Vec<_> = result
            .issues
            .iter()
            .filter(|i| i.message.contains("Patrol points"))
            .map(|i| i.position)
            .collect();
        assert_eq!(
            positions,
            vec![Some(s.map.patrol[0]), Some(s.map.patrol[1])]
        );
    }

    #[test]
    fn full_size_analysis_handles_many_obstacles_and_patrol_points() {
        let mut s = scenario();
        s.map = ArenaMap::flat(128, 128);
        for y in 0..128 {
            for x in 0..128 {
                if (x + y) % 2 == 0 {
                    s.map.obstacles.push(Obstacle {
                        x,
                        y,
                        width: 1,
                        height: 1,
                        height_metres: 1.0,
                    });
                }
                s.map.patrol.push(Point {
                    x: x as f64 + 0.5,
                    y: y as f64 + 0.5,
                });
            }
        }
        let result = analyze_scenario(&s);
        assert!(result.structural_valid);
        assert_eq!(result.cells.len(), 128 * 128);
        assert!(!result.can_start);
    }

    #[test]
    fn analysis_rejects_unsafe_structure_before_terrain_queries() {
        let mut s = scenario();
        s.map.elevations.clear();
        let result = analyze_scenario(&s);
        assert!(!result.structural_valid && !result.can_start);
        assert!(result.cells.is_empty());
    }

    #[test]
    fn analysis_keeps_invalid_layout_editable_and_warns_about_regions() {
        let mut s = scenario();
        s.map = ArenaMap::flat(3, 2);
        s.map.obstacles.push(Obstacle {
            x: 1,
            y: 0,
            width: 1,
            height: 2,
            height_metres: 1.0,
        });
        s.map.patrol.push(Point { x: 1.5, y: 0.5 });
        let result = analyze_scenario(&s);
        assert!(result.structural_valid && !result.can_start);
        assert!(!result.cells[1].traversable);
        assert!(result
            .issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Error
                && i.code == IssueCode::BlockedPatrolPoint
                && i.position == Some(Point { x: 1.5, y: 0.5 })));
        assert!(result
            .issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Warning
                && i.code == IssueCode::DisconnectedRegions));
    }

    #[test]
    fn analysis_reports_steep_transitions_and_empty_patrol() {
        let mut s = scenario();
        s.map = ArenaMap::flat(3, 2);
        for y in 0..=2 {
            s.map.elevations[y * 4 + 1] = 2.0;
        }
        let result = analyze_scenario(&s);
        assert!(!result.steep_edges.is_empty());
        assert!(result
            .issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Warning && i.code == IssueCode::NoPatrolPoints));
        assert!(result.issues.iter().any(|i| {
            i.severity == IssueSeverity::Warning && i.code == IssueCode::SteepTransitions
        }));
    }

    #[test]
    fn rejects_malformed_terrain_arrays_without_accessing_them() {
        let mut s = scenario();
        s.map.elevations.clear();
        s.map.surfaces.clear();
        assert!(!validate_scenario(&s, false).valid);
    }

    #[test]
    fn rejects_overlapping_and_out_of_bounds_obstacles() {
        let mut s = scenario();
        s.map.obstacles.push(s.map.obstacles[0].clone());
        assert!(!validate_scenario(&s, false).valid);
        s.map.obstacles.clear();
        s.map.obstacles.push(Obstacle {
            x: u32::MAX,
            y: 0,
            width: 2,
            height: 1,
            height_metres: 1.0,
        });
        assert!(!validate_scenario(&s, false).valid);
    }

    #[test]
    fn inventory_doctrine_rejects_invalid_steps_and_unsafe_ranges() {
        let mut s = scenario();
        s.units.push(UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: crate::catalog().default_doctrine.into(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 2.1;
        let invalid = validate_scenario(&s, false);
        assert!(!invalid.valid);
        assert_eq!(invalid.issues[0].code, IssueCode::InvalidInventoryDoctrine);
        assert_eq!(invalid.issues[0].unit_id, Some(1));
        assert!(invalid.issues[0].message.contains("Inventory doctrine"));

        // Out-of-range grenade settings remain structurally safe/editable in Map Maker,
        // while still blocking battle start with a located error issue.
        s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 2.0;
        s.units[0].doctrine.grenades.as_mut().unwrap().safety_margin = 0.5;
        let unsafe_range = analyze_scenario(&s);
        assert!(unsafe_range.structural_valid);
        assert!(!unsafe_range.can_start);
        assert!(!unsafe_range.cells.is_empty());
        assert!(unsafe_range.issues.iter().any(|i| {
            i.severity == IssueSeverity::Error
                && i.code == IssueCode::InvalidInventoryDoctrine
                && i.unit_id == Some(1)
                && i.position == Some(Point { x: 2.5, y: 2.5 })
        }));

        // Non-finite inventory doctrine values are still rejected at the structural gate.
        s.units[0].doctrine.medical.as_mut().unwrap().hp_threshold = f64::NAN;
        let non_finite = analyze_scenario(&s);
        assert!(!non_finite.structural_valid);
        assert_eq!(non_finite.issues[0].code, IssueCode::NonFiniteValue);

        s.units[0].doctrine.medical.as_mut().unwrap().hp_threshold = 50.0;
        s.units[0].doctrine.grenades.as_mut().unwrap().max_distance = 3.0;
        let fixed = analyze_scenario(&s);
        assert!(fixed.structural_valid);
        assert!(validate_scenario(&s, false).valid);
    }

    #[test]
    fn validation_accepts_three_factions_and_rejects_single_or_duplicate_factions() {
        let mut s = scenario();
        s.factions.push(FactionDefinition {
            id: 3,
            name: "East".into(),
            color: 0x5d6e37,
            patrol_direction: PatrolDirection::Forward,
            doctrine: DoctrineOverrides::default(),
        });
        assert!(validate_scenario(&s, false).valid);
        s.factions.truncate(1);
        assert!(!validate_scenario(&s, false).valid);
        s.factions.push(s.factions[0].clone());
        assert!(!validate_scenario(&s, false).valid);
    }

    #[test]
    fn custom_loadout_validation_checks_items_names_and_capacity() {
        let mut s = scenario();
        s.loadouts.push(NamedLoadout {
            name: "Marksman".into(),
            entries: vec![
                LoadoutEntry {
                    item_id: "rifle".into(),
                    quantity: 1,
                },
                LoadoutEntry {
                    item_id: "rifle-ammo".into(),
                    quantity: 30,
                },
            ],
        });
        s.units.push(UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: crate::catalog().default_doctrine.into(),
            group: None,
            loadout: Some(UnitLoadout::Named {
                name: "Marksman".into(),
            }),
            ..Default::default()
        });
        assert!(validate_scenario(&s, false).valid);

        // Missing named loadout is rejected.
        s.units[0].loadout = Some(UnitLoadout::Named {
            name: "Nonexistent".into(),
        });
        assert!(!validate_scenario(&s, false).valid);

        // Overweight inline loadout is rejected.
        s.units[0].loadout = Some(UnitLoadout::Inline {
            entries: vec![LoadoutEntry {
                item_id: "entrenching-tool".into(),
                quantity: 25,
            }],
        });
        let overweight = validate_scenario(&s, false);
        assert!(!overweight.valid);
        assert!(overweight
            .issues
            .iter()
            .any(|i| i.message.contains("capacity")));

        // Unknown catalog item is rejected.
        s.units[0].loadout = Some(UnitLoadout::Inline {
            entries: vec![LoadoutEntry {
                item_id: "plasma-cannon".into(),
                quantity: 1,
            }],
        });
        let unknown = validate_scenario(&s, false);
        assert!(!unknown.valid);
        assert!(unknown
            .issues
            .iter()
            .any(|i| i.message.contains("unknown catalog item")));
    }

    #[test]
    fn analysis_warns_when_engagement_distance_exceeds_weapon_range() {
        let mut s = scenario();
        let mut d = crate::catalog().default_doctrine;
        d.engagement_distance = 8.0;
        s.units = vec![
            UnitPlacement {
                id: 1,
                faction: 1,
                definition_id: "infantry".into(),
                position: Point { x: 2.5, y: 2.5 },
                doctrine: d.clone().into(),
                group: None,
                loadout: Some(UnitLoadout::Inline {
                    entries: vec![
                        LoadoutEntry {
                            item_id: "test-carbine".into(),
                            quantity: 1,
                        },
                        LoadoutEntry {
                            item_id: "rifle-ammo".into(),
                            quantity: 30,
                        },
                    ],
                }),
                ..Default::default()
            },
            UnitPlacement {
                id: 2,
                faction: 2,
                definition_id: "infantry".into(),
                position: Point { x: 10.5, y: 2.5 },
                doctrine: d.into(),
                group: None,
                loadout: None,
                ..Default::default()
            },
        ];
        assert!(validate_scenario(&s, true).valid);
        let analysis = analyze_scenario(&s);
        assert!(analysis.structural_valid && analysis.can_start);
        let warnings: Vec<_> = analysis
            .issues
            .iter()
            .filter(|i| i.code == IssueCode::EngagementDistanceExceedsWeaponRange)
            .collect();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].severity, IssueSeverity::Warning);
        assert_eq!(warnings[0].unit_id, Some(1));
        assert_eq!(warnings[0].position, Some(Point { x: 2.5, y: 2.5 }));

        s.units[0].doctrine.engagement_distance = Some(5.0);
        let cleared = analyze_scenario(&s);
        assert!(cleared
            .issues
            .iter()
            .all(|i| i.code != IssueCode::EngagementDistanceExceedsWeaponRange));
    }

    #[test]
    fn analysis_warns_when_inherited_engagement_distance_exceeds_weapon_range() {
        let mut s = scenario();
        s.groups = vec![GroupDefinition {
            id: 10,
            name: "Carbine Section".into(),
            faction: 1,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides {
                engagement_distance: Some(9.0),
                ..DoctrineOverrides::default()
            },
            standing_plan: None,
        }];
        s.units = vec![
            UnitPlacement {
                id: 1,
                faction: 1,
                definition_id: "infantry".into(),
                position: Point { x: 2.5, y: 2.5 },
                doctrine: DoctrineOverrides::default(),
                group: Some(10),
                loadout: Some(UnitLoadout::Inline {
                    entries: vec![
                        LoadoutEntry {
                            item_id: "test-carbine".into(),
                            quantity: 1,
                        },
                        LoadoutEntry {
                            item_id: "rifle-ammo".into(),
                            quantity: 30,
                        },
                    ],
                }),
                ..Default::default()
            },
            UnitPlacement {
                id: 2,
                faction: 2,
                definition_id: "infantry".into(),
                position: Point { x: 10.5, y: 2.5 },
                doctrine: DoctrineOverrides::default(),
                group: None,
                loadout: None,
                ..Default::default()
            },
        ];
        let analysis = analyze_scenario(&s);
        assert!(analysis.can_start);
        assert!(analysis.issues.iter().any(|i| {
            i.code == IssueCode::EngagementDistanceExceedsWeaponRange
                && i.severity == IssueSeverity::Warning
                && i.unit_id == Some(1)
        }));
    }

    #[test]
    fn charge_distance_and_skirmish_faction_cap_validation() {
        let mut s = scenario();
        s.units.push(UnitPlacement {
            id: 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 2.5, y: 2.5 },
            doctrine: DoctrineOverrides {
                charge_distance: Some(f64::NAN),
                ..DoctrineOverrides::default()
            },
            group: None,
            loadout: None,
            ..Default::default()
        });
        let nan_analysis = analyze_scenario(&s);
        assert!(!nan_analysis.structural_valid);
        assert_eq!(nan_analysis.issues[0].code, IssueCode::NonFiniteValue);

        s.units[0].doctrine.charge_distance = Some(f64::INFINITY);
        assert!(!analyze_scenario(&s).structural_valid);

        // Out-of-range or non-integer charge_distance stays structurally editable but fails validation.
        s.units[0].doctrine.charge_distance = Some(12.5);
        let frac = analyze_scenario(&s);
        assert!(frac.structural_valid);
        assert!(!frac.can_start);
        assert!(frac
            .issues
            .iter()
            .any(|i| i.code == IssueCode::InvalidDoctrine && i.unit_id == Some(1)));

        s.units[0].doctrine.charge_distance = Some(250.0);
        assert!(analyze_scenario(&s)
            .issues
            .iter()
            .any(|i| i.code == IssueCode::InvalidDoctrine && i.unit_id == Some(1)));

        // Skirmish faction cap accepts SKIRMISH_MAX_PER_FACTION and rejects +1.
        let mut cap = Scenario {
            map: ArenaMap::flat(32, 32),
            seed: 1,
            factions: crate::default_factions(),
            groups: vec![],
            loadouts: vec![],
            units: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(60.0),
        };
        let total = SKIRMISH_MAX_PER_FACTION;
        for i in 0..total {
            cap.units.push(UnitPlacement {
                id: i + 1,
                faction: 0,
                definition_id: "infantry".into(),
                position: Point {
                    x: (i % 20) as f64 + 1.5,
                    y: (i / 20) as f64 + 1.5,
                },
                doctrine: DoctrineOverrides::default(),
                group: None,
                loadout: None,
                ..Default::default()
            });
        }
        cap.units.push(UnitPlacement {
            id: total + 1,
            faction: 1,
            definition_id: "infantry".into(),
            position: Point { x: 25.5, y: 25.5 },
            doctrine: DoctrineOverrides::default(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        assert!(validate_skirmish_scenario(&cap, true).valid);

        cap.units.push(UnitPlacement {
            id: total + 2,
            faction: 0,
            definition_id: "infantry".into(),
            position: Point { x: 1.5, y: 15.5 },
            doctrine: DoctrineOverrides::default(),
            group: None,
            loadout: None,
            ..Default::default()
        });
        let over = validate_skirmish_scenario(&cap, true);
        assert!(!over.valid);
        assert!(over
            .issues
            .iter()
            .any(|i| i.code == IssueCode::FactionUnitLimitExceeded));
    }
}
