use sim_bench::doctrine_suite::{
    fingerprints_from_reports, load_fingerprints, run_scenario, run_standard_suite,
    standard_scenarios, DEFAULT_SEEDS,
};
use sim_bench::metrics::run_battle_metrics;
use sim_core::{
    catalog, default_factions, DoctrineOverrides, GroupDefinition, Point, Scenario, UnitPlacement,
};
use std::path::Path;

fn scenario(name: &str) -> sim_bench::doctrine_suite::StandardScenario {
    standard_scenarios()
        .into_iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("unknown standard scenario `{name}`"))
}

#[test]
fn engagement_distance_changes_first_firing_position_across_seeds() {
    let short = run_scenario(&scenario("engagement_short"), DEFAULT_SEEDS);
    let long = run_scenario(&scenario("engagement_long"), DEFAULT_SEEDS);
    let closer_count = short
        .runs
        .iter()
        .zip(&long.runs)
        .filter(|(s, l)| {
            match (
                s.faction(0).mean_first_shot_x(),
                l.faction(0).mean_first_shot_x(),
            ) {
                (Some(sx), Some(lx)) => sx > lx + 2.0,
                _ => false,
            }
        })
        .count();
    assert!(
        closer_count * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected engagement_short to fire closer in >= 80% of seeds, got {closer_count}/{}",
        DEFAULT_SEEDS.len()
    );
}

#[test]
fn position_preference_separates_cover_and_concealment_across_seeds() {
    let cover = run_scenario(&scenario("position_cover"), DEFAULT_SEEDS);
    let balanced = run_scenario(&scenario("position_balanced"), DEFAULT_SEEDS);
    let concealment = run_scenario(&scenario("position_concealment"), DEFAULT_SEEDS);

    let cover_more_protected_than_concealment = cover
        .runs
        .iter()
        .zip(&concealment.runs)
        .filter(|(c, con)| c.faction(0).mean_protection() > con.faction(0).mean_protection())
        .count();
    let concealment_more_veg_than_cover = concealment
        .runs
        .iter()
        .zip(&cover.runs)
        .filter(|(con, c)| con.faction(0).vegetation_share() > c.faction(0).vegetation_share())
        .count();
    assert!(
        cover_more_protected_than_concealment * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected Cover to exceed Concealment protection in >= 80% of seeds, got {cover_more_protected_than_concealment}/{} (cover mean {:.3} vs concealment {:.3}, balanced {:.3})",
        DEFAULT_SEEDS.len(),
        cover.mean_protection_f0,
        concealment.mean_protection_f0,
        balanced.mean_protection_f0,
    );
    assert!(
        concealment_more_veg_than_cover * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected Concealment to exceed Cover vegetation share in >= 80% of seeds, got {concealment_more_veg_than_cover}/{} (concealment {:.1}% vs cover {:.1}%)",
        DEFAULT_SEEDS.len(),
        concealment.mean_veg_share_f0 * 100.0,
        cover.mean_veg_share_f0 * 100.0,
    );
}

#[test]
fn protected_route_reduces_exposed_advancing_ticks_across_seeds() {
    let protected = run_scenario(&scenario("route_protected"), DEFAULT_SEEDS);
    let fastest = run_scenario(&scenario("route_fastest"), DEFAULT_SEEDS);
    let less_exposed = protected
        .runs
        .iter()
        .zip(&fastest.runs)
        .filter(|(p, f)| {
            p.faction(0).exposed_advancing_ticks < f.faction(0).exposed_advancing_ticks
        })
        .count();
    assert!(
        less_exposed * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected Protected to have fewer exposed advancing ticks than Fastest in >= 80% of seeds, got {less_exposed}/{} (protected mean {:.1} vs fastest {:.1})",
        DEFAULT_SEEDS.len(),
        protected.mean_exposed_advancing_f0,
        fastest.mean_exposed_advancing_f0,
    );
}

#[test]
fn grenade_policy_controls_grenade_usage_across_seeds() {
    let active = run_scenario(&scenario("grenades_any_safe"), DEFAULT_SEEDS);
    let never = run_scenario(&scenario("grenades_never"), DEFAULT_SEEDS);
    assert!(
        never
            .runs
            .iter()
            .all(|r| r.faction(0).item_use_count("frag-grenade") == 0),
        "grenades_never must never throw grenades"
    );
    let threw = active
        .runs
        .iter()
        .filter(|r| r.faction(0).item_use_count("frag-grenade") > 0)
        .count();
    assert!(
        threw * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected grenades_any_safe to throw grenades in >= 80% of seeds, got {threw}/{}",
        DEFAULT_SEEDS.len()
    );
}

