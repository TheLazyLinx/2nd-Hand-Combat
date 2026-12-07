//! The combat stage's shared fire context and the landing of one traced round (review SMELL-1).
//! Rifle fire (`aim::execute_fire`), grenades, melee strikes, and heavy-MG bursts all resolve
//! through one `FireContext`.
//!
//! Invariant: every landed round records suppression (when the battle has a suppression pad),
//! then combat noise, then queues its hit for the simultaneous damage pass, then logs its impact
//! event, in that order, whatever fired it.

use crate::{
    ballistics::{NearMiss, ShotTrace},
    morale::{self, events::SuppressionPads},
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
    world::WorldView,
};

/// Everything a combat-stage fire action reads and writes.
pub(crate) struct FireContext<'a> {
    pub units: &'a mut [Unit],
    pub spatial: &'a SpatialGrid,
    pub terrain: Terrain<'a>,
    pub rng: &'a mut u64,
    pub tick: u32,
    pub pads: SuppressionPads,
    pub near_misses: &'a mut Vec<NearMiss>,
    pub suppression_scratch: &'a mut Vec<(usize, f64)>,
    pub hits: &'a mut Vec<crate::wounds::IncomingHit>,
    pub impacts: &'a mut Vec<ImpactEvent>,
}

impl FireContext<'_> {
    /// The read-only world as this fire action sees it.
    pub(crate) fn view(&self) -> WorldView<'_> {
        WorldView {
            units: self.units,
            spatial: self.spatial,
            terrain: self.terrain,
            tick: self.tick,
        }
    }

    /// Lands one traced round fired by `shooter_idx` that deals `damage` on a hit.
    pub(crate) fn land_round(&mut self, shooter_idx: usize, trace: &ShotTrace, damage: f64) {
        let shooter_pos = self.units[shooter_idx].nav.position;
        if self.pads.shot > 0.0 {
            morale::events::record_shot(self, shooter_idx, trace);
        }
        morale::noise::record_shot(
            self.units,
            self.spatial,
            shooter_pos,
            trace.impact,
            trace.kind,
            self.suppression_scratch,
        );
        let (hit_unit_id, friendly_fire) = if let Some(victim_idx) = trace.hit_unit_idx {
            self.hits.push(crate::wounds::IncomingHit {
                target_idx: victim_idx,
                damage,
                source: crate::wounds::HitSource::Shot,
                hit_height_above_ground: trace.hit_height_above_ground,
            });
            (
                Some(self.units[victim_idx].placement.id),
                !is_hostile(
                    self.units[shooter_idx].placement.faction,
                    self.units[victim_idx].placement.faction,
                ),
            )
        } else {
            (None, false)
        };
        self.impacts.push(ImpactEvent {
            tick: self.tick,
            shooter_id: self.units[shooter_idx].placement.id,
            source: ImpactSource::Shot,
            origin: Some(shooter_pos),
            impact: trace.impact,
            kind: trace.kind,
            hit_unit_id,
            friendly_fire,
        });
    }
}
