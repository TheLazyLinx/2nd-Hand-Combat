//! Built-in *Château-Bois Counterattack, September 1914* preset (`chateau-bois-1914`): a
//! fictional 384 × 256 m estate fight testing pre-authored command plans.
//!
//! A German Halbzug holds a walled château (north) and its home farm (south), with an emplaced
//! MG 08 at the edge of the park wood between them. A French section counterattacks from the west under fog
//! of war: each escouade carries a standing plan (march, deploy, charge from behind a fold, or a
//! fire base on it) with Plan B / Plan C contingencies for pinning, casualties, a captured
//! objective, or low ammunition.

use super::{
    mg_teams1914::{emplaced, mg_team},
    scenarios::{block, command, deployed_line, paint, H, W},
    FULL_OBSTACLE_HEIGHT, LOW_OBSTACLE_HEIGHT,
};
use crate::types::*;

const CHATEAU: u32 = 1;
const FARM: u32 = 2;
const CHATEAU_AT: Point = Point { x: 306.0, y: 70.0 };
const FARM_AT: Point = Point { x: 306.0, y: 188.0 };
/// The walls the Germans hold in front of the château and the farm, where the fire base aims.
const CHATEAU_WALL: Point = Point { x: 287.0, y: 62.0 };
const FARM_WALL: Point = Point { x: 287.0, y: 188.0 };
/// The top of the fold, the first ground that sees the estate.
const FOLD_CREST_X_M: f64 = 186.5;
/// The two support escouades' groups (the 2e and the 4e).
const NORTH_BASE: u32 = 3;
const SOUTH_BASE: u32 = 5;
/// Just short of it, still in dead ground: where the assault escouades start their charge.
const CHARGE_FROM_X_M: f64 = 182.0;
/// The support plan's step that ends on the crest; the assault waits for word of it.
const BASE_ON_CREST_STEP: u32 = 2;

fn chateau_bois_map() -> ArenaMap {
    let mut m = ArenaMap::flat(W, H);

    // French assembly wood and the estate park wood (Bois) between château and farm.
    paint(&mut m, 0, 40, 64, 216, Surface::Woodland);
    // A low fold (+3 m, grade 0.19) screening the French deployment line behind the hedgerow.
    super::encounter1914::grade_columns(&mut m, 172, 204, 16, 3.0, 0, H);
    paint(&mut m, 264, 104, 312, 152, Surface::Woodland);
    paint(&mut m, 256, 96, 320, 104, Surface::Brush);
    paint(&mut m, 256, 152, 320, 160, Surface::Brush);
    // Avenue from the west and the estate drive linking château and farm.
    paint(&mut m, 0, 126, 264, 130, Surface::Road);
    paint(&mut m, 320, 64, 324, 192, Surface::Road);
    // Hedgerows across the approach with gaps for each escouade's axis.
    for (y0, y1) in [(40, 100), (156, 216)] {
        paint(&mut m, 168, y0, 170, y1, Surface::Brush);
    }

    // Château: main house and park wall (low) with a west gate.
    block(&mut m, 300, 52, 18, 12, FULL_OBSTACLE_HEIGHT);
    block(&mut m, 284, 40, 1, 18, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 284, 66, 1, 18, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 285, 40, 43, 1, LOW_OBSTACLE_HEIGHT);
    // Home farm: barn, house, and yard wall (low) open to the west.
    block(&mut m, 300, 196, 16, 10, FULL_OBSTACLE_HEIGHT);
    block(&mut m, 328, 180, 10, 8, FULL_OBSTACLE_HEIGHT);
    block(&mut m, 284, 172, 1, 12, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 284, 192, 1, 20, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 284, 212, 44, 1, LOW_OBSTACLE_HEIGHT);

    m.patrol = vec![
        Point { x: 44.5, y: 128.5 },
        Point { x: 200.5, y: 128.5 },
        Point { x: 300.5, y: 128.5 },
    ];
    m
}

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

fn advance(x: f64, y: f64, radius_m: f64) -> OrderStep {
    step(
        OrderPayload::MoveAdvance {
            destination: Point { x, y },
            route: Some(RoutePreference::Protected),
        },
        StepCompletion::OnArrival { radius_m },
    )
}

