//! The read-only world view a simulation stage hands to its systems (review SMELL-1): the units,
//! the spatial grid, the terrain, and the tick, as they stand at one point in the step.
//!
//! Invariant: a view is a snapshot of borrows. Anything that moves or damages units, or rebuilds
//! the grid, ends the view first; the borrow checker enforces it.

use crate::{spatial::SpatialGrid, terrain::Terrain, unit::Unit};

#[derive(Clone, Copy)]
pub(crate) struct WorldView<'a> {
    pub units: &'a [Unit],
    pub spatial: &'a SpatialGrid,
    pub terrain: Terrain<'a>,
    pub tick: u32,
}
