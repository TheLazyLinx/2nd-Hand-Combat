//! Built-in 1914 Encounter Battle preset (*Vaux-sur-Semois, 22 August 1914*):
//! a fictional 384 × 256 m August 1914 meeting engagement inspired by Ardennes vanguard clashes.
//!
//! French and German columns advance from opposite sides of twin low hill crests in fog of war,
//! each under orders to take a neutral stone bridge and crossroads objective (`hold_seconds: 30`),
//! testing recon under fog, `Column -> SkirmishLine` deployment inertia, beaten-zone suppression,
//! territorial capture, and Officer Mode command.

use super::{
    scenarios::{block, command, paint, H, W},
    FULL_OBSTACLE_HEIGHT, LOW_OBSTACLE_HEIGHT,
};
use crate::types::*;

/// Raises or lowers vertical strips of vertices across `x0..=x1` with smooth `taper`-column
/// ramps on both sides (so all slopes stay comfortably below the 0.60 passability limit).
pub(super) fn grade_columns(
    m: &mut ArenaMap,
    x0: u32,
    x1: u32,
    taper: u32,
    height: f64,
    y0: u32,
    y1: u32,
) {
    for vy in y0..=y1.min(H) {
        let y_from_end = (vy - y0).min(y1.min(H) - vy) as f64;
        let y_scale = (y_from_end / taper as f64).min(1.0);
        for vx in x0..=x1.min(W) {
            let x_from_end = (vx - x0).min(x1.min(W) - vx) as f64;
            let x_scale = (x_from_end / taper as f64).min(1.0);
            let idx = (vy * (W + 1) + vx) as usize;
            m.elevations[idx] += height * x_scale * y_scale;
        }
    }
}

fn encounter_map() -> ArenaMap {
    let mut m = ArenaMap::flat(W, H);

    // Twin rolling hill crests (+2.2 m, grade <= 0.16) screen both columns at tick 0 so neither
    // side sees the other until cresting into the crossroads valley.
    grade_columns(&mut m, 116, 160, 14, 2.2, 24, 232);
    grade_columns(&mut m, 224, 268, 14, 2.2, 24, 232);

    // Shallow north-south creek depression on either side of the bridge (-1.0 m, grade <= 0.25).
    grade_columns(&mut m, 184, 200, 4, -1.0, 0, 120);
    grade_columns(&mut m, 184, 200, 4, -1.0, 136, H);
    paint(&mut m, 189, 0, 195, 123, Surface::Mud);
    paint(&mut m, 189, 133, 195, H, Surface::Mud);

    // Flanking woodlands and brush fringes framing the valley floor.
    paint(&mut m, 80, 0, 304, 72, Surface::Woodland);
    paint(&mut m, 80, 72, 304, 80, Surface::Brush);
    paint(&mut m, 80, 184, 304, H, Surface::Woodland);
    paint(&mut m, 80, 176, 304, 184, Surface::Brush);

    // Staggered field hedgerows with wide gaps on the east and west approaches.
    for x0 in [108, 274] {
        for (y0, y1) in [(84, 118), (138, 172)] {
            paint(&mut m, x0, y0, x0 + 2, y1, Surface::Brush);
        }
    }

    // Main east-west macadam road and north-south crossroad meeting at the stone bridge (192, 128).
    paint(&mut m, 0, 126, W, 130, Surface::Road);
    paint(&mut m, 190, 40, 194, 216, Surface::Road);

    // Low stone bridge parapets flanking the 8 m bridge roadway without blocking column movement.
    block(&mut m, 186, 123, 12, 1, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 186, 132, 12, 1, LOW_OBSTACLE_HEIGHT);

    // Roadside toll-houses and short stone garden walls near the crossroads.
    block(&mut m, 170, 108, 8, 8, FULL_OBSTACLE_HEIGHT);
    block(&mut m, 206, 140, 8, 8, FULL_OBSTACLE_HEIGHT);
    block(&mut m, 174, 140, 1, 16, LOW_OBSTACLE_HEIGHT);
    block(&mut m, 209, 100, 1, 16, LOW_OBSTACLE_HEIGHT);

    m.patrol = vec![
        Point { x: 48.5, y: 128.5 },
        Point { x: 192.5, y: 128.5 },
        Point { x: 336.5, y: 128.5 },
    ];
    m
}

