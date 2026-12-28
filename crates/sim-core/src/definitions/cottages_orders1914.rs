//! The orders of *The cottages* (`cottages1914`): the two plans the player chooses from for the
//! assault, and the German counterattack. The French hold the cottages without a plan.
//!
//! A squad leader can queue four steps, so an escouade that covers the others closes in by a
//! contingency, on word that they leave the lane.

use super::{
    cottages1914::ZUG,
    la_ferte1914::SUNKEN_LANE,
    la_ferte_orders1914::{advance, hold, on_last_leg, step, wait_for},
};
use crate::{
    operation::{OperationPlan, SquadPlan},
    types::*,
};
use RoutePreference::{Fastest, Protected};

/// How long the counterattack fires from the lower terrace wall before it charges.
const FIRE_SECONDS: f64 = 45.0;

const LIEUTENANT: u32 = 1;
const FIRST: u32 = 2;
const SECOND: u32 = 3;
const THIRD: u32 = 4;
/// Middles of the two cottages and of the gap between them.
const NORTH_COTTAGE: Point = Point { x: 216.5, y: 106.5 };
const SOUTH_COTTAGE: Point = Point { x: 216.5, y: 119.5 };

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub(super) fn charge(target_point: Point) -> OrderStep {
    step(
        OrderPayload::AssaultCharge { target_point },
        StepCompletion::Immediate,
    )
}

pub(super) fn squad(
    group: u32,
    steps: Vec<OrderStep>,
    contingencies: Vec<ContingencyBranch>,
) -> SquadPlan {
    SquadPlan {
        group,
        plan: OrderPlan {
            steps,
            contingencies,
        },
    }
}

/// The lieutenant follows as far as the crest, from where he sees the cottages.
fn lieutenant() -> SquadPlan {
    let steps = vec![
        advance(at(76.0, 118.0), Protected, 6.0),
        hold(StepCompletion::Immediate),
    ];
    squad(LIEUTENANT, steps, vec![])
}

/// Over the crest and across the valley along `y`, then in with the bayonet.
fn straight(group: u32, y: f64, target: Point) -> SquadPlan {
    let steps = vec![
        advance(at(112.0, y), Protected, 6.0),
        advance(at(185.0, y), Protected, 6.0),
        charge(target),
    ];
    squad(group, steps, vec![])
}

/// Down the sunken lane, out of it north of the cottages and in with the bayonet.
fn round_by_the_lane() -> SquadPlan {
    let steps = vec![
        advance(SUNKEN_LANE[1], Protected, 6.0),
        advance(on_last_leg(200.0), Fastest, 6.0),
        advance(at(214.0, 62.0), Fastest, 6.0),
        charge(NORTH_COTTAGE),
    ];
    squad(FIRST, steps, vec![])
}

/// Fires from the crest once the lane squad is well on its way, and closes in as it attacks.
fn cover(group: u32, y: f64, from: Point) -> SquadPlan {
    let steps = vec![
        advance(at(58.0, y), Protected, 6.0),
        wait_for(FIRST, 1),
        advance(at(80.0, y), Protected, 6.0),
        hold(StepCompletion::Immediate),
    ];
    let close_in = ContingencyBranch {
        label: "Close in".into(),
        trigger: ContingencyTrigger::GroupStepCompleted {
            group_id: FIRST,
            step_index: 2,
        },
        steps: vec![advance(from, Protected, 6.0), charge(SOUTH_COTTAGE)],
    };
    squad(group, steps, vec![close_in])
}

/// The plans for the assault, the default first. All three escouades attack in each.
pub(super) fn plans() -> Vec<OperationPlan> {
    vec![
        OperationPlan {
            name: "Straight across".into(),
            description: "All three escouades come over the crest and shoot their way across the \
                          open valley. They charge if the outpost does not run first. It takes \
                          about three minutes, costs a third of the men or more, and can fail."
                .into(),
            squads: vec![
                lieutenant(),
                straight(FIRST, 90.0, NORTH_COTTAGE),
                straight(SECOND, 113.0, SOUTH_COTTAGE),
                straight(THIRD, 136.0, SOUTH_COTTAGE),
            ],
        },
        OperationPlan {
            name: "Round by the lane".into(),
            description: "The 1re escouade goes down the sunken lane and opens fire from its end. \
                          The others join in from the crest about a minute later, and all three \
                          close in if the outpost does not run first. It costs fewer men, most \
                          of them from the 1re, and takes about two minutes more."
                .into(),
            squads: vec![
                lieutenant(),
                round_by_the_lane(),
                cover(SECOND, 120.0, at(185.0, 122.0)),
                cover(THIRD, 140.0, at(185.0, 126.0)),
            ],
        },
    ]
}

/// The `y` that Gruppe number `i` of the counterattack forms up and attacks along.
pub(super) fn front_of(i: u32) -> f64 {
    77.5 + 18.0 * f64::from(i % 5)
}

/// What a Gruppe of the counterattack does, by its place in its wave of five from north to south.
#[derive(Clone, Copy, PartialEq)]
enum Task {
    /// Fires from the upper terrace wall.
    Cover,
    /// Goes to the lower terrace wall, fires from there for `FIRE_SECONDS`, and charges.
    Front,
    /// Goes round the end of the walls and comes at the cottages from the side.
    Flank,
}

fn task_of(i: u32) -> Task {
    match i % 5 {
        0 | 4 => Task::Flank,
        2 => Task::Cover,
        _ => Task::Front,
    }
}

/// The counterattack of `count` Gruppen.
pub(super) fn counterattack(count: u32) -> Vec<SquadPlan> {
    let gruppe = |i: u32| {
        let y = front_of(i);
        let north = y < 113.0;
        let target = if north { NORTH_COTTAGE } else { SOUTH_COTTAGE };
        let target = charge(at(target.x - 100.0, target.y));
        let steps = match task_of(i) {
            Task::Cover => vec![
                advance(at(200.0, y), Protected, 6.0),
                hold(StepCompletion::Immediate),
            ],
            Task::Front => vec![
                advance(at(151.0, y), Protected, 6.0),
                hold(StepCompletion::AfterSeconds {
                    seconds: FIRE_SECONDS,
                }),
                target,
            ],
            Task::Flank => {
                let y = if north { 56.0 } else { 172.0 };
                let beside = at(124.0, if north { 66.0 } else { 160.0 });
                vec![
                    advance(at(210.0, y), Protected, 8.0),
                    advance(at(151.0, y), Protected, 8.0),
                    advance(beside, Protected, 8.0),
                    target,
                ]
            }
        };
        squad(ZUG + 1 + i, steps, vec![])
    };
    (0..count).map(gruppe).collect()
}

/// How near Gruppe number `i` of the counterattack goes before it stops to fire: the covering one
/// fires from afar, and the others do not halt in the open.
pub(super) fn engagement_of(i: u32) -> f64 {
    match task_of(i) {
        Task::Cover => 260.0,
        Task::Front | Task::Flank => 60.0,
    }
}

/// Gives the groups of `squads` their plans.
pub(super) fn follow(groups: &mut [GroupDefinition], squads: &[SquadPlan]) {
    for SquadPlan { group, plan } in squads {
        if let Some(g) = groups.iter_mut().find(|g| g.id == *group) {
            g.standing_plan = Some(plan.clone());
        }
    }
}
