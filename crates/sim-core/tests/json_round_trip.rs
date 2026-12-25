//! A built-in scenario read back from JSON, as the browser hands it over, is the same scenario to the
//! last digit and plays the same battle (#222).

use sim_core::{catalog, Battle, Scenario};

#[test]
fn a_built_in_scenario_read_back_from_json_plays_the_same_battle() {
    for preset in catalog().scenarios {
        let json = serde_json::to_string(&preset.scenario).expect("serialize");
        let read: Scenario = serde_json::from_str(&json).expect("parse");
        let again = serde_json::to_string(&read).expect("serialize");
        assert!(again == json, "{} changed", preset.id);
        if preset.id != "la-ferte-1914" {
            continue;
        }
        // The battle that used to part from its original after 0.45 s.
        let mut original = Battle::new(preset.scenario).expect("valid");
        let mut replay = Battle::new(read).expect("valid");
        for tick in 1..=60 {
            original.step();
            replay.step();
            assert!(original.snapshot() == replay.snapshot(), "tick {tick}");
        }
    }
}
