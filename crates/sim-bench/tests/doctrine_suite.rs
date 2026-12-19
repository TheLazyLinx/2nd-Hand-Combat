//! Multi-seed doctrine suite: each doctrine setting must change measured behaviour across seeds,
//! and the standard scenarios' outcome fingerprints must match `fingerprints.json`.

use sim_bench::doctrine_suite::{
    fingerprints_from_reports, load_fingerprints, run_scenario, run_standard_suite,
    standard_scenarios, DEFAULT_SEEDS,
};
use sim_bench::metrics::{run_battle_metrics, RunMetrics};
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
    let exposed_advancing_share = |r: &sim_bench::metrics::RunMetrics| {
        let f = r.faction(0);
        let adv = *f.behavior_ticks.get("advancing").unwrap_or(&0);
        if adv == 0 {
            0.0
        } else {
            f.exposed_advancing_ticks as f64 / adv as f64
        }
    };
    let lower_exposed_share = protected
        .runs
        .iter()
        .zip(&fastest.runs)
        .filter(|(p, f)| exposed_advancing_share(p) < exposed_advancing_share(f))
        .count();
    let higher_cover = protected
        .runs
        .iter()
        .zip(&fastest.runs)
        .filter(|(p, f)| p.faction(0).cover_share() > f.faction(0).cover_share())
        .count();
    assert!(
        lower_exposed_share * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected Protected to have a lower exposed advancing share than Fastest in >= 80% of seeds, got {lower_exposed_share}/{} (protected mean exposed {:.1} vs fastest {:.1})",
        DEFAULT_SEEDS.len(),
        protected.mean_exposed_advancing_f0,
        fastest.mean_exposed_advancing_f0,
    );
    assert!(
        higher_cover * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected Protected to have a higher cover share than Fastest in >= 80% of seeds, got {higher_cover}/{} (protected mean cover {:.1}% vs fastest {:.1}%)",
        DEFAULT_SEEDS.len(),
        protected.mean_cover_share_f0 * 100.0,
        fastest.mean_cover_share_f0 * 100.0,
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
    /// `fallbackHp` of the `fallback_high` fixture (`doctrine_suite/scenarios.rs`).
    const FALLBACK_HP: f64 = 80.0;
    let high = run_scenario(&scenario("fallback_high"), DEFAULT_SEEDS);
    let none = run_scenario(&scenario("fallback_none"), DEFAULT_SEEDS);
    let retreat_share = |r: &RunMetrics| {
        r.faction(0).behavior_share("falling_back") + r.faction(0).behavior_share("defending")
    };
    // The threshold acts only on a man hit but still upright: in a seed whose first hits put
    // every French soldier down outright (ADR 0031 §1) nobody is left to fall back.
    let applicable: Vec<(&RunMetrics, &RunMetrics)> = high
        .runs
        .iter()
        .zip(&none.runs)
        .filter(|(h, _)| {
            h.faction(0)
                .walking_wounded_min_hp
                .is_some_and(|hp| hp < FALLBACK_HP)
        })
        .collect();
    assert!(
        applicable.len() * 2 >= DEFAULT_SEEDS.len(),
        "expected walking wounded below fallbackHp in at least half the seeds, got {}/{}",
        applicable.len(),
        DEFAULT_SEEDS.len()
    );
    let more_retreat = applicable
        .iter()
        .filter(|(h, n)| retreat_share(h) > retreat_share(n) + 0.05)
        .count();
    assert!(
        more_retreat * 10 >= applicable.len() * 8,
        "expected fallback_high to spend more time falling back/defending in >= 80% of the seeds where it can act, got {more_retreat}/{}",
        applicable.len()
    );
    let mean_falling_back = |runs: &[RunMetrics]| {
        runs.iter()
            .map(|r| r.faction(0).behavior_share("falling_back"))
            .sum::<f64>()
            / runs.len() as f64
    };
    let (high_mean, none_mean) = (mean_falling_back(&high.runs), mean_falling_back(&none.runs));
    assert!(
        high_mean > none_mean + 0.10,
        "expected fallback_high to fall back clearly more over all seeds, got {high_mean:.3} vs {none_mean:.3}"
    );
}

