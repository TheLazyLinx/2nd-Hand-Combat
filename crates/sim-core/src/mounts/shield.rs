//! A field gun's steel shield (ADR 0034): a plate across the front of the carriage that stops
//! every bullet from the front, whoever stands behind it.
//!
//! Invariant: the plate belongs to the gun, not to its crew's roles or its state, so it is there
//! while they turn the gun, reload or lie wounded. Only a gun packed for the road or a wreck gives
//! no cover. The shot trace meets the plate through the men it shelters, so an abandoned gun stops
//! nothing. Without field guns every soldier's `gun_shield` stays `None` and nothing changes.

use super::{MountRuntime, MountState};
use crate::{types::Point, unit::Unit};

/// How far ahead of the gunner's place the plate stands (m).
const STANDOFF_M: f64 = 0.5;
/// Half the width it covers: the shield, and the armoured ammunition wagon set down beside it (m,
/// provisional).
const HALF_WIDTH_M: f64 = 1.5;
/// Men this close to the gun are checked against its plate (m): the whole crew at their places.
const SHELTER_M: f64 = 3.5;

/// A field gun's shield, as the shot trace and the men beside it meet it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plate {
    centre: Point,
    /// Unit vector the gun faces along.
    facing: (f64, f64),
}

impl Plate {
    /// Height of the top edge above the ground (m, provisional).
    pub(crate) const TOP_M: f64 = 1.5;
    /// Share of a bullet's suppression felt by a man who has the plate between him and the
    /// shooter (provisional): crews were given it to serve the gun under rifle fire.
    pub(crate) const FELT_SHARE: f64 = 0.1;

    fn of(mount: &MountRuntime) -> Option<Self> {
        if !mount.spec.field_gun() || mount.destroyed {
            return None;
        }
        let facing = match mount.state {
            MountState::Packed => return None,
            MountState::SettingUp {
                target_facing_rad, ..
            } => target_facing_rad,
            _ => mount.facing_rad,
        };
        Some(Self::ahead_of(mount.position, facing))
    }

    pub(crate) fn ahead_of(gun: Point, facing_rad: f64) -> Self {
        let (y, x) = facing_rad.sin_cos();
        Self {
            centre: Point {
                x: gun.x + x * STANDOFF_M,
                y: gun.y + y * STANDOFF_M,
            },
            facing: (x, y),
        }
    }

    /// How far along the way from `a` to `b` (0 to 1) it crosses the plate from the front, or
    /// `None` when it passes beside it or comes from behind.
    pub(crate) fn crossing(&self, a: Point, b: Point) -> Option<f64> {
        let (fx, fy) = self.facing;
        let ahead = (a.x - self.centre.x) * fx + (a.y - self.centre.y) * fy;
        let closing = (a.x - b.x) * fx + (a.y - b.y) * fy;
        if ahead <= 0.0 || closing < ahead {
            return None;
        }
        let t = ahead / closing;
        let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let aside = (y - self.centre.y) * fx - (x - self.centre.x) * fy;
        (aside.abs() <= HALF_WIDTH_M).then_some(t)
    }
}

/// Gives every soldier beside a field gun its plate, and takes it from everyone else.
pub(super) fn refresh(mounts: &[MountRuntime], units: &mut [Unit]) {
    for u in units.iter_mut() {
        u.combat.gun_shield = None;
    }
    for m in mounts {
        let Some(plate) = Plate::of(m) else {
            continue;
        };
        for u in units.iter_mut() {
            if u.nav.position.distance(m.position) <= SHELTER_M {
                u.combat.gun_shield = Some(plate);
            }
        }
    }
}
