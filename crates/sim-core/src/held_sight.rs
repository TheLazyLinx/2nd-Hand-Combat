//! What an observer goes on holding between two samples of far sight (`perception.rs`): marks for
//! his previous sight list, and the changed ground across which he looks again.

use crate::{changed_ground::ChangedGround, perception::Sighting, types::Point, unit::Unit};

/// One observer's previous sightings by unit index, stamped so that loading the next observer's
/// needs no clearing.
#[derive(Default)]
pub(crate) struct HeldMarks {
    stamp: Vec<u32>,
    held: Vec<Option<Sighting>>,
    current: u32,
    /// Ground that shells changed last tick (`changed_ground.rs`).
    pub(crate) changed: Vec<ChangedGround>,
}

impl HeldMarks {
    pub(crate) fn load(&mut self, units: usize, previous: &[Sighting]) {
        if self.stamp.len() < units {
            self.stamp.resize(units, 0);
            self.held.resize(units, None);
        }
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            self.stamp.fill(0);
            self.current = 1;
        }
        for &s in previous {
            self.stamp[s.index] = self.current;
            self.held[s.index] = Some(s);
        }
    }

    /// Whether his sight line to `target` crosses changed ground. `#[cold]` keeps it out of the
    /// hot loop: written inline there, it stopped `sight` being inlined and made both perception
    /// stages up to twice as slow in battles without a single shell (`bench:rust:check`).
    #[cold]
    pub(crate) fn crosses_changed(&self, me: &Unit, target: Point) -> bool {
        let from = me.nav.position;
        self.changed.iter().any(|g| g.crosses(from, target))
    }

    #[inline]
    pub(crate) fn get(&self, j: usize) -> Option<Sighting> {
        (self.stamp[j] == self.current)
            .then(|| self.held[j])
            .flatten()
    }
}
