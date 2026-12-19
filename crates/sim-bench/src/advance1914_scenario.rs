//! Scenario data for the advance fixture (`advance1914`): a French section advancing on a German
//! section lying in the open, and the French rifles that may cover the advance with fire on the
//! defenders' position.

use crate::advance1914::{
    Support, ADVANCE_AT_S, ATTACKERS, DEFENDERS, FIRST_ATTACKER, FIRST_DEFENDER, FIRST_SUPPORT,
    SUPPORTERS, SUPPORT_STOPS_AT_S,
};
use sim_core::*;

const MAP_CELLS: (u32, u32) = (384, 256);
/// The attackers start this far west of the defenders and advance `ADVANCE_M` toward them.
pub const START_RANGE_M: f64 = 250.0;
pub const ADVANCE_M: f64 = 100.0;
pub const DEFENDERS_X: f64 = 300.5;
pub const LINE_Y: f64 = 120.5;
/// Men in each line stand this far apart.
const SPACING_M: f64 = 2.0;
/// Both sections engage out to this range; the supporting rifles lie beyond it from the
/// defenders, so the defenders do not answer them.
const ENGAGEMENT_M: f64 = 280.0;
const SUPPORT_AT: Point = Point { x: 20.5, y: 240.5 };
/// Radius of the supporting rifles' beaten zone around the defenders' line.
const BEATEN_ZONE_M: f64 = 8.0;
/// Longer than any trial: a step that should last the whole trial.
const FOR_GOOD_S: f64 = 10_000.0;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

fn hold_for(seconds: f64) -> OrderStep {
    step(
        OrderPayload::Hold { position: None },
        StepCompletion::AfterSeconds { seconds },
    )
}

/// Fire doctrine; `hold` keeps a man where he is, otherwise his section's plan moves him.
fn doctrine(engagement: f64, tempo: FireTempo, hold: bool) -> DoctrineOverrides {
    DoctrineOverrides {
        mission: hold.then_some(Mission::Hold),
        engagement_distance: Some(engagement),
        fire_posture: Some(FirePosture::Prone),
        fire_tempo: Some(tempo),
        fire_at_suspected: Some(false),
        ..Default::default()
    }
}

/// Where man `k` of a line of `n` stands, the line running north-south through `(x, LINE_Y)`.
fn in_line(x: f64, k: u32, n: u32) -> Point {
    pt(
        x,
        LINE_Y + (f64::from(k) - f64::from(n - 1) / 2.0) * SPACING_M,
    )
}

pub fn defender_positions() -> Vec<Point> {
    (0..DEFENDERS)
        .map(|k| in_line(DEFENDERS_X, k, DEFENDERS))
        .collect()
}

pub fn attackers_start_x() -> f64 {
    DEFENDERS_X - START_RANGE_M
}

pub fn scenario(support: Support, seed: u32) -> Scenario {
    let start_x = attackers_start_x();
    let mut units = Vec::new();
    let mut groups = vec![
        GroupDefinition {
            id: 1,
            name: "attacking section".into(),
            faction: 0,
            leader: Some(FIRST_ATTACKER),
            standing_plan: Some(OrderPlan {
                steps: vec![
                    hold_for(ADVANCE_AT_S),
                    step(
                        OrderPayload::MoveAdvance {
                            destination: pt(start_x + ADVANCE_M, LINE_Y),
                            route: None,
                        },
                        StepCompletion::OnArrival { radius_m: 3.0 },
                    ),
                    hold_for(FOR_GOOD_S),
                ],
                contingencies: vec![],
            }),
            ..Default::default()
        },
        GroupDefinition {
            id: 2,
            name: "defending section".into(),
            faction: 1,
            leader: Some(FIRST_DEFENDER),
            ..Default::default()
        },
    ];
    for k in 0..ATTACKERS {
        units.push(UnitPlacement {
            id: FIRST_ATTACKER + k,
            faction: 0,
            definition_id: "fr-infantry-1914".into(),
            position: in_line(start_x, k, ATTACKERS),
            doctrine: doctrine(ENGAGEMENT_M, FireTempo::Aimed, false),
            group: Some(1),
            ..Default::default()
        });
    }
    for (k, position) in defender_positions().into_iter().enumerate() {
        units.push(UnitPlacement {
            id: FIRST_DEFENDER + k as u32,
            faction: 1,
            definition_id: "de-infantry-1914".into(),
            position,
            doctrine: doctrine(ENGAGEMENT_M, FireTempo::Aimed, true),
            group: Some(2),
            ..Default::default()
        });
    }
    if support != Support::Absent {
        let fire = step(
            OrderPayload::FireOnBeatenZone {
                center: pt(DEFENDERS_X, LINE_Y),
                radius: BEATEN_ZONE_M,
            },
            match support {
                Support::EndsEarly => StepCompletion::AfterSeconds {
                    seconds: SUPPORT_STOPS_AT_S,
                },
                _ => StepCompletion::AfterSeconds {
                    seconds: FOR_GOOD_S,
                },
            },
        );
        let cease = step(
            OrderPayload::SetFireDiscipline {
                discipline: FireDiscipline::HoldFire,
            },
            StepCompletion::Immediate,
        );
        groups.push(GroupDefinition {
            id: 3,
            name: "supporting rifles".into(),
            faction: 0,
            leader: Some(FIRST_SUPPORT),
            standing_plan: Some(OrderPlan {
                steps: vec![fire, cease, hold_for(FOR_GOOD_S)],
                contingencies: vec![],
            }),
            ..Default::default()
        });
        for k in 0..SUPPORTERS {
            units.push(UnitPlacement {
                id: FIRST_SUPPORT + k,
                faction: 0,
                definition_id: "fr-infantry-1914".into(),
                position: pt(SUPPORT_AT.x, SUPPORT_AT.y - SPACING_M * f64::from(k)),
                doctrine: doctrine(20.0, FireTempo::Rapid, true),
                group: Some(3),
                ..Default::default()
            });
        }
    }
    Scenario {
        map: ArenaMap::flat(MAP_CELLS.0, MAP_CELLS.1),
        seed,
        factions: default_factions(),
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    }
}
