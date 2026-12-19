//! Tests for `ranging`: a member in earshot sets his sights for the range his leader calls; out
//! of earshot, on a man his leader has not identified, or within near sight, he judges himself.

use super::*;
use crate::{
    definitions::catalog,
    types::{DoctrineOverrides, Point, UnitPlacement},
};

const TARGET: usize = 4;

fn soldier(id: u32, group: Option<u32>, faction: u32, x: f64, y: f64) -> Unit {
    Unit::new(UnitPlacement {
        id,
        faction,
        definition_id: "fr-infantry-1914".into(),
        position: Point { x, y },
        doctrine: catalog().default_doctrine.into(),
        group,
        loadout: None,
        ..Default::default()
    })
}

fn sighting(index: usize, at: Point, range_error: f64) -> Sighting {
    let units = units();
    Sighting {
        index,
        position: at,
        body: units[index].body(),
        observed_tick: 1,
        fresh: true,
        range_error,
        in_view_since: 0,
    }
}

/// Leader 1 and members 2 (2 m off) and 3 (60 m off, out of earshot), all in group 1, and enemy
/// soldiers 5 (index 4, 200 m off) and 6 (index 5, 40 m from member 2).
fn units() -> Vec<Unit> {
    vec![
        soldier(1, Some(1), 0, 10.5, 10.5),
        soldier(2, Some(1), 0, 10.5, 12.5),
        soldier(3, Some(1), 0, 10.5, 70.5),
        soldier(4, None, 0, 0.5, 0.5),
        soldier(5, None, 1, 210.5, 10.5),
        soldier(6, None, 1, 50.5, 12.5),
    ]
}

fn group() -> Vec<GroupDefinition> {
    vec![GroupDefinition {
        id: 1,
        name: "Escouade".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }]
}

#[test]
fn a_member_in_earshot_fires_on_the_range_his_leader_calls() {
    let units = units();
    let far = units[TARGET].nav.position;
    let mut seen = vec![Vec::new(); units.len()];
    // The leader judges the man 25% long; his men judge him short.
    seen[0] = vec![sighting(TARGET, far, 0.25)];
    seen[1] = vec![
        sighting(TARGET, far, -0.1),
        sighting(5, units[5].nav.position, 0.0),
    ];
    seen[2] = vec![sighting(TARGET, far, -0.2)];
    apply_called_ranges(&group(), &units, &mut seen, &mut Vec::new());
    let called = 200.0 * 1.25;
    let d = units[1].nav.position.distance(far);
    assert!((seen[1][0].range_error - (called / d - 1.0)).abs() < 1e-12);
    assert!(
        (d * (1.0 + seen[1][0].range_error) - called).abs() < 1e-9,
        "he sets the called 250 m"
    );
    assert_eq!(seen[0][0].range_error, 0.25, "the leader keeps his own");
    assert_eq!(
        seen[1][1].range_error, 0.0,
        "a man within near sight he judges himself"
    );
    assert_eq!(
        seen[2][0].range_error, -0.2,
        "out of earshot he judges himself"
    );
}

#[test]
fn a_man_the_leader_has_not_identified_is_judged_by_the_member() {
    let units = units();
    let mut seen = vec![Vec::new(); units.len()];
    seen[1] = vec![sighting(TARGET, units[TARGET].nav.position, -0.1)];
    apply_called_ranges(&group(), &units, &mut seen, &mut Vec::new());
    assert_eq!(seen[1][0].range_error, -0.1);
}
