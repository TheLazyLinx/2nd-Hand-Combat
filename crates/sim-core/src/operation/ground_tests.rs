//! The map shifts east or west between two linked battles (#256).

use super::{fixture::*, *};
use crate::{earthworks::ScrapeCover, unit::Unit};

/// `p` on a map that lies `shift` further east.
fn moved(p: Point, shift: i32) -> Point {
    pt(p.x - f64::from(shift), p.y)
}

/// The second battle of `s` on a map as large as the first but `shift` further east, with everybody
/// and everything on the same ground as before. The new ground is open mud.
fn shift(s: &mut OperationSetup, shift: i32) {
    s.map_shift = shift;
    let second = &mut s.second;
    let (width, height) = (second.map.width as i32, second.map.height as i32);
    let new = |x: i32| !(0..width).contains(&(x + shift));
    for y in 0..height {
        for x in (0..width).filter(|&x| new(x)) {
            second.map.surfaces[(y * width + x) as usize] = Surface::Mud;
        }
    }
    for o in &mut second.map.obstacles {
        o.x = (o.x as i32 - shift) as u32;
    }
    for u in &mut second.units {
        u.position = moved(u.position, shift);
    }
    for zone in &mut second.objective_zones {
        match &mut zone.shape {
            ObjectiveZoneShape::Rect { x, .. } => *x -= f64::from(shift),
            ObjectiveZoneShape::Circle { center, .. } => *center = moved(*center, shift),
        }
    }
    let west = (60.0 - f64::from(shift)).max(0.0);
    s.deployment_areas = DeploymentAreas(vec![between(west, 130.0 - f64::from(shift))]);
    let plans = second.groups.iter_mut().flat_map(|g| &mut g.standing_plan);
    for step in plans.flat_map(|p| &mut p.steps) {
        match &mut step.payload {
            OrderPayload::MoveAdvance { destination, .. } => {
                *destination = moved(*destination, shift);
            }
            OrderPayload::AssaultCharge { target_point } => {
                *target_point = moved(*target_point, shift);
            }
            _ => {}
        }
    }
}

/// Both battles of `s`, the first one over.
fn both(s: OperationSetup) -> (Regroup, Battle) {
    let op = Operation::new(s).expect("a sound setup");
    let mut a = op.begin().unwrap();
    fight(&mut a);
    let regroup = op.regroup(&a).unwrap();
    let b = regroup
        .begin_second(&regroup.deployment().expect("it goes on"))
        .unwrap();
    (regroup, b)
}

/// Whoever lies in a finished pit at the start, where on the first map, and the pit.
fn covered(b: &Battle, shift: i32) -> Vec<(u32, Point, ScrapeCover)> {
    let man = |u: &Unit| {
        let place = moved(u.nav.position, -shift);
        Some((u.placement.id, place, u.combat.scrape?))
    };
    b.units_for_test().iter().filter_map(man).collect()
}

/// The platoon digs in, and the same men lie in the same pits whichever way the map moves.
#[test]
fn pits_stay_where_they_are_on_the_ground() {
    let (_, still) = both(holding(60.0));
    let pits = covered(&still, 0);
    assert!(pits.len() > 10, "only {} dug in", pits.len());
    for metres in [50, 60, -10] {
        let mut s = holding(60.0);
        shift(&mut s, metres);
        let (regroup, b) = both(s);
        assert_eq!(regroup.report(&Viewer::AllSeeing).map_shift, metres);
        assert_eq!(covered(&b, metres), pits, "{metres} m");
        assert_eq!(
            b.earthworks_for_test().scrapes().len(),
            still.earthworks_for_test().scrapes().len()
        );
    }
}

/// The new map starts between the command group and the squads. The orderly's pit is gone, and does
/// not turn up at the far end of the row above. The squads' pits stay.
#[test]
fn a_pit_off_the_new_map_is_gone() {
    let (_, still) = both(holding(60.0));
    let mut pits = covered(&still, 0);
    pits.retain(|&(id, ..)| id > 2);
    assert_eq!(covered(&still, 0).len(), pits.len() + 1);
    // The Germans dug in too, in the east.
    let all = still.earthworks_for_test().scrapes().len();

    let mut s = holding(60.0);
    shift(&mut s, 95);
    for u in s.second.units.iter_mut().filter(|u| u.group == Some(HQ)) {
        u.position.x += 20.0;
    }
    if let ObjectiveZoneShape::Rect { x, .. } = &mut s.second.objective_zones[0].shape {
        *x = 0.0;
    }
    let (_, b) = both(s);
    assert_eq!(covered(&b, 95), pits);
    assert_eq!(b.earthworks_for_test().scrapes().len(), all - 1);
}

/// An assault and then a defence, the map moving after the men, and the battle is fought out.
#[test]
fn an_assault_goes_on_as_a_defence_further_east() {
    let mut s = setup();
    shift(&mut s, 60);
    // The Germans come from the far end of the new ground.
    for u in s.second.units.iter_mut().filter(|u| u.faction == DE) {
        u.position.x += 60.0;
    }
    let (_, mut b) = both(s);
    let result = fight(&mut b);
    assert_ne!(result.reason, ResultReason::Stopped);
    assert!(result.elapsed > 1.0);
}

