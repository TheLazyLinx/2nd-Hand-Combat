//! Built-in 1914 Encounter Battle preset (*Vaux-sur-Semois, 22 August 1914*, Sprint E Phase 26):
//! a fictional 384 × 256 m August 1914 meeting engagement inspired by Ardennes vanguard clashes.
//!
//! French and German columns advance from opposite sides of twin low hill crests in fog of war,
//! converging on a neutral stone bridge and crossroads objective (`hold_seconds: 30`), testing
//! recon under fog, `Column -> SkirmishLine` deployment inertia, beaten-zone suppression,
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

/// Two-file march column along the road, starting with the section leader at the leading edge
/// (`head_x`) and extending backward by `dir_x` (`-1.0` for eastward march, `+1.0` for westward).
fn road_column(head_x: f64, dir_x: f64, pairs: u32) -> Vec<Point> {
    let mut pts = Vec::with_capacity((pairs * 2) as usize);
    for rank in 0..pairs {
        let x = head_x + dir_x * (rank as f64 * 2.0);
        pts.push(Point { x, y: 127.25 });
        pts.push(Point { x, y: 129.25 });
    }
    pts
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

    // France: lieutenant + 3 escouades of 10 marching east in road columns.
    let fr_cols = vec![
        road_column(92.5, -1.0, 5),
        road_column(64.5, -1.0, 5),
        road_column(46.5, -1.0, 5),
    ];
    let (mut groups, mut units) = command(
        0,
        1,
        1,
        "Avant-garde, 1re section",
        ("fr-officer-1914", Point { x: 68.5, y: 128.5 }, None),
        &["1re escouade", "2e escouade", "3e escouade"],
        "fr-infantry-1914",
        &fr_cols,
    );
    // Rear support escouade prepares synchronized volleys once deployed.
    if let Some(rear) = groups.iter_mut().find(|g| g.id == 4) {
        rear.doctrine.fire_discipline = Some(FireDiscipline::Volley);
    }
    if let Some(lt) = units.iter_mut().find(|u| u.id == 1) {
        lt.doctrine.engagement_distance = Some(25.0);
    }

    // Germany: officer + 3 Gruppen of 10 marching west in road columns.
    let de_cols = vec![
        road_column(291.5, 1.0, 5),
        road_column(319.5, 1.0, 5),
        road_column(337.5, 1.0, 5),
    ];
    let (mut de_groups, mut de_units) = command(
        1,
        100,
        200,
        "Vorhut, 1. Zug",
        ("de-officer-1914", Point { x: 315.5, y: 128.5 }, None),
        &["1. Gruppe", "2. Gruppe", "3. Gruppe"],
        "de-infantry-1914",
        &de_cols,
    );
    if let Some(rear) = de_groups.iter_mut().find(|g| g.id == 103) {
        rear.doctrine.fire_discipline = Some(FireDiscipline::Volley);
    }
    if let Some(lt) = de_units.iter_mut().find(|u| u.id == 200) {
        lt.doctrine.engagement_distance = Some(50.0);
    }

    groups.extend(de_groups);
    units.extend(de_units);

    ScenarioPreset {
        id: "encounter-1914".into(),
        name: "Vaux-sur-Semois, 22 August 1914 (Encounter)".into(),
        description: "French and German vanguards march in road columns from opposite sides of \
                      twin hill crests into fog of war, deploying under inertia to seize and hold \
                      the Vaux crossroads stone bridge. Fictional; playable in Skirmish or Officer \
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
