//! Per-unit move and hold directives for the gunner and loader assigned to a mount, including
//! dragging a packed mount to its relocation point.

use super::*;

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
        if u.nav.position.distance(mount.position) > 0.9 {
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

    if is_loader || mount.crew.contains(&unit_idx) {
        let anchor = if mount.state.kind() == MountStateKind::Packed {
            mount
                .gunner
                .map(|g| units[g].nav.position)
                .unwrap_or(mount.position)
        } else {
            mount.position
        };
        let (fx, fy) = (mount.facing_rad.cos(), mount.facing_rad.sin());
        let side = if is_loader { 1.0 } else { -1.0 };
        let offset = Point {
            x: anchor.x - fx * 0.9 - fy * 0.8 * side,
            y: anchor.y - fy * 0.9 + fx * 0.8 * side,
        };
        let spot = project_clear(terrain, offset);
        if u.nav.position.distance(spot) > 1.4 {
            return Some(MountDirective {
                move_to: Some(spot),
                hold: false,
            });
        }
        return Some(MountDirective {
            move_to: None,
            hold: true,
        });
    }

    None
}