/// An assault escouade's plan: march to the hedgerow, deploy into Skirmish Line and wait there for
/// word that `base` is on the crest and firing, come up behind the crest, and charge its objective
/// from there. (Advancing over the open slope beyond at a walk, the escouades were stopped on the
/// crest at their first losses and never crossed it.) Plan B suppresses the objective when pinned,
/// then charges again; Plan C falls back to the hedgerow after heavy losses.
fn assault_plan(hedge_y: f64, objective: Point, base: u32) -> OrderPlan {
    let charge = step(
        OrderPayload::AssaultCharge {
            target_point: objective,
        },
        StepCompletion::Immediate,
    );
    OrderPlan {
        steps: vec![
            advance(160.5, hedge_y, 8.0),
            step(
                OrderPayload::SetFormation {
                    formation: Formation::SkirmishLine,
                },
                StepCompletion::OnGroupStepCompleted {
                    group_id: base,
                    step_index: BASE_ON_CREST_STEP,
                },
            ),
            advance(CHARGE_FROM_X_M, objective.y, 8.0),
            charge,
        ],
        contingencies: vec![
            ContingencyBranch {
                label: "Plan B (Pinned: suppress, then charge)".into(),
                trigger: ContingencyTrigger::PinnedForSeconds { seconds: 20.0 },
                steps: vec![
                    step(
                        OrderPayload::FireOnBeatenZone {
                            center: objective,
                            radius: 10.0,
                        },
                        StepCompletion::AfterSeconds { seconds: 30.0 },
                    ),
                    charge,
                ],
            },
            ContingencyBranch {
                label: "Plan C (Losses: fall back)".into(),
                trigger: ContingencyTrigger::CasualtiesExceedPercent { percent: 40.0 },
                steps: vec![step(
                    OrderPayload::FallBackRally {
                        destination: Point {
                            x: 150.5,
                            y: hedge_y,
                        },
                    },
                    StepCompletion::Immediate,
                )],
            },
        ],
    }
}

/// A support escouade's plan: form Line at `base_y` in the dead ground behind the fold, step up to
/// its crest, and fire at will (ADR 0032 §4) on the wall the assault beside it will charge. Plan B
/// reinforces the farm once the château falls; Plan C holds when low on ammunition.
fn support_plan(base_y: f64, wall: Point) -> OrderPlan {
    OrderPlan {
        steps: vec![
            advance(172.0, base_y, 8.0),
            step(
                OrderPayload::SetFormation {
                    formation: Formation::Line,
                },
                StepCompletion::OnFormationReady,
            ),
            advance(FOLD_CREST_X_M, base_y, 5.0),
            step(
                OrderPayload::FireOnBeatenZone {
                    center: wall,
                    radius: 12.0,
                },
                StepCompletion::OnObjectiveCaptured {
                    objective_id: CHATEAU,
                },
            ),
        ],
        contingencies: vec![
            ContingencyBranch {
                label: "Plan B (Château taken: to the farm)".into(),
                trigger: ContingencyTrigger::ObjectiveCaptured {
                    objective_id: CHATEAU,
                },
                steps: vec![advance(262.5, FARM_AT.y, 8.0)],
            },
            ContingencyBranch {
                label: "Plan C (Low ammunition: hold)".into(),
                trigger: ContingencyTrigger::AmmoBelowPercent { percent: 25.0 },
                steps: vec![step(
                    OrderPayload::Hold { position: None },
                    StepCompletion::Immediate,
                )],
            },
        ],
    }
}