#[test]
fn fire_while_moving_increases_shots_while_advancing_across_seeds() {
    let on = run_scenario(&scenario("fire_on_move_on"), DEFAULT_SEEDS);
    let off = run_scenario(&scenario("fire_on_move_off"), DEFAULT_SEEDS);
    assert!(
        off.runs
            .iter()
            .all(|r| r.faction(0).shots_in_behavior("advancing") == 0),
        "fire_on_move_off must not fire shots while advancing"
    );
    let more_advancing_shots = on
        .runs
        .iter()
        .zip(&off.runs)
        .filter(|(a, b)| {
            a.faction(0).shots_in_behavior("advancing")
                > b.faction(0).shots_in_behavior("advancing")
        })
        .count();
    let on_adv_mean = on
        .runs
        .iter()
        .map(|r| r.faction(0).shots_in_behavior("advancing") as f64)
        .sum::<f64>()
        / on.runs.len() as f64;
    let off_adv_mean = off
        .runs
        .iter()
        .map(|r| r.faction(0).shots_in_behavior("advancing") as f64)
        .sum::<f64>()
        / off.runs.len() as f64;
    assert!(
        more_advancing_shots * 10 >= DEFAULT_SEEDS.len() * 8,
        "expected fire_on_move_on to fire more advancing shots than fire_on_move_off in >= 80% of seeds, got {more_advancing_shots}/{} (advancing mean {:.1} vs {:.1}; total mean {:.1} vs {:.1})",
        DEFAULT_SEEDS.len(),
        on_adv_mean,
        off_adv_mean,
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
    //    (c) each soldier inherits the same doctrine through a two-level group chain with no
    //        sharing partners (co-grouped allies intentionally share contacts).
    let preset_seeds = [1_u32, 2, 3];
    for preset in &cat.maps {
        for &seed in &preset_seeds {
            let build_preset = |unit_overrides: DoctrineOverrides, with_groups: bool| {
                let groups = if with_groups {
                    let mut out = Vec::new();
                    let mut gid = 1_u32;
                    for (uid, faction) in [(1, 0), (2, 0), (3, 1), (4, 1)] {
                        let root = gid;
                        gid += 1;
                        let leaf = gid;
                        gid += 1;
                        out.push(GroupDefinition {
                            id: root,
                            name: format!("Platoon {uid}"),
                            faction,
                            parent: None,
                            leader: None,
                            doctrine: DoctrineOverrides {
                                engagement_distance: Some(default_doctrine.engagement_distance),
                                ..DoctrineOverrides::default()
                            },
                            standing_plan: None,
                        });
                        out.push(GroupDefinition {
                            id: leaf,
                            name: format!("Element {uid}"),
                            faction,
                            parent: Some(root),
                            leader: Some(uid),
                            doctrine: DoctrineOverrides {
                                fallback_hp: Some(default_doctrine.fallback_hp),
                                ..DoctrineOverrides::default()
                            },
                            standing_plan: None,
                        });
                    }
                    out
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
                            position: Point { x: 18.5, y: 30.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(2),
                            loadout: None,
                            ..Default::default()
                        },
                        UnitPlacement {
                            id: 2,
                            faction: 0,
                            definition_id: "infantry".into(),
                            position: Point { x: 18.5, y: 50.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(4),
                            loadout: None,
                            ..Default::default()
                        },
                        UnitPlacement {
                            id: 3,
                            faction: 1,
                            definition_id: "infantry".into(),
                            position: Point { x: 108.5, y: 30.5 },
                            doctrine: unit_overrides.clone(),
                            group: with_groups.then_some(6),
                            loadout: None,
                            ..Default::default()
                        },
                        UnitPlacement {
                            id: 4,
                            faction: 1,
                            definition_id: "infantry".into(),
                            position: Point { x: 108.5, y: 50.5 },
                            doctrine: unit_overrides,
                            group: with_groups.then_some(8),
                            loadout: None,
                            ..Default::default()
                        },
                    ],
                    objective_zones: vec![],
                    emplaced_weapons: vec![],
                    officer_mode: None,
                    time_limit: Some(180.0),
                }
            };

            let v3_migrated =
                run_battle_metrics(build_preset(default_doctrine.clone().into(), false), 1200);
            let v4_default =
                run_battle_metrics(build_preset(DoctrineOverrides::default(), false), 1200);
            // Morale casualty notice and leadership depend on group membership, so compare
            // grouped explicit overrides against grouped two-level inheritance directly.
            let v4_grouped_explicit =
                run_battle_metrics(build_preset(default_doctrine.clone().into(), true), 1200);
            let v4_grouped_inherited =
                run_battle_metrics(build_preset(DoctrineOverrides::default(), true), 1200);

            assert_eq!(
                v3_migrated.fingerprint, v4_default.fingerprint,
                "preset `{}` seed {seed}: v3-migrated explicit overrides differed from v4 defaults",
                preset.id
            );
            assert_eq!(
                v4_grouped_explicit.fingerprint, v4_grouped_inherited.fingerprint,
                "preset `{}` seed {seed}: v4 two-level group inheritance differed from grouped explicit baseline",
                preset.id
            );
        }
    }

    // 2. Every standard doctrine scenario produces bit-identical fingerprints when per-unit
    //    doctrines are hoisted into faction overrides and two-level group chains.
    for std_scenario in standard_scenarios() {
        for &seed in &[1_u32, 2, 3] {
            let baseline_scenario = (std_scenario.build)(seed);
            let baseline = run_battle_metrics(baseline_scenario.clone(), 1200);

            // (a) Faction-level inheritance (ungrouped):
            let mut faction_inherited = baseline_scenario.clone();
            for faction in &mut faction_inherited.factions {
                if let Some(sample) = faction_inherited
                    .units
                    .iter()
                    .find(|u| u.faction == faction.id)
                    .cloned()
                {
                    faction.doctrine = sample.doctrine.clone();
                    for u in &mut faction_inherited.units {
                        if u.faction == faction.id && u.doctrine == sample.doctrine {
                            u.doctrine = DoctrineOverrides::default();
                        }
                    }
                }
            }
            let faction_run = run_battle_metrics(faction_inherited, 1200);
            assert_eq!(
                baseline.fingerprint, faction_run.fingerprint,
                "standard scenario `{}` seed {seed}: faction-level v4 inheritance changed outcome fingerprint",
                std_scenario.name
            );

            // (b) Two-level group inheritance compared against the same group structure with explicit unit overrides:
            let mut grouped_explicit = baseline_scenario.clone();
            let mut inherited = baseline_scenario.clone();
            let mut next_group_id = 1_u32;
            for idx in 0..inherited.units.len() {
                let sample = inherited.units[idx].doctrine.clone();
                let uid = inherited.units[idx].id;
                let faction = inherited.units[idx].faction;
                let root_id = next_group_id;
                next_group_id += 1;
                let leaf_id = next_group_id;
                next_group_id += 1;
                grouped_explicit.groups.push(GroupDefinition {
                    id: root_id,
                    name: format!("Platoon #{uid}"),
                    faction,
                    parent: None,
                    leader: None,
                    doctrine: DoctrineOverrides::default(),
                    standing_plan: None,
                });
                grouped_explicit.groups.push(GroupDefinition {
                    id: leaf_id,
                    name: format!("Element #{uid}"),
                    faction,
                    parent: Some(root_id),
                    leader: Some(uid),
                    doctrine: DoctrineOverrides::default(),
                    standing_plan: None,
                });
                grouped_explicit.units[idx].group = Some(leaf_id);

                inherited.groups.push(GroupDefinition {
                    id: root_id,
                    name: format!("Platoon #{uid}"),
                    faction,
                    parent: None,
                    leader: None,
                    doctrine: DoctrineOverrides {
                        engagement_distance: sample.engagement_distance,
                        fallback_hp: sample.fallback_hp,
                        position_preference: sample.position_preference,
                        route_preference: sample.route_preference,
                        ..DoctrineOverrides::default()
                    },
                    standing_plan: None,
                });
                inherited.groups.push(GroupDefinition {
                    id: leaf_id,
                    name: format!("Element #{uid}"),
                    faction,
                    parent: Some(root_id),
                    leader: Some(uid),
                    doctrine: DoctrineOverrides {
                        grenades: sample.grenades.clone(),
                        medical: sample.medical.clone(),
                        out_of_ammo_behavior: sample.out_of_ammo_behavior,
                        fire_while_moving: sample.fire_while_moving,
                        fire_while_rushing: sample.fire_while_rushing,
                        ..DoctrineOverrides::default()
                    },
                    standing_plan: None,
                });
                inherited.units[idx].group = Some(leaf_id);
                inherited.units[idx].doctrine = DoctrineOverrides::default();
            }

            let grouped_baseline = run_battle_metrics(grouped_explicit, 1200);
            let inherited_run = run_battle_metrics(inherited, 1200);
            assert_eq!(
                grouped_baseline.fingerprint, inherited_run.fingerprint,
                "standard scenario `{}` seed {seed}: inherited v4 group chain changed outcome fingerprint",
                std_scenario.name
            );
        }
    }
}
