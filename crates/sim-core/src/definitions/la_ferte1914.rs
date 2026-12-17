//! Built-in *La Ferté Ridge, September 1914* preset (`la-ferte-1914`, Sprint F Phase 32): a
//! fictional 384 × 256 m Marne-period assault on a terraced ridge.
//!
//! Two German MG 08 teams on the upper terrace cross their beaten zones over the open wheat slope,
//! with a Halbzug of riflemen on the terrace walls. A French section of four escouades
//! advances in Skirmish Line from a wood hidden behind the western crest, supported by a
//! St-Étienne Mle 1907 section on a knoll atop that crest. A sunken lane on the northern flank
//! offers dead ground for turning the guns. Tests grazing lanes, jam friction, flanking capture
//! of emplaced guns, and wound stabilization.

use super::{
    encounter1914::grade_columns,
    mg_teams1914::{emplaced, mg_team},
    scenarios::{block, command, deployed_line, paint, H, W},
    LOW_OBSTACLE_HEIGHT,
};
use crate::types::*;

const MG_AMMO_ROUNDS: u32 = 1500;
const ST_ETIENNE_AMMO_ROUNDS: u32 = 1200;

fn la_ferte_map() -> ArenaMap {
    let mut m = ArenaMap::flat(W, H);

    // Two terraces (+3 m each, grade <= 0.15) rising east; the crest falls away to a reverse
    // slope at the eastern edge, sheltering the German rear.
    grade_columns(&mut m, 224, W, 20, 3.0, 0, H);
    grade_columns(&mut m, 276, W, 20, 3.0, 0, H);
    // Western crest (+4 m, grade 0.25) hiding the French assembly wood from the ridge, with a
    // low knoll (+1 m) on top for the St-Étienne section.
    grade_columns(&mut m, 60, 124, 16, 4.0, 0, H);
    grade_columns(&mut m, 88, 112, 6, 1.0, 116, 140);
    // French jump-off wood, orchard patches on the slope, and the German reverse-slope copse.
    paint(&mut m, 0, 60, 44, 200, Surface::Woodland);
    // Copse on the crest knoll concealing the St-Étienne section, with an earth parapet low
    // enough for the gun (muzzle 0.7 m) to fire over and high enough to shield a prone crew.
    paint(&mut m, 94, 118, 108, 139, Surface::Woodland);
    block(&mut m, 106, 124, 1, 9, ST_ETIENNE_PARAPET_M);
    sunken_lane(&mut m);
    paint(&mut m, 180, 84, 212, 106, Surface::Brush);
    paint(&mut m, 180, 150, 212, 172, Surface::Brush);
    paint(&mut m, 344, 60, W, 200, Surface::Woodland);

    // Terrace retaining walls with gaps (lower at x = 248, upper at x = 296).
    for (y, len) in [(64, 40), (112, 32), (152, 40)] {
        block(&mut m, 248, y, 1, len, LOW_OBSTACLE_HEIGHT);
    }
    for (y, len) in [(80, 8), (104, 48), (168, 8)] {
        block(&mut m, 296, y, 1, len, LOW_OBSTACLE_HEIGHT);
    }

    m.patrol = vec![
        Point { x: 44.5, y: 128.5 },
        Point { x: 200.5, y: 128.5 },
        Point { x: 318.5, y: 128.5 },
    ];
    m
}

/// Sunken lane (holloway) on the northern flank: three straight legs from inside the French
/// wood, up the western crest's slope, over its low northern shoulder, and east to the German
/// left. No leg points at the German guns, so the hedged banks screen it (a straight lane was
/// enfiladed).
pub(super) const SUNKEN_LANE: [Point; 4] = [
    Point { x: 36.0, y: 66.0 },
    Point { x: 84.0, y: 10.0 },
    Point { x: 136.0, y: 6.0 },
    Point { x: 292.0, y: 40.0 },
];
/// The first legs, through the western crest, run in a cutting whose floor stays at the valley's
/// level: a lane cut only `LANE_DEPTH_M` into the crest would climb into the terraces' view and
/// lose its cover down the forward slope.
const LANE_CUTTING_LEGS: usize = 2;
const LANE_FLOOR_HALF_WIDTH_M: f64 = 2.0;
const LANE_DEPTH_M: f64 = 3.0;
/// Bank grade, under the 0.60 passability limit so the lane's ends can be walked out of.
const LANE_BANK_GRADE: f64 = 0.55;
const ST_ETIENNE_PARAPET_M: f64 = 0.6;
/// How long the St-Étienne stays silent before opening fire: about the time the section takes
/// to reach the crest.
const ST_ETIENNE_SILENT_SECONDS: f64 = 40.0;

