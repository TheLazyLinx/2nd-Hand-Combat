//! Tests for `laid`: a man showing again where the rifle is laid is lined up as quickly as a
//! follow-up, a man showing elsewhere takes the full line-up, and an aim left longer than the hold
//! has lapsed, so his return starts a new line-up rather than an instant shot.

use crate::{aim::timing::AimKey, definitions::STEP, types::*, unit::Unit, Battle};

const SHOOTER: u32 = 1;
const MAN: u32 = 50;
const SHOWN: Point = Point { x: 130.5, y: 12.5 };
/// 13 m from `SHOWN`, in the open.
const ELSEWHERE: Point = Point { x: 125.5, y: 0.5 };
/// Behind a 3 m wall, out of the shooter's sight.
const HIDDEN: Point = Point { x: 160.5, y: 30.5 };

/// A French rifleman at the west end, aimed fire, and an unarmed man in the open 120 m east, with
/// a tall wall that hides `HIDDEN`. They know each other from the start.
fn battle() -> Battle {
    let hold = DoctrineOverrides {
        mission: Some(Mission::Hold),
        fire_posture: Some(FirePosture::Standing),
        fire_tempo: Some(FireTempo::Aimed),
        tempo_latitude: Some(TempoLatitude::Strict),
        engagement_distance: Some(250.0),
        ..Default::default()
    };
    let man = |id, faction, position, armed: bool| UnitPlacement {
        id,
        faction,
        definition_id: "fr-infantry-1914".into(),
        position,
        doctrine: hold.clone(),
        loadout: (!armed).then(|| UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let mut map = ArenaMap::flat(200, 40);
    map.obstacles.push(Obstacle {
        x: 150,
        y: 24,
        width: 1,
        height: 12,
        height_metres: 3.0,
    });
    let units = vec![
        man(SHOOTER, 0, Point { x: 10.5, y: 12.5 }, true),
        man(MAN, 1, SHOWN, false),
    ];
    let mut b = Battle::new(crate::test_builders::scenario(map, units)).unwrap();
    b.identify_all_for_test();
    b
}

fn shooter(battle: &Battle) -> &Unit {
    battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == SHOOTER)
        .unwrap()
}

/// Steps until the shooter begins a line-up on the man at or after tick `since`; returns its
/// length in ticks.
fn line_up_from(battle: &mut Battle, since: u32) -> u32 {
    for _ in 0..(10.0 / STEP) as usize {
        battle.step();
        let aim = shooter(battle).combat.aim;
        if aim.target == Some(AimKey::Unit(MAN)) {
            if let Some(laid) = aim.laid.filter(|l| l.tick >= since) {
                assert_eq!(shooter(battle).combat.shots, 0, "no shot before the test");
                return aim.aim_from_tick - laid.tick;
            }
        }
    }
    panic!("the shooter never lined up on the man");
}

/// First line-up, then the man hides before the shot and shows again at `back` 10 s later; the
/// two line-ups in ticks.
fn first_and_return(back: Point) -> (u32, u32) {
    let mut b = battle();
    let first = line_up_from(&mut b, 0);
    b.bench_place(MAN, HIDDEN);
    for _ in 0..(10.0 / STEP) as usize {
        b.step();
    }
    assert_eq!(
        shooter(&b).combat.shots,
        0,
        "he never fired at the hidden man"
    );
    b.bench_place(MAN, back);
    b.bench_identify(SHOOTER, MAN);
    let since = b.tick();
    (first, line_up_from(&mut b, since))
}

#[test]
fn a_man_showing_again_where_the_rifle_is_laid_is_lined_up_quickly() {
    let (first, again) = first_and_return(SHOWN);
    assert!(
        again * 4 <= first,
        "laid on him: {again} ticks against {first} for a new man"
    );
}

#[test]
fn a_man_showing_elsewhere_takes_the_full_line_up() {
    let (first, again) = first_and_return(ELSEWHERE);
    assert!(
        again * 5 >= first * 4,
        "not laid on him: {again} ticks against {first}"
    );
}