/// Two-file march column of `men` along the road, starting with the squad leader at the leading
/// edge (`head_x`) and extending backward by `dir_x` (`-1.0` for eastward march, `+1.0` for
/// westward), ranks 2 m apart.
fn road_column(head_x: f64, dir_x: f64, men: u32) -> Vec<Point> {
    (0..men)
        .map(|k| Point {
            x: head_x + dir_x * f64::from(k / 2) * 2.0,
            y: if k % 2 == 0 { 127.25 } else { 129.25 },
        })
        .collect()
}

fn vanguard_doctrine() -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Patrol),
        engagement_distance: Some(220.0),
        charge_distance: Some(60.0),
        fire_while_moving: Some(false),
        route_preference: Some(RoutePreference::Fastest),
        fallback_hp: Some(0.0),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        max_shooters_per_target: Some(3),
        bayonet: Some(BayonetPolicy::OnCharge),
        formation: Some(Formation::Column),
        formation_over_cover: Some(false),
        fire_discipline: Some(FireDiscipline::AtWill),
        initiative: Some(Initiative::Low),
        deployment_inertia: Some(1.0),
        ..DoctrineOverrides::default()
    }
}

/// The bridge, and distances from it at which both sides' plans happen. They are the same for both,
/// so neither side has the better orders.
const BRIDGE: Point = Point { x: 192.5, y: 128.5 };
/// Where columns shake out: on the reverse slope, out of each other's sight.
const DEPLOY_M: f64 = 76.0;
/// The top of each side's own crest, where the following squads cover the leading ones.
const COVER_M: f64 = 60.0;
/// Where the leading squads fix bayonets and charge the bridge.
const CHARGE_M: f64 = 34.0;
/// The near end of the bridge, for the squads that follow.
const NEAR_BANK_M: f64 = 6.0;
/// How long the following squads take to line the crest and fire before they go down too.
const COVER_SECONDS: f64 = 90.0;

/// Gives `squads`, in march order, their side's orders. The leading half, the larger one of an odd
/// number, shakes out astride the road and goes straight for the bridge; the following half shakes
/// out wider, covers it from the crest, then goes down to the bridge as well. `toward_home` is
/// `-1.0` for the French (west).
fn vanguard_plans(squads: &mut [GroupDefinition], toward_home: f64) {
    let leading = squads.len().div_ceil(2);
    for (k, squad) in squads.iter_mut().enumerate() {
        let (leads, place) = (k < leading, k % leading);
        // Alternately north and south of the road, later pairs filling in beside the first.
        let side = if place % 2 == 0 { -1.0 } else { 1.0 };
        let pair = f64::from((place / 2) as u32);
        let off_road = if leads {
            7.0 + 6.0 * pair
        } else {
            38.0 - 13.0 * pair
        };
        let advance = |from_bridge: f64, off_road: f64, advance_when| OrderStep {
            payload: OrderPayload::MoveAdvance {
                destination: Point {
                    x: BRIDGE.x + toward_home * from_bridge,
                    y: BRIDGE.y + side * off_road,
                },
                route: Some(RoutePreference::Fastest),
            },
            advance_when,
        };
        let there = StepCompletion::OnArrival { radius_m: 8.0 };
        let mut steps = vec![
            advance(DEPLOY_M, off_road, there),
            OrderStep {
                payload: OrderPayload::SetFormation {
                    formation: Formation::SkirmishLine,
                },
                advance_when: StepCompletion::OnFormationReady,
            },
        ];
        if leads {
            steps.push(advance(CHARGE_M, off_road, there));
            steps.push(OrderStep {
                payload: OrderPayload::AssaultCharge {
                    target_point: Point {
                        x: BRIDGE.x,
                        y: BRIDGE.y + side * 4.0,
                    },
                },
                advance_when: StepCompletion::Immediate,
            });
        } else {
            let covered = StepCompletion::AfterSeconds {
                seconds: COVER_SECONDS,
            };
            steps.push(advance(COVER_M, off_road, covered));
            steps.push(advance(NEAR_BANK_M, 7.0, there));
        }
        squad.standing_plan = Some(OrderPlan {
            steps,
            contingencies: vec![],
        });
    }
}

