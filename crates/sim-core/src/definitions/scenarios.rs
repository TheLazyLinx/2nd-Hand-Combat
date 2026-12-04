//! Built-in scenario presets (ADR 0016 §8, Sprint D Phase 17): complete scenarios with map,
//! factions, groups, loadouts, soldiers, and doctrine, listed in `catalog().scenarios`.
//!
//! *Bois-le-Comte, 22 August 1914* is a fictional village inspired by the Ardennes fighting:
//! no real regiments or named people. The French attack east across about 280 m of fields
//! (hedgerows, a sunken lane, a woodland edge on the north flank) against a German Zug holding
//! the village edge (stone walls, houses, an orchard). One cell is one metre.
//!
//! Invariant: every preset validates and can start (tested in `scenarios_tests`).

use super::{FULL_OBSTACLE_HEIGHT, LOW_OBSTACLE_HEIGHT};
use crate::types::*;

pub(super) const W: u32 = 384;
pub(super) const H: u32 = 256;

pub(super) fn paint(m: &mut ArenaMap, x0: u32, y0: u32, x1: u32, y1: u32, s: Surface) {
    for y in y0..y1.min(H) {
        for x in x0..x1.min(W) {
            m.surfaces[(y * W + x) as usize] = s;
        }
    }
}

pub(super) fn block(m: &mut ArenaMap, x: u32, y: u32, width: u32, height: u32, height_metres: f64) {
    m.obstacles.push(Obstacle {
        x,
        y,
        width,
        height,
        height_metres,
    });
}

/// Sets vertex elevations on rows `vy` for vertex columns `x0..=x1`, tapering to zero over
/// `taper` columns at each end so the cut stays passable (grade at most 0.5).
fn cut_rows(m: &mut ArenaMap, profile: &[(u32, f64)], x0: u32, x1: u32, taper: u32) {
    for &(vy, depth) in profile {
        for vx in x0..=x1 {
            let from_end = (vx - x0).min(x1 - vx) as f64;
            let scale = (from_end / taper as f64).min(1.0);
            m.elevations[(vy * (W + 1) + vx) as usize] = depth * scale;
        }
    }
}

fn bois_le_comte_map() -> ArenaMap {
    let mut m = ArenaMap::flat(W, H);
    // Woodland edge on the north flank, with a brush fringe.
    paint(&mut m, 70, 0, 300, 44, Surface::Woodland);
    paint(&mut m, 70, 44, 300, 50, Surface::Brush);
    // Two north–south hedgerows with gates.
    for x0 in [140, 220] {
        for (y0, y1) in [(56, 100), (106, 150), (156, 200), (206, 250)] {
            paint(&mut m, x0, y0, x0 + 2, y1, Surface::Brush);
        }
    }
    // Sunken lane: a road along a 1.5 m cut, running from the French start toward the village.
    cut_rows(
        &mut m,
        &[
            (174, -0.5),
            (175, -1.0),
            (176, -1.5),
            (177, -1.5),
            (178, -1.5),
            (179, -1.0),
            (180, -0.5),
        ],
        20,
        296,
        3,
    );
    paint(&mut m, 20, 176, 296, 178, Surface::Road);
    // Village edge: a stone wall with gaps, houses behind it, an orchard to the south.
    for (y0, y1) in [(70, 96), (102, 126), (132, 156), (162, 186), (192, 214)] {
        block(&mut m, 303, y0, 1, y1 - y0, LOW_OBSTACLE_HEIGHT);
    }
    for (x, y) in [
        (318, 72),
        (330, 90),
        (318, 112),
        (342, 118),
        (330, 146),
        (318, 168),
        (342, 176),
        (356, 100),
        (356, 150),
    ] {
        block(&mut m, x, y, 8, 8, FULL_OBSTACLE_HEIGHT);
    }
    paint(&mut m, 306, 214, 340, 244, Surface::Brush);
    // Village street.
    paint(&mut m, 304, 127, 384, 131, Surface::Road);
    m.patrol = vec![Point { x: 60.5, y: 128.5 }, Point { x: 350.5, y: 128.5 }];
    m
}

