//! *The cottages* as authored: both plans can be fought, and the French stay where they are posted.

use super::*;
use crate::{
    battle::{Battle, ConductRecord},
    navigation::Search,
    operation::{Operation, Regroup, SquadPlan},
};
use std::collections::{BTreeMap, BTreeSet};

/// The operation with the first battle fought by plan number `plan`.
fn with_plan(plan: usize, seed: u32) -> Operation {
    let preset = cottages_1914();
    let mut setup = preset.setup;
    setup.first.seed = seed;
    orders::follow(&mut setup.first.groups, &preset.plans[plan].squads);
    Operation::new(setup).expect("a sound operation")
}

fn men(battle: &Scenario, faction: u32) -> usize {
    let men = battle.units.iter().filter(|u| u.faction == faction);
    men.count()
}

fn after_assault(plan: usize, seed: u32) -> Regroup {
    let operation = with_plan(plan, seed);
    let mut first = operation.begin().unwrap();
    while !first.is_finished() {
        first.step();
    }
    operation.regroup(&first).unwrap()
}

#[test]
fn the_forces_are_infantry_alone_with_their_usual_kit() {
    let OperationSetup { first, second, .. } = cottages_1914().setup;
    assert_eq!((men(&first, FRENCH), men(&first, GERMAN)), (46, 13));
    assert_eq!((men(&second, FRENCH), men(&second, GERMAN)), (61, 91));
    for battle in [&first, &second] {
        assert!(battle.emplaced_weapons.is_empty());
        let field = battle.map.battlefield.as_ref().unwrap();
        assert!(field.batteries.is_empty());
        assert_eq!(field.rooms.len(), 2);
        assert!(battle.units.iter().all(|u| u.loadout.is_none()));
        assert_eq!(battle.objective_zones.len(), 1);
    }
}

/// The counterattack has open ground to cross, and starts out of the way.
#[test]
fn the_counterattack_starts_far_from_the_cottages() {
    let second = cottages_1914().setup.second;
    let germans = second.units.iter().filter(|u| u.faction == GERMAN);
    for u in germans {
        assert!(
            u.position.x >= 120.0 + 220.0,
            "#{} at {:?}",
            u.id,
            u.position
        );
    }
}

/// Every escouade of the plan attacks, and every place it is sent can be walked to.
#[test]
fn both_plans_and_the_counterattack_can_be_carried_out() {
    let preset = cottages_1914();
    assert_eq!(preset.plans.len(), 2);
    let reach = |battle: &Scenario, squads: &[SquadPlan]| {
        for SquadPlan { group, plan } in squads {
            let leader = battle
                .groups
                .iter()
                .find(|g| g.id == *group)
                .unwrap()
                .leader;
            let from = battle.units.iter().find(|u| Some(u.id) == leader).unwrap();
            let search = Search::new(&battle.map, from.position, None, RoutePreference::Fastest);
            let branches = plan.contingencies.iter().flat_map(|c| &c.steps);
            for step in plan.steps.iter().chain(branches) {
                let to = match step.payload {
                    OrderPayload::MoveAdvance { destination, .. } => destination,
                    OrderPayload::AssaultCharge { target_point } => target_point,
                    _ => continue,
                };
                assert!(search.cost(to).is_some(), "group {group} to {to:?}");
            }
        }
    };
    for (i, plan) in preset.plans.iter().enumerate() {
        with_plan(i, 1);
        reach(&preset.setup.first, &plan.squads);
        for escouade in 2..=4 {
            let squad = plan.squads.iter().find(|s| s.group == escouade).unwrap();
            let branches = squad.plan.contingencies.iter().flat_map(|c| &c.steps);
            let mut steps = squad.plan.steps.iter().chain(branches);
            assert!(steps.any(|s| matches!(s.payload, OrderPayload::AssaultCharge { .. })));
        }
    }
    reach(&preset.setup.second, &orders::counterattack(GRUPPEN));
}

