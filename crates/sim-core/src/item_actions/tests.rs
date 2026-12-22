//! Readiness gates for a soldier who has reached his goal but not yet cleared it (#129).

use super::*;
use crate::test_builders::hold_soldier;

const HERE: Point = Point { x: 5.5, y: 5.5 };

/// A French rifleman at `HERE` in `behavior`, without fire while moving, with `goal`.
fn rifleman(behavior: Behavior, goal: Option<Point>) -> Unit {
    let mut u = Unit::new(hold_soldier(1, 0, "fr-infantry-1914", HERE, None));
    u.combat.behavior = behavior;
    u.doctrine.fire_while_moving = false;
    u.nav.goal = goal;
    u
}

#[test]
fn he_counts_as_moving_only_until_he_reaches_his_goal() {
    let goal = |x| Some(Point { x, y: HERE.y });
    assert!(!rifleman(Behavior::Pinned, None).en_route());
    assert!(!rifleman(Behavior::Pinned, goal(HERE.x)).en_route());
    assert!(!rifleman(Behavior::Pinned, goal(HERE.x + 0.15)).en_route());
    assert!(rifleman(Behavior::Pinned, goal(HERE.x + 0.5)).en_route());
}

#[test]
fn a_pinned_man_on_the_spot_he_was_sent_to_fires_one_still_crawling_does_not() {
    assert!(can_attack(&rifleman(Behavior::Pinned, None), 0));
    assert!(
        can_attack(&rifleman(Behavior::Pinned, Some(HERE)), 0),
        "arrived, his goal not yet cleared"
    );
    let cover = Point { x: 8.5, y: 5.5 };
    assert!(
        !can_attack(&rifleman(Behavior::Pinned, Some(cover)), 0),
        "still crawling to cover"
    );
}
