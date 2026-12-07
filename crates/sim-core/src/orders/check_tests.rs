//! `Battle::check_order` (review SMELL-2): the browser's dry run of `queue_order`. It must refuse
//! exactly what `queue_order` refuses, with the same message, and never queue or log anything.

use super::*;
use crate::{battle::Battle, definitions::default_factions};

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A French officer (unit 1) commanding squad group 10 (units 2 and 3) in Officer Mode.
fn officer_battle() -> Battle {
    let soldier = |id, faction, def: &str, pos, group| UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: pos,
        group,
        ..Default::default()
    };
    Battle::new(Scenario {
        map: ArenaMap::flat(100, 60),
        seed: 3,
        factions: default_factions(),
        groups: vec![GroupDefinition {
            id: 10,
            name: "1re escouade".into(),
            faction: 0,
            parent: None,
            leader: Some(2),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        units: vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 30.5), None),
            soldier(2, 0, "fr-infantry-1914", p(14.5, 30.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(14.5, 32.5), Some(10)),
            soldier(20, 1, "de-infantry-1914", p(90.5, 30.5), None),
        ],
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        }),
        time_limit: None,
    })
    .expect("valid scenario")
}

fn hold_step() -> OrderStep {
    OrderStep {
        payload: OrderPayload::Hold { position: None },
        advance_when: StepCompletion::Immediate,
    }
}

fn plan_order(plan: OrderPlan) -> OrderInput {
    OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::Hold { position: None },
        plan: Some(plan),
    }
}

#[test]
fn check_order_refuses_what_queue_order_refuses_with_the_same_message() {
    let empty_branch = plan_order(OrderPlan {
        steps: vec![hold_step()],
        contingencies: vec![ContingencyBranch {
            label: "Plan B".into(),
            trigger: ContingencyTrigger::HeavyMgJammedOrLost,
            steps: vec![],
        }],
    });
    for refused in [plan_order(OrderPlan::default()), empty_branch] {
        let mut battle = officer_battle();
        let checked = battle.check_order(&refused).expect_err("check refuses");
        let queued = battle.queue_order(refused).expect_err("queue refuses");
        assert_eq!(checked, queued);
    }
}

#[test]
fn check_order_accepts_a_valid_plan_without_queuing_it() {
    let mut battle = officer_battle();
    let order = plan_order(OrderPlan {
        steps: vec![hold_step()],
        contingencies: vec![],
    });
    assert_eq!(battle.check_order(&order), Ok(()));
    assert!(battle.order_log().is_empty(), "a check never queues");
    battle
        .queue_order(order)
        .expect("the same order is accepted");
    assert_eq!(battle.order_log().len(), 1);
}