fn doctrine_overrides(
    mission: Mission,
    engagement: f64,
    charge: f64,
    fire_while_moving: bool,
) -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(mission),
        engagement_distance: Some(engagement),
        charge_distance: Some(charge),
        fire_while_moving: Some(fire_while_moving),
        fallback_hp: Some(0.0),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        // Spread fire once three friends are on a target.
        max_shooters_per_target: Some(3),
        ..DoctrineOverrides::default()
    }
}

#[allow(clippy::too_many_arguments)]
/// A leader group with child sections. `files` lists each section's soldier positions; the
/// first soldier of each section leads it. Returns (groups, units) with IDs from `first_id`.
pub(super) fn command(
    faction: u32,
    first_group: u32,
    first_id: u32,
    name: &str,
    leader: (&str, Point, Option<UnitLoadout>),
    section_names: &[&str],
    soldier: &str,
    files: &[Vec<Point>],
) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let mut units = Vec::new();
    let mut id = first_id;
    let mut place =
        |definition: &str, at: Point, group: u32, loadout: Option<UnitLoadout>| -> u32 {
            units.push(UnitPlacement {
                id,
                faction,
                definition_id: definition.into(),
                position: at,
                doctrine: DoctrineOverrides::default(),
                group: Some(group),
                loadout,
            });
            id += 1;
            id - 1
        };
    let leader_id = place(leader.0, leader.1, first_group, leader.2);
    let mut groups = vec![GroupDefinition {
        id: first_group,
        name: name.into(),
        faction,
        parent: None,
        leader: Some(leader_id),
        doctrine: DoctrineOverrides::default(),
    }];
    for (k, file) in files.iter().enumerate() {
        let gid = first_group + 1 + k as u32;
        let mut section_leader = None;
        for &at in file {
            let uid = place(soldier, at, gid, None);
            section_leader.get_or_insert(uid);
        }
        groups.push(GroupDefinition {
            id: gid,
            name: section_names[k].into(),
            faction,
            parent: Some(first_group),
            leader: section_leader,
            doctrine: DoctrineOverrides::default(),
        });
    }
    (groups, units)
}

fn file(x: f64, y0: f64, count: u32, spacing: f64) -> Vec<Point> {
    (0..count)
        .map(|k| Point {
            x,
            y: y0 + k as f64 * spacing,
        })
        .collect()
}

pub(crate) const BOIS_LE_COMTE_RED9: &str = "German leader (C96 Red 9)";

