//! A small operation on open ground: a French platoon takes a post from four Germans, then holds it
//! against a new force from the east.

use super::*;
use crate::test_builders::{scenario, soldier};

pub(super) const FR: u32 = 0;
pub(super) const DE: u32 = 1;
pub(super) const HQ: u32 = 1;
pub(super) const FIRST: u32 = 2;
pub(super) const SECOND: u32 = 3;
/// The post.
pub(super) const POST: u32 = 1;
/// Germans of the second battle: two squads that always come and four that may.
pub(super) const DETACHMENT: [u32; 6] = [101, 102, 103, 104, 105, 106];

pub(super) fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn plan(steps: Vec<(OrderPayload, StepCompletion)>) -> Option<OrderPlan> {
    let steps = steps.into_iter();
    Some(OrderPlan {
        steps: steps
            .map(|(payload, advance_when)| OrderStep {
                payload,
                advance_when,
            })
            .collect(),
        contingencies: vec![],
    })
}

/// Go to `x`, then charge the post.
fn attack(x: f64, y: f64) -> Option<OrderPlan> {
    let to = OrderPayload::MoveAdvance {
        destination: pt(x, y),
        route: None,
    };
    let charge = OrderPayload::AssaultCharge {
        target_point: pt(96.0, 45.0),
    };
    plan(vec![
        (to, StepCompletion::OnArrival { radius_m: 6.0 }),
        (charge, StepCompletion::Immediate),
    ])
}

fn hold() -> Option<OrderPlan> {
    let hold = OrderPayload::Hold { position: None };
    plan(vec![(hold, StepCompletion::Immediate)])
}

fn squad(id: u32, faction: u32, parent: Option<u32>, plan: Option<OrderPlan>) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Group {id}"),
        faction,
        parent,
        leader: None,
        doctrine: DoctrineOverrides::default(),
        standing_plan: plan,
    }
}

/// `count` men of `group` in a north-south line around `at`.
pub(super) fn line(first: u32, count: u32, group: u32, at: Point) -> Vec<UnitPlacement> {
    let (side, kind) = if group > 90 {
        (DE, "de-infantry-1914")
    } else {
        (FR, "fr-infantry-1914")
    };
    let man = |i: u32| {
        let y = at.y + 2.0 * (f64::from(i) - f64::from(count - 1) / 2.0);
        UnitPlacement {
            group: Some(group),
            ..soldier(first + i, side, kind, pt(at.x, y))
        }
    };
    (0..count).map(man).collect()
}

/// The platoon with its lieutenant at `hq` and its squads at `first` and `second`.
fn platoon(hq: Point, first: Point, second: Point) -> Vec<UnitPlacement> {
    let mut men = line(1, 2, HQ, hq);
    men[0].definition_id = "fr-officer-1914".into();
    men.extend(line(11, 12, FIRST, first));
    men.extend(line(31, 12, SECOND, second));
    men
}

fn battle(units: Vec<UnitPlacement>, groups: Vec<GroupDefinition>, limit: f64) -> Scenario {
    Scenario {
        groups,
        objective_zones: vec![ObjectiveZoneDefinition {
            id: POST,
            name: "The post".into(),
            shape: ObjectiveZoneShape::Rect {
                x: 90.0,
                y: 30.0,
                width: 12.0,
                height: 30.0,
            },
            hold_seconds: 45.0,
            initial_owner: Some(DE),
        }],
        time_limit: Some(limit),
        ..scenario(ArenaMap::flat(200, 90), units)
    }
}

pub(crate) fn setup() -> OperationSetup {
    let mut men = platoon(pt(8.5, 45.5), pt(20.5, 30.5), pt(20.5, 60.5));
    men.extend(line(901, 4, 91, pt(95.5, 45.5)));
    let mut first = battle(
        men,
        vec![
            squad(HQ, FR, None, hold()),
            squad(FIRST, FR, Some(HQ), attack(70.0, 35.0)),
            squad(SECOND, FR, Some(HQ), attack(70.0, 55.0)),
            squad(91, DE, None, None),
        ],
        300.0,
    );
    first.groups[0].leader = Some(1);
    first.factions[0].doctrine.mission = Some(Mission::Patrol);
    first.factions[0].doctrine.charge_distance = Some(45.0);
    first.factions[1].doctrine.mission = Some(Mission::Hold);

    let mut men = platoon(pt(92.5, 45.5), pt(100.5, 32.5), pt(100.5, 58.5));
    let mut groups = vec![
        squad(HQ, FR, None, hold()),
        squad(FIRST, FR, Some(HQ), hold()),
        squad(SECOND, FR, Some(HQ), hold()),
    ];
    for (i, id) in (0..).zip(DETACHMENT) {
        let y = 24.5 + 40.0 * f64::from(i % 2);
        let x = 180.5 + 4.0 * f64::from(i / 2);
        men.extend(line(1001 + 20 * i, 9, id, pt(x, y)));
        groups.push(squad(id, DE, None, attack(135.0, y)));
    }
    let mut second = battle(men, groups, 300.0);
    second.factions[0].doctrine.mission = Some(Mission::Hold);
    second.factions[0].doctrine.charge_distance = Some(0.0);
    second.factions[1].doctrine.mission = Some(Mission::Patrol);
    OperationSetup {
        faction: FR,
        first,
        start_areas: DeploymentAreas::default(),
        second,
        late_groups: LateGroups(DETACHMENT[2..].to_vec()),
        map_shift: 0,
        deployment_areas: DeploymentAreas(vec![between(60.0, 130.0)]),
    }
}

/// The ground from `x0` to `x1`, from the north edge to the south edge.
pub(super) fn between(x0: f64, x1: f64) -> DeploymentArea {
    DeploymentArea {
        name: format!("{x0} to {x1}"),
        shape: ObjectiveZoneShape::Rect {
            x: x0,
            y: 0.0,
            width: x1 - x0,
            height: 90.0,
        },
        places: vec![],
    }
}

pub(super) fn operation(seed: u32) -> Operation {
    let mut setup = setup();
    setup.first.seed = seed;
    Operation::new(setup).expect("a sound setup")
}

pub(crate) fn fight(battle: &mut Battle) -> BattleResult {
    while !battle.is_finished() {
        battle.step();
    }
    battle.result().unwrap().clone()
}

/// The other order: the platoon holds the post for `seconds` against nine Germans who stay behind a
/// high wall, digging in, then goes on from there to a second post further east.
pub(super) fn holding(seconds: f64) -> OperationSetup {
    let mut s = setup();
    let wall = Obstacle {
        x: 130,
        y: 0,
        width: 1,
        height: 90,
        height_metres: 3.0,
    };
    for battle in [&mut s.first, &mut s.second] {
        battle.map.obstacles.push(wall.clone());
        battle.objective_zones[0].initial_owner = Some(FR);
    }
    s.first.time_limit = Some(seconds);
    s.first.factions = s.second.factions.clone();
    s.first.units = platoon(pt(92.5, 45.5), pt(100.5, 32.5), pt(100.5, 58.5));
    s.first.units.extend(line(901, 9, 91, pt(180.5, 45.5)));
    s.first.factions[1].doctrine.mission = Some(Mission::Hold);
    for g in &mut s.first.groups {
        g.standing_plan = None;
    }
    s
}
