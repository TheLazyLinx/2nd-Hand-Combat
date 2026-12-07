//! Controlled heavy machine gun study (ADR 0022, Sprint F Phase 29): compares the water-cooled
//! German **MG 08** (*Schlitten 08*, 250-rd belts) against the air-cooled French **St-Étienne
//! Mle 1907** (tripod, 24-rd strips) across identical trained/untrained/solo/2-man crew profiles
//! firing on advancing open-field infantry and sustained beaten zones.

use sim_core::*;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const STEP_SECONDS: f64 = 0.05;

#[derive(Clone, Copy)]
struct MgProfile {
    name: &'static str,
    mount_id: &'static str,
    crew_count: u32,
    trained: bool,
    beaten_zone_mode: bool,
}

const PROFILES: [MgProfile; 6] = [
    MgProfile {
        name: "MG 08 (2-man trained, sustained)",
        mount_id: "mg-08",
        crew_count: 2,
        trained: true,
        beaten_zone_mode: true,
    },
    MgProfile {
        name: "St-Etienne 1907 (2-man trained, sustained)",
        mount_id: "st-etienne-1907",
        crew_count: 2,
        trained: true,
        beaten_zone_mode: true,
    },
    MgProfile {
        name: "MG 08 (1-man trained vs 16 attackers)",
        mount_id: "mg-08",
        crew_count: 1,
        trained: true,
        beaten_zone_mode: false,
    },
    MgProfile {
        name: "St-Etienne 1907 (1-man trained vs 16 attackers)",
        mount_id: "st-etienne-1907",
        crew_count: 1,
        trained: true,
        beaten_zone_mode: false,
    },
    MgProfile {
        name: "MG 08 (2-man trained vs 16 attackers)",
        mount_id: "mg-08",
        crew_count: 2,
        trained: true,
        beaten_zone_mode: false,
    },
    MgProfile {
        name: "MG 08 (2-man UNTRAINED vs 16 attackers)",
        mount_id: "mg-08",
        crew_count: 2,
        trained: false,
        beaten_zone_mode: false,
    },
];

#[derive(Default)]
struct RunStats {
    elapsed: f64,
    mg_wins: u32,
    rounds_fired: u32,
    peak_heat: f64,
    overheat_seconds: f64,
    jammed_seconds: f64,
    attacker_casualties: u32,
    attacker_pinned_seconds: f64,
}

fn build_scenario(profile: MgProfile, seed: u32) -> Scenario {
    let mut map = ArenaMap::flat(320, 60);
    map.patrol = vec![Point { x: 20.5, y: 30.5 }, Point { x: 280.5, y: 30.5 }];
    // Low stone parapet protecting the MG crew in front of x = 22.
    map.obstacles.push(Obstacle {
        x: 24,
        y: 24,
        width: 1,
        height: 12,
        height_metres: 0.40,
    });
    let mut factions = default_factions();
    factions[0].name = "MG Defender".into();
    factions[0].doctrine.mission = Some(Mission::Hold);
    factions[0].doctrine.fallback_hp = Some(0.0);
    factions[1].name = "Infantry Assault".into();
    factions[1].patrol_direction = PatrolDirection::Reverse;
    factions[1].doctrine.mission = Some(if profile.beaten_zone_mode {
        Mission::Hold
    } else {
        Mission::Patrol
    });
    factions[1].doctrine.engagement_distance =
        Some(if profile.beaten_zone_mode { 5.0 } else { 80.0 });
    factions[1].doctrine.fallback_hp = Some(0.0);

    let crew_def = if profile.trained {
        if profile.mount_id == "mg-08" {
            "de-mg-crew-1914"
        } else {
            "fr-mg-crew-1914"
        }
    } else {
        "de-infantry-1914"
    };

    let mut units = Vec::new();
    for k in 0..profile.crew_count {
        units.push(UnitPlacement {
            id: 1 + k,
            faction: 0,
            definition_id: crew_def.into(),
            position: Point {
                x: 22.0 - k as f64 * 0.9,
                y: 30.0 + k as f64 * 0.8,
            },
            group: Some(1),
            ..Default::default()
        });
    }

    if profile.beaten_zone_mode {
        // Distant pistol targets out of pistol range so the MG fires continuously for 45 s.
        for k in 0..4u32 {
            units.push(UnitPlacement {
                id: 100 + k,
                faction: 1,
                definition_id: "fr-officer-1914".into(),
                position: Point {
                    x: 280.5,
                    y: 26.0 + k as f64 * 2.5,
                },
                ..Default::default()
            });
        }
    } else {
        // 16 riflemen advancing over 240 m of open ground.
        for k in 0..16u32 {
            let col = k / 8;
            let row = k % 8;
            units.push(UnitPlacement {
                id: 100 + k,
                faction: 1,
                definition_id: "fr-infantry-1914".into(),
                position: Point {
                    x: 250.5 + col as f64 * 6.0,
                    y: 16.0 + row as f64 * 4.0,
                },
                ..Default::default()
            });
        }
    }

    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG Team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        standing_plan: None,
    }];

    let emplaced_weapons = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: profile.mount_id.into(),
        position: Point { x: 22.0, y: 30.0 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 1000,
        assigned_group: Some(1),
        ranged_in: None,
    }];

    Scenario {
        map,
        seed,
        factions,
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons,
        officer_mode: if profile.beaten_zone_mode {
            Some(OfficerModeConfig {
                player_faction: 0,
                commander_unit_id: Some(1),
                allow_all_seeing_viewer: true,
            })
        } else {
            None
        },
        time_limit: Some(if profile.beaten_zone_mode {
            45.0
        } else {
            120.0
        }),
    }
}

