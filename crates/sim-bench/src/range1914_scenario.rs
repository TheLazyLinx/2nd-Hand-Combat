//! Scenario data for the range fixture (`range1914`): the rifleman, his targets and their cover,
//! the comrade, and the enemy firers with their standing beaten-zone order.
//!
//! Engine limits shape it: a map is at most 384 × 256 cells, a standing plan holds at most four
//! steps, a holding soldier moves only within his reposition radius, and a walk ends within the
//! step's arrival radius of its goal. So a fleeting target shows himself once, stepping about
//! 3 m sideways out from behind his wall, and the firers fire for the whole trial.

use crate::range1914::{Case, Condition, Exposure, COMRADE, FIRST_FIRER, FIRST_TARGET, SHOOTER};
use sim_core::*;

pub const SHOOTER_AT: Point = Point { x: 20.5, y: 60.5 };
/// The largest map the engine accepts; the firers stand in its far corner, about 400 m off.
const MAP_CELLS: (u32, u32) = (384, 256);
const WALL_STANDOFF_CELLS: u32 = 2;
/// Bearing of the flanking fleeting target off the rifleman's line to the others.
const FLANK_DEGREES: f64 = 60.0;
/// Line targets stand this far apart, across the line of fire.
pub const LINE_SPACING_M: f64 = 2.0;
pub const LINE_TARGETS: u32 = 5;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn infantry(faction: u32) -> &'static str {
    if faction == 0 {
        "fr-infantry-1914"
    } else {
        "de-infantry-1914"
    }
}

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

fn holding(engagement: f64, posture: FirePosture) -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Hold),
        engagement_distance: Some(engagement),
        fire_posture: Some(posture),
        fire_tempo: Some(FireTempo::Aimed),
        tempo_latitude: Some(TempoLatitude::Strict),
        fire_at_suspected: Some(false),
        ..Default::default()
    }
}

fn unarmed() -> Option<UnitLoadout> {
    Some(UnitLoadout::Inline { entries: vec![] })
}

/// A wall one cell thick `WALL_STANDOFF_CELLS` in front of `at`: west of him, from `before` cells
/// under his row to `after` over it (`across` false), or south of him, from `before` cells west of
/// his column to `after` east of it (`across` true).
fn wall(at: Point, across: bool, before: u32, after: u32, height_m: f64) -> Obstacle {
    let (x, y) = (at.x as u32, at.y as u32);
    let span = before + 1 + after;
    if across {
        Obstacle {
            x: x - before,
            y: y - WALL_STANDOFF_CELLS,
            width: span,
            height: 1,
            height_metres: height_m,
        }
    } else {
        Obstacle {
            x: x - WALL_STANDOFF_CELLS,
            y: y - before,
            width: 1,
            height: span,
            height_metres: height_m,
        }
    }
}

/// The fleeting target's routine: 12 s hidden behind the wall, out into view, `seconds` there,
/// and back. A walk ends within 1.2 m of its goal, as soldiers stop short of an exact point.
fn fleeting_plan(hide: Point, show: Point, seconds: f64) -> OrderPlan {
    let hold = |seconds| {
        step(
            OrderPayload::Hold { position: None },
            StepCompletion::AfterSeconds { seconds },
        )
    };
    let walk = |destination| {
        step(
            OrderPayload::MoveAdvance {
                destination,
                route: None,
            },
            StepCompletion::OnArrival { radius_m: 1.2 },
        )
    };
    OrderPlan {
        steps: vec![hold(12.0), walk(show), hold(seconds), walk(hide)],
        contingencies: vec![],
    }
}

/// Where the targets stand: one, or a line of `LINE_TARGETS` across the line of fire; the
/// flanking fleeting target stands `FLANK_DEGREES` off the line.
pub fn target_positions(case: Case) -> Vec<Point> {
    let range = f64::from(case.range_m);
    match case.exposure {
        Exposure::Line => (0..LINE_TARGETS)
            .map(|k| {
                let offset = (f64::from(k) - f64::from(LINE_TARGETS - 1) / 2.0) * LINE_SPACING_M;
                pt(SHOOTER_AT.x + range, SHOOTER_AT.y + offset)
            })
            .collect(),
        Exposure::FleetingFlank { .. } => {
            let a = FLANK_DEGREES.to_radians();
            vec![pt(
                (SHOOTER_AT.x + range * a.cos()).floor() + 0.5,
                (SHOOTER_AT.y + range * a.sin()).floor() + 0.5,
            )]
        }
        _ => vec![pt(SHOOTER_AT.x + range, SHOOTER_AT.y)],
    }
}