/// Cuts `SUNKEN_LANE` into the map: full depth across the floor, tapering over banks of grade
/// `LANE_BANK_GRADE` (wider where the cutting is deeper). The floor is road; the banks are
/// hedged, with woodland hedgerows over the crest.
fn sunken_lane(m: &mut ArenaMap) {
    let uncut = m.elevations.clone();
    for vy in 0..=H {
        for vx in 0..=W {
            let idx = (vy * (W + 1) + vx) as usize;
            let p = Point {
                x: vx as f64,
                y: vy as f64,
            };
            let (cut, _) = lane_cut(p, m.elevations[idx]);
            m.elevations[idx] -= cut;
        }
    }
    for y in 0..H {
        for x in 0..W {
            let centre = Point {
                x: x as f64 + 0.5,
                y: y as f64 + 0.5,
            };
            let d = SUNKEN_LANE
                .windows(2)
                .map(|leg| segment_distance(centre, leg[0], leg[1]))
                .fold(f64::INFINITY, f64::min);
            let (_, on_bank) = lane_cut(centre, uncut[(y * (W + 1) + x) as usize]);
            let surface = if d <= LANE_FLOOR_HALF_WIDTH_M {
                Surface::Road
            } else if on_bank && (56..=136).contains(&x) {
                Surface::Woodland
            } else if on_bank {
                Surface::Brush
            } else {
                continue;
            };
            m.surfaces[(y * W + x) as usize] = surface;
        }
    }
}

/// Depth the lane cuts at `p`, whose uncut ground stands at `ground`, and whether `p` lies within
/// a metre of the lane's banks. Each leg cuts its own profile; where legs meet, the deeper wins.
fn lane_cut(p: Point, ground: f64) -> (f64, bool) {
    let mut cut: f64 = 0.0;
    let mut on_bank = false;
    for (i, leg) in SUNKEN_LANE.windows(2).enumerate() {
        let depth = if i < LANE_CUTTING_LEGS {
            LANE_DEPTH_M + ground.max(0.0)
        } else {
            LANE_DEPTH_M
        };
        let bank = depth / LANE_BANK_GRADE;
        let outer = LANE_FLOOR_HALF_WIDTH_M + bank;
        let d = segment_distance(p, leg[0], leg[1]);
        if d < outer {
            cut = cut.max(depth * ((outer - d) / bank).min(1.0));
        }
        on_bank |= d <= outer + 1.0;
    }
    (cut, on_bank)
}

fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

