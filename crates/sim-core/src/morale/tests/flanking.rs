//! Being flanked in a battle (ADR 0014, amendment of 30 December 2026): which way a man faces, and
//! what it costs him in the open, in a rifle pit and in a building. The enemies are known from
//! reports only, so where they are is all that differs.

use super::*;
use crate::{earthworks::ScrapeCover, unit::ContactReport};

const FRENCH: &str = "fr-infantry-1914";
const HERE: Point = Point { x: 163.5, y: 120.5 };

/// A building round `HERE`, its roof on or shot away.
fn building(roof_damage: u8) -> Option<Room> {
    Some(Room {
        x: 160,
        y: 117,
        roof_damage,
        ..Default::default()
    })
}

/// Soldier 1 at `HERE`, holding, his side's rear to the west; the only German boxed in far off.
/// With a `squad` he has a front of his own.
fn man(squad: bool, building: Option<Room>) -> Battle {
    let mut map = ArenaMap::flat(330, 240);
    map.patrol.clear();
    map.battlefield = building.map(|room| Battlefield {
        rooms: vec![room],
        ..Default::default()
    });
    box_around(&mut map, 320, 10);
    box_around(&mut map, 5, 120);
    let mut leader = soldier(1, 0, FRENCH, HERE, squad.then_some(1));
    leader.doctrine.mission = Some(Mission::Hold);
    let units = vec![
        leader,
        // A boxed-in friend, so that his side's rear lies west.
        soldier(2, 0, FRENCH, pt(5.5, 120.5), None),
        soldier(100, 1, "de-infantry-1914", pt(320.5, 10.5), None),
    ];
    let group = GroupDefinition {
        id: 1,
        name: "Squad".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            formation: Some(Formation::SkirmishLine),
            ..Default::default()
        },
        standing_plan: None,
    };
    let groups = if squad { vec![group] } else { vec![] };
    Battle::new(scenario(map, 1, groups, units)).unwrap()
}

/// Reports an enemy at each offset from `HERE`, with IDs from 200 up in the order given.
fn report(b: &mut Battle, offsets: &[(f64, f64)]) {
    let tick = b.tick();
    let me = &mut b.units_mut_for_test()[0];
    let body = me.body();
    for (id, &(x, y)) in (200..).zip(offsets) {
        me.perception.receive_report(
            tick,
            &ContactReport {
                enemy_id: id,
                enemy_faction: 1,
                position: pt(HERE.x + x, HERE.y + y),
                body,
                observed_tick: tick,
                hops: 1,
                error_radius: 0.0,
            },
        );
    }
}

/// Morale he loses in one second with those enemies about him, never quiet enough to recover. What
/// cover from the first of them saves him, as a wall or a sill may, is added back.
fn loss(b: &mut Battle, offsets: &[(f64, f64)]) -> f64 {
    report(b, offsets);
    // A moment to face the first enemy he hears of.
    step(b);
    (0..(1.0 / STEP) as usize).map(|_| step(b)).sum()
}

fn step(b: &mut Battle) -> f64 {
    let tick = b.tick();
    let me = &mut b.units_mut_for_test()[0];
    me.perception.last_contact = tick;
    me.nav.position = HERE;
    let before = morale_of(b, 1).morale;
    b.step();
    let m = morale_of(b, 1);
    let cover = if m.in_cover {
        m.spec.cover_loss_multiplier
    } else {
        1.0
    };
    (before - m.morale) / cover
}

/// `n` enemies in a line 40 m ahead, 100 m wide, and then `last`.
fn line_and(n: u32, last: (f64, f64)) -> Vec<(f64, f64)> {
    let step = 100.0 / f64::from(n - 1);
    let mut all: Vec<_> = (0..n)
        .map(|i| (40.0, -50.0 + step * f64::from(i)))
        .collect();
    all.push(last);
    all
}

fn turned(offsets: &[(f64, f64)]) -> Vec<(f64, f64)> {
    offsets.iter().map(|&(x, y)| (y, -x)).collect()
}

const AHEAD: (f64, f64) = (45.0, 0.0);
const BEHIND: (f64, f64) = (-45.0, 0.0);

/// What an enemy behind him costs over one more ahead.
fn cost_of_flanking(mut scene: impl FnMut() -> Battle) -> f64 {
    let faced = loss(&mut scene(), &line_and(10, AHEAD));
    loss(&mut scene(), &line_and(10, BEHIND)) - faced
}

#[test]
fn a_broad_attack_from_the_front_does_not_flank_but_an_enemy_behind_does() {
    for squad in [true, false] {
        // Alone, with nobody to steady him: the flanking rate in full, 1.5 a second.
        let cost = cost_of_flanking(|| man(squad, None));
        assert!((1.2..1.6).contains(&cost), "in a squad {squad}: {cost}");
    }
}

/// Its side faces east. The squad has turned north, where the enemies it knows of stand up to 51
/// degrees to either side of its front: abreast of the side's.
#[test]
fn a_squad_that_has_turned_is_not_flanked_by_the_enemies_it_faces() {
    let cost = |squad, last| {
        let mut north = line_and(10, last);
        north.swap(0, 5);
        loss(&mut man(squad, None), &turned(&north))
    };
    let faced = cost(true, AHEAD);
    assert!(cost(true, BEHIND) > faced + 0.5, "an enemy to the south");
    // A man without a squad has only his side's front.
    assert!(cost(false, AHEAD) > faced + 0.5, "facing east");
}

#[test]
fn a_rifle_pit_gives_no_relief_and_a_building_halves_it() {
    let open = cost_of_flanking(|| man(true, None));
    let pit = cost_of_flanking(|| {
        let mut b = man(true, None);
        b.units_mut_for_test()[0].combat.scrape = Some(ScrapeCover { facing: None });
        b
    });
    assert!((pit / open - 1.0).abs() < 0.01, "pit {pit}, open {open}");
    let house = cost_of_flanking(|| man(true, building(0)));
    assert!((house / open - 0.5).abs() < 0.01, "{house}, open {open}");
    let ruin = cost_of_flanking(|| man(true, building(u8::MAX)));
    assert!((ruin / open - 1.0).abs() < 0.01, "{ruin}, open {open}");
}

/// Issue #306: only the first 32 known enemies used to count, by ID.
#[test]
fn neither_the_number_of_enemies_nor_their_ids_matter() {
    for n in [31, 32, 33, 91] {
        let last = line_and(n - 1, BEHIND);
        let mut first = last.clone();
        // Keeps the enemy he faces in the first place, and moves the one behind him to the second.
        first.remove(last.len() - 1);
        first.insert(1, BEHIND);
        let by_id = [&last, &first].map(|e| loss(&mut man(true, None), e));
        assert_eq!(by_id[0], by_id[1], "{n} enemies");
        let faced = loss(&mut man(true, None), &line_and(n - 1, AHEAD));
        assert!(by_id[0] > faced + 0.5, "{n} enemies: {by_id:?}, {faced}");
    }
}
