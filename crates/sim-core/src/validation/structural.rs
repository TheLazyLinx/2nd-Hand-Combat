//! The structural safety gate: element counts, finite numbers, map bounds, and group cycles
//! and depth, checked before any terrain work so malformed input never stalls analysis.

use super::*;

pub(super) fn structural_problem(s: &Scenario) -> Option<(IssueCode, &'static str)> {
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
    if let Some(message) = m.battlefield_problem(&s.factions) {
        return Some((IssueCode::InvalidObstacle, message));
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

/// The first of `points` a soldier cannot be placed at. `m` is structurally sound.
pub(crate) fn first_blocked(m: &ArenaMap, points: &[Point]) -> Option<Point> {
    let mut occupied = vec![false; (m.width * m.height) as usize];
    for o in m.obstacles.iter().chain(&m.room_walls()) {
        for y in o.y..o.y + o.height {
            for x in o.x..o.x + o.width {
                occupied[(y * m.width + x) as usize] = true;
            }
        }
    }
    (points.iter().copied()).find(|&p| grid_blocked(m, &occupied, p))
}

pub(super) fn grid_blocked(m: &ArenaMap, occupied: &[bool], p: Point) -> bool {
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