pub(crate) fn encounter_1914() -> ScenarioPreset {
    let map = encounter_map();
    let factions = vec![
        FactionDefinition {
            id: 0,
            name: "Republic of France".into(),
            color: 0x3b5ba5,
            patrol_direction: PatrolDirection::Forward,
            doctrine: vanguard_doctrine(),
        },
        FactionDefinition {
            id: 1,
            name: "German Empire".into(),
            color: 0x6b6f5a,
            patrol_direction: PatrolDirection::Reverse,
            doctrine: vanguard_doctrine(),
        },
    ];

    // France: a full section at paper strength: lieutenant + 4 escouades of 15 marching east
    // in road columns, each 14 m long, the lieutenant behind the leading escouade.
    let fr_cols: Vec<Vec<Point>> = [100.5, 80.5, 62.5, 44.5]
        .iter()
        .map(|&head| road_column(head, -1.0, 15))
        .collect();
    let (mut groups, mut units) = command(
        0,
        1,
        1,
        "Avant-garde, 1re section",
        ("fr-officer-1914", Point { x: 83.5, y: 128.5 }, None),
        &["1re escouade", "2e escouade", "3e escouade", "4e escouade"],
        "fr-infantry-1914",
        &fr_cols,
    );
    vanguard_plans(&mut groups[1..], -1.0);
    // Every escouade, the rear support one included, gives controlled aimed fire at will once
    // deployed (`vanguard_doctrine`; no synchronized volleys, ADR 0032 §4).
    if let Some(lt) = units.iter_mut().find(|u| u.id == 1) {
        lt.doctrine.engagement_distance = Some(25.0);
    }

    // Germany: a Zug one Gruppe short, 64 men against the French 61, for an even battle (a full Zug
    // won 38 of 40): officer + 7 Gruppen of 9 marching west in road columns, each 8 m long, the
    // officer behind the leading Gruppe. Its head starts as far from the bridge as the French head
    // (91.5 m).
    let de_cols: Vec<Vec<Point>> = [283.5, 296.5, 307.5, 318.5, 329.5, 340.5, 351.5]
        .iter()
        .map(|&head| road_column(head, 1.0, 9))
        .collect();
    let (mut de_groups, mut de_units) = command(
        1,
        100,
        200,
        "Vorhut, 1. Zug",
        ("de-officer-1914", Point { x: 293.5, y: 128.5 }, None),
        &[
            "1. Gruppe",
            "2. Gruppe",
            "3. Gruppe",
            "4. Gruppe",
            "5. Gruppe",
            "6. Gruppe",
            "7. Gruppe",
        ],
        "de-infantry-1914",
        &de_cols,
    );
    vanguard_plans(&mut de_groups[1..], 1.0);
    if let Some(lt) = de_units.iter_mut().find(|u| u.id == 200) {
        lt.doctrine.engagement_distance = Some(25.0);
    }

    groups.extend(de_groups);
    units.extend(de_units);

    ScenarioPreset {
        id: "encounter-1914".into(),
        name: "Vaux-sur-Semois, 22 August 1914 (Encounter)".into(),
        description: "French and German vanguards march in road columns from opposite sides of \
                      twin hill crests into fog of war. On each side the leading squads shake out \
                      and charge for the Vaux crossroads stone bridge while the rest cover \
                      them from the crest, then follow. Fictional; playable in Skirmish or Officer \
                      Mode."
            .into(),
        scenario: Scenario {
            map,
            seed: 1914,
            factions,
            groups,
            loadouts: vec![],
            units,
            objective_zones: vec![ObjectiveZoneDefinition {
                id: 1,
                name: "Vaux Bridge & Crossroads".into(),
                shape: ObjectiveZoneShape::Circle {
                    center: Point { x: 192.0, y: 128.0 },
                    radius: 18.0,
                },
                hold_seconds: 30.0,
                initial_owner: None,
            }],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(1800.0),
        },
    }
}
