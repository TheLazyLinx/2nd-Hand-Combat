//! Viewer contacts stand where the soldier who saw the enemy judges him to be (ADR 0030 §3), on the
//! faction's own map and in the reports that reach the commander.

use crate::{
    battle::Battle,
    test_builders::{hold_soldier, scenario},
    types::*,
};

fn pt(x: f64) -> Point {
    Point { x, y: 20.5 }
}

/// Officer 1 behind a wall at x = 30, squad leader 2 beyond it, and German 3 some 100 m further
/// on, in the open before a second wall at x = 180. The leader and the German are unarmed, so nobody fires.
fn battle() -> Battle {
    let mut map = ArenaMap::flat(200, 40);
    for x in [30, 180] {
        map.obstacles.push(Obstacle {
            x,
            y: 0,
            width: 1,
            height: 40,
            height_metres: 4.0,
        });
    }
    let unarmed = |u: UnitPlacement| UnitPlacement {
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        doctrine: DoctrineOverrides {
            out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
            ..u.doctrine.clone()
        },
        ..u
    };
    Battle::new(Scenario {
        groups: vec![GroupDefinition {
            id: 10,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        }),
        ..scenario(
            map,
            vec![
                hold_soldier(1, 0, "fr-officer-1914", pt(10.5), None),
                unarmed(hold_soldier(2, 0, "fr-infantry-1914", pt(60.5), Some(10))),
                unarmed(hold_soldier(3, 1, "de-infantry-1914", pt(160.5), None)),
            ],
        )
    })
    .expect("valid scenario")
}

/// Where the squad leader judges the German to be.
fn judged(battle: &Battle) -> Point {
    battle.units_for_test()[1].perception.threats()[0].judged
}

fn contact(battle: &Battle, viewer: &Viewer) -> Option<ViewerContact> {
    battle.viewer_contacts(viewer).into_iter().next()
}

#[test]
fn a_man_in_view_is_shown_where_he_is_and_one_out_of_view_where_he_was_judged_to_be() {
    let faction = Viewer::Faction { faction_id: 0 };
    let mut b = battle();
    while contact(&b, &faction).is_none() {
        assert!(b.tick() < 400, "the leader identifies him");
        b.step();
    }
    let seen = contact(&b, &faction).unwrap();
    assert!(seen.currently_seen);
    assert_eq!(seen.position, pt(160.5));

    // He slips behind the far wall, out of everybody's sight.
    b.units_mut_for_test()[2].nav.position = pt(190.5);
    for _ in 0..20 {
        b.step();
    }
    let judged = judged(&b);
    assert!(judged.distance(pt(160.5)) > 0.5, "a misjudged range");
    let remembered = contact(&b, &faction).unwrap();
    assert!(!remembered.currently_seen);
    assert_eq!(remembered.position, judged);
}

#[test]
fn the_commander_is_told_where_the_squad_judges_the_enemy_to_be() {
    let commander = Viewer::Commander { unit_id: 1 };
    let mut b = battle();
    while contact(&b, &commander).is_none() {
        assert!(b.tick() < 1500, "the report arrives");
        b.step();
    }
    let judged = judged(&b);
    assert!(judged.distance(pt(160.5)) > 0.5, "a misjudged range");
    let told = contact(&b, &commander).unwrap();
    assert_eq!(told.source, ContactSource::Reported);
    assert_eq!(told.position, judged);
}

#[test]
fn an_enemy_seen_lying_dead_is_no_longer_a_contact_but_one_not_seen_still_is() {
    let faction = Viewer::Faction { faction_id: 0 };
    let shown = |b: &Battle| {
        b.snapshot_for_viewer(&faction)
            .units
            .iter()
            .any(|u| u.id == 3)
    };
    let mut b = battle();
    while contact(&b, &faction).is_none() {
        assert!(b.tick() < 400, "the leader identifies him");
        b.step();
    }
    b.units_mut_for_test()[2].vitals.hp = 0.0;
    b.step();
    assert_eq!(b.units_for_test()[1].perception.threats().len(), 1);
    assert!(shown(&b), "his body lies in plain sight");
    assert!(contact(&b, &faction).is_none(), "nobody marks him as lost");

    // Out of everybody's sight, nobody knows that he fell.
    b.units_mut_for_test()[2].nav.position = pt(190.5);
    assert!(!shown(&b));
    assert!(contact(&b, &faction).is_some_and(|c| !c.currently_seen));
}