fn run_one(profile: MgProfile, seed: u32) -> RunStats {
    let sc = build_scenario(profile, seed);
    let mut battle = Battle::new(sc).expect("mg-study scenario starts");
    if profile.beaten_zone_mode {
        let _ = battle.queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 1 },
            payload: OrderPayload::FireOnBeatenZone {
                center: Point { x: 260.5, y: 30.0 },
                radius: 5.0,
            },
            plan: None,
        });
    }
    let mut stats = RunStats::default();
    let mut compact_buf = Vec::new();
    while battle.result().is_none() {
        battle.step();
        let mounts = battle.mounts_for_viewer(&Viewer::AllSeeing);
        if let Some(m) = mounts.first() {
            if let Some(h) = m.heat {
                stats.peak_heat = stats.peak_heat.max(h);
            }
            if m.overheated {
                stats.overheat_seconds += STEP_SECONDS;
            }
            if m.jammed {
                stats.jammed_seconds += STEP_SECONDS;
            }
            stats.rounds_fired = m.shots_fired;
        }
        battle.write_compact_units(&mut compact_buf);
        let count = compact_buf.len() / COMPACT_UNIT_BYTES;
        for i in 0..count {
            let rec = &compact_buf[i * COMPACT_UNIT_BYTES..(i + 1) * COMPACT_UNIT_BYTES];
            let faction = u32::from_le_bytes(
                rec[COMPACT_OFFSET_FACTION..COMPACT_OFFSET_FACTION + 4]
                    .try_into()
                    .unwrap(),
            );
            if faction == 1
                && rec[COMPACT_OFFSET_MORALE] & COMPACT_MORALE_STATE_MASK
                    == encode_morale(Some(MoraleStateKind::Pinned), false)
            {
                stats.attacker_pinned_seconds += STEP_SECONDS;
            }
        }
    }
    let res = battle.result().unwrap();
    stats.elapsed = res.elapsed;
    if res.winner == Some(0) {
        stats.mg_wins = 1;
    }
    if let Some(f1) = res.factions.iter().find(|f| f.faction == 1) {
        stats.attacker_casualties = f1.casualties;
    }
    stats
}

pub fn format_study(seeds: &[u32], threads: Option<usize>) -> String {
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
        .min((PROFILES.len() * seeds.len()).max(1));
    let jobs: Vec<(usize, u32)> = (0..PROFILES.len())
        .flat_map(|p| seeds.iter().map(move |&s| (p, s)))
        .collect();
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    let mut results: Vec<(usize, RunStats)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(p, seed)) = jobs.get(k) else {
                            break;
                        };
                        local.push((p, run_one(PROFILES[p], seed)));
                    }
                    local
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("mg-study worker"))
            .collect()
    });
    results.sort_by_key(|(p, _)| *p);

    let mut out = String::new();
    let _ = writeln!(
        out,
        "## Controlled Heavy MG Study: MG 08 vs. St-Etienne Mle 1907 ({} seeds per profile)\n\nCompleted {} battles on {threads} thread(s) in {:.1} s.\n",
        seeds.len(),
        jobs.len(),
        started.elapsed().as_secs_f64()
    );
    let _ = writeln!(
        out,
        "| Profile | MG Win% | Mean len (s) | Rounds | Eff RPM | Peak Heat | Overheat (s) | Jammed (s) | Atk Cas | Atk Pinned-s |"
    );
    let _ = writeln!(
        out,
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for (idx, profile) in PROFILES.iter().enumerate() {
        let runs: Vec<&RunStats> = results
            .iter()
            .filter(|(p, _)| *p == idx)
            .map(|(_, r)| r)
            .collect();
        let n = runs.len().max(1) as f64;
        let mean = |f: fn(&RunStats) -> f64| runs.iter().map(|r| f(r)).sum::<f64>() / n;
        let mean_len = mean(|r| r.elapsed);
        let mean_rounds = mean(|r| r.rounds_fired as f64);
        let eff_rpm = if mean_len > 0.1 {
            mean_rounds / mean_len * 60.0
        } else {
            0.0
        };
        let _ = writeln!(
            out,
            "| {} | {:5.1}% | {:5.1} | {:6.1} | {:6.1} | {:5.1} | {:5.1} | {:5.1} | {:5.1} | {:6.0} |",
            profile.name,
            mean(|r| r.mg_wins as f64) * 100.0,
            mean_len,
            mean_rounds,
            eff_rpm,
            mean(|r| r.peak_heat),
            mean(|r| r.overheat_seconds),
            mean(|r| r.jammed_seconds),
            mean(|r| r.attacker_casualties as f64),
            mean(|r| r.attacker_pinned_seconds),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mg_study_profiles_all_validate_and_run_deterministically() {
        for p in PROFILES {
            let sc = build_scenario(p, 1);
            let v = validate_skirmish_scenario(&sc, true);
            assert!(v.valid, "{}: {:?}", p.name, v.issues);
        }
        let a = run_one(PROFILES[0], 3);
        let b = run_one(PROFILES[0], 3);
        assert_eq!(a.rounds_fired, b.rounds_fired);
        assert!(a.rounds_fired > 100);
    }
}