#[test]
fn medical_policy_controls_medical_usage_across_seeds() {
    let active = run_scenario(&scenario("medical_low_health"), DEFAULT_SEEDS);
    let never = run_scenario(&scenario("medical_never"), DEFAULT_SEEDS);
    assert!(
        never
            .runs
            .iter()
            .all(|r| r.faction(0).item_use_count("medical-supply") == 0),
        "medical_never must never use medical supplies"
    );
    let healed = active
        .runs
        .iter()
        .filter(|r| r.faction(0).item_use_count("medical-supply") > 0)
        .count();
    assert!(
        healed * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected medical_low_health to use medical supplies in >= 80% of seeds, got {healed}/{}",
        DEFAULT_SEEDS.len()
    );
}

#[test]
fn fallback_threshold_increases_fallback_and_defending_share_across_seeds() {
    let high = run_scenario(&scenario("fallback_high"), DEFAULT_SEEDS);
    let none = run_scenario(&scenario("fallback_none"), DEFAULT_SEEDS);
    let more_retreat = high
        .runs
        .iter()
        .zip(&none.runs)
        .filter(|(h, n)| {
            let h_share = h.faction(0).behavior_share("falling_back")
                + h.faction(0).behavior_share("defending");
            let n_share = n.faction(0).behavior_share("falling_back")
                + n.faction(0).behavior_share("defending");
            h_share > n_share + 0.05
        })
        .count();
    assert!(
        more_retreat * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected fallback_high to spend more time falling back/defending in >= 80% of seeds, got {more_retreat}/{}",
        DEFAULT_SEEDS.len()
    );
}

#[test]
fn fire_while_moving_increases_shots_while_advancing_across_seeds() {
    let on = run_scenario(&scenario("fire_on_move_on"), DEFAULT_SEEDS);
    let off = run_scenario(&scenario("fire_on_move_off"), DEFAULT_SEEDS);
    let more_shots = on
        .runs
        .iter()
        .zip(&off.runs)
        .filter(|(a, b)| a.faction(0).shots_fired > b.faction(0).shots_fired)
        .count();
    assert!(
        more_shots * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected fire_on_move_on to fire more shots than fire_on_move_off in >= 80% of seeds, got {more_shots}/{} (mean {:.1} vs {:.1})",
        DEFAULT_SEEDS.len(),
        on.mean_shots_f0,
        off.mean_shots_f0
    );
}

#[test]
fn standard_doctrine_outcome_fingerprints_match_baseline() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fingerprints.json");
    let expected = load_fingerprints(&path).unwrap_or_else(|e| {
        panic!("Missing or unreadable baseline fingerprints ({e}). Run `npm run report:doctrine -- --update-fingerprints`.")
    });
    let reports = run_standard_suite(&expected.seeds);
    let actual = fingerprints_from_reports(&reports, &expected.seeds);
    if actual != expected {
        let mut diffs = Vec::new();
        for (name, exp_hash) in &expected.scenarios {
            let got = actual
                .scenarios
                .get(name)
                .map(String::as_str)
                .unwrap_or("<missing>");
            if got != exp_hash {
                diffs.push(format!("  {name}: expected {exp_hash}, got {got}"));
            }
        }
        for name in actual.scenarios.keys() {
            if !expected.scenarios.contains_key(name) {
                diffs.push(format!("  {name}: new scenario not in fingerprints.json"));
            }
        }
        panic!(
            "Standard doctrine outcome fingerprints changed!\n{}\n\
             If this behaviour change is intentional, run `npm run report:doctrine -- --update-fingerprints`, \
             inspect the before/after report, and document the change in your handoff (requires human approval).",
            diffs.join("\n")
        );
    }
}

