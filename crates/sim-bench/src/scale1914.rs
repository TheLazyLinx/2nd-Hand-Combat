//! Sprint D Phase 16 scale benchmarks (ADR 0016 §7): a 384 × 256 open map, a 1914 fixture
//! (a French section of 48 attacking a German Zug of 32 across ~210 m), and Map Maker analysis
//! time at the new cap.
//!
//! Gates (stop and report options before optimizing): analysis > 100 ms, or a native worst step
//! > 40 ms in the 1914 fixture (raised from 20 ms by the project owner, ADR 0016 §7).

use sim_core::*;
use std::time::Instant;

pub const WIDTH: u32 = 384;
pub const HEIGHT: u32 = 256;

/// Flat 384 × 256 open map with a short north–south patrol axis.
pub fn open_map() -> ArenaMap {
    let mut map = ArenaMap::flat(WIDTH, HEIGHT);
    map.patrol = vec![Point { x: 192.5, y: 230.5 }, Point { x: 192.5, y: 20.5 }];
    map
}

fn doctrine(mission: Mission, charge_distance: f64) -> DoctrineOverrides {
    DoctrineOverrides {
        fallback_hp: Some(0.0),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        mission: Some(mission),
        charge_distance: Some(charge_distance),
        ..DoctrineOverrides::default()
    }
}

/// Two-level tree: a leader group with `sections` child groups of `per_section` soldiers.
#[expect(
    clippy::too_many_arguments,
    reason = "one positional call per force keeps the benchmark roster readable"
)]
fn force(
    faction: u32,
    first_id: u32,
    first_group: u32,
    officer: &str,
    soldier: &str,
    sections: u32,
    per_section: u32,
    y: f64,
    d: &DoctrineOverrides,
) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let mut groups = Vec::new();
    let mut units = Vec::new();
    let mut id = first_id;
    let root = first_group;
    let mut place = |def: &str, x: f64, y: f64, group: u32, units: &mut Vec<UnitPlacement>| {
        units.push(UnitPlacement {
            id,
            faction,
            definition_id: def.into(),
            position: Point { x, y },
            doctrine: d.clone(),
            group: Some(group),
            loadout: None,
            ..Default::default()
        });
        id += 1;
        id - 1
    };
    // The leader stands 4 m behind the line (away from the enemy).
    let behind = if faction == 0 { 4.0 } else { -4.0 };
    let leader = place(officer, 192.5, y + behind, root, &mut units);
    groups.push(GroupDefinition {
        id: root,
        name: format!("Leader {faction}"),
        faction,
        parent: None,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    });
    let span = 160.0 / sections as f64;
    for s in 0..sections {
        let gid = root + 1 + s;
        let x0 = 112.5 + s as f64 * span;
        let mut section_leader = None;
        for k in 0..per_section {
            let uid = place(soldier, x0 + k as f64 * 3.0, y, gid, &mut units);
            section_leader.get_or_insert(uid);
        }
        groups.push(GroupDefinition {
            id: gid,
            name: format!("Section {faction}.{s}"),
            faction,
            parent: Some(root),
            leader: section_leader,
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        });
    }
    (groups, units)
}

/// 48 French (lieutenant + 4 escouades of ~12) attack 32 Germans (leader + 4 Gruppen of ~8).
pub fn fixture_1914() -> (ArenaMap, Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let map = open_map();
    let (mut groups, mut units) = force(
        0,
        1,
        1,
        "fr-officer-1914",
        "fr-infantry-1914",
        4,
        12,
        235.5,
        &doctrine(Mission::Patrol, 70.0),
    );
    let (g2, u2) = force(
        1,
        200,
        100,
        "de-officer-1914",
        "de-infantry-1914",
        4,
        8,
        25.5,
        &doctrine(Mission::Hold, 0.0),
    );
    groups.extend(g2);
    units.extend(u2);
    (map, groups, units)
}

/// Mean and worst Map Maker analysis time (ms) for the 384 × 256 fixture over `runs` runs.
pub fn analysis_timing(runs: usize) -> (f64, f64) {
    let (map, groups, units) = fixture_1914();
    let scenario = Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(1800.0),
    };
    let mut total = 0.0;
    let mut worst: f64 = 0.0;
    for _ in 0..runs.max(1) {
        let t0 = Instant::now();
        let analysis = analyze_scenario(&scenario);
        std::hint::black_box(analysis.cells.len());
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        total += ms;
        worst = worst.max(ms);
    }
    (total / runs.max(1) as f64, worst)
}
