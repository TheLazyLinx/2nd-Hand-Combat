//! The leader's word passes from man to man: a low-initiative man out of his earshot is led as long
//! as his neighbours are.

use super::super::{tests::make_squad_scenario, FormationSystem};
use crate::{types::*, Battle};

/// Whether each man of a line along x at `xs`, led by the first, is reached by his word.
fn led(xs: &[f64], initiative: Initiative) -> Vec<bool> {
    let men: Vec<(u32, Point)> = (1u32..)
        .zip(xs)
        .map(|(id, &x)| (id, Point { x, y: 25.5 }))
        .collect();
    let sc = make_squad_scenario(
        ArenaMap::flat(200, 50),
        3,
        DoctrineOverrides {
            initiative: Some(initiative),
            ..Default::default()
        },
        &men,
        &[(100, Point { x: 195.5, y: 25.5 })],
        DoctrineOverrides::default(),
    );
    let battle = Battle::new(sc.clone()).unwrap();
    let units = battle.units_for_test();
    let system = FormationSystem::new(&sc, units);
    let mut led = vec![false; units.len()];
    super::pass(&system.groups[0], units, 0, &mut Vec::new(), &mut led);
    led.truncate(xs.len());
    led
}

#[test]
fn men_out_of_the_leaders_earshot_follow_the_man_beside_them() {
    // The voice carries 30 m: the third and fourth man hear only their neighbours.
    let chain = led(&[10.5, 30.5, 50.5, 70.5], Initiative::Low);
    assert_eq!(chain, [true; 4]);
}

#[test]
fn a_gap_wider_than_a_voice_breaks_the_chain() {
    let gap = led(&[10.5, 30.5, 65.5, 85.5], Initiative::Low);
    assert_eq!(gap, [true, true, false, false]);
}