/// They hold the post and then go on to a second one, the map moving ahead of them.
#[test]
fn a_defence_goes_on_as_an_attack_further_east() {
    let mut s = holding(20.0);
    let mut next = s.second.objective_zones[0].clone();
    next.id = POST + 1;
    next.initial_owner = Some(DE);
    next.shape = ObjectiveZoneShape::Circle {
        center: pt(170.0, 45.0),
        radius: 8.0,
    };
    s.second.objective_zones.push(next);
    s.second.factions[0].doctrine.mission = Some(Mission::Patrol);
    shift(&mut s, 80);
    let (regroup, mut b) = both(s);
    let zones = &regroup.second().unwrap().objective_zones;
    let owners: Vec<_> = zones.iter().map(|z| z.initial_owner).collect();
    assert_eq!(owners, [Some(FR), Some(DE)]);
    let result = fight(&mut b);
    assert_ne!(result.reason, ResultReason::Stopped);
    assert!(result.elapsed > 1.0);
}

/// Each cell, corner, wall and room on both maps counts, and nothing beyond them.
#[test]
fn only_shared_ground_must_be_the_same() {
    // The first map's x = 50 to 199 is the second's 0 to 149.
    const EAST: i32 = 50;
    const W: usize = 200;
    type Change = fn(&mut ArenaMap, &mut ArenaMap);
    fn rooms(map: &mut ArenaMap, rooms: Vec<Room>) {
        map.battlefield = Some(Battlefield {
            rooms,
            batteries: vec![],
        });
    }
    let refused: [(&str, Change); 9] = [
        ("the surface at (50, 3)", |_, b| {
            b.surfaces[3 * W] = Surface::Road
        }),
        ("the surface at (199, 0)", |a, _| {
            a.surfaces[199] = Surface::Road
        }),
        ("the height at (200, 90)", |_, b| {
            b.elevations[90 * (W + 1) + 150] = 0.1;
        }),
        ("the obstacle at (130, 0)", |_, b| {
            b.obstacles[0].height_metres = 2.0
        }),
        ("the obstacle at (130, 89)", |_, b| {
            b.obstacles[0].height = 89
        }),
        ("the room at (60, 70)", |a, _| rooms(a, vec![new_room(60)])),
        ("the room at (61, 70)", |a, b| {
            rooms(a, vec![new_room(61)]);
            let material = Material::Stone;
            rooms(
                b,
                vec![Room {
                    material,
                    ..new_room(11)
                }],
            );
        }),
        ("cuts the room at (46, 70)", |a, _| {
            rooms(a, vec![new_room(46)])
        }),
        ("cuts the room at (195, 70)", |_, b| {
            rooms(b, vec![new_room(145)])
        }),
    ];
    let shifted = |change: Change| {
        let mut s = holding(5.0);
        shift(&mut s, EAST);
        change(&mut s.first.map, &mut s.second.map);
        Operation::new(s)
    };
    for (expected, change) in refused {
        let error = shifted(change).expect_err(expected);
        assert!(error.contains(expected), "{expected}: {error}");
    }
    let allowed: [Change; 5] = [
        |a, _| a.surfaces[49] = Surface::Road,
        |a, b| {
            a.elevations[49] = 1.0;
            b.elevations[151] = 1.0;
        },
        // A wall over the edge is shorter on the other map, and may be in pieces there.
        |a, b| {
            let wall = |x, width| Obstacle {
                x,
                y: 80,
                width,
                height: 1,
                height_metres: 1.0,
            };
            a.obstacles.push(wall(40, 20));
            b.obstacles.extend([wall(0, 4), wall(4, 6)]);
        },
        |a, b| {
            rooms(a, vec![new_room(43), new_room(50)]);
            rooms(b, vec![new_room(150), new_room(0)]);
        },
        |_, b| b.patrol.clear(),
    ];
    for (i, change) in allowed.into_iter().enumerate() {
        shifted(change).unwrap_or_else(|e| panic!("{i}: {e}"));
    }
}

fn new_room(x: u32) -> Room {
    Room {
        x,
        y: 70,
        ..Default::default()
    }
}

#[test]
fn maps_that_do_not_meet_are_refused() {
    for metres in [200, -200, i32::MAX, i32::MIN] {
        let mut s = setup();
        s.map_shift = metres;
        let error = Operation::new(s).expect_err("no shared ground");
        assert!(error.contains("share no ground"), "{metres}: {error}");
    }
    let mut s = setup();
    s.second.map = ArenaMap::flat(200, 91);
    let error = Operation::new(s).expect_err("another height");
    assert!(error.contains("same height"), "{error}");
}

/// A wider second map is new ground on the east side, without any shift.
#[test]
fn the_second_map_may_be_wider() {
    let mut s = holding(60.0);
    let wall = s.second.map.obstacles.clone();
    s.second.map = ArenaMap::flat(260, 90);
    s.second.map.obstacles = wall;
    let (_, wide) = both(s);
    let (_, narrow) = both(holding(60.0));
    assert_eq!(covered(&wide, 0), covered(&narrow, 0));
}