#[test]
fn v4_migration_and_group_inheritance_preserve_preset_and_doctrine_fingerprints() {
    let cat = catalog();
    let default_doctrine = cat.default_doctrine;

    // 1. Every built-in preset map produces bit-identical fingerprints when:
    //    (a) every unit carries full v3-migrated explicit overrides,
    //    (b) every unit uses empty v4 overrides inheriting game defaults, and
    //    (c) units belong to a two-level group tree whose resolved doctrine equals the same values.
    let preset_seeds = [1_u32, 2, 3];
    for preset in &cat.maps {
        for &seed in &preset_seeds {
            let build_preset = |unit_overrides: DoctrineOverrides, with_groups: bool| {
                let groups = if with_groups {
                    vec![
                        GroupDefinition {
                            id: 1,
                            name: "1st Platoon".into(),
                            faction: 0,
                            parent: None,
                            leader: None,
                            doctrine: DoctrineOverrides {
                                engagement_distance: Some(default_doctrine.engagement_distance),
                                ..DoctrineOverrides::default()
                            },
                        },
                        GroupDefinition {
                            id: 2,
                            name: "Alpha Section".into(),
                            faction: 0,
                            parent: Some(1),
                            leader: Some(1),
                            doctrine: DoctrineOverrides {
                                fallback_hp: Some(default_doctrine.fallback_hp),
                                ..DoctrineOverrides::default()
                            },
                        },
                        GroupDefinition {
                            id: 3,
                            name: "Bravo Section".into(),
                            faction: 1,
                            parent: None,
                            leader: Some(4),
                            doctrine: DoctrineOverrides::default(),
                        },
                    ]
                } else {
                    vec![]
                };
                Scenario {
                    map: preset.map.clone(),
                    seed,
                    factions: default_factions(),
                    groups,
                    loadouts: vec![],
                    units: vec![
                        UnitPlacement {
                            id: 1,
                            faction: 0,
                            definition_id: "infantry".into(),
                            position: Point { x: 4.5, y: 7.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(2),
                            loadout: None,
                        },
                        UnitPlacement {
                            id: 2,
                            faction: 0,
                            definition_id: "infantry".into(),
                            position: Point { x: 4.5, y: 12.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(2),
                            loadout: None,
                        },
                        UnitPlacement {
                            id: 3,
                            faction: 1,
                            definition_id: "infantry".into(),
                            position: Point { x: 27.5, y: 7.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(3),
                            loadout: None,
                        },
                        UnitPlacement {
                            id: 4,
                            faction: 1,
                            definition_id: "infantry".into(),
                            position: Point { x: 27.5, y: 12.5 },
                            doctrine: unit_overrides,
                            group: with_groups.then_some(3),
                            loadout: None,
                        },
                    ],
                    time_limit: Some(180.0),
                }
            };

            let v3_migrated =
                run_battle_metrics(build_preset(default_doctrine.clone().into(), false), 1200);
            let v4_default =
                run_battle_metrics(build_preset(DoctrineOverrides::default(), false), 1200);
            let v4_grouped =
                run_battle_metrics(build_preset(DoctrineOverrides::default(), true), 1200);

            assert_eq!(
                v3_migrated.fingerprint, v4_default.fingerprint,
                "preset `{}` seed {seed}: v3-migrated explicit overrides differed from v4 defaults",
                preset.id
            );
            assert_eq!(
                v3_migrated.fingerprint, v4_grouped.fingerprint,
                "preset `{}` seed {seed}: v4 grouped inheritance differed from ungrouped baseline",
                preset.id
            );
        }
    }

    // 2. Every standard doctrine scenario produces bit-identical fingerprints when per-unit
    //    doctrines are hoisted into faction/group inheritance layers in a two-level group tree.
    for std_scenario in standard_scenarios() {
        for &seed in &[1_u32, 2, 3] {
            let baseline_scenario = (std_scenario.build)(seed);
            let baseline = run_battle_metrics(baseline_scenario.clone(), 1200);

            let mut inherited = baseline_scenario.clone();
            let mut next_group_id = 1_u32;
            for faction in &inherited.factions {
                let first_unit = inherited
                    .units
                    .iter()
                    .find(|u| u.faction == faction.id)
                    .cloned();
                let Some(sample) = first_unit else {
                    continue;
                };
                let root_id = next_group_id;
                next_group_id += 1;
                let leaf_id = next_group_id;
                next_group_id += 1;
                inherited.groups.push(GroupDefinition {
                    id: root_id,
                    name: format!("{} Platoon", faction.name),
                    faction: faction.id,
                    parent: None,
                    leader: None,
                    doctrine: DoctrineOverrides {
                        engagement_distance: sample.doctrine.engagement_distance,
                        fallback_hp: sample.doctrine.fallback_hp,
                        position_preference: sample.doctrine.position_preference,
                        route_preference: sample.doctrine.route_preference,
                        ..DoctrineOverrides::default()
                    },
                });
                inherited.groups.push(GroupDefinition {
                    id: leaf_id,
                    name: format!("{} Section", faction.name),
                    faction: faction.id,
                    parent: Some(root_id),
                    leader: Some(sample.id),
                    doctrine: DoctrineOverrides {
                        grenades: sample.doctrine.grenades.clone(),
                        medical: sample.doctrine.medical.clone(),
                        out_of_ammo_behavior: sample.doctrine.out_of_ammo_behavior,
                        fire_while_moving: sample.doctrine.fire_while_moving,
                        ..DoctrineOverrides::default()
                    },
                });
                for u in &mut inherited.units {
                    if u.faction == faction.id {
                        u.group = Some(leaf_id);
                        if u.doctrine == sample.doctrine {
                            u.doctrine = DoctrineOverrides::default();
                        }
                    }
                }
            }

            let inherited_run = run_battle_metrics(inherited, 1200);
            assert_eq!(
                baseline.fingerprint, inherited_run.fingerprint,
                "standard scenario `{}` seed {seed}: inherited v4 group tree changed outcome fingerprint",
                std_scenario.name
            );
        }
    }
}
