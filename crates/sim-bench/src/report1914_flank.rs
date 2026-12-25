//! The *La Ferté* sunken-lane flank for the report variants (`report1914`): the 1re escouade
//! turns the guns through the lane's dead ground while the other escouades hold the crest,
//! written as an ordinary standing plan (scenario data only).
//!
//! In the 3:1 version every copied escouade follows the same plan, and they charge together.
//! Arrival is judged on the squad leader, and each copy starts farther back, so without this the
//! leading escouade charged alone while the others were still in the lane. Every escouade but the
//! last holds on the assault line until word arrives (`StepCompletion::OnGroupStepCompleted`,
//! ADR 0024 §2a) that the last one has reached it; the plan keeps its four steps, the most a
//! section commander can queue. The St-Étienne gives covering fire (owner decision): it stays silent until word comes that the leading escouade is halfway down the
//! lane, then puts its beaten zone on the gun the flank will charge instead of the German wall.
//! The friendly-safety rules lift that fire as the charge closes in. (Covering fire from the
//! crest escouades was tried first: from the assembly wood the trees stop their rounds, and on
//! the forward crest the MG 08s cut them down before they fire.)

use crate::report1914_variants::{reinforce_three_to_one, LA_FERTE_ASSAULT_LINE};
use sim_core::*;

/// The flanking escouade.
const FLANK: u32 = 2;
/// The northern MG 08 the flank charges.
const CHARGE_TARGET: Point = Point { x: 300.5, y: 96.5 };
/// The escouades that hold the crest.
const CREST: std::ops::RangeInclusive<u32> = 3..=5;
/// The St-Étienne section's group.
const ST_ETIENNE: u32 = 6;
/// Plan step index of the move halfway down the lane, on whose word the St-Étienne opens fire.
const MID_LANE_STEP: u32 = 1;
/// Seconds from that word until the St-Étienne opens fire for a single escouade: alone, it is soon
/// silenced.
const ST_ETIENNE_DELAY_S: f64 = 91.0;
/// Radius of the St-Étienne's beaten zone on the gun.
const COVER_RADIUS_M: f64 = 5.0;
/// Plan step index of the move onto the assault line.
const ASSAULT_LINE_STEP: usize = 2;

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

/// The 1re escouade (group 2) turns the guns through the sunken lane while the other escouades
/// hold where they are. Their authored orders, which send the 2e escouade down the lane as well,
/// are taken away. The St-Étienne opens fire `ST_ETIENNE_DELAY_S` after word that the 1re escouade
/// is over the crest.
pub fn apply(s: &mut Scenario) {
    for g in s.groups.iter_mut().filter(|g| CREST.contains(&g.id)) {
        g.doctrine.mission = Some(Mission::Hold);
        g.doctrine.formation = None;
        g.standing_plan = None;
    }
    let st = s.groups.iter_mut().find(|g| g.id == ST_ETIENNE).unwrap();
    st.standing_plan = Some(st_etienne_cover());
    // One step per straight leg of the lane (`SUNKEN_LANE` in `la_ferte1914.rs`), ending on the
    // assault line at the lane's eastern end.
    let leg = |x: f64, y: f64, route| {
        step(
            OrderPayload::MoveAdvance {
                destination: Point { x, y },
                route: Some(route),
            },
            StepCompletion::OnArrival { radius_m: 6.0 },
        )
    };
    let g = s.groups.iter_mut().find(|g| g.id == FLANK).unwrap();
    g.standing_plan = Some(OrderPlan {
        steps: vec![
            leg(84.0, 10.0, RoutePreference::Protected),
            leg(136.0, 6.0, RoutePreference::Fastest),
            leg(
                LA_FERTE_ASSAULT_LINE.x,
                LA_FERTE_ASSAULT_LINE.y,
                RoutePreference::Fastest,
            ),
            step(
                OrderPayload::AssaultCharge {
                    target_point: CHARGE_TARGET,
                },
                StepCompletion::Immediate,
            ),
        ],
        contingencies: vec![],
    });
}

/// The flank at 3:1: every reinforcement copies the 1re escouade and its plan, the escouades
/// charge together once the last one (the farthest back) has reached the assault line, and the
/// St-Étienne covers them with a beaten zone on the gun.
pub fn apply_three_to_one(s: &mut Scenario) {
    apply(s);
    let first_copy = s.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
    reinforce_three_to_one(s, &[FLANK]);
    let last = s.groups.iter().map(|g| g.id).max().unwrap();
    assert!(last >= first_copy, "the 3:1 flank has copied escouades");
    for g in s
        .groups
        .iter_mut()
        .filter(|g| g.id != last && (g.id == FLANK || g.id >= first_copy))
    {
        let plan = g.standing_plan.as_mut().expect("the flank plan is copied");
        plan.steps[ASSAULT_LINE_STEP].advance_when = StepCompletion::OnGroupStepCompleted {
            group_id: last,
            step_index: ASSAULT_LINE_STEP as u32,
        };
    }
    // Word of the leading escouade is enough here: the wait of `apply` goes.
    st_etienne_plan(s).steps.remove(1);
}

fn st_etienne_plan(s: &mut Scenario) -> &mut OrderPlan {
    let st = s.groups.iter_mut().find(|g| g.id == ST_ETIENNE).unwrap();
    st.standing_plan.as_mut().expect("the flank gives it one")
}

/// Holds until word that the leading escouade is in mid-lane, waits, then covers its charge.
fn st_etienne_cover() -> OrderPlan {
    let hold = OrderPayload::Hold { position: None };
    OrderPlan {
        steps: vec![
            step(
                hold,
                StepCompletion::OnGroupStepCompleted {
                    group_id: FLANK,
                    step_index: MID_LANE_STEP,
                },
            ),
            step(
                hold,
                StepCompletion::AfterSeconds {
                    seconds: ST_ETIENNE_DELAY_S,
                },
            ),
            step(
                OrderPayload::SetFireDiscipline {
                    discipline: FireDiscipline::AtWill,
                },
                StepCompletion::Immediate,
            ),
            step(
                OrderPayload::FireOnBeatenZone {
                    center: CHARGE_TARGET,
                    radius: COVER_RADIUS_M,
                },
                StepCompletion::Immediate,
            ),
        ],
        contingencies: vec![],
    }
}
