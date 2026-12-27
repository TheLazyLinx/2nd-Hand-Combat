//! Where the player may deploy between two linked battles (#257). The fixture's area runs from
//! x = 60 to x = 130, and its Germans start at x = 180.

use super::{fixture::*, *};
use crate::battle::platoon_scene::{edit, kill};

fn regroup(setup: OperationSetup, lost: impl IntoIterator<Item = u32>) -> Regroup {
    let op = Operation::new(setup).expect("a sound setup");
    let mut a = op.begin().unwrap();
    for id in lost {
        edit(&mut a, id, kill);
    }
    fight(&mut a);
    op.regroup(&a).unwrap()
}

/// `regroup`'s own deployment with soldier `id` at `to`.
fn with(regroup: &Regroup, id: u32, to: Point) -> Result<Battle, String> {
    let mut chosen = regroup.deployment().unwrap();
    let mut men = chosen.units.iter_mut();
    men.find(|u| u.id == id).unwrap().position = to;
    regroup.begin_second(&chosen)
}

/// A German stands on one of these spots and nobody on the others. The words are the same.
#[test]
fn a_man_outside_is_refused_whoever_is_there() {
    let regroup = regroup(holding(5.0), []);
    let mut hidden = regroup.second().unwrap().units.iter();
    let hidden = hidden.rfind(|u| u.faction == DE).unwrap().position;
    let spots = [hidden, pt(hidden.x - 10.0, hidden.y), pt(59.0, 45.0)];
    for to in spots.into_iter().chain([pt(-5.0, 1.0), pt(f64::NAN, 45.0)]) {
        let error = with(&regroup, 15, to).err();
        let expected = "Soldier #15 is outside the deployment area.";
        assert_eq!(error.as_deref(), Some(expected), "{to:?}");
    }
    with(&regroup, 15, pt(61.0, 45.0)).expect("he can try again");
}

/// The nearest a German may start is just clear of a man on the very edge.
#[test]
fn no_enemy_is_in_the_way_of_a_man_inside() {
    let edge = |gap: f64, id: u32| {
        let mut s = holding(5.0);
        let german = s.second.units.iter_mut().find(|u| u.id == id);
        german.unwrap().position = pt(130.0 + gap, 20.0);
        // The wall of this scene stands there.
        s.first.map.obstacles.clear();
        s.second.map.obstacles.clear();
        s
    };
    // The second is one who comes only if the first battle takes long.
    for id in [1001, 1101] {
        let error = Operation::new(edge(0.4, id)).expect_err("too close");
        assert_eq!(
            error,
            format!("Enemy #{id} starts in a deployment area."),
            "{id}"
        );
    }
    let regroup = regroup(edge(0.6, 1001), []);
    with(&regroup, 15, pt(130.0, 20.0)).expect("there is room for both");
}

/// The areas of the first battle are held to the same rules, and an operation may do without.
#[test]
fn the_men_may_be_given_areas_to_start_in() {
    let start = |x0: f64, x1: f64| {
        let mut s = setup();
        s.start_areas = DeploymentAreas(vec![between(x0, x1)]);
        Operation::new(s).map(|_| ())
    };
    assert_eq!(start(0.0, 40.0), Ok(()));
    let refused = |e: &str| Err(format!("First battle: {e}"));
    let outside = "Soldier #1 is outside the deployment area.";
    assert_eq!(start(10.0, 40.0), refused(outside));
    let enemy = "Enemy #901 starts in a deployment area.";
    assert_eq!(start(0.0, 100.0), refused(enemy));
}

#[test]
fn the_default_deployment_is_accepted_down_to_one_squad() {
    // The command group and one of the squads are gone, and so are the Germans.
    let lost = [1, 2].into_iter().chain(31..=42).chain(901..=904);
    let regroup = regroup(setup(), lost);
    let deployment = regroup.deployment().unwrap();
    assert_eq!(deployment.groups.len(), 2, "one squad under an empty HQ");
    regroup.begin_second(&deployment).unwrap();
}

/// A man may stand in any of several areas but not between them, and the player is told them all.
#[test]
fn there_may_be_several_areas() {
    let mut s = holding(5.0);
    let rear = DeploymentArea {
        name: "Rear".into(),
        shape: ObjectiveZoneShape::Circle {
            center: pt(40.0, 45.0),
            radius: 5.0,
        },
        places: vec![pt(40.0, 45.0), pt(41.0, 45.0)],
    };
    s.deployment_areas.0.push(rear);
    let areas = s.deployment_areas.0.clone();
    let regroup = regroup(s, []);
    let report = regroup.report(&Viewer::Faction { faction_id: FR });
    assert_eq!(report.deployment_areas.0, areas);
    with(&regroup, 15, pt(44.0, 45.0)).unwrap();
    assert!(with(&regroup, 15, pt(50.0, 45.0)).is_err());
}

#[test]
fn unsound_areas_are_refused() {
    let rect = |x: f64, width: f64| between(x, x + width);
    let with = |name: &str, places: Vec<Point>| {
        let area = between(60.0, 130.0);
        vec![DeploymentArea {
            name: name.into(),
            places,
            ..area
        }]
    };
    let cases = [
        (vec![], "Soldier #1 is outside"),
        (vec![rect(99.0, 20.0)], "Soldier #1 is outside"),
        (vec![rect(60.0, 70.0), rect(-1.0, 20.0)], "fit inside"),
        (vec![rect(60.0, 70.0), rect(10.0, 1.0)], "fit inside"),
        (vec![rect(60.0, f64::INFINITY)], "fit inside"),
        (vec![rect(60.0, 140.0)], "Enemy #1001 starts"),
        (with(" ", vec![]), "valid name"),
        (
            with("Post", vec![pt(59.0, 1.0)]),
            "Place 1 of the deployment area 'Post' is outside",
        ),
        (
            with("Post", vec![pt(70.0, 5.0), pt(70.4, 5.0)]),
            "Place 2 of the deployment area 'Post' is outside it or taken",
        ),
        // Up against the wall of this scene.
        (with("Post", vec![pt(119.9, 5.0)]), "not on open ground"),
    ];
    for (areas, expected) in cases {
        let mut s = setup();
        for map in [&mut s.first.map, &mut s.second.map] {
            map.obstacles.push(Obstacle {
                x: 120,
                y: 0,
                width: 1,
                height: 10,
                height_metres: 2.0,
            });
        }
        s.deployment_areas = DeploymentAreas(areas);
        let error = Operation::new(s).expect_err(expected);
        assert!(error.contains(expected), "{expected}: {error}");
    }
}