fn bois_le_comte() -> ScenarioPreset {
    let map = bois_le_comte_map();
    let factions = vec![
        FactionDefinition {
            id: 0,
            name: "Republic of France".into(),
            color: 0x3b5ba5,
            patrol_direction: PatrolDirection::Forward,
            // Assault doctrine (1914 Skirmish Line): advance under leader control without stopping
            // to fire, charge from 70 m with bayonets. The fire base escouades override below.
            doctrine: DoctrineOverrides {
                formation: Some(Formation::SkirmishLine),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::AtWill),
                initiative: Some(Initiative::Low),
                deployment_inertia: Some(1.0),
                bayonet: Some(BayonetPolicy::OnCharge),
                ..doctrine_overrides(Mission::Patrol, 60.0, 70.0, false)
            },
        },
        FactionDefinition {
            id: 1,
            name: "German Empire".into(),
            color: 0x6b6f5a,
            patrol_direction: PatrolDirection::Forward,
            // 1914 Fire Base behind the village wall: synchronized Mauser volleys in Line.
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(false),
                fire_discipline: Some(FireDiscipline::Volley),
                initiative: Some(Initiative::Low),
                deployment_inertia: Some(1.0),
                position_preference: Some(PositionPreference::Cover),
                ..doctrine_overrides(Mission::Hold, 400.0, 0.0, false)
            },
        },
    ];
    // France: a lieutenant and four escouades of 12 in line, 3 m apart, west of the fields.
    let fr_files: Vec<Vec<Point>> = [62.5, 102.5, 142.5, 182.5]
        .iter()
        .map(|&y0| file(40.5, y0, 12, 3.0))
        .collect();
    let (mut groups, mut units) = command(
        0,
        1,
        1,
        "1re section",
        ("fr-officer-1914", Point { x: 36.5, y: 128.5 }, None),
        &["1re escouade", "2e escouade", "3e escouade", "4e escouade"],
        "fr-infantry-1914",
        &fr_files,
    );
    // Fire and movement: the 1re and 2e escouades (north) hold their start line as a 1914 Fire Base
    // delivering synchronized Lebel volleys out to 400 m; 3e and 4e escouades and the lieutenant assault.
    for g in groups.iter_mut().filter(|g| g.id == 2 || g.id == 3) {
        g.doctrine = DoctrineOverrides {
            mission: Some(Mission::Hold),
            engagement_distance: Some(400.0),
            charge_distance: Some(0.0),
            formation: Some(Formation::Line),
            formation_over_cover: Some(false),
            fire_discipline: Some(FireDiscipline::Volley),
            position_preference: Some(PositionPreference::Cover),
            ..DoctrineOverrides::default()
        };
    }
    // Match each officer's engagement distance to their carried sidearm range (avoiding Map Maker
    // range warnings while preserving identical combat clamping).
    if let Some(lt) = units.iter_mut().find(|u| u.id == 1) {
        lt.doctrine.engagement_distance = Some(25.0);
    }
    // Germany: a leader and four Gruppen of 8 lining the wall.
    let de_files: Vec<Vec<Point>> = [72.5, 104.5, 134.5, 164.5]
        .iter()
        .map(|&y0| file(305.5, y0, 8, 2.75))
        .collect();
    let (de_groups, mut de_units) = command(
        1,
        100,
        200,
        "1. Zug",
        (
            "de-officer-1914",
            Point { x: 312.5, y: 128.5 },
            Some(UnitLoadout::Named {
                name: BOIS_LE_COMTE_RED9.into(),
            }),
        ),
        &["1. Gruppe", "2. Gruppe", "3. Gruppe", "4. Gruppe"],
        "de-infantry-1914",
        &de_files,
    );
    if let Some(leader) = de_units.iter_mut().find(|u| u.id == 200) {
        leader.doctrine.engagement_distance = Some(50.0);
    }
    groups.extend(de_groups);
    units.extend(de_units);
    let entry = |item_id: &str, quantity: u32| LoadoutEntry {
        item_id: item_id.into(),
        quantity,
    };
    ScenarioPreset {
        id: "bois-le-comte-1914".into(),
        name: "Bois-le-Comte, 22 August 1914".into(),
        description: "A French section attacks east across open fields, hedgerows, and a sunken \
                      lane to seize the Bois-le-Comte village wall from a German Zug: two \
                      escouades deliver synchronized Lebel volleys from the start line while two \
                      assault in skirmish lines. Fictional; playable in Skirmish or Officer Mode."
            .into(),
        scenario: Scenario {
            map,
            seed: 22,
            factions,
            groups,
            loadouts: vec![NamedLoadout {
                name: BOIS_LE_COMTE_RED9.into(),
                entries: vec![
                    entry("c96-red9", 1),
                    entry("9mm-parabellum", 40),
                    entry("degen-1889", 1),
                    entry("field-dressing", 1),
                    entry("ration", 1),
                    entry("water", 1),
                ],
            }],
            units,
            objective_zones: vec![ObjectiveZoneDefinition {
                id: 1,
                name: "Bois-le-Comte Village Wall".into(),
                shape: ObjectiveZoneShape::Rect {
                    x: 304.0,
                    y: 108.0,
                    width: 14.0,
                    height: 40.0,
                },
                hold_seconds: 25.0,
                initial_owner: Some(1),
            }],
            officer_mode: None,
            time_limit: Some(1800.0),
        },
    }
}

/// Built-in scenario presets for `catalog().scenarios`.
pub(crate) fn scenario_presets() -> Vec<ScenarioPreset> {
    vec![bois_le_comte(), super::encounter1914::encounter_1914()]
}

#[cfg(test)]
#[path = "scenarios_tests.rs"]
mod scenarios_tests;
