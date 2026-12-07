//! Presentation viewer policy (ADR 0021 §12, review ARCH-3): which fog-of-war viewer a client
//! may show for a battle. In an Officer Mode battle without `allowAllSeeingViewer`, the only
//! viewer is the active commander's own point of view. It follows the 2IC handover, and no other
//! unit's eyes (an enemy's least of all) can be borrowed. Vanilla battles allow every viewer.
//!
//! Invariant: viewers are presentation only. Nothing here changes battle state, and the policy
//! reads only the Officer Mode configuration and the active commander.

use crate::{battle::Battle, types::Viewer};

impl Battle {
    /// The viewer a client starts with: the active commander's point of view in an Officer Mode
    /// battle, otherwise All-seeing (also when no commander survives).
    pub fn initial_viewer(&self) -> Viewer {
        match (self.officer_mode_config(), self.active_commander_id()) {
            (Some(_), Some(unit_id)) => Viewer::Commander { unit_id },
            _ => Viewer::AllSeeing,
        }
    }

    /// `requested` if this battle allows it. An Officer Mode battle locked to the commander's
    /// point of view refuses every other viewer, including another unit's point of view.
    pub fn resolve_viewer(&self, requested: Viewer) -> Result<Viewer, String> {
        let Some(cfg) = self.officer_mode_config() else {
            return Ok(requested);
        };
        if cfg.allow_all_seeing_viewer {
            return Ok(requested);
        }
        match (&requested, self.active_commander_id()) {
            (Viewer::Commander { unit_id }, Some(active)) if *unit_id == active => Ok(requested),
            (Viewer::Commander { .. }, _) => Err(
                "Officer Mode's Commander POV shows only the active commander's point of view."
                    .into(),
            ),
            _ => Err(
                "Officer Mode locks viewer to Commander POV unless All-seeing viewer was enabled before start."
                    .into(),
            ),
        }
    }

    /// `viewer` after the battle has advanced: a Commander viewer follows the active commander
    /// through a 2IC handover. Any other viewer is unchanged.
    pub fn follow_commander(&self, viewer: Viewer) -> Viewer {
        match (&viewer, self.active_commander_id()) {
            (Viewer::Commander { .. }, Some(unit_id)) => Viewer::Commander { unit_id },
            _ => viewer,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{battle::Battle, types::*};

    fn soldier(
        id: u32,
        faction: u32,
        definition_id: &str,
        x: f64,
        group: Option<u32>,
    ) -> UnitPlacement {
        UnitPlacement {
            id,
            faction,
            definition_id: definition_id.into(),
            position: Point { x, y: 20.5 },
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
            group,
            ..Default::default()
        }
    }

    /// Commander 1 with 2IC 2 in the HQ group, and enemy 50 behind a wall; `officer` sets the
    /// Officer Mode block (`None` for a Vanilla battle).
    fn battle(officer: Option<bool>) -> Battle {
        let mut map = ArenaMap::flat(200, 40);
        map.obstacles.push(Obstacle {
            x: 170,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 3.0,
        });
        Battle::new(Scenario {
            map,
            seed: 3,
            factions: crate::default_factions(),
            groups: vec![GroupDefinition {
                id: 1,
                name: "HQ".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            loadouts: vec![],
            units: vec![
                soldier(1, 0, "fr-officer-1914", 10.5, Some(1)),
                soldier(2, 0, "fr-officer-1914", 12.5, Some(1)),
                soldier(50, 1, "de-infantry-1914", 180.5, None),
            ],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: officer.map(|allow_all_seeing_viewer| OfficerModeConfig {
                player_faction: 0,
                commander_unit_id: Some(1),
                allow_all_seeing_viewer,
            }),
            time_limit: Some(300.0),
        })
        .expect("valid viewer-policy scenario")
    }

    #[test]
    fn officer_mode_starts_on_the_commander_and_vanilla_starts_all_seeing() {
        assert_eq!(
            battle(Some(false)).initial_viewer(),
            Viewer::Commander { unit_id: 1 }
        );
        assert_eq!(battle(None).initial_viewer(), Viewer::AllSeeing);
    }

    #[test]
    fn locked_officer_mode_refuses_every_viewer_but_the_commanders_own() {
        let b = battle(Some(false));
        let own = Viewer::Commander { unit_id: 1 };
        assert_eq!(b.resolve_viewer(own.clone()), Ok(own));
        for refused in [
            Viewer::AllSeeing,
            Viewer::Faction { faction_id: 1 },
            Viewer::Commander { unit_id: 2 },
            Viewer::Commander { unit_id: 50 },
        ] {
            assert!(
                b.resolve_viewer(refused.clone()).is_err(),
                "{refused:?} must be refused"
            );
        }
    }

    #[test]
    fn all_seeing_officer_mode_and_vanilla_battles_allow_any_viewer() {
        for b in [battle(Some(true)), battle(None)] {
            for viewer in [
                Viewer::AllSeeing,
                Viewer::Faction { faction_id: 1 },
                Viewer::Commander { unit_id: 50 },
            ] {
                assert_eq!(b.resolve_viewer(viewer.clone()), Ok(viewer));
            }
        }
    }

    #[test]
    fn commander_viewer_follows_the_2ic_handover_and_others_stay() {
        let mut b = battle(Some(false));
        b.units_mut_for_test()[0].vitals.hp = 0.0;
        b.step();
        assert_eq!(b.active_commander_id(), Some(2));
        let followed = b.follow_commander(Viewer::Commander { unit_id: 1 });
        assert_eq!(followed, Viewer::Commander { unit_id: 2 });
        assert_eq!(b.resolve_viewer(followed.clone()), Ok(followed));
        assert!(b.resolve_viewer(Viewer::Commander { unit_id: 1 }).is_err());
        assert_eq!(b.follow_commander(Viewer::AllSeeing), Viewer::AllSeeing);
    }
}