pub fn scenario(case: Case, seed: u32) -> Scenario {
    let (own, enemy) = case.arm.factions();
    let range = f64::from(case.range_m);
    let mut map = ArenaMap::flat(MAP_CELLS.0, MAP_CELLS.1);
    let mut units = vec![UnitPlacement {
        id: SHOOTER,
        faction: own,
        definition_id: infantry(own).into(),
        position: SHOOTER_AT,
        doctrine: holding(range + 50.0, FirePosture::Prone),
        ..Default::default()
    }];
    let mut groups = Vec::new();
    let targets = target_positions(case);
    let at = targets[0];
    match case.exposure {
        Exposure::BehindWall => map.obstacles.push(wall(at, false, 2, 2, 1.2)),
        // The wall's end reaches 1.5 m past his hiding place; he steps out about 3 m.
        Exposure::Fleeting { .. } => map.obstacles.push(wall(at, false, 3, 1, 2.5)),
        // Seen from the south-west, so the wall runs east-west and he steps out east.
        Exposure::FleetingFlank { .. } => map.obstacles.push(wall(at, true, 4, 0, 2.5)),
        Exposure::Open | Exposure::Prone | Exposure::Line => {}
    }
    let posture = if case.exposure == Exposure::Prone {
        FirePosture::Prone
    } else {
        FirePosture::Standing
    };
    let fleeting = match case.exposure {
        Exposure::Fleeting { seconds } => Some((seconds, pt(at.x, at.y + 4.0))),
        Exposure::FleetingFlank { seconds } => Some((seconds, pt(at.x + 4.0, at.y))),
        _ => None,
    };
    for (k, &position) in targets.iter().enumerate() {
        units.push(UnitPlacement {
            id: FIRST_TARGET + k as u32,
            faction: enemy,
            definition_id: infantry(enemy).into(),
            position,
            doctrine: holding(2.0, posture),
            loadout: unarmed(),
            group: fleeting.map(|_| 1),
            ..Default::default()
        });
    }
    if let Some((seconds, show)) = fleeting {
        groups.push(GroupDefinition {
            id: 1,
            name: "target".into(),
            faction: enemy,
            leader: Some(FIRST_TARGET),
            standing_plan: Some(fleeting_plan(at, show, f64::from(seconds))),
            ..Default::default()
        });
    }
    let comrade_at = pt(SHOOTER_AT.x, SHOOTER_AT.y + 3.0);
    if case.condition == Condition::SustainedWithCasualty {
        units.push(UnitPlacement {
            id: COMRADE,
            faction: own,
            definition_id: infantry(own).into(),
            position: comrade_at,
            doctrine: holding(2.0, FirePosture::Prone),
            loadout: unarmed(),
            ..Default::default()
        });
    }
    let firers = case.condition.firers();
    if firers > 0 {
        let (center, radius, tempo) = match case.condition {
            Condition::Intermittent => (
                pt(SHOOTER_AT.x + 4.0, SHOOTER_AT.y),
                3.0,
                FireTempo::Deliberate,
            ),
            _ => (comrade_at, 2.0, FireTempo::Rapid),
        };
        groups.push(GroupDefinition {
            id: 2,
            name: "firers".into(),
            faction: enemy,
            leader: Some(FIRST_FIRER),
            standing_plan: Some(OrderPlan {
                steps: vec![step(
                    OrderPayload::FireOnBeatenZone { center, radius },
                    StepCompletion::Immediate,
                )],
                contingencies: vec![],
            }),
            ..Default::default()
        });
        for k in 0..firers {
            units.push(UnitPlacement {
                id: FIRST_FIRER + k,
                faction: enemy,
                definition_id: infantry(enemy).into(),
                position: pt(
                    f64::from(MAP_CELLS.0) - 13.5,
                    f64::from(MAP_CELLS.1) - 15.5 - 2.0 * f64::from(k),
                ),
                doctrine: DoctrineOverrides {
                    fire_tempo: Some(tempo),
                    ..holding(20.0, FirePosture::Prone)
                },
                group: Some(2),
                ..Default::default()
            });
        }
    }
    Scenario {
        map,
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
