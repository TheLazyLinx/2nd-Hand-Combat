//! Built-in *La Ferté Ridge, September 1914* preset (`la-ferte-1914`, Sprint F Phase 32): a
//! fictional 384 × 256 m Marne-period assault on a terraced ridge.
//!
//! Two German MG 08 teams on the upper terrace cross their beaten zones over the open wheat slope,
//! with a Zug of riflemen behind the lower terrace wall. A French section of four escouades
//! advances in Skirmish Line from a wood hidden behind the western crest, supported by a
//! St-Étienne Mle 1907 section on a knoll atop that crest. A sunken lane on the northern flank
//! offers dead ground for turning the guns. Tests grazing lanes, jam friction, flanking capture
//! of emplaced guns, and wound stabilization.

use super::{
    encounter1914::grade_columns,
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
    // Sunken lane on the northern flank (-1.4 m, banks grade 0.35) with hedged banks.
    grade_columns(&mut m, 56, 300, 4, -1.4, 34, 46);
    paint(&mut m, 56, 37, 300, 43, Surface::Road);
    paint(&mut m, 56, 33, 300, 35, Surface::Brush);
    paint(&mut m, 56, 45, 300, 47, Surface::Brush);

    // French jump-off wood, orchard patches on the slope, and the German reverse-slope copse.
    paint(&mut m, 0, 60, 44, 200, Surface::Woodland);
    // Copse on the crest knoll concealing and partly shielding the St-Étienne section.
    paint(&mut m, 94, 118, 108, 139, Surface::Woodland);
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

#[allow(clippy::too_many_arguments)]
/// A three-man crew squad (leader on the gun, two behind at `behind_x`) under `parent`.
pub(super) fn mg_team(
    faction: u32,
    group_id: u32,
    parent: u32,
    first_id: u32,
    name: &str,
    crew: &str,
    at: Point,
    behind_x: f64,
) -> (GroupDefinition, Vec<UnitPlacement>) {
    let units: Vec<UnitPlacement> = [(0.0, 0.0), (behind_x, -1.0), (behind_x, 1.0)]
        .iter()
        .enumerate()
        .map(|(k, &(dx, dy))| UnitPlacement {
            id: first_id + k as u32,
            faction,
            definition_id: crew.into(),
            position: Point {
                x: at.x + dx,
                y: at.y + dy,
            },
            group: Some(group_id),
            ..Default::default()
        })
        .collect();
    let group = GroupDefinition {
        id: group_id,
        name: name.into(),
        faction,
        parent: Some(parent),
        leader: Some(first_id),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..DoctrineOverrides::default()
        },
        standing_plan: None,
    };
    (group, units)
}

/// An emplaced heavy MG held and crewed from the start.
pub(super) fn emplaced(
    id: u32,
    definition: &str,
    at: Point,
    facing_rad: f64,
    faction: u32,
    group: u32,
    ammo: u32,
) -> EmplacedWeaponPlacement {
    EmplacedWeaponPlacement {
        id,
        definition_id: definition.into(),
        position: at,
        facing_rad,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(faction),
        ammo_rounds: ammo,
        assigned_group: Some(group),
    }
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

    // France: lieutenant + 4 escouades of 10 in skirmish ranks inside the western wood.
    let fr_files: Vec<Vec<Point>> = [72.5, 108.5, 148.5, 184.5]
        .iter()
        .map(|&y| deployed_line(28.5, 32.5, y, 9, 3.0))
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
    // St-Étienne Mle 1907 section emplaced in the crest copse; its standing plan sweeps the
    // 1. Gruppe's wall with a beaten zone from the first tick.
    let st_etienne_at = Point { x: 102.5, y: 128.5 };
    let (mut st_group, st_units) = mg_team(
        0,
        6,
        1,
        50,
        "Section de mitrailleuses",
        "fr-mg-crew-1914",
        st_etienne_at,
        -1.5,
    );
    st_group.standing_plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::FireOnBeatenZone {
                center: Point { x: 250.5, y: 92.5 },
                radius: 10.0,
            },
            advance_when: StepCompletion::Immediate,
        }],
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

    // Germany: Zugführer + 2 Gruppen of 6 behind the lower terrace wall.
    let de_files: Vec<Vec<Point>> = [92.5, 164.5]
        .iter()
        .map(|&y| deployed_line(256.5, 250.5, y, 5, 3.0))
        .collect();
    let (de_groups, de_units) = command(
        1,
        100,
        200,
        "2. Zug, 7. Kompanie",
        ("de-officer-1914", Point { x: 270.5, y: 128.5 }, None),
        &["1. Gruppe", "2. Gruppe"],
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
        (103, 240, "MG-Trupp Nord", north_mg),
        (104, 250, "MG-Trupp Süd", south_mg),
    ] {
        let (g, u) = mg_team(1, gid, 100, first, name, "de-mg-crew-1914", at, 1.5);
        groups.push(g);
        units.extend(u);
    }

    ScenarioPreset {
        id: "la-ferte-1914".into(),
        name: "La Ferté Ridge, September 1914".into(),
        description: "A French section, backed by a St-Étienne machine-gun section on a crest, \
                      assaults a terraced ridge held by a German Zug with two MG 08 whose beaten \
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
                emplaced(1, "mg-08", north_mg, cross, 1, 103, MG_AMMO_ROUNDS),
                emplaced(2, "mg-08", south_mg, -cross, 1, 104, MG_AMMO_ROUNDS),
                st_etienne,
            ],
            officer_mode: None,
            time_limit: Some(1800.0),
        },
    }
}
