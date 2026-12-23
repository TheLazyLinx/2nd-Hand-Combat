//! What share of his section fallen a man can bear.

use super::*;
use crate::definitions::STANDARD_MORALE;

/// The share, in hundredths, at which man `id` breaks.
fn bears(id: u32, led: bool) -> u32 {
    (1..=100)
        .find(|&pct| {
            ceiling(&STANDARD_MORALE, id, f64::from(pct) / 100.0, led)
                .is_some_and(|most| most < STANDARD_MORALE.broken_below)
        })
        .expect("nobody bears the loss of all")
}

#[test]
fn men_differ_in_the_losses_they_bear_and_a_leader_steadies_them_all() {
    let shares: Vec<u32> = (1..=200).map(|id| bears(id, false)).collect();
    let (least, most) = (shares.iter().min().unwrap(), shares.iter().max().unwrap());
    assert!((40..=45).contains(least), "the first to go: {least}%");
    assert!((76..=81).contains(most), "the last to go: {most}%");
    for id in 1..=200 {
        assert!(bears(id, true) >= bears(id, false) + 9, "man {id}");
    }
}

#[test]
fn no_losses_and_an_unworn_spec_leave_morale_alone() {
    assert_eq!(ceiling(&STANDARD_MORALE, 1, 0.0, false), None);
    let test_spec = &crate::definitions::TEST_MORALE_SPEC;
    assert_eq!(ceiling(test_spec, 1, 0.9, false), None);
}
