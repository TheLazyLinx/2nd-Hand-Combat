//! Several friends on the line of fire, and a friend on the move (ADR 0019 Â§4, amendment of
//! 22 December 2026): one step aside clears every friend he knows of, and he waits in place only
//! for a man moving just in front of his muzzle.

use super::{safety::*, *};
use crate::{terrain::TerrainCache, test_builders::hold_soldier};

const SHOOTER_AT: Point = Point { x: 10.5, y: 12.5 };
/// 100 m east of the shooter, on his row.
const AIM: Point = Point { x: 110.5, y: 12.5 };

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A friend standing at `at`; `goal` gives him an order to walk, `moved` that he walked last tick.
#[derive(Clone, Copy)]
struct Friend {
    at: Point,
    goal: bool,
    moved: bool,
}

fn still(at: Point) -> Friend {
    Friend {
        at,
        goal: false,
        moved: false,
    }
}

/// `way_past_friend` for a standing French rifleman at `shooter_at` aiming at a man's chest at
/// `AIM`, with French riflemen as `friends`.
fn way_from(shooter_at: Point, friends: &[Friend]) -> Option<FriendInWay> {
    let mut units: Vec<Unit> =
        std::iter::once(hold_soldier(1, 0, "fr-infantry-1914", shooter_at, None))
            .chain(
                friends
                    .iter()
                    .enumerate()
                    .map(|(i, f)| hold_soldier(2 + i as u32, 0, "fr-infantry-1914", f.at, None)),
            )
            .map(Unit::new)
            .collect();
    for (u, f) in units[1..].iter_mut().zip(friends) {
        if f.goal {
            u.nav.goal = Some(AIM);
        }
        if f.moved {
            u.nav.movement_multiplier = 1.0;
        }
    }
    way_among(&units, 0, AIM)
}

/// `way_past_friend` for `units[shooter]` aiming at a man's chest at `aim`.
fn way_among(units: &[Unit], shooter: usize, aim: Point) -> Option<FriendInWay> {
    let map = ArenaMap::flat(200, 24);
    let cache = TerrainCache::without_neighbors(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let world = WorldView {
        units,
        spatial: &spatial,
        terrain: cache.view(&map),
        tick: 0,
    };
    let man = &units[shooter];
    way_past_friend(man, shooter, world, man.body().muzzle_height(), aim, 1.2)
}

/// Where he steps past `friends`, checked to be within `MAX_SIDE_STEP_M` and to clear them all.
fn step_past(friends: &[Friend]) -> Point {
    let to = way_from(SHOOTER_AT, friends)
        .expect("a friend in the way")
        .step_to
        .expect("a step");
    let moved = to.distance(SHOOTER_AT);
    assert!(moved > 0.0 && moved <= MAX_SIDE_STEP_M, "stepped {moved} m");
    assert_eq!(
        way_from(to, friends),
        None,
        "the step leaves a friend in the way"
    );
    to
}

#[test]
fn one_step_clears_two_friends_on_either_side_of_the_line() {
    // 5 m out a little north of the line, and 20 m out a little south: a step that clears only
    // the nearer one puts the line on the farther.
    let friends = [still(pt(15.5, 12.3)), still(pt(30.5, 12.7))];
    step_past(&friends);
}

#[test]
fn he_does_not_step_the_line_onto_a_friend_beside_it() {
    // Just south of the line, a step north clears him.
    let ahead = still(pt(11.5, 12.55));
    assert!(step_past(&[ahead]).y < SHOOTER_AT.y);
    // With a friend a little farther north, beside the line but not on it, that step would put
    // the line on him: he steps south instead.
    let beside = still(pt(11.5, 12.0));
    assert!(way_from(SHOOTER_AT, &[beside]).is_none(), "beside the line");
    assert!(step_past(&[ahead, beside]).y > SHOOTER_AT.y);
}

#[test]
fn no_step_when_no_short_step_clears_every_friend() {
    // Two friends shoulder to shoulder across the line close to the man: no step of a metre does.
    let friends = [still(pt(100.5, 12.3)), still(pt(100.5, 12.7))];
    assert_eq!(
        way_from(SHOOTER_AT, &friends).expect("in the way").step_to,
        None
    );
}

#[test]
fn he_waits_only_for_a_friend_moving_just_in_front_of_him() {
    let walking = |x| Friend {
        at: pt(x, 12.5),
        goal: true,
        moved: true,
    };
    let step_to = |f| way_from(SHOOTER_AT, &[f]).expect("in the way").step_to;
    assert_eq!(step_to(walking(11.5)), Some(SHOOTER_AT), "crossing at 1 m");
    // Walking along the line 20 m out, or stopped with his order still set, he steps past him.
    step_past(&[walking(30.5)]);
    step_past(&[Friend {
        moved: false,
        ..walking(11.5)
    }]);
}

#[test]
fn of_two_men_in_each_others_way_only_one_steps_aside() {
    let side = |me: usize| {
        let at = [SHOOTER_AT, pt(11.5, 12.5)];
        let mut units: Vec<Unit> = (0..2)
            .map(|i| {
                Unit::new(hold_soldier(
                    i as u32 + 1,
                    0,
                    "fr-infantry-1914",
                    at[i],
                    None,
                ))
            })
            .collect();
        units[1 - me].nav.side_step = Some(pt(at[1 - me].x, 13.5));
        // The front man aims back past the other, the rear man forward past him.
        let aim = [AIM, pt(-60.0, 12.5)][me];
        way_among(&units, me, aim).expect("in the way").step_to
    };
    assert_ne!(side(0), Some(SHOOTER_AT), "the first in the roll steps");
    assert_eq!(side(1), Some(pt(11.5, 12.5)), "the other waits for him");
}