/// One, two or three escouades, whole and all sent to the same place where it has the room: the
/// defence starts, and is not over before the enemy can come.
#[test]
fn any_force_can_be_posted_anywhere_and_must_fight() {
    let second = cottages_1914().setup.second;
    for (i, area) in posts().0.iter().enumerate() {
        assert!(area.places.len() >= 15, "{}", area.name);
        for escouades in 1..=area.places.len() / 15 {
            let mut battle = second.clone();
            let last = 1 + escouades as u32;
            battle
                .units
                .retain(|u| u.faction == GERMAN || u.group <= Some(last));
            battle
                .groups
                .retain(|g| g.faction == GERMAN || g.id <= last);
            let mut places = area.places.iter();
            for u in (battle.units.iter_mut()).filter(|u| u.faction == FRENCH && u.id != 1) {
                u.position = *places.next().unwrap();
            }
            let mut battle = Battle::new(battle).unwrap_or_else(|e| panic!("area {i}: {e}"));
            for _ in 0..1200 {
                battle.step();
            }
            assert!(!battle.is_finished(), "{escouades} in {}", area.name);
        }
    }
}

/// What had happened to a man who left his post.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Left {
    /// He had broken under fire in this battle.
    Broke,
    /// He had set out to a wounded comrade, or was seeing to him.
    Helped,
    /// Neither: he should have stayed.
    Strayed,
}

/// How far a man told to hold may go from his post: 10 m, and from there one step aside for a clear
/// shot past a friend, which is not measured from the post.
const POST_M: f64 = 10.0 + crate::aim::MAX_SIDE_STEP_M;

/// Fights the defence out and says who left his post, in seconds from the start.
fn who_left(regroup: &Regroup) -> BTreeMap<u32, (Left, f64)> {
    let deployment = regroup.deployment().expect("the cottages are taken");
    let mut battle = regroup.begin_second(&deployment).unwrap();
    let mut now: Vec<ConductRecord> = Vec::new();
    let (mut broke, mut helped) = (BTreeSet::new(), BTreeSet::new());
    let mut left = BTreeMap::new();
    while !battle.is_finished() {
        battle.step();
        battle.conduct(&mut now);
        // He is on his way to the man from the moment he sets out, not only once he kneels by him.
        let units = battle.units_for_test().iter();
        helped.extend(
            units
                .filter(|u| u.combat.aiding.is_some())
                .map(|u| u.placement.id),
        );
        for man in now.iter().filter(|m| m.faction == FRENCH) {
            let id = man.unit_id;
            if man.broken {
                broke.insert(id);
            }
            if man.dressing.as_ref().is_some_and(|d| d.comrade) {
                helped.insert(id);
            }
            let post = deployment.units.iter().find(|u| u.id == id).unwrap();
            if man.able && man.position.distance(post.position) > POST_M {
                let why = if broke.contains(&id) {
                    Left::Broke
                } else if helped.contains(&id) {
                    Left::Helped
                } else {
                    Left::Strayed
                };
                left.entry(id).or_insert((why, battle.elapsed()));
            }
        }
    }
    left
}

/// Both plans can take the cottages, both meet the whole Zug, and in the defence a man leaves his
/// post only if he broke or went to a comrade (owner decision, 27 December 2026).
#[test]
fn both_plans_lead_to_a_defence_in_which_men_keep_their_posts() {
    let fights = [(0, 2), (0, 4), (1, 1), (1, 2)];
    let results: Vec<_> = std::thread::scope(|scope| {
        let fight = |(plan, seed)| {
            scope.spawn(move || {
                let regroup = after_assault(plan, seed);
                let enemies = men(regroup.second().expect("taken"), GERMAN);
                (plan, seed, enemies, who_left(&regroup))
            })
        };
        let fights = fights.map(fight);
        fights.map(|f| f.join().unwrap()).into()
    });
    for (plan, seed, enemies, left) in results {
        assert_eq!(enemies, 91, "plan {plan}, seed {seed}");
        let strayed = left.values().filter(|(why, _)| *why == Left::Strayed);
        assert_eq!(strayed.count(), 0, "plan {plan}, seed {seed}: {left:?}");
    }
}
