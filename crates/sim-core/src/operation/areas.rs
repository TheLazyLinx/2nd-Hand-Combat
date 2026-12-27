//! Where the player may put his men between two linked battles (#257).
//!
//! Invariants:
//! - The areas are the author's. They do not depend on which enemy came, so they tell nothing of him.
//! - No enemy stands where he could be in the way of a man inside an area, so no refusal gives him
//!   away. A man outside is refused for that alone, whoever else is there.

use crate::{
    objectives::shape_fits,
    types::*,
    validation::{first_blocked, name_valid, MIN_PLACEMENT_GAP_M, NAME_MAX},
};
use serde::{Deserialize, Serialize};

/// Part of the ground the side may deploy on, and where a squad sent there stands.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct DeploymentArea {
    /// What the player calls it, such as "North cottage".
    pub name: String,
    pub shape: ObjectiveZoneShape,
    /// Places for one man each, the first to be taken first. A squad that the player sends here
    /// needs one for every man.
    pub places: Vec<Point>,
}

/// The areas in which the side that fights on may deploy, on the map of the second battle.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct DeploymentAreas(pub Vec<DeploymentArea>);

impl DeploymentAreas {
    /// Every area is sound on the map of `second`, with every man of `faction` in one of them and every
    /// enemy clear of them all.
    pub(super) fn check(&self, second: &Scenario, faction: u32) -> Result<(), String> {
        for area in &self.0 {
            area.check(&second.map)?;
        }
        self.admit(second, faction)?;
        let mut enemies = second.units.iter().filter(|u| u.faction != faction);
        let near = |u: &&UnitPlacement| {
            let mut areas = self.0.iter();
            areas.any(|area| grown(area.shape, MIN_PLACEMENT_GAP_M).contains(u.position))
        };
        match enemies.find(near) {
            Some(u) => Err(format!("Enemy #{} starts in a deployment area.", u.id)),
            None => Ok(()),
        }
    }

    /// Refuses `second` if a man of `faction` stands outside every area.
    pub(super) fn admit(&self, second: &Scenario, faction: u32) -> Result<(), String> {
        let mut own = second.units.iter().filter(|u| u.faction == faction);
        match own.find(|u| !self.contain(u.position)) {
            Some(u) => Err(format!("Soldier #{} is outside the deployment area.", u.id)),
            None => Ok(()),
        }
    }

    pub(super) fn contain(&self, p: Point) -> bool {
        self.0.iter().any(|area| area.shape.contains(p))
    }
}

impl DeploymentArea {
    /// It has a name and fits on `map`, and a man can stand on each of its places with a man on
    /// every other.
    fn check(&self, map: &ArenaMap) -> Result<(), String> {
        let name = &self.name;
        if !name_valid(name, NAME_MAX) || !shape_fits(self.shape, map) {
            return Err(
                "Deployment areas must have a valid name and fit inside the map of the second battle with size >= 2 m."
                    .into(),
            );
        }
        for (i, &place) in self.places.iter().enumerate() {
            let taken = |&other: &Point| place.distance(other) < MIN_PLACEMENT_GAP_M;
            if !self.shape.contains(place) || self.places[..i].iter().any(taken) {
                return Err(format!(
                    "Place {} of the deployment area '{name}' is outside it or taken.",
                    i + 1
                ));
            }
        }
        match first_blocked(map, &self.places) {
            Some(p) => Err(format!(
                "The place at ({}, {}) in the deployment area '{name}' is not on open ground.",
                p.x, p.y
            )),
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
