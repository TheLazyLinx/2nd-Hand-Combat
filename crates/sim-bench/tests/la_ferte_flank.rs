//! BAL-2 regression (Sprint G Phase 35): on *La Ferté Ridge*, the 1re escouade's flank through
//! the sunken lane reaches its assault line at the lane's eastern end. Before Phase 35 the
//! St-Étienne was knocked out at once, the lane was enfiladed and crossed the crest in view of
//! the terraces, and the Skirmish Line spread over the banks: the flank never got past x ≈ 110.

use sim_bench::report1914_variants::{la_ferte_variants, preset_scenario, LA_FERTE_ASSAULT_LINE};
use sim_core::Battle;

const FLANK_GROUP: u32 = 2;
const ARRIVAL_RADIUS_M: f64 = 8.0;
const DEADLINE_S: f64 = 600.0;

/// Seconds until a living member of the flank stands within `ARRIVAL_RADIUS_M` of the assault
/// line, or `None` if none does before `DEADLINE_S`.
fn flank_arrival(seed: u32) -> Option<f64> {
    let variant = la_ferte_variants()
        .into_iter()
        .find(|v| v.name.contains("sunken lane; the others hold"))
        .expect("the sunken-lane flank variant exists");
    let mut scenario = preset_scenario("la-ferte-1914");
    scenario.seed = seed;
    (variant.apply)(&mut scenario);
    let flank: Vec<u32> = scenario
        .units
        .iter()
        .filter(|u| u.group == Some(FLANK_GROUP))
        .map(|u| u.id)
        .collect();
    assert!(!flank.is_empty(), "the flank group has soldiers");
    let mut battle = Battle::new(scenario).expect("valid La Ferté scenario");
    while battle.elapsed() < DEADLINE_S && !battle.is_finished() {
        battle.step();
        if !battle.tick().is_multiple_of(20) {
            continue;
        }
        let arrived = battle.snapshot().units.iter().any(|u| {
            flank.contains(&u.id)
                && u.hp.unwrap() > 0.0
                && (u.position.x - LA_FERTE_ASSAULT_LINE.x)
                    .hypot(u.position.y - LA_FERTE_ASSAULT_LINE.y)
                    <= ARRIVAL_RADIUS_M
        });
        if arrived {
            return Some(battle.elapsed());
        }
    }
    None
}

#[test]
fn sunken_lane_flank_reaches_its_assault_line() {
    let arrivals: Vec<Option<f64>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (1..=3)
            .map(|seed| scope.spawn(move || flank_arrival(seed)))
            .collect();
        runs.into_iter()
            .map(|run| run.join().expect("flank run panicked"))
            .collect()
    });
    let reached = arrivals.iter().filter(|a| a.is_some()).count();
    assert!(
        reached >= 2,
        "the flank must reach the assault line in at least 2 of 3 seeds, got {arrivals:?}"
    );
}
