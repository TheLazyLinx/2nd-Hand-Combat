//! The French section's orders at *La Ferté Ridge* (`la_ferte1914`): turn the northern MG 08
//! through the sunken lane, under fire from the crest and the St-Étienne.
//!
//! The 1re and 2e escouades file down the lane in Column, unseen, and never stop in it: a squad
//! that halted there spread up the banks into view of the ridge and was shot down. The 3e and 4e
//! stay in the wood until word comes that the 1re is over the crest, then line the crest as the
//! 1re nears the lane's end. The St-Étienne opens on the gun the 1re will charge.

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
/// Seconds from the 1re escouade crossing the crest until the covering escouades leave the wood,
/// so that they open fire as it reaches the lane's end.
const COVER_DELAY_SECONDS: f64 = 60.0;
/// The St-Étienne opens this much later, as they come up beside it: alone, it is soon silenced.
const ST_ETIENNE_DELAY_SECONDS: f64 = COVER_DELAY_SECONDS + 45.0;
/// The 1re escouade's step that takes it over the crest; the others wait for word of it.
const OVER_THE_CREST_STEP: u32 = 1;

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

fn advance(destination: Point, route: RoutePreference, radius_m: f64) -> OrderStep {
    step(
        OrderPayload::MoveAdvance {
            destination,
            route: Some(route),
        },
        StepCompletion::OnArrival { radius_m },
    )
}

fn hold(advance_when: StepCompletion) -> OrderStep {
    step(OrderPayload::Hold { position: None }, advance_when)
}

/// Down the lane without a halt, out of it at `line`, and at `target` with the bayonet.
fn flank_steps(line: Point, target: Point) -> Vec<OrderStep> {
    vec![
        advance(SUNKEN_LANE[1], RoutePreference::Protected, 6.0),
        advance(SUNKEN_LANE[2], RoutePreference::Fastest, 6.0),
        advance(line, RoutePreference::Fastest, 6.0),
        step(
            OrderPayload::AssaultCharge {
                target_point: target,
            },
            StepCompletion::Immediate,
        ),
    ]
}

/// Holds until `delay_seconds` after word that the 1re escouade is over the crest.
fn wait_for_flank(delay_seconds: f64) -> [OrderStep; 2] {
    [
        hold(StepCompletion::OnGroupStepCompleted {
            group_id: FIRST_ESCOUADE,
            step_index: OVER_THE_CREST_STEP,
        }),
        hold(StepCompletion::AfterSeconds {
            seconds: delay_seconds,
        }),
    ]
}

fn cover_steps(y: f64) -> Vec<OrderStep> {
    let crest = Point { x: CREST_X_M, y };
    let mut steps = wait_for_flank(COVER_DELAY_SECONDS).to_vec();
    steps.push(advance(crest, RoutePreference::Protected, 3.0));
    steps.push(hold(StepCompletion::Immediate));
    steps
}

fn st_etienne_steps() -> Vec<OrderStep> {
    let mut steps = wait_for_flank(ST_ETIENNE_DELAY_SECONDS).to_vec();
    steps.push(step(
        OrderPayload::SetFireDiscipline {
            discipline: FireDiscipline::AtWill,
        },
        StepCompletion::Immediate,
    ));
    steps.push(step(
        OrderPayload::FireOnBeatenZone {
            center: NORTH_MG,
            radius: 5.0,
        },
        StepCompletion::Immediate,
    ));
    steps
}

/// Gives the French squads among `groups` their orders.
pub(super) fn give(groups: &mut [GroupDefinition]) {
    for group in groups {
        let steps = match group.id {
            FIRST_ESCOUADE => flank_steps(SUNKEN_LANE[3], NORTH_MG),
            SECOND_ESCOUADE => flank_steps(WALL_LINE, WALL),
            THIRD_ESCOUADE => cover_steps(146.5),
            FOURTH_ESCOUADE => cover_steps(180.5),
            ST_ETIENNE => st_etienne_steps(),
            _ => continue,
        };
        if matches!(group.id, FIRST_ESCOUADE | SECOND_ESCOUADE) {
            group.doctrine.formation = Some(Formation::Column);
        }
        group.standing_plan = Some(OrderPlan {
            steps,
            contingencies: vec![],
        });
    }
}
