//! Benchmark maps and spawns: opposing sides, grids, contact grids, and a company group tree.

use super::*;

pub(super) fn spawn_sides(
    per_side: u32,
    map: &ArenaMap,
    route_pref: RoutePreference,
) -> Vec<UnitPlacement> {
    let mut out = Vec::new();
    let mut id = 1;
    let w = map.width as f64;
    let h = map.height as f64;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Cover;
    doctrine.route_preference = route_pref;

    for faction in 0..2u32 {
        let mut placed = 0;
        let mut y = 1.5;
        let step_y = ((h - 2.0) / per_side as f64).max(1.0);
        while placed < per_side && y < h - 0.5 {
            let x = if faction == 0 { 2.5 } else { w - 2.5 };
            let blocked = map.obstacles.iter().any(|o| {
                x >= o.x as f64 - 0.5
                    && x <= (o.x + o.width) as f64 + 0.5
                    && y >= o.y as f64 - 0.5
                    && y <= (o.y + o.height) as f64 + 0.5
            });
            if !blocked {
                out.push(UnitPlacement {
                    id,
                    faction,
                    definition_id: "infantry".into(),
                    position: Point { x, y },
                    doctrine: doctrine.clone().into(),
                    group: None,
                    loadout: None,
                    ..Default::default()
                });
                id += 1;
                placed += 1;
            }
            y += step_y;
        }
    }
    out
}

pub(super) fn large_map(obstacles_count: usize) -> ArenaMap {
    let mut m = ArenaMap::flat(128, 128);
    let mut rng = 12345u64;
    let mut placed = HashSet::new();
    while placed.len() < obstacles_count {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let x = 6 + (rng % 116) as u32;
        let y = 1 + ((rng >> 20) % 126) as u32;
        if placed.insert((x, y)) {
            m.obstacles.push(Obstacle {
                x,
                y,
                width: 1,
                height: 1,
                height_metres: if rng.is_multiple_of(3) { 2.4 } else { 0.9 },
            });
        }
    }
    m.patrol = vec![Point { x: 40.5, y: 64.5 }, Point { x: 88.5, y: 64.5 }];
    m.obstacles
        .retain(|o| !((o.x == 40 || o.x == 88) && o.y == 64));
    m
}

pub(super) fn spawn_grid(
    per_side: u32,
    map: &ArenaMap,
    route_pref: RoutePreference,
) -> Vec<UnitPlacement> {
    let mut out = Vec::with_capacity((per_side * 2) as usize);
    let mut id = 1;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Cover;
    doctrine.route_preference = route_pref;
    let rows = (map.height - 2).max(1);
    for faction in 0..2u32 {
        for idx in 0..per_side {
            let col = idx / rows;
            let row = idx % rows;
            let x = if faction == 0 {
                2.5 + col as f64
            } else {
                map.width as f64 - 2.5 - col as f64
            };
            let y = 1.5 + row as f64;
            out.push(UnitPlacement {
                id,
                faction,
                definition_id: "infantry".into(),
                position: Point { x, y },
                doctrine: doctrine.clone().into(),
                group: None,
                loadout: None,
                ..Default::default()
            });
            id += 1;
        }
    }
    out
}

pub(super) fn spawn_contact_grid(
    per_side: u32,
    map: &ArenaMap,
    route_pref: RoutePreference,
) -> Vec<UnitPlacement> {
    let mut out = Vec::with_capacity((per_side * 2) as usize);
    let mut id = 1;
    let mut doctrine = catalog().default_doctrine;
    doctrine.position_preference = PositionPreference::Balanced;
    doctrine.route_preference = route_pref;
    let rows = (map.height - 2).max(1);
    let mid = map.width as f64 / 2.0;
    for faction in 0..2u32 {
        for idx in 0..per_side {
            let col = idx / rows;
            let row = idx % rows;
            let x = if faction == 0 {
                mid - 4.5 - col as f64
            } else {
                mid + 4.5 + col as f64
            };
            let y = 1.5 + row as f64;
            out.push(UnitPlacement {
                id,
                faction,
                definition_id: "infantry".into(),
                position: Point { x, y },
                doctrine: doctrine.clone().into(),
                group: None,
                loadout: None,
                ..Default::default()
            });
            id += 1;
        }
    }
    out
}

