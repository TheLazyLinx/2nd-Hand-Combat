//! Per-unit move and hold directives for the gunner and loader assigned to a mount, including
//! dragging a packed mount to its relocation point.

use super::*;
use crate::map;

/// Computes the movement/hold directive for a unit currently assigned to a mount, if any.
pub(in crate::mounts) fn unit_directive(
    mount: &MountRuntime,
    unit_idx: usize,
    units: &[Unit],
    terrain: Terrain<'_>,
) -> Option<MountDirective> {
    let u = &units[unit_idx];
    if !u.is_combat_effective() || u.melee.contact {
        return None;
    }
    let is_gunner = mount.gunner == Some(unit_idx);
    let is_loader = mount.loader == Some(unit_idx);

    if is_gunner {
        if mount.state.kind() == MountStateKind::Packed {
            if let Some((dest, _)) = mount.relocate_order {
                if u.nav.position.distance(dest) > 1.0 {
                    return Some(MountDirective {
                        move_to: Some(project_clear(terrain, dest)),
                        hold: false,
                    });
                }
            }
            return None;
        }
        let tolerance = if going_to(u, mount.position) {
            ARRIVED_M
        } else {
            0.9
        };
        if u.nav.position.distance(mount.position) > tolerance {
            return Some(MountDirective {
                move_to: Some(project_clear(terrain, mount.position)),
                hold: false,
            });
        }
        return Some(MountDirective {
            move_to: None,
            hold: true,
        });
    }

    if !is_loader && !mount.crew.contains(&unit_idx) {
        return None;
    }
    let (back, side) = if is_loader {
        LOADER_PLACE
    } else {
        crew_place(mount, unit_idx)
    };
    let gunner = mount
        .gunner
        .filter(|_| mount.state.kind() == MountStateKind::Packed)
        .map(|g| &units[g]);
    // Around a gun on the move his place is where it is going, not where it was.
    let ahead = gunner.and_then(|g| {
        let way = g.nav.goal.filter(|p| p.distance(g.nav.position) > 1.0)?;
        let from = g.nav.position;
        Some(map::point(
            from,
            way,
            (DRAG_LEAD_M / from.distance(way)).min(1.0),
        ))
    });
    let anchor = ahead.unwrap_or(gunner.map_or(mount.position, |g| g.nav.position));
    let facing = match (ahead, gunner) {
        (Some(to), Some(g)) => (to.y - g.nav.position.y).atan2(to.x - g.nav.position.x),
        _ => mount.facing_rad,
    };
    let (fx, fy) = (facing.cos(), facing.sin());
    let spot = project_clear(
        terrain,
        Point {
            x: anchor.x - fx * back - fy * side,
            y: anchor.y - fy * back + fx * side,
        },
    );
    // Men on their way go all the way, so that two who cross do not stop on one spot.
    let tolerance = if going_to(u, spot) {
        ARRIVED_M
    } else {
        PLACE_TOLERANCE_M
    };
    let there = ahead.is_none() && u.nav.position.distance(spot) <= tolerance;
    Some(MountDirective {
        move_to: (!there).then_some(spot),
        hold: there,
    })
}

/// Metres behind the gun and to its left where the loader works.
const LOADER_PLACE: (f64, f64) = (0.9, 0.8);
/// Places of the others, as the squad templates set them out: the leader or the first of them, then
/// the rest.
const CREW_PLACES: [(f64, f64); 5] = [
    (1.8, -1.6),
    (0.9, -0.8),
    (2.34, 0.0),
    (2.4, 1.6),
    (3.2, -0.8),
];
/// A crewman this close to his place is in it.
const PLACE_TOLERANCE_M: f64 = 1.1;
/// A crewman walking to his place stops this close to it.
const ARRIVED_M: f64 = 0.3;
/// How far ahead of a gun on the move its crew makes for, so that they keep up with it.
const DRAG_LEAD_M: f64 = 2.0;

fn going_to(u: &Unit, place: Point) -> bool {
    u.nav.goal.is_some_and(|g| g.distance(place) < 0.5)
}

/// The place of a crewman who is neither gunner nor loader: his own while the crew is unchanged.
fn crew_place(mount: &MountRuntime, unit_idx: usize) -> (f64, f64) {
    let nth = mount
        .crew
        .iter()
        .filter(|&&i| Some(i) != mount.gunner && Some(i) != mount.loader)
        .position(|&i| i == unit_idx)
        .unwrap_or(0);
    let (back, side) = CREW_PLACES[nth % CREW_PLACES.len()];
    // A larger crew than the templates' stands in further rows behind.
    (back + 2.4 * (nth / CREW_PLACES.len()) as f64, side)
}
