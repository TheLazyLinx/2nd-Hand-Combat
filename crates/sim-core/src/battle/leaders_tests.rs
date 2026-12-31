//! Who led each squad in turn (#312).

use super::super::{platoon_scene::*, Battle};
use crate::morale::Band;

/// The leader falls and his deputy takes over; another breaks and his deputy leads while he is
/// broken. The man who rallies is not listed again, and a man who never led is not listed at all.
#[test]
fn every_man_who_took_a_squad_over_is_listed_in_turn() {
    let mut b = Battle::new(platoon()).unwrap();
    assert_eq!(b.led_by(FIRST), [11], "the man listed leads the squad in");
    edit(&mut b, 11, kill);
    b.step();
    assert_eq!(b.led_by(FIRST), [11, 12]);
    edit(&mut b, 12, |u| band(u, Band::Broken, 5.0));
    b.step();
    assert_eq!(b.led_by(FIRST), [11, 12, 13]);
    // He rallies and takes the squad back.
    edit(&mut b, 12, |u| band(u, Band::Steady, 80.0));
    b.step();
    b.step();
    assert_eq!(b.led_by(FIRST), [11, 12, 13], "nobody twice");
    assert_eq!(b.snapshot().groups[1].led_by, [11, 12, 13]);
    assert!(b.led_by(99).is_empty());
}
