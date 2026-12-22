//! What a viewer may see of recent impacts (ADR 0011), split from `fog/mod.rs`.
//!
//! Invariant: read-only; an impact never gives away a shooter or a struck man the viewer does not
//! see.

use super::ViewerVisibility;
use crate::{types::*, unit::Unit};

impl ViewerVisibility<'_> {
    /// Filters impact events for this viewer: omits `origin` when the shooter is unseen,
    /// clears `hit_unit_id` if the struck unit is hidden from the viewer, and drops unseen
    /// melee events so hidden close-combat positions never leak in multi-faction fog of war.
    /// In Commander view a hit on a soldier out of his sight is dropped: he has yet to hear of it.
    pub(crate) fn filter_impacts(
        &self,
        impacts: &[ImpactEvent],
        units: &[Unit],
    ) -> Vec<ImpactEvent> {
        if self.is_all_seeing {
            return impacts.to_vec();
        }
        impacts
            .iter()
            .filter_map(|ev| {
                let shooter_visible = self.is_id_visible(units, ev.shooter_id);
                let hit_unit_id = ev.hit_unit_id.filter(|&id| self.is_id_visible(units, id));
                if ev.source == ImpactSource::Melee && !shooter_visible && hit_unit_id.is_none() {
                    return None;
                }
                if self.reports.is_some() && ev.hit_unit_id.is_some() && hit_unit_id.is_none() {
                    return None;
                }
                Some(ImpactEvent {
                    tick: ev.tick,
                    shooter_id: ev.shooter_id,
                    source: ev.source,
                    origin: if shooter_visible { ev.origin } else { None },
                    impact: ev.impact,
                    kind: ev.kind,
                    hit_unit_id,
                    friendly_fire: if ev.source == ImpactSource::Blast {
                        ev.friendly_blast_victims
                            .iter()
                            .any(|&i| self.is_index_visible(i))
                    } else {
                        ev.friendly_fire
                    },
                    blast_radius: ev.blast_radius,
                    friendly_blast_victims: Vec::new(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[test]
fn blast_colour_only_reports_visible_friendly_victims() {
    let mut vis = ViewerVisibility {
        is_all_seeing: false,
        viewer_units: vec![],
        viewer_unit_mask: vec![],
        visible_unit: vec![false, true],
        friendly_unit: vec![],
        currently_seen_enemy: vec![],
        exact_enemy_hp: false,
        reports: None,
    };
    for origin in [None, Some(Point::default())] {
        let mut blast = ImpactEvent {
            tick: 1,
            shooter_id: 0,
            source: ImpactSource::Blast,
            origin,
            impact: Point::default(),
            kind: ImpactKind::Blast,
            hit_unit_id: None,
            friendly_fire: true,
            blast_radius: Some(7.),
            friendly_blast_victims: vec![0],
        };
        for (victims, expected) in [(vec![0], false), (vec![1], true), (vec![0, 1], true)] {
            blast.friendly_blast_victims = victims;
            let filtered = vis.filter_impacts(std::slice::from_ref(&blast), &[]);
            assert_eq!(filtered[0].friendly_fire, expected);
            assert!(filtered[0].friendly_blast_victims.is_empty());
            assert_eq!(filtered[0].blast_radius, Some(7.));
        }
        vis.is_all_seeing = true;
        blast.friendly_blast_victims = vec![0];
        assert!(vis.filter_impacts(&[blast], &[])[0].friendly_fire);
        vis.is_all_seeing = false;
    }
}

#[cfg(test)]
#[test]
fn commander_view_drops_a_hit_on_a_man_out_of_his_sight() {
    let hit = ImpactEvent {
        tick: 1,
        shooter_id: 0,
        source: ImpactSource::Shot,
        origin: None,
        impact: Point::default(),
        kind: ImpactKind::Soldier,
        hit_unit_id: Some(7),
        friendly_fire: false,
        blast_radius: None,
        friendly_blast_victims: vec![],
    };
    let miss = ImpactEvent {
        kind: ImpactKind::Ground,
        hit_unit_id: None,
        ..hit.clone()
    };
    let reports = crate::orders::FriendlyReports::default();
    let vis = ViewerVisibility {
        is_all_seeing: false,
        viewer_units: vec![],
        viewer_unit_mask: vec![],
        visible_unit: vec![],
        friendly_unit: vec![],
        currently_seen_enemy: vec![],
        exact_enemy_hp: true,
        reports: Some(&reports),
    };
    let seen = vis.filter_impacts(&[hit, miss], &[]);
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].kind, ImpactKind::Ground);
}
