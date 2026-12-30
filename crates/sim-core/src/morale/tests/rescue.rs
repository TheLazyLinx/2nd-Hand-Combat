//! Prisoners freed by their own side (ADR 0014, amendment of 30 December 2026), with the 1914
//! infantry specs.

use super::{surrender::*, *};
use crate::morale::Band;

/// The friend who may free him.
const FRIEND: u32 = 10;
const CAPTORS: [u32; 3] = [100, 101, 102];
const SQUAD: u32 = 5;

/// `MAN`, who leads a squad, gives himself up to three Germans 40 m off, with a friend at `friend`.
/// Behind high walls at either end one more man of each side keeps the battle going.
fn taken(friend: Point, change: impl FnOnce(&mut ArenaMap)) -> Battle {
    let mut map = ArenaMap::flat(160, 40);
    map.patrol.clear();
    box_around(&mut map, 2, 20);
    box_around(&mut map, 157, 20);
    change(&mut map);
    let squad = GroupDefinition {
        id: SQUAD,
        name: "Squad".into(),
        faction: 0,
        parent: None,
        leader: Some(MAN),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let mut units = vec![
        soldier(MAN, 0, FRENCH, pt(60.5, 20.5), Some(SQUAD)),
        soldier(2, 0, FRENCH, pt(2.5, 20.5), None),
        soldier(FRIEND, 0, FRENCH, friend, Some(SQUAD)),
        soldier(103, 1, GERMAN, pt(157.5, 20.5), None),
    ];
    for (id, y) in CAPTORS.into_iter().zip([18.5, 20.5, 22.5]) {
        units.push(soldier(id, 1, GERMAN, pt(100.5, y), None));
    }
    for u in &mut units {
        u.doctrine.mission = Some(Mission::Hold);
        u.doctrine.position_preference = Some(PositionPreference::Concealment);
    }
    let mut battle = Battle::new(scenario(map, 1, vec![squad], units)).unwrap();
    quiet(&mut battle, 3.0);
    breaks(&mut battle, 90.0);
    assert!(prisoner(&battle));
    battle
}

fn prisoner(battle: &Battle) -> bool {
    unit_by_id(battle, MAN).is_surrendered()
}

fn beside() -> Point {
    pt(58.5, 20.5)
}

fn change(battle: &mut Battle, ids: &[u32], how: impl Fn(&mut Unit)) {
    let units = battle.units_mut_for_test().iter_mut();
    units
        .filter(|u| ids.contains(&u.placement.id))
        .for_each(how);
}

fn fall(u: &mut Unit) {
    u.vitals.hp = 0.0;
}

fn flee(u: &mut Unit) {
    u.morale.as_mut().unwrap().fled = true;
}

fn break_down(u: &mut Unit) {
    let m = u.morale.as_mut().unwrap();
    (m.band, m.morale) = (Band::Broken, 0.0);
}

/// His captors gone, however they went.
#[test]
fn a_friend_by_him_frees_a_prisoner_once_no_guard_is_left() {
    for gone in [fall, flee, break_down] {
        let mut battle = taken(beside(), |_| {});
        quiet(&mut battle, 10.0);
        assert!(prisoner(&battle), "his captors are still there");
        change(&mut battle, &CAPTORS[1..], gone);
        quiet(&mut battle, 10.0);
        assert!(prisoner(&battle), "one is enough to guard him");
        change(&mut battle, &CAPTORS, gone);
        quiet(&mut battle, 2.0);
        assert!(prisoner(&battle), "it takes a moment");
        quiet(&mut battle, 2.0);
        assert!(!prisoner(&battle));
    }
}

/// Like a man who has just rallied: shaken, where he was, and with his rifle. He leads his squad
/// again, and is no longer among the losses.
#[test]
fn a_freed_man_is_shaken_and_back_with_his_squad() {
    let mut battle = taken(beside(), |_| {});
    let leader = |b: &Battle| b.acting_leader(SQUAD);
    assert_eq!(leader(&battle), Some(FRIEND));
    let at = unit_by_id(&battle, MAN).nav.position;
    change(&mut battle, &CAPTORS, fall);
    // To the very tick he is freed.
    let freed = (0..200).any(|_| {
        quiet(&mut battle, STEP);
        !prisoner(&battle)
    });
    assert!(freed);
    let man = unit_by_id(&battle, MAN);
    let morale = man.morale.as_ref().unwrap();
    assert_eq!(morale.kind(), MoraleStateKind::Shaken);
    assert_eq!(morale.morale, morale.spec.rally_morale);
    assert!(man.is_combat_effective());
    assert_eq!(man.combat.weapons[0].loaded, 8);
    quiet(&mut battle, 1.0);
    assert_eq!(leader(&battle), Some(MAN));
    assert!(unit_by_id(&battle, MAN).nav.position.distance(at) < 2.0);

    change(&mut battle, &[103], fall);
    battle.step();
    let side = &battle.result().expect("nobody is left to fight").factions[0];
    assert_eq!(
        (side.surrendered, side.survivors, side.casualties),
        (0, 3, 0)
    );
}

#[test]
fn he_can_be_taken_and_freed_twice() {
    let mut battle = taken(beside(), |_| {});
    let away = |b: &mut Battle, y: f64| {
        change(b, &CAPTORS, |u| {
            u.nav.position.y = y + f64::from(u.placement.id - CAPTORS[0]);
        });
    };
    // They go off to the edge of the map, too far to guard him, and come back.
    let hide = |b: &mut Battle| {
        change(b, &CAPTORS, |u| u.nav.position.x = 159.5);
        away(b, 2.0);
    };
    let back = |b: &mut Battle| {
        change(b, &CAPTORS, |u| u.nav.position.x = 100.5);
        away(b, 18.5);
    };
    for round in 0..2 {
        hide(&mut battle);
        quiet(&mut battle, 6.0);
        assert!(!prisoner(&battle), "round {round}");
        back(&mut battle);
        quiet(&mut battle, 2.0);
        assert!(!prisoner(&battle), "seeing them alone does not break him");
        breaks(&mut battle, 90.0);
        assert!(prisoner(&battle), "round {round}");
    }
}

#[test]
fn nobody_frees_him_from_afar_through_a_wall_or_when_broken_himself() {
    let freed = |friend: Point, map: fn(&mut ArenaMap), broken: bool| {
        let mut battle = taken(friend, map);
        change(&mut battle, &CAPTORS, fall);
        if broken {
            change(&mut battle, &[FRIEND], break_down);
        }
        quiet(&mut battle, 5.0);
        !prisoner(&battle)
    };
    let between = |map: &mut ArenaMap| map.obstacles.push(wall(59, 10, 1, 20));
    assert!(freed(pt(52.5, 20.5), |_| {}, false), "8 m away");
    assert!(!freed(pt(46.5, 20.5), |_| {}, false), "14 m away");
    assert!(!freed(beside(), between, false), "behind a wall");
    assert!(!freed(beside(), |_| {}, true), "broken");
}

/// His captors go behind a high wall 35 m from him, near enough to guard him. That he is freed tells
/// only that his friend sees no one.
#[test]
fn an_enemy_his_friend_does_not_see_is_no_guard() {
    for walled in [true, false] {
        let mut battle = taken(beside(), |map| {
            if walled {
                map.obstacles.push(wall(90, 28, 1, 12));
            }
        });
        change(&mut battle, &CAPTORS, |u| {
            u.nav.position = pt(92.5, 33.5 + f64::from(u.placement.id - CAPTORS[0]));
        });
        quiet(&mut battle, 5.0);
        assert_eq!(prisoner(&battle), !walled);
    }
}
