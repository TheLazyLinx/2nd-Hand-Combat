//! Tests for the advance fixture (`advance1914`): a trial is deterministic, support fires only
//! when present and ceases when told, and with no wounds nobody goes down.

use crate::advance1914::{run_trial, Mode, Support, SUPPORT_STOPS_AT_S};

#[test]
fn a_trial_repeats_exactly_on_its_seed() {
    let a = run_trial(Support::Active, Mode::Live, 3);
    assert_eq!(a, run_trial(Support::Active, Mode::Live, 3));
}

#[test]
fn support_fires_only_when_present_and_stops_when_ordered() {
    let none = run_trial(Support::Absent, Mode::NoWounds, 1);
    assert_eq!(none.support_rounds, 0);
    let early = run_trial(Support::EndsEarly, Mode::NoWounds, 1);
    assert!(early.support_rounds > 0);
    let last = early.last_support_s.expect("the support fired");
    assert!(last <= SUPPORT_STOPS_AT_S + 1.0, "ceased at {last} s");
}

#[test]
fn with_no_wounds_nobody_goes_down_but_hits_are_counted() {
    let t = run_trial(Support::Active, Mode::NoWounds, 1);
    assert_eq!((t.attackers_down, t.defenders_down), (0, 0));
    assert!(t.attacker_hits + t.defender_hits > 0);
}
