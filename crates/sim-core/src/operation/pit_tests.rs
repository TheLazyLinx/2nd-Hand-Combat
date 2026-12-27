//! Rifle pits stay where they were dug, for whoever fights there next (#239).

use super::{fixture::*, *};
use crate::{
    battle::platoon_scene::{edit, kill},
    earthworks::dig_seconds,
    unit::Unit,
};

/// Who digs in the first battle, and who lies in his pit in the second.
const DIGGER: u32 = 15;
const HEIR: u32 = 35;

fn unit(b: &Battle, id: u32) -> &Unit {
    let mut units = b.units_for_test().iter();
    units.find(|u| u.placement.id == id).unwrap()
}

/// `holding`, with the French in the west of the map, so that they look east while no enemy is known.
fn holding_in_the_west(seconds: f64) -> OperationSetup {
    let mut setup = holding(seconds);
    setup.deployment_areas = DeploymentAreas(vec![between(30.0, 45.0)]);
    let battles = [&mut setup.first, &mut setup.second].into_iter();
    for u in battles
        .flat_map(|s| &mut s.units)
        .filter(|u| u.faction == FR)
    {
        u.position.x -= 60.0;
    }
    setup
}

/// The second battle, `HEIR` in the place where `DIGGER` spent `seconds` before he fell.
fn after_digging(seconds: f64, change: impl FnOnce(&mut OperationSetup)) -> Battle {
    let mut setup = holding_in_the_west(seconds);
    let place = |s: &Scenario, id| s.units.iter().find(|u| u.id == id).unwrap().position;
    let (pit, away) = (place(&setup.first, DIGGER), place(&setup.first, HEIR));
    for u in &mut setup.second.units {
        match u.id {
            HEIR => u.position = pit,
            DIGGER => u.position = away,
            _ => {}
        }
    }
    change(&mut setup);
    let op = Operation::new(setup).unwrap();
    let mut a = op.begin().unwrap();
    fight(&mut a);
    edit(&mut a, DIGGER, kill);
    let before = a.earthworks_for_test().scrapes().to_vec();
    assert!(!before.is_empty(), "nobody dug");
    let regroup = op.regroup(&a).unwrap();
    let b = regroup
        .begin_second(&regroup.deployment().unwrap())
        .unwrap();
    assert_eq!(b.earthworks_for_test().scrapes(), before);
    let again = op.begin().unwrap();
    assert!(again.earthworks_for_test().scrapes().is_empty());
    b
}

/// The pit was dug facing east. It covers its new man from the first tick, and still faces east at
/// first though the enemy now comes from the west.
#[test]
fn a_finished_pit_covers_the_next_man_in_it_and_keeps_its_direction() {
    let b = after_digging(60.0, |setup| {
        for u in setup.second.units.iter_mut().filter(|u| u.faction == DE) {
            u.position.x -= 170.0;
        }
    });
    let man = unit(&b, HEIR);
    let pit = man.combat.scrape.expect("he lies in the pit");
    let (east, _) = pit.facing.expect("a facing");
    assert!(east > 0.9);
    let at = man.nav.position;
    assert!(pit.shields_from(at, pt(at.x + 50.0, at.y)));
    assert!(!pit.shields_from(at, pt(at.x - 50.0, at.y)));
}

/// The Germans dug here facing west. The Frenchman who takes the pit over expects them from the east,
/// so he digs it again. Until he is done he has the old one.
#[test]
fn a_man_in_a_captured_pit_digs_it_again_to_face_the_enemy() {
    let mut setup = holding_in_the_west(60.0);
    setup.deployment_areas.0.push(between(178.0, 183.0));
    for u in &mut setup.second.units {
        if u.faction == DE {
            // Behind the wall from him, until he is done.
            u.position.x -= 45.0;
        } else if u.id == HEIR {
            u.position = pt(180.5, 45.5);
        }
    }
    let wall = setup.first.map.obstacles[0].clone();
    for map in [&mut setup.first.map, &mut setup.second.map] {
        map.obstacles.push(Obstacle {
            x: 160,
            ..wall.clone()
        });
    }
    let op = Operation::new(setup).unwrap();
    let mut first = op.begin().unwrap();
    fight(&mut first);
    let regroup = op.regroup(&first).unwrap();
    let mut b = regroup
        .begin_second(&regroup.deployment().unwrap())
        .unwrap();
    let east = |b: &Battle| {
        let pit = unit(b, HEIR).combat.scrape.expect("he lies in a pit");
        pit.facing.expect("a facing").0
    };
    assert!(east(&b) < -0.9);
    while east(&b) < 0.9 {
        b.step();
        assert!(b.elapsed() < 60.0 && !b.is_finished(), "he never did");
    }
    assert!(b.elapsed() > dig_seconds(HEIR), "it takes a pit's work");
}

/// The lieutenant has no spade, but a pit is a pit.
#[test]
fn a_man_who_cannot_dig_is_covered_by_a_pit_he_is_given() {
    let b = after_digging(60.0, |setup| {
        let second = &mut setup.second.units;
        let i = second.iter().position(|u| u.id == HEIR).unwrap();
        let j = second.iter().position(|u| u.id == 1).unwrap();
        let (pit, hq) = (second[i].position, second[j].position);
        (second[i].position, second[j].position) = (hq, pit);
    });
    assert!(unit(&b, 1).combat.scrape.is_some());
}

/// Digging does not go on in the break. The next man does only the work that is left.
#[test]
fn a_half_dug_pit_is_finished_by_the_next_man() {
    let mut b = after_digging(20.0, |_| {});
    assert!(unit(&b, HEIR).combat.scrape.is_none());
    while unit(&b, HEIR).combat.scrape.is_none() {
        b.step();
        assert!(b.elapsed() < 60.0, "he never finished it");
    }
    let whole = dig_seconds(HEIR);
    let took = b.elapsed();
    assert!(
        took > whole - 21.0 && took < whole - 12.0,
        "{took:.1} s of a pit that takes {whole:.1} s"
    );
}
