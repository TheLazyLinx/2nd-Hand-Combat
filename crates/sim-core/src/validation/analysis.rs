//! Editor analysis: per-cell readouts, steep edges, located issues, and resolved unit and group
//! doctrines with provenance.

use super::*;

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
    pub(super) const HALF_DIRS: [(isize, isize, u8, u8); 4] = [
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
