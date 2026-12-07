//! Scenario builder for the rifle study (`rifle_study.rs`): a flat 360 × 96 m map, optional low
//! walls in front of each line, and two three-squad `de-infantry-1914` platoons that differ only
//! in rifle, ammunition and bayonet loadouts.
//!
//! Invariant: odd seeds put the Lebel platoon in the west as faction 0, even seeds in the east as
//! faction 1, so a directional bias cancels across seed pairs.

use crate::rifle_study::RangeProfile;
use sim_core::*;

const MAP_WIDTH: u32 = 360;
const MAP_HEIGHT: u32 = 96;
const SOLDIERS_PER_SQUAD: u32 = 8;
const LOADOUT_LEBEL: &str = "Lebel 1886";
const LOADOUT_GEWEHR: &str = "Gewehr 98";

fn rifle_loadout(name: &str, rifle: &str, ammo: &str, bayonet: &str) -> NamedLoadout {
    let e = |id: &str, quantity: u32| LoadoutEntry {
        item_id: id.into(),
        quantity,
    };
    NamedLoadout {
        name: name.into(),
        entries: vec![
            e(rifle, 1),
            e(ammo, 120),
            e(bayonet, 1),
            e("entrenching-tool", 1),
            e("field-dressing", 1),
            e("ration", 2),
            e("water", 2),
        ],
    }
}

pub(crate) fn build_scenario(
    profile: RangeProfile,
    seed: u32,
    discipline: FireDiscipline,
) -> (Scenario, u32, u32) {
    let mut map = ArenaMap::flat(MAP_WIDTH, MAP_HEIGHT);
    let mid_x = MAP_WIDTH as f64 / 2.0;
    let half = (profile.distance_m / 2.0).round();
    let x_west = (mid_x - half).floor() + 0.5;
    let x_east = (mid_x + half).floor() + 0.5;

    if profile.low_wall_cover {
        // Symmetric 0.9 m stone walls placed 1 m in front of each platoon's firing line.
        for wall_x in [(x_west.floor() as u32) + 1, (x_east.floor() as u32) - 1] {
            map.obstacles.push(Obstacle {
                x: wall_x,
                y: 16,
                width: 1,
                height: 64,
                height_metres: 0.9,
            });
        }
    }
    map.patrol = vec![Point { x: x_west, y: 47.5 }, Point { x: x_east, y: 47.5 }];

    let lebel_is_west = seed % 2 == 1;
    let (lebel_faction, gewehr_faction) = if lebel_is_west { (0, 1) } else { (1, 0) };
    let (west_name, east_name) = if lebel_is_west {
        (LOADOUT_LEBEL, LOADOUT_GEWEHR)
    } else {
        (LOADOUT_GEWEHR, LOADOUT_LEBEL)
    };
    let (west_color, east_color) = if lebel_is_west {
        (0x3b5ba5, 0x6b6f5a)
    } else {
        (0x6b6f5a, 0x3b5ba5)
    };

    let doctrine = DoctrineOverrides {
        mission: Some(Mission::Hold),
        engagement_distance: Some(400.0),
        fallback_hp: Some(0.0),
        charge_distance: Some(0.0),
        fire_while_moving: Some(false),
        position_preference: Some(if profile.low_wall_cover {
            PositionPreference::Cover
        } else {
            PositionPreference::Balanced
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        max_shooters_per_target: Some(3),
        fire_discipline: Some(discipline),
        ..DoctrineOverrides::default()
    };

    let factions = vec![
        FactionDefinition {
            id: 0,
            name: west_name.into(),
            color: west_color,
            patrol_direction: PatrolDirection::Forward,
            doctrine: doctrine.clone(),
        },
        FactionDefinition {
            id: 1,
            name: east_name.into(),
            color: east_color,
            patrol_direction: PatrolDirection::Reverse,
            doctrine,
        },
    ];
    let loadouts = vec![
        rifle_loadout(LOADOUT_LEBEL, "lebel-1886", "8mm-lebel", "lebel-bayonet"),
        rifle_loadout(LOADOUT_GEWEHR, "gewehr-98", "792-mauser", "sg-98-bayonet"),
    ];

    let mut groups = Vec::new();
    let mut units = Vec::new();
    let mut next_id = 1u32;
    for (faction, x_pos, loadout_name, group_base) in
        [(0u32, x_west, west_name, 1u32), (1, x_east, east_name, 100)]
    {
        for (s_idx, &y0) in [20.5_f64, 40.5, 60.5].iter().enumerate() {
            let gid = group_base + s_idx as u32;
            let mut leader = None;
            for k in 0..SOLDIERS_PER_SQUAD {
                let id = next_id;
                next_id += 1;
                leader.get_or_insert(id);
                units.push(UnitPlacement {
                    id,
                    faction,
                    definition_id: "de-infantry-1914".into(),
                    position: Point {
                        x: x_pos,
                        y: y0 + k as f64 * 2.0,
                    },
                    doctrine: DoctrineOverrides::default(),
                    group: Some(gid),
                    loadout: Some(UnitLoadout::Named {
                        name: loadout_name.into(),
                    }),
                    ..Default::default()
                });
            }
            groups.push(GroupDefinition {
                id: gid,
                name: format!("Squad {faction}.{}", s_idx + 1),
                faction,
                parent: None,
                leader,
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            });
        }
    }

    let scenario = Scenario {
        map,
        seed,
        factions,
        groups,
        loadouts,
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(300.0),
    };
    (scenario, lebel_faction, gewehr_faction)
}
