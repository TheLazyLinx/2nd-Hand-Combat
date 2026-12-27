//! Objective zone structural and gameplay validation (ADR 0020 §4).

use crate::{
    types::*,
    validation::{name_valid, NAME_MAX},
};
use std::collections::HashSet;

pub const ENGINE_MAX_OBJECTIVE_ZONES: usize = 32;
pub(crate) const MIN_OBJECTIVE_SIZE_M: f64 = 2.0;
pub(crate) const MIN_OBJECTIVE_HOLD_SECONDS: f64 = 5.0;
pub(crate) const MAX_OBJECTIVE_HOLD_SECONDS: f64 = 600.0;
const BOUNDS_EPS: f64 = 1e-9;

/// Structural safety checks for objective zones before terrain queries (ADR 0020 §4).
pub(crate) fn structural_objective_problem(s: &Scenario) -> Option<(IssueCode, &'static str)> {
    if s.objective_zones.len() > ENGINE_MAX_OBJECTIVE_ZONES {
        return Some((
            IssueCode::ExcessiveScenarioElements,
            "The scenario contains too many objective zones.",
        ));
    }
    for z in &s.objective_zones {
        let shape_finite = match z.shape {
            ObjectiveZoneShape::Circle { center, radius } => {
                center.x.is_finite() && center.y.is_finite() && radius.is_finite()
            }
            ObjectiveZoneShape::Rect {
                x,
                y,
                width,
                height,
            } => x.is_finite() && y.is_finite() && width.is_finite() && height.is_finite(),
        };
        if !shape_finite || !z.hold_seconds.is_finite() {
            return Some((
                IssueCode::NonFiniteValue,
                "Objective zone coordinates, dimensions, and hold time must be finite.",
            ));
        }
    }
    None
}

/// Whether `shape` is at least the smallest size and lies inside `map`. False if it is not finite.
pub(crate) fn shape_fits(shape: ObjectiveZoneShape, map: &ArenaMap) -> bool {
    let w = map.width as f64;
    let h = map.height as f64;
    match shape {
        ObjectiveZoneShape::Circle { center, radius } => {
            radius >= MIN_OBJECTIVE_SIZE_M
                && center.x - radius >= -BOUNDS_EPS
                && center.x + radius <= w + BOUNDS_EPS
                && center.y - radius >= -BOUNDS_EPS
                && center.y + radius <= h + BOUNDS_EPS
        }
        ObjectiveZoneShape::Rect {
            x,
            y,
            width,
            height,
        } => {
            width >= MIN_OBJECTIVE_SIZE_M
                && height >= MIN_OBJECTIVE_SIZE_M
                && x >= -BOUNDS_EPS
                && y >= -BOUNDS_EPS
                && x + width <= w + BOUNDS_EPS
                && y + height <= h + BOUNDS_EPS
        }
    }
}

/// Validates objective zone IDs, names, bounds, hold timers, initial owners, and walkable space.
pub(crate) fn validate_objectives(
    s: &Scenario,
    faction_ids: &HashSet<u32>,
    occupied: &[bool],
    add: &mut dyn FnMut(IssueCode, String, Option<u32>),
) {
    if s.objective_zones.is_empty() {
        return;
    }
    let mut seen_ids = HashSet::with_capacity(s.objective_zones.len());
    for z in &s.objective_zones {
        if !seen_ids.insert(z.id) {
            add(
                IssueCode::DuplicateObjectiveId,
                "Objective zone IDs must be unique.".into(),
                None,
            );
        }
        if !name_valid(&z.name, NAME_MAX)
            || !(MIN_OBJECTIVE_HOLD_SECONDS..=MAX_OBJECTIVE_HOLD_SECONDS).contains(&z.hold_seconds)
            || !shape_fits(z.shape, &s.map)
        {
            add(
                IssueCode::InvalidObjectiveZone,
                "Objective zones must have a valid name, fit inside the map with size >= 2 m, and hold for 5–600 s."
                    .into(),
                None,
            );
        } else if !has_walkable_cell(&s.map, occupied, z.shape) {
            add(
                IssueCode::BlockedObjectiveZone,
                "Objective zone contains no walkable open cells.".into(),
                None,
            );
        }
        if let Some(owner) = z.initial_owner {
            if !faction_ids.contains(&owner) {
                add(
                    IssueCode::UnknownObjectiveFaction,
                    "Objective zone initial owner is not in the scenario.".into(),
                    None,
                );
            }
        }
    }
}

fn has_walkable_cell(map: &ArenaMap, occupied: &[bool], shape: ObjectiveZoneShape) -> bool {
    let (min_x, min_y, max_x, max_y) = match shape {
        ObjectiveZoneShape::Circle { center, radius } => (
            (center.x - radius).floor().max(0.0) as u32,
            (center.y - radius).floor().max(0.0) as u32,
            (center.x + radius).ceil().min(map.width as f64) as u32,
            (center.y + radius).ceil().min(map.height as f64) as u32,
        ),
        ObjectiveZoneShape::Rect {
            x,
            y,
            width,
            height,
        } => (
            x.floor().max(0.0) as u32,
            y.floor().max(0.0) as u32,
            (x + width).ceil().min(map.width as f64) as u32,
            (y + height).ceil().min(map.height as f64) as u32,
        ),
    };
    let w = map.width as usize;
    for cy in min_y..max_y.min(map.height) {
        let row = cy as usize * w;
        for cx in min_x..max_x.min(map.width) {
            let p = Point {
                x: cx as f64 + 0.5,
                y: cy as f64 + 0.5,
            };
            if shape.contains(p) && !occupied[row + cx as usize] {
                return true;
            }
        }
    }
    false
}