pub(super) fn spawn_company_tree(map: &ArenaMap) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    // 120 soldiers per side (240 total) in a 3-level tree:
    // Company HQ (3) -> 3 Platoon HQs (3 each = 9) -> 3 Sections/Platoon (12 each = 108).
    let mut groups = Vec::with_capacity(26);
    let mut units = Vec::with_capacity(240);
    let mut next_group_id = 1_u32;
    let mut next_unit_id = 1_u32;
    let mid_x = map.width as f64 / 2.0;
    let mid_y = map.height as f64 / 2.0;

    let mut push_unit = |faction: u32, x: f64, y: f64, group_id: u32| -> u32 {
        let id = next_unit_id;
        next_unit_id += 1;
        units.push(UnitPlacement {
            id,
            faction,
            definition_id: "infantry".into(),
            position: Point { x, y },
            doctrine: DoctrineOverrides::default(),
            group: Some(group_id),
            loadout: None,
            ..Default::default()
        });
        id
    };

    for faction in 0..2_u32 {
        let dir = if faction == 0 { -1.0 } else { 1.0 };
        let company_id = next_group_id;
        next_group_id += 1;
        let co_x = mid_x + dir * 24.5;
        let co_leader = push_unit(faction, co_x, mid_y, company_id);
        push_unit(faction, co_x, mid_y - 1.0, company_id);
        push_unit(faction, co_x, mid_y + 1.0, company_id);
        groups.push(GroupDefinition {
            id: company_id,
            name: format!("F{faction} Company"),
            faction,
            parent: None,
            leader: Some(co_leader),
            doctrine: DoctrineOverrides {
                position_preference: Some(PositionPreference::Balanced),
                route_preference: Some(RoutePreference::Fastest),
                ..DoctrineOverrides::default()
            },
            standing_plan: None,
        });

        for p_idx in 0..3_usize {
            let platoon_y = mid_y + (p_idx as f64 - 1.0) * 20.0;
            let platoon_x = mid_x + dir * 14.5;
            let platoon_id = next_group_id;
            next_group_id += 1;
            let plt_leader = push_unit(faction, platoon_x, platoon_y, platoon_id);
            push_unit(faction, platoon_x, platoon_y - 1.0, platoon_id);
            push_unit(faction, platoon_x, platoon_y + 1.0, platoon_id);
            groups.push(GroupDefinition {
                id: platoon_id,
                name: format!("F{faction} Platoon {}", p_idx + 1),
                faction,
                parent: Some(company_id),
                leader: Some(plt_leader),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            });

            for s_idx in 0..3_usize {
                let sec_center_y = platoon_y + (s_idx as f64 - 1.0) * 6.0;
                let sec_id = next_group_id;
                next_group_id += 1;
                let mut sec_leader = None;
                for m_idx in 0..12_usize {
                    let rank = m_idx / 6; // 2 ranks of 6
                    let file = m_idx % 6;
                    let x = mid_x + dir * (6.5 + rank as f64 * 1.5);
                    let y = sec_center_y + (file as f64 - 2.5) * 0.9;
                    let uid = push_unit(faction, x, y, sec_id);
                    if sec_leader.is_none() {
                        sec_leader = Some(uid);
                    }
                }
                groups.push(GroupDefinition {
                    id: sec_id,
                    name: format!("F{faction} P{} S{}", p_idx + 1, s_idx + 1),
                    faction,
                    parent: Some(platoon_id),
                    leader: sec_leader,
                    doctrine: DoctrineOverrides::default(),
                    standing_plan: None,
                });
            }
        }
    }
    (groups, units)
}

/// The *Vaux-sur-Semois* preset with the report's Loose Skirmish control variant, seed 1.
pub(super) fn vaux_loose_scenario() -> Scenario {
    let mut scenario = crate::report1914::preset_scenario("encounter-1914");
    let variant = crate::report1914::encounter_variants()
        .into_iter()
        .find(|v| v.name.starts_with("Loose Skirmish control"))
        .expect("the Loose Skirmish control variant exists");
    (variant.apply)(&mut scenario);
    scenario.seed = 1;
    scenario
}

/// Steps the quick run gives `VAUX_LOOSE_ROW`: past the first wide investigation searches, which
/// are what the row measures (#100).
pub(super) const VAUX_LOOSE_QUICK_STEPS: usize = 900;

/// The mill hamlet preset, seed 1, with the French officer asking for his battery's fire on the
/// house it is authored to shell. Without the request its fire would follow the enemies his men
/// see, away from the walls the row is there to have knocked down.
pub(super) fn hamlet_shelling_battle() -> Battle {
    let mut scenario = crate::report1914::preset_scenario("hamlet-1914");
    scenario.seed = 1;
    let battlefield = scenario.map.battlefield.as_ref();
    let battery = &battlefield.expect("the hamlet has batteries").batteries[0];
    let order = OrderInput {
        target: OrderTarget::CommanderSelf,
        payload: OrderPayload::RequestFire {
            center: battery.target,
        },
        plan: None,
    };
    scenario.officer_mode = Some(OfficerModeConfig {
        player_faction: battery.faction,
        commander_unit_id: None,
        allow_all_seeing_viewer: true,
    });
    let mut battle = Battle::new(scenario).expect("valid benchmark scenario");
    battle
        .queue_order(order)
        .expect("the officer can ask for fire");
    battle
}