pub(crate) fn la_ferte_1914() -> ScenarioPreset {
    let map = la_ferte_map();
    let factions = vec![
        FactionDefinition {
            id: 0,
            name: "Republic of France".into(),
            color: 0x3b5ba5,
            patrol_direction: PatrolDirection::Forward,
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Patrol),
                engagement_distance: Some(260.0),
                charge_distance: Some(45.0),
                fire_while_moving: Some(false),
                fallback_hp: Some(0.0),
                out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
                max_shooters_per_target: Some(3),
                bayonet: Some(BayonetPolicy::OnCharge),
                formation: Some(Formation::SkirmishLine),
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
                engagement_distance: Some(380.0),
                fallback_hp: Some(0.0),
                out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
                max_shooters_per_target: Some(3),
                fire_at_suspected: Some(true),
                ..DoctrineOverrides::default()
            },
        },
    ];

    // France: a full section at paper strength (H6): lieutenant + 4 escouades of 15 in skirmish
    // ranks inside the western wood.
    let fr_files: Vec<Vec<Point>> = [76.5, 110.5, 146.5, 180.5]
        .iter()
        .map(|&y| deployed_line(28.5, 32.5, y, 14, 2.5))
        .collect();
    let (mut groups, mut units) = command(
        0,
        1,
        1,
        "1re section, 3e compagnie",
        ("fr-officer-1914", Point { x: 22.5, y: 128.5 }, None),
        &["1re escouade", "2e escouade", "3e escouade", "4e escouade"],
        "fr-infantry-1914",
        &fr_files,
    );
    // St-Étienne Mle 1907 section emplaced in the crest copse behind its parapet, crew prone.
    // It stays silent and concealed while the section crosses the crest, then sweeps the
    // 1. Gruppe's wall with a beaten zone (a gun that opened at once was killed within 5 s).
    let st_etienne_at = Point { x: 104.5, y: 128.5 };
    let (mut st_group, st_units) = mg_team(
        0,
        6,
        1,
        70,
        "Section de mitrailleuses",
        &super::ww1::FR_MG_TEAM,
        st_etienne_at,
        -1.5,
    );
    // The chargeur and aide-chargeur lie at their crew spots (0.9 m behind the gun, 0.8 m to
    // either side), so nobody stands up to change places in view of the MG 08s.
    st_group.doctrine.fire_posture = Some(FirePosture::Prone);
    st_group.doctrine.fire_discipline = Some(FireDiscipline::HoldFire);
    let st_step = |payload, advance_when| OrderStep {
        payload,
        advance_when,
    };
    st_group.standing_plan = Some(OrderPlan {
        steps: vec![
            st_step(
                OrderPayload::Hold { position: None },
                StepCompletion::AfterSeconds {
                    seconds: ST_ETIENNE_SILENT_SECONDS,
                },
            ),
            st_step(
                OrderPayload::SetFireDiscipline {
                    discipline: FireDiscipline::AtWill,
                },
                StepCompletion::Immediate,
            ),
            st_step(
                OrderPayload::FireOnBeatenZone {
                    center: Point { x: 250.5, y: 92.5 },
                    radius: 10.0,
                },
                StepCompletion::Immediate,
            ),
        ],
        contingencies: vec![],
    });
    groups.push(st_group);
    units.extend(st_units);
    let st_etienne = emplaced(
        3,
        "st-etienne-1907",
        st_etienne_at,
        0.0,
        0,
        6,
        ST_ETIENNE_AMMO_ROUNDS,
    );

    // Germany: a Halbzug at paper strength (H6): Zugführer + 4 Gruppen of 9, three behind the
    // lower terrace wall's three stretches and the 4. Gruppe in reserve behind the upper wall.
    let mut de_files: Vec<Vec<Point>> = [84.5, 128.5, 172.5]
        .iter()
        .map(|&y| deployed_line(256.5, 250.5, y, 8, 2.5))
        .collect();
    de_files.push(deployed_line(304.5, 298.5, 128.5, 8, 2.5));
    let (de_groups, de_units) = command(
        1,
        100,
        200,
        "1. Halbzug, 2. Zug, 7. Kompanie",
        ("de-officer-1914", Point { x: 270.5, y: 128.5 }, None),
        &["1. Gruppe", "2. Gruppe", "3. Gruppe", "4. Gruppe"],
        "de-infantry-1914",
        &de_files,
    );
    groups.extend(de_groups);
    units.extend(de_units);
    // Two MG 08 on the upper terrace, angled inward (y grows southward) so their beaten zones
    // interlock mid-slope.
    let north_mg = Point { x: 300.5, y: 96.5 };
    let south_mg = Point { x: 300.5, y: 160.5 };
    let cross = (54.0_f64).atan2(-100.0);
    for (gid, first, name, at) in [
        (105, 240, "MG-Trupp Nord", north_mg),
        (106, 250, "MG-Trupp Süd", south_mg),
    ] {
        let (g, u) = mg_team(1, gid, 100, first, name, &super::ww1::DE_MG_TEAM, at, 1.5);
        groups.push(g);
        units.extend(u);
    }

    ScenarioPreset {
        id: "la-ferte-1914".into(),
        name: "La Ferté Ridge, September 1914".into(),
        description: "A French section, backed by a St-Étienne machine-gun section on a crest, \
                      assaults a terraced ridge held by a German Halbzug with two MG 08 whose beaten \
                      zones cross over the open slope. A sunken lane on the northern flank offers \
                      a covered approach for turning the guns. Fictional; playable in Skirmish \
                      or Officer Mode."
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
                name: "La Ferté Crest".into(),
                shape: ObjectiveZoneShape::Circle {
                    center: Point { x: 316.0, y: 128.0 },
                    radius: 22.0,
                },
                hold_seconds: 30.0,
                initial_owner: Some(1),
            }],
            emplaced_weapons: vec![
                emplaced(1, "mg-08", north_mg, cross, 1, 105, MG_AMMO_ROUNDS),
                emplaced(2, "mg-08", south_mg, -cross, 1, 106, MG_AMMO_ROUNDS),
                st_etienne,
            ],
            officer_mode: None,
            time_limit: Some(1800.0),
        },
    }
}
