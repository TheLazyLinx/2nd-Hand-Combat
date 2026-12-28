//! *The counterattack* as authored: the forces, the plans for the wood, and both battles in turn.

use super::*;
use crate::{
    navigation::Search,
    operation::{Operation, Verdict},
};

fn men(battle: &Scenario, faction: u32) -> usize {
    battle.units.iter().filter(|u| u.faction == faction).count()
}

#[test]
fn the_same_section_holds_first_and_attacks_with_a_fresh_escouade() {
    let preset = counterattack_1914();
    let OperationSetup { first, second, .. } = &preset.setup;
    assert_eq!((men(first, FRENCH), men(first, GERMAN)), (46, 55));
    assert_eq!((men(second, FRENCH), men(second, GERMAN)), (61, 18));
    let owner = |battle: &Scenario| battle.objective_zones[0].initial_owner;
    assert_eq!((owner(first), owner(second)), (Some(FRENCH), Some(GERMAN)));
    let mission = |battle: &Scenario| battle.faction(FRENCH).unwrap().doctrine.mission;
    assert_eq!(mission(first), Some(Mission::Hold));
    assert_eq!(mission(second), Some(Mission::Patrol));
}

/// In each plan every escouade has orders, and can walk to where they send it from any place it may
/// form up in.
#[test]
fn both_plans_for_the_wood_can_be_carried_out() {
    let preset = counterattack_1914();
    let map = &preset.setup.second.map;
    assert_eq!(preset.second_plans.len(), 2);
    for plan in &preset.second_plans {
        let groups: Vec<u32> = plan.squads.iter().map(|s| s.group).collect();
        assert_eq!(groups, [1, 2, 3, 4, 5], "{}", plan.name);
        for area in &preset.setup.deployment_areas.0 {
            let from = area.places[0];
            let search = Search::new(map, from, None, RoutePreference::Fastest);
            for step in plan.squads.iter().flat_map(|s| &s.plan.steps) {
                let to = match step.payload {
                    OrderPayload::MoveAdvance { destination, .. } => destination,
                    OrderPayload::AssaultCharge { target_point } => target_point,
                    _ => continue,
                };
                assert!(search.cost(to).is_some(), "{} to {to:?}", area.name);
            }
        }
    }
}

/// Unattended, the section holds the cottages, and then either plan brings it to blows at the wood.
#[test]
fn the_hold_leads_to_an_attack_on_the_wood_with_either_plan() {
    let preset = counterattack_1914();
    let operation = Operation::new(preset.setup.clone()).expect("a sound operation");
    let mut first = operation.begin().unwrap();
    while !first.is_finished() {
        first.step();
    }
    let regroup = operation.regroup(&first).unwrap();
    assert_eq!(regroup.verdict(), Verdict::GoesOn { secured: true });
    let default = regroup.deployment().unwrap();
    for plan in &preset.second_plans {
        let mut chosen = default.clone();
        follow(&mut chosen.groups, &plan.squads);
        let mut second = regroup.begin_second(&chosen).unwrap();
        while !second.is_finished() {
            second.step();
        }
        let farthest = (second.units_for_test().iter())
            .filter(|u| u.placement.faction == FRENCH)
            .map(|u| u.nav.position.x)
            .fold(0.0, f64::max);
        assert!(
            farthest > LOWER_WALL_X_M + 20.0,
            "{}: {farthest:.0}",
            plan.name
        );
    }
}
