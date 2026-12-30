//! Optional scenario features and the cumulative changes since deployment (ADR 0033).
use super::{ArenaMap, FactionDefinition, Obstacle, Point};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Battlefield {
    pub rooms: Vec<Room>,
    pub batteries: Vec<Battery>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Material {
    Stone,
    #[default]
    Brick,
    Timber,
    Earth,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub x: u32,
    pub y: u32,
    pub material: Material,
    /// Damage belongs to the battle copy only.
    #[serde(skip)]
    #[cfg_attr(feature = "ts-export", ts(skip))]
    pub(crate) damage: Vec<u8>,
    #[serde(skip)]
    #[cfg_attr(feature = "ts-export", ts(skip))]
    pub(crate) roof_damage: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum Shell {
    #[default]
    He,
    Shrapnel,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub faction: u32,
    pub gun: String,
    pub target: Point,
    pub shell: Shell,
    pub rounds: u32,
    pub start_seconds: u32,
    pub interval_seconds: u32,
    pub hold_for_orders: bool,
    pub lift_for_friendlies: bool,
    /// An officer asked for this mission, so it waits for no sighting. Belongs to the battle copy
    /// only.
    #[serde(skip)]
    #[cfg_attr(feature = "ts-export", ts(skip))]
    pub(crate) requested: bool,
    /// The last round it corrects its fire from. Belongs to the battle copy only.
    #[serde(skip)]
    #[cfg_attr(feature = "ts-export", ts(skip))]
    pub(crate) fall: Option<crate::artillery::Fall>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct TerrainDelta {
    pub revision: u32,
    pub changed_tick: u32,
    pub cells: std::collections::BTreeMap<u32, super::TerrainCellInfo>,
    /// Cell index and new height in centimetres (zero means rubble).
    pub walls: Vec<(u32, u32)>,
    pub roofs: Vec<u32>,
    pub cleared: Vec<u32>,
    pub craters: Vec<u32>,
}

pub(crate) const SIDE: u32 = 7;
/// Rounding allowed for in telling whether a shell stopped at a wall face, metres.
const FACE_M: f64 = 1e-6;
impl Room {
    pub(crate) fn contains(&self, p: Point) -> bool {
        (self.x as f64..(self.x + SIDE) as f64).contains(&p.x)
            && (self.y as f64..(self.y + SIDE) as f64).contains(&p.y)
    }
    /// Whether `p` lies in the room or on the outer face of any of its walls, which a shell that
    /// strikes one stops at.
    pub(crate) fn touches(&self, p: Point) -> bool {
        let on = |v: f64, from: u32| {
            let from = f64::from(from);
            (from - FACE_M..=from + f64::from(SIDE) + FACE_M).contains(&v)
        };
        on(p.x, self.x) && on(p.y, self.y)
    }
    pub(crate) fn strength(&self) -> u8 {
        match self.material {
            Material::Stone => 6,
            Material::Brick => 4,
            Material::Timber => 2,
            Material::Earth => 5,
        }
    }
    // A doorway facing each end of the street and a low sill on each face.
    pub(crate) fn height(&self, i: u32) -> u32 {
        let (x, y) = (i % SIDE, i / SIDE);
        let edge = SIDE - 1;
        if (x != 0 && x != edge && y != 0 && y != edge) || (x == 3 && (y == 0 || y == edge)) {
            return 0;
        }
        let sill = y == 3 || x == 1 || x == 5;
        let loss = self.damage.get(i as usize).copied().unwrap_or_default();
        if loss >= self.strength() {
            0
        } else if loss > 0 {
            if sill {
                40
            } else {
                110
            }
        } else if sill {
            85
        } else {
            300
        }
    }
}

impl ArenaMap {
    /// Whether `p` lies in a building: a room whose roof still holds.
    pub(crate) fn indoors(&self, p: Point) -> bool {
        self.battlefield.as_ref().is_some_and(|b| {
            b.rooms
                .iter()
                .any(|r| r.contains(p) && r.roof_damage < r.strength())
        })
    }
    pub(crate) fn room_walls(&self) -> Vec<Obstacle> {
        let mut walls = Vec::new();
        if let Some(b) = &self.battlefield {
            for r in &b.rooms {
                for i in 0..SIDE * SIDE {
                    let h = r.height(i);
                    if h > 0 {
                        walls.push(Obstacle {
                            x: r.x + i % SIDE,
                            y: r.y + i / SIDE,
                            width: 1,
                            height: 1,
                            height_metres: f64::from(h) / 100.,
                        });
                    }
                }
            }
        }
        walls
    }
    pub(crate) fn battlefield_problem(
        &self,
        factions: &[FactionDefinition],
    ) -> Option<&'static str> {
        let b = self.battlefield.as_ref()?;
        if b.rooms.len() > 128 || b.batteries.len() > 8 {
            return Some("Use at most 128 rooms and eight batteries.");
        }
        for (i, r) in b.rooms.iter().enumerate() {
            if r.x.saturating_add(SIDE) > self.width
                || r.y.saturating_add(SIDE) > self.height
                || b.rooms[..i]
                    .iter()
                    .any(|o| o.x.abs_diff(r.x) < SIDE && o.y.abs_diff(r.y) < SIDE)
                || self.obstacles.iter().any(|o| {
                    o.x < r.x + SIDE
                        && r.x < o.x + o.width
                        && o.y < r.y + SIDE
                        && r.y < o.y + o.height
                })
            {
                return Some("Each room needs a clear 7 by 7 area inside the map.");
            }
        }
        for (i, a) in b.batteries.iter().enumerate() {
            if !matches!(a.gun.as_str(), "canon-75" | "fk-77")
                || !factions.iter().any(|f| f.id == a.faction)
                || b.batteries[..i].iter().any(|o| o.faction == a.faction)
                || !(1..=100).contains(&a.rounds)
                || !(2..=120).contains(&a.interval_seconds)
                || a.start_seconds > 3600
                || !(0.0..self.width as f64).contains(&a.target.x)
                || !(0.0..self.height as f64).contains(&a.target.y)
            {
                return Some("Use one 75 or 77 mm battery per faction, 1–100 rounds, 2–120 s intervals, start by 3600 s and an on-map target.");
            }
        }
        None
    }
}
