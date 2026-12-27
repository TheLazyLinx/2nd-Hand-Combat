//! The ground two linked battles share when the map shifts east or west between them (#256).
//!
//! Invariants:
//! - A point at `x` on the first map is at `x - shift` on the second. `y` is the same on both.
//! - Whatever both maps show is the same on both. Ground on only one of them may be anything.
//! - The second battle's men, plans and objectives are authored on its own map. Only what is left
//!   lying on the ground, the rifle pits, is moved.

use crate::types::{SIDE as ROOM_SIDE, *};
use std::ops::Range;

/// How the cells of the first map lie on the second.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ground {
    shift: i64,
    first_width: i64,
    second_width: i64,
}

impl Ground {
    /// The second map lies `shift` metres further east than the first.
    pub(super) fn new(first: &ArenaMap, second: &ArenaMap, shift: i32) -> Self {
        Self {
            shift: i64::from(shift),
            first_width: i64::from(first.width),
            second_width: i64::from(second.width),
        }
    }

    /// Refuses maps that share no ground or differ where they do. Each must be sound on its own.
    pub(super) fn check(&self, first: &ArenaMap, second: &ArenaMap) -> Result<(), String> {
        if first.height != second.height {
            return Err("Both battles must be fought on maps of the same height.".into());
        }
        if self.columns().is_empty() {
            return Err("The maps of the two battles share no ground.".into());
        }
        self.compare_cells(first, second)?;
        self.compare_rooms(first, second)
    }

    /// The columns of the first map that are on the second too.
    fn columns(&self) -> Range<i64> {
        self.shift.max(0)..self.first_width.min(self.shift + self.second_width)
    }

    /// The cell of the second map that is `cell` of the first. `None` if it is off the map.
    pub(super) fn moved(&self, cell: usize) -> Option<usize> {
        let cell = cell as i64;
        let (x, y) = (cell % self.first_width, cell / self.first_width);
        let on_both = self.columns().contains(&x);
        on_both.then(|| (y * self.second_width + x - self.shift) as usize)
    }

    /// The middle of `cell` of the first map, on the second.
    pub(super) fn place(&self, cell: usize) -> Option<Point> {
        let cell = self.moved(cell)? as i64;
        Some(Point {
            x: (cell % self.second_width) as f64 + 0.5,
            y: (cell / self.second_width) as f64 + 0.5,
        })
    }

    fn compare_cells(&self, first: &ArenaMap, second: &ArenaMap) -> Result<(), String> {
        self.compare_grid("surface", (&first.surfaces, &second.surfaces), 0)?;
        self.compare_grid("height", (&first.elevations, &second.elevations), 1)?;
        self.compare_grid("obstacle", (&wall_heights(first), &wall_heights(second)), 0)
    }

    /// Compares two grids row by row where they overlap. Each has a value for every cell of its map
    /// and `extra` more in a row: the ground's height is given at the corners.
    fn compare_grid<T: PartialEq>(
        &self,
        what: &str,
        (first, second): (&[T], &[T]),
        extra: i64,
    ) -> Result<(), String> {
        let columns = self.columns();
        let part =
            |shift: i64| (columns.start - shift) as usize..(columns.end - shift + extra) as usize;
        let (here, there) = (part(0), part(self.shift));
        let first_rows = first.chunks((self.first_width + extra) as usize);
        let second_rows = second.chunks((self.second_width + extra) as usize);
        for (y, (a, b)) in first_rows.zip(second_rows).enumerate() {
            let mut pairs = a[here.clone()].iter().zip(&b[there.clone()]);
            if let Some(i) = pairs.position(|(a, b)| a != b) {
                return Err(different(what, columns.start + i as i64, y));
            }
        }
        Ok(())
    }

    fn compare_rooms(&self, first: &ArenaMap, second: &ArenaMap) -> Result<(), String> {
        let a = self.shared_rooms(first, 0)?;
        let b = self.shared_rooms(second, self.shift)?;
        let missing = |from: &[SharedRoom], other: &[SharedRoom]| {
            from.iter().find(|r| !other.contains(r)).copied()
        };
        match missing(&a, &b).or_else(|| missing(&b, &a)) {
            Some((x, y, _)) => Err(different("room", x, y as usize)),
            None => Ok(()),
        }
    }

    /// The rooms of `map` on shared ground, by their place on the first map, `east` of their own.
    fn shared_rooms(&self, map: &ArenaMap, east: i64) -> Result<Vec<SharedRoom>, String> {
        let columns = self.columns();
        let mut shared = Vec::new();
        for room in map.battlefield.iter().flat_map(|b| &b.rooms) {
            let x = i64::from(room.x) + east;
            let end = x + i64::from(ROOM_SIDE);
            if columns.start <= x && end <= columns.end {
                shared.push((x, room.y, room.material));
            } else if x < columns.end && columns.start < end {
                return Err(format!(
                    "The edge of a map cuts the room at ({x}, {}) of the first map.",
                    room.y
                ));
            }
        }
        Ok(shared)
    }
}

/// A room by its corner on the first map.
type SharedRoom = (i64, u32, Material);

fn different(what: &str, x: i64, y: usize) -> String {
    format!(
        "Both battles must be fought on the same ground: the {what} at ({x}, {y}) of the first map is different on the second."
    )
}

/// The height of the obstacle on each cell, 0 without one. The tallest counts, as in battle.
fn wall_heights(map: &ArenaMap) -> Vec<f64> {
    let mut heights = vec![0.0_f64; map.surfaces.len()];
    for o in &map.obstacles {
        for y in o.y..o.y + o.height {
            for x in o.x..o.x + o.width {
                let cell = &mut heights[(y * map.width + x) as usize];
                *cell = cell.max(o.height_metres);
            }
        }
    }
    heights
}