pub(crate) fn chateau_bois_1914() -> ScenarioPreset {
    let map = chateau_bois_map();
    let factions = vec![
        FactionDefinition {
            id: 0,
            name: "Republic of France".into(),
            color: 0x3b5ba5,
            patrol_direction: PatrolDirection::Forward,
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Patrol),
                engagement_distance: Some(220.0),
                charge_distance: Some(40.0),
                fire_while_moving: Some(false),
                fallback_hp: Some(0.0),
                out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
                max_shooters_per_target: Some(3),
                bayonet: Some(BayonetPolicy::OnCharge),
                formation: Some(Formation::Column),
                ..DoctrineOverrides::default()
            },
        },
        FactionDefinition {
            id: 1,
            name: "German Empire".into(),
            color: 0x6b6f5a,
            patrol_direction: PatrolDirection::Reverse,
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                engagement_distance: Some(300.0),
                fallback_hp: Some(0.0),
                out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
                max_shooters_per_target: Some(3),
                fire_at_suspected: Some(true),
                ..DoctrineOverrides::default()
            },
        },
    ];

    // France: a full section at paper strength: lieutenant + 4 escouades of 15 in the
    // assembly wood. The 1re and 3e escouades assault the château and the farm; the 2e and 4e
    // form the fire base on the avenue, north and south of the road.
    let fr_files: Vec<Vec<Point>> = [70.5, 108.5, 186.5, 148.5]
        .iter()
        .map(|&y| deployed_line(24.5, 30.5, y, 14, 2.5))
        .collect();
    let (mut groups, mut units) = command(
        0,
        1,
        1,
        "2e section, 5e compagnie",
        ("fr-officer-1914", Point { x: 18.5, y: 128.5 }, None),
        &["1re escouade", "2e escouade", "3e escouade", "4e escouade"],
        "fr-infantry-1914",
        &fr_files,
    );
    // At the wood's western edge, looking down the avenue: 30 m further back the trees stopped
    // half its rounds (#180).
    let mg_at = Point { x: 265.5, y: 128.5 };
    for g in groups.iter_mut() {
        g.standing_plan = match g.id {
            2 => Some(assault_plan(80.5, CHATEAU_AT, NORTH_BASE)),
            NORTH_BASE => Some(support_plan(110.5, CHATEAU_WALL)),
            4 => Some(assault_plan(176.5, FARM_AT, SOUTH_BASE)),
            SOUTH_BASE => Some(support_plan(146.5, FARM_WALL)),
            _ => None,
        };
    }

    // Germany: a Halbzug at paper strength: Zugführer + 4 Gruppen of 9 (château, farm, and
    // two in the park wood behind the MG 08, to either side of its line) and an MG 08 team.
    let de_files = vec![
        deployed_line(292.5, 287.5, 62.5, 8, 2.5),
        deployed_line(292.5, 287.5, 188.5, 8, 2.5),
        deployed_line(304.5, 300.5, 116.5, 8, 2.0),
        deployed_line(304.5, 300.5, 140.5, 8, 2.0),
    ];
    let (de_groups, de_units) = command(
        1,
        100,
        200,
        "1. Halbzug, 1. Zug, 3. Kompanie",
        ("de-officer-1914", Point { x: 340.5, y: 128.5 }, None),
        &[
            "Schloss-Gruppe",
            "Hof-Gruppe",
            "Park-Reserve",
            "Park-Gruppe",
        ],
        "de-infantry-1914",
        &de_files,
    );
    groups.extend(de_groups);
    units.extend(de_units);
    let (mg_group, mg_units) = mg_team(
        1,
        105,
        100,
        240,
        "MG-Trupp Park",
        &super::ww1::DE_MG_TEAM,
        mg_at,
        1.5,
    );
    groups.push(mg_group);
    units.extend(mg_units);

    let estate = |id: u32, name: &str, center: Point| ObjectiveZoneDefinition {
        id,
        name: name.into(),
        shape: ObjectiveZoneShape::Circle {
            center,
            radius: 20.0,
        },
        hold_seconds: 30.0,
        initial_owner: Some(1),
    };

    ScenarioPreset {
        id: "chateau-bois-1914".into(),
        name: "Château-Bois Counterattack, September 1914".into(),
        description: "A French section counterattacks a German Halbzug holding a walled château \
                      and its home farm, with an MG 08 at the edge of the park wood between them. Each \
                      escouade follows a pre-authored plan (march, deploy, charge from the fold, or a \
                      fire base) with Plan B and Plan C contingencies, under fog of war. Fictional; \
                      playable in Skirmish or Officer Mode."
            .into(),
        scenario: Scenario {
            map,
            seed: 1914,
            factions,
            groups,
            loadouts: vec![],
            units,
            objective_zones: vec![
                estate(CHATEAU, "Château", CHATEAU_AT),
                estate(FARM, "Home Farm", FARM_AT),
            ],
            emplaced_weapons: vec![emplaced(
                1,
                "mg-08",
                mg_at,
                std::f64::consts::PI,
                1,
                105,
                1500,
            )],
            officer_mode: None,
            time_limit: Some(1800.0),
        },
    }
}
