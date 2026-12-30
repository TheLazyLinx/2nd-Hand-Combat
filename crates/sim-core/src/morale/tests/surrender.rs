//! When a broken man gives himself up and when he does not (ADR 0014, amendment of 30 December
//! 2026), with the 1914 infantry specs.

use super::*;

pub(super) const FRENCH: &str = "fr-infantry-1914";
pub(super) const GERMAN: &str = "de-infantry-1914";
/// The man who breaks.
pub(super) const MAN: u32 = 1;

/// Runs `seconds` in which nobody fires.
pub(super) fn quiet(battle: &mut Battle, seconds: f64) {
    for u in battle.units_mut_for_test() {
        u.combat.set_attack_cooldown(10_000);
    }
    for _ in 0..(seconds / STEP) as usize {
        battle.step();
    }
}

/// He breaks with `suppression` on him, and has time to look for a way out.
pub(super) fn breaks(battle: &mut Battle, suppression: f64) {
    with_morale(battle, MAN, |m| {
        m.morale = 5.0;
        m.suppression = suppression;
    });
    quiet(battle, 1.5);
    assert!(unit_by_id(battle, MAN).is_broken());
}

/// A man in the open with `friends` around him and `enemies` 40 m to the east. A boxed-in friend
/// far behind keeps their side in the fight.
fn in_the_open(friends: &[Point], enemies: u32, change: impl FnOnce(&mut ArenaMap)) -> Battle {
    let mut map = ArenaMap::flat(160, 40);
    map.patrol.clear();
    box_around(&mut map, 2, 20);
    change(&mut map);
    let mut units = vec![
        soldier(MAN, 0, FRENCH, pt(60.5, 20.5), None),
        soldier(2, 0, FRENCH, pt(2.5, 20.5), None),
    ];
    for (id, &at) in (10..).zip(friends) {
        units.push(soldier(id, 0, FRENCH, at, None));
    }
    for k in 0..enemies {
        let at = pt(100.5, 14.5 + 2.0 * f64::from(k));
        units.push(soldier(100 + k, 1, GERMAN, at, None));
    }
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    // Long enough to see each other.
    quiet(&mut battle, 3.0);
    battle
}

/// Whether he surrenders, held down by fire, with `friends` of his around him.
fn gives_up(friends: &[Point], enemies: u32) -> bool {
    let mut battle = in_the_open(friends, enemies, |_| {});
    breaks(&mut battle, 90.0);
    unit_by_id(&battle, MAN).is_surrendered()
}

const BESIDE: [Point; 3] = [
    Point { x: 58.5, y: 18.5 },
    Point { x: 58.5, y: 20.5 },
    Point { x: 58.5, y: 22.5 },
];

#[test]
fn three_friends_by_him_keep_a_man_held_down_by_fire_from_surrendering() {
    assert!(gives_up(&[], 6));
    assert!(gives_up(&BESIDE[..2], 6), "two are not enough");
    assert!(!gives_up(&BESIDE, 6));
}

#[test]
fn so_do_as_many_friends_as_the_enemies_he_sees() {
    assert!(gives_up(&[], 1));
    assert!(!gives_up(&BESIDE[..1], 1));
    assert!(gives_up(&BESIDE[..1], 2));
    assert!(!gives_up(&BESIDE[..2], 2));
}

#[test]
fn friends_who_are_far_off_behind_a_wall_or_broken_are_no_help() {
    let far = BESIDE.map(|p| pt(p.x - 12.0, p.y));
    assert!(gives_up(&far, 6), "14 m away");

    let mut walled = in_the_open(&BESIDE, 6, |map| {
        map.obstacles.push(wall(59, 10, 1, 20));
    });
    breaks(&mut walled, 90.0);
    assert!(unit_by_id(&walled, MAN).is_surrendered(), "behind a wall");

    let mut broken = in_the_open(&BESIDE, 6, |_| {});
    for id in 10..13 {
        with_morale(&mut broken, id, |m| {
            m.morale = 0.0;
            m.band = crate::morale::Band::Broken;
        });
    }
    breaks(&mut broken, 90.0);
    assert!(unit_by_id(&broken, MAN).is_surrendered(), "broken too");
}

/// He is in a yard walled on three sides, with a German 12 m off to the west, where his side runs
/// to. The way past him is the only one, unless there is a `door` in the south wall.
fn in_a_yard(door: bool) -> Battle {
    let mut map = ArenaMap::flat(160, 60);
    map.patrol.clear();
    box_around(&mut map, 2, 30);
    map.obstacles.push(wall(47, 27, 24, 1));
    map.obstacles.push(wall(70, 28, 1, 5));
    if door {
        map.obstacles.push(wall(47, 33, 17, 1));
        map.obstacles.push(wall(66, 33, 5, 1));
    } else {
        map.obstacles.push(wall(47, 33, 24, 1));
    }
    box_around(&mut map, 150, 30);
    let units = vec![
        soldier(MAN, 0, FRENCH, pt(62.5, 30.5), None),
        soldier(2, 0, FRENCH, pt(2.5, 30.5), None),
        soldier(100, 1, GERMAN, pt(50.5, 30.5), None),
        soldier(101, 1, GERMAN, pt(150.5, 30.5), None),
    ];
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    quiet(&mut battle, 1.0);
    battle
}

#[test]
fn a_man_whose_only_way_out_leads_past_the_enemy_surrenders() {
    let mut battle = in_a_yard(false);
    breaks(&mut battle, 0.0);
    assert!(unit_by_id(&battle, MAN).is_surrendered());
}

#[test]
fn a_man_with_a_door_to_run_through_does_not() {
    let mut battle = in_a_yard(true);
    breaks(&mut battle, 0.0);
    let man = unit_by_id(&battle, MAN);
    assert!(!man.is_surrendered());
    assert_eq!(man.combat.behavior, Behavior::Routing);
}
