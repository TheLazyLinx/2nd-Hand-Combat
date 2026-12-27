//! Where the player may put his men between two linked battles (#257).
//!
//! Invariants:
//! - The areas are the author's. They do not depend on which enemy came, so they tell nothing of him.
//! - No enemy stands where he could be in the way of a man inside an area, so no refusal gives him
//!   away. A man outside is refused for that alone, whoever else is there.

use crate::{objectives::shape_fits, types::*, validation::MIN_PLACEMENT_GAP_M};
use serde::{Deserialize, Serialize};

/// The areas in which the side that fights on may deploy, on the map of the second battle.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct DeploymentAreas(pub Vec<ObjectiveZoneShape>);

impl DeploymentAreas {
    /// Every area fits on the map of `second`, with every man of `faction` in one of them and every
    /// enemy clear of them all.
    pub(super) fn check(&self, second: &Scenario, faction: u32) -> Result<(), String> {
        if !self.0.iter().all(|&area| shape_fits(area, &second.map)) {
            return Err(
                "Deployment areas must fit inside the map of the second battle with size >= 2 m."
                    .into(),
            );
        }
        self.admit(second, faction)?;
        let mut enemies = second.units.iter().filter(|u| u.faction != faction);
        let near = |u: &&UnitPlacement| {
            let mut areas = self.0.iter();
            areas.any(|&area| grown(area, MIN_PLACEMENT_GAP_M).contains(u.position))
        };
        match enemies.find(near) {
            Some(u) => Err(format!("Enemy #{} starts in a deployment area.", u.id)),
            None => Ok(()),
        }
    }

    /// Refuses `second` if a man of `faction` stands outside every area.
    pub(super) fn admit(&self, second: &Scenario, faction: u32) -> Result<(), String> {
        let mut own = second.units.iter().filter(|u| u.faction == faction);
        match own.find(|u| !self.0.iter().any(|area| area.contains(u.position))) {
            Some(u) => Err(format!("Soldier #{} is outside the deployment area.", u.id)),
            None => Ok(()),
        }
    }
}

/// `area` with `margin` metres more on every side.
fn grown(area: ObjectiveZoneShape, margin: f64) -> ObjectiveZoneShape {
    match area {
        ObjectiveZoneShape::Circle { center, radius } => ObjectiveZoneShape::Circle {
            center,
            radius: radius + margin,
        },
        ObjectiveZoneShape::Rect {
            x,
            y,
            width,
            height,
        } => ObjectiveZoneShape::Rect {
            x: x - margin,
            y: y - margin,
            width: width + 2.0 * margin,
            height: height + 2.0 * margin,
        },
    }
}
