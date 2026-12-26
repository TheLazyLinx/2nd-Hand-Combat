//! Who marches in close order this tick (`formationOverCover`, ADR 0018 §3).

use super::GroupFormationState;
use crate::{types::*, unit::Unit};

/// Marks the men of `g` who keep their places whatever the cover. In Loose there are none to keep.
pub(super) fn mark(g: &GroupFormationState, units: &mut [Unit]) {
    for &i in &g.members {
        units[i].combat.close_order =
            g.active_formation != Formation::Loose && units[i].doctrine.formation_over_cover;
    }
}
