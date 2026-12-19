//! Tests for the Hitchman fixture (`hitchman1951`): an exposure repeats on its seed, the
//! rifleman fires only while the target shows, and with time to aim he fires at a known lane.

use crate::hitchman1951::{run_exposure, Trial, LONG_S};
use crate::range1914::Arm;
use sim_core::FireTempo;

const LONG_AIMED: Trial = Trial {
    lane_known: true,
    tempo: FireTempo::Aimed,
    exposure_s: LONG_S,
};

#[test]
fn an_exposure_repeats_exactly_on_its_seed() {
    let a = run_exposure(Arm::Lebel, LONG_AIMED, 4);
    assert_eq!(a, run_exposure(Arm::Lebel, LONG_AIMED, 4));
}

#[test]
fn he_fires_at_a_known_lane_only_while_the_target_shows() {
    for seed in 1..=4 {
        let e = run_exposure(Arm::Lebel, LONG_AIMED, seed);
        assert!(e.fired, "seed {seed}: no shot in {LONG_S} s");
        assert!(
            e.shot_after_s > 0.0 && e.shot_after_s < LONG_S,
            "seed {seed}: shot at {} s",
            e.shot_after_s
        );
    }
}
