//! The French section's orders at *La Ferté Ridge* (`la_ferte1914`): turn the northern MG 08
//! through the sunken lane, under fire from the crest and the St-Étienne.
//!
//! The 1re and 2e escouades file down the lane in Column, unseen, and never stop in it: a squad
//! that halted there spread up the banks into view of the ridge and was shot down. The 3e and 4e
//! wait at the edge of the wood, just behind the crest, until word comes that the 1re is well down
//! the lane, then line the crest as it reaches the lane's end. The St-Étienne opens a little
//! earlier, on word of the 2e, at the gun the 1re will charge; any sooner it would be silenced
//! before the others can help it.
//!
//! Every part starts on word of another, never on a clock, so a change in how fast men walk moves
//! them all together.
//!
//! *The mill hamlet* (`hamlet1914`) lies on the same ground, and its four escouades have the same
//! orders; its 75 fires at will from the start.

use super::la_ferte1914::SUNKEN_LANE;
use crate::types::*;

const FIRST_ESCOUADE: u32 = 2;
const SECOND_ESCOUADE: u32 = 3;
const THIRD_ESCOUADE: u32 = 4;
const FOURTH_ESCOUADE: u32 = 5;
const ST_ETIENNE: u32 = 6;

/// The northern MG 08, which the 1re escouade charges.
const NORTH_MG: Point = Point { x: 300.5, y: 96.5 };
/// Where the 2e escouade leaves the lane, and the end of the lower terrace wall it charges.
const WALL_LINE: Point = Point { x: 262.0, y: 34.0 };
const WALL: Point = Point { x: 251.5, y: 84.5 };
/// How far east the covering escouades go: the first ground on the crest that sees the terraces.
const CREST_X_M: f64 = 75.0;
/// Where they wait for word, still in the wood and out of the terraces' sight.
const WOOD_EDGE_X_M: f64 = 58.0;
/// Where each flanking escouade sends its word from, on the lane's last leg. The runner takes most
/// of a minute, in which the 1re comes close to the lane's end.
const FIRST_SIGNAL_X_M: f64 = 200.0;
const SECOND_SIGNAL_X_M: f64 = 177.0;
/// The step of a flanking escouade that ends there.
const SIGNAL_STEP: u32 = 1;

pub(super) fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

pub(super) fn advance(destination: Point, route: RoutePreference, radius_m: f64) -> OrderStep {
    step(
        OrderPayload::MoveAdvance {
            destination,
            route: Some(route),
        },
        StepCompletion::OnArrival { radius_m },
    )
}

pub(super) fn hold(advance_when: StepCompletion) -> OrderStep {
    step(OrderPayload::Hold { position: None }, advance_when)
}

/// Holds until word comes that squad `group_id` has completed its step `step_index`.
pub(super) fn wait_for(group_id: u32, step_index: u32) -> OrderStep {
    hold(StepCompletion::OnGroupStepCompleted {
        group_id,
        step_index,
    })
}

/// Down the lane without a halt, sending word at `signal_x`, out of it at `line`, and at `target`
/// with the bayonet.
fn flank_steps(signal_x: f64, line: Point, target: Point) -> Vec<OrderStep> {
    vec![
        // Without this point a squad takes the open crest instead of the lane.
        advance(SUNKEN_LANE[1], RoutePreference::Protected, 6.0),
        advance(on_last_leg(signal_x), RoutePreference::Fastest, 6.0),
        advance(line, RoutePreference::Fastest, 6.0),
        step(
            OrderPayload::AssaultCharge {
                target_point: target,
            },
            StepCompletion::Immediate,
        ),
    ]
}

/// The point of the lane's last leg at `x`.
pub(super) fn on_last_leg(x: f64) -> Point {
    let (from, to) = (SUNKEN_LANE[2], SUNKEN_LANE[3]);
    Point {
        x,
        y: from.y + (to.y - from.y) * (x - from.x) / (to.x - from.x),
    }
}

fn cover_steps(y: f64) -> Vec<OrderStep> {
    let at = |x| Point { x, y };
    vec![
        advance(at(WOOD_EDGE_X_M), RoutePreference::Protected, 3.0),
        wait_for(FIRST_ESCOUADE, SIGNAL_STEP),
        advance(at(CREST_X_M), RoutePreference::Protected, 3.0),
        hold(StepCompletion::Immediate),
    ]
}

fn st_etienne_steps() -> Vec<OrderStep> {
    vec![
        wait_for(SECOND_ESCOUADE, SIGNAL_STEP),
        step(
            OrderPayload::SetFireDiscipline {
                discipline: FireDiscipline::AtWill,
            },
            StepCompletion::Immediate,
        ),
        step(
            OrderPayload::FireOnBeatenZone {
                center: NORTH_MG,
                radius: 5.0,
            },
            StepCompletion::Immediate,
        ),
    ]
}

/// Gives the French squads among `groups` their orders at *La Ferté*.
pub(super) fn give(groups: &mut [GroupDefinition]) {
    give_escouades(groups);
    for group in groups.iter_mut().filter(|g| g.id == ST_ETIENNE) {
        group.standing_plan = Some(plan(st_etienne_steps()));
    }
}

/// Gives the four French escouades among `groups` their orders: two flank, two cover them.
pub(super) fn give_escouades(groups: &mut [GroupDefinition]) {
    for group in groups {
        let steps = match group.id {
            FIRST_ESCOUADE => flank_steps(FIRST_SIGNAL_X_M, SUNKEN_LANE[3], NORTH_MG),
            SECOND_ESCOUADE => flank_steps(SECOND_SIGNAL_X_M, WALL_LINE, WALL),
            THIRD_ESCOUADE => cover_steps(146.5),
            FOURTH_ESCOUADE => cover_steps(180.5),
            _ => continue,
        };
        if matches!(group.id, FIRST_ESCOUADE | SECOND_ESCOUADE) {
            group.doctrine.formation = Some(Formation::Column);
        }
        group.standing_plan = Some(plan(steps));
    }
}

fn plan(steps: Vec<OrderStep>) -> OrderPlan {
    OrderPlan {
        steps,
        contingencies: vec![],
    }
}
