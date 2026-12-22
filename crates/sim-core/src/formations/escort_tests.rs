//! An officer without orders goes with his squads (`escort`): behind the nearest one advancing,
//! on to another when it is lost, and not at all on Hold or once he is given an order.

use crate::{definitions::STEP, types::*, Battle};

const OFFICER: u32 = 1;
const NORTH: [u32; 4] = [11, 12, 13, 14];
const SOUTH: [u32; 4] = [21, 22, 23, 24];

/// An officer 15 m ahead of two Skirmish Line squads of four that march east across open ground,
/// with the enemy behind a wall at the far end.
fn section(edit: impl FnOnce(&mut Scenario)) -> Battle {
    let mut map = ArenaMap::flat(240, 100);
    map.patrol = vec![Point { x: 210.5, y: 50.5 }];
    map.obstacles.push(Obstacle {
        x: 230,
        y: 0,
        width: 1,
        height: 100,
        height_metres: 3.0,
    });
    let man = |id, group, faction, x, y| UnitPlacement {
        id,
        faction,
        definition_id: "test-instant-infantry".into(),
        position: Point { x, y },
        group: Some(group),
        ..Default::default()
    };
    let mut units = vec![man(OFFICER, 1, 0, 35.5, 50.5), man(100, 9, 1, 235.5, 50.5)];
    for (group, ids, y) in [(2, NORTH, 30.5), (3, SOUTH, 70.5)] {
        for (i, id) in ids.into_iter().enumerate() {
            units.push(man(id, group, 0, 20.5, y + 5.0 * i as f64));
        }
    }
    let group = |id, faction, parent, leader| GroupDefinition {
        id,
        name: format!("Group {id}"),
        faction,
        parent,
        leader: Some(leader),
        doctrine: DoctrineOverrides {
            formation: Some(Formation::SkirmishLine),
            mission: (faction == 1).then_some(Mission::Hold),
            ..Default::default()
        },
        standing_plan: None,
    };
    let mut s = Scenario {
        seed: 5,
        groups: vec![
            group(1, 0, None, OFFICER),
            group(2, 0, Some(1), NORTH[0]),
            group(3, 0, Some(1), SOUTH[0]),
            group(9, 1, None, 100),
        ],
        time_limit: Some(300.0),
        ..crate::test_builders::scenario(map, units)
    };
    edit(&mut s);
    Battle::new(s).unwrap()
}

fn run(b: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP).round() as u32 {
        b.step();
    }
}

fn at(b: &Battle, id: u32) -> Point {
    let units = b.units_for_test();
    let unit = units.iter().find(|u| u.placement.id == id).unwrap();
    unit.nav.position
}

fn kill(b: &mut Battle, ids: &[u32]) {
    for u in b.units_mut_for_test() {
        if ids.contains(&u.placement.id) {
            u.vitals.hp = 0.0;
        }
    }
}

#[test]
fn an_officer_without_orders_stays_behind_an_advancing_squad() {
    let mut b = section(|_| {});
    run(&mut b, 60.0);
    let (officer, north, south) = (at(&b, OFFICER), at(&b, NORTH[0]), at(&b, SOUTH[0]));
    assert!(north.x > 50.0, "the squads march east, at {north:?}");
    assert!(
        officer.x < north.x && officer.x < south.x,
        "he follows, never leads: {officer:?} v {north:?}, {south:?}"
    );
    let gap = officer.distance(north).min(officer.distance(south));
    assert!(gap < 15.0, "he keeps close behind a squad, {gap:.1} m");
}

#[test]
fn he_goes_with_a_squad_that_advances_rather_than_a_nearer_one_that_holds() {
    let mut b = section(|s| {
        s.groups[1].doctrine.mission = Some(Mission::Hold);
        s.units[0].position = Point { x: 20.5, y: 42.5 };
    });
    run(&mut b, 60.0);
    let (officer, south) = (at(&b, OFFICER), at(&b, SOUTH[0]));
    let gap = officer.distance(south);
    assert!(south.x > 50.0 && gap < 15.0, "{gap:.1} m from {south:?}");
}

#[test]
fn he_joins_another_squad_when_his_is_lost_and_stays_put_when_none_is_left() {
    let mut b = section(|_| {});
    // Seeing a whole squad fall at once would break him; this is about where he goes.
    b.units_mut_for_test()[0].morale = None;
    run(&mut b, 20.0);
    let nearest_is_north =
        at(&b, OFFICER).distance(at(&b, NORTH[0])) < at(&b, OFFICER).distance(at(&b, SOUTH[0]));
    let (his, other) = if nearest_is_north {
        (NORTH, SOUTH)
    } else {
        (SOUTH, NORTH)
    };
    kill(&mut b, &his);
    run(&mut b, 80.0);
    let gap = at(&b, OFFICER).distance(at(&b, other[0]));
    assert!(gap < 15.0, "he should join the other squad, {gap:.1} m off");
    kill(&mut b, &other);
    run(&mut b, 1.0);
    let from = at(&b, OFFICER);
    run(&mut b, 20.0);
    assert!(from.distance(at(&b, OFFICER)) < 1.0, "nobody left to lead");
}

#[test]
fn an_officer_on_hold_keeps_his_post_and_one_with_an_order_obeys_it() {
    let mut b = section(|s| s.units[0].doctrine.mission = Some(Mission::Hold));
    let post = at(&b, OFFICER);
    run(&mut b, 40.0);
    assert!(post.distance(at(&b, OFFICER)) < 1.0);

    let mut b = section(|s| {
        s.officer_mode = Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(OFFICER),
            allow_all_seeing_viewer: false,
        });
    });
    let destination = Point { x: 60.5, y: 10.5 };
    b.queue_order(OrderInput {
        target: OrderTarget::CommanderSelf,
        payload: OrderPayload::CommanderMove {
            destination,
            route: None,
        },
        plan: None,
    })
    .unwrap();
    run(&mut b, 60.0);
    let off = at(&b, OFFICER).distance(destination);
    assert!(off < 3.0, "the player's order comes first, {off:.1} m off");
}

#[test]
fn a_squad_leader_with_a_team_attached_leads_his_own_men() {
    // Group 2 gets a team of its own men's size: its leader is no officer with squads.
    let mut b = section(|s| s.groups[2].parent = Some(2));
    run(&mut b, 60.0);
    let x = at(&b, NORTH[0]).x;
    assert!(x > 50.0, "he marches his squad east himself, at x {x:.1}");
}
