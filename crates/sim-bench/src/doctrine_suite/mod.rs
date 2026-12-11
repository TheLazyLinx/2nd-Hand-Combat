//! Standard doctrine scenario suite, multi-seed reporting, and outcome fingerprints.
//! `mod.rs` holds the suite table, runs, fingerprint I/O, and the Markdown report; `scenarios.rs`
//! the controlled scenario builders.

use crate::metrics::{fnv1a_update, run_battle_metrics, RunMetrics};
use serde::{Deserialize, Serialize};
use sim_core::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

mod scenarios;
use scenarios::*;

pub const DEFAULT_SEEDS: &[u32] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
const MAX_TICKS: u32 = 1200; // 60 s simulated limit per standard scenario

#[derive(Clone, Debug)]
pub struct StandardScenario {
    pub name: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub build: fn(u32) -> Scenario,
}

#[derive(Clone, Debug)]
pub struct SuiteReport {
    pub name: String,
    pub group: String,
    pub seeds: Vec<u32>,
    pub runs: Vec<RunMetrics>,
    pub win_rate_f0: f64,
    pub win_rate_f1: f64,
    pub draw_rate: f64,
    pub mean_elapsed: f64,
    pub mean_shots_f0: f64,
    pub mean_damage_taken_f0: f64,
    pub mean_cover_share_f0: f64,
    pub mean_protection_f0: f64,
    pub mean_veg_share_f0: f64,
    pub mean_exposed_advancing_f0: f64,
    pub mean_behavior_f0: BTreeMap<String, f64>,
    pub mean_item_uses_f0: BTreeMap<String, f64>,
    pub suite_fingerprint: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FingerprintFile {
    pub seeds: Vec<u32>,
    pub scenarios: BTreeMap<String, String>,
}

pub fn standard_scenarios() -> Vec<StandardScenario> {
    vec![
        StandardScenario {
            name: "engagement_short",
            group: "engagement",
            description: "1v1 open arena (220 m), F0 engagement_distance=180 m",
            build: engagement_short,
        },
        StandardScenario {
            name: "engagement_long",
            group: "engagement",
            description: "1v1 open arena (220 m), F0 engagement_distance=230 m",
            build: engagement_long,
        },
        StandardScenario {
            name: "position_cover",
            group: "position",
            description: "2v2 cover + woodland (150 m), F0 Cover preference",
            build: position_cover,
        },
        StandardScenario {
            name: "position_balanced",
            group: "position",
            description: "2v2 cover + woodland (150 m), F0 Balanced preference",
            build: position_balanced,
        },
        StandardScenario {
            name: "position_concealment",
            group: "position",
            description: "2v2 cover + woodland (150 m), F0 Concealment preference",
            build: position_concealment,
        },
        StandardScenario {
            name: "route_protected",
            group: "route",
            description: "2v2 open lane vs parapet flank (40 m), F0 Protected route",
            build: route_protected,
        },
        StandardScenario {
            name: "route_fastest",
            group: "route",
            description: "2v2 open lane vs parapet flank (40 m), F0 Fastest route",
            build: route_fastest,
        },
        StandardScenario {
            name: "grenades_any_safe",
            group: "grenades",
            description: "2v3 cluster within 6 m, F0 AnySafeTarget grenades",
            build: grenades_any_safe,
        },
        StandardScenario {
            name: "grenades_never",
            group: "grenades",
            description: "2v3 cluster within 6 m, F0 Never grenades",
            build: grenades_never,
        },
        StandardScenario {
            name: "medical_low_health",
            group: "medical",
            description: "2v2 cover duel (58 m), F0 LowHealth medical (80% HP)",
            build: medical_low_health,
        },
        StandardScenario {
            name: "medical_never",
            group: "medical",
            description: "2v2 cover duel (58 m), F0 Never medical",
            build: medical_never,
        },
        StandardScenario {
            name: "fallback_high",
            group: "fallback",
            description: "2v2 near walls (50 m), F0 fallback_hp=80%",
            build: fallback_high,
        },
        StandardScenario {
            name: "fallback_none",
            group: "fallback",
            description: "2v2 near walls (50 m), F0 fallback_hp=0%",
            build: fallback_none,
        },
        StandardScenario {
            name: "fire_on_move_on",
            group: "fire_on_move",
            description: "2v2 assault closing 70 m -> 20 m, F0 fire_while_moving=true",
            build: fire_on_move_on,
        },
        StandardScenario {
            name: "fire_on_move_off",
            group: "fire_on_move",
            description: "2v2 assault closing 70 m -> 20 m, F0 fire_while_moving=false",
            build: fire_on_move_off,
        },
    ]
}

pub fn run_scenario(spec: &StandardScenario, seeds: &[u32]) -> SuiteReport {
    let runs: Vec<RunMetrics> = seeds
        .iter()
        .map(|&seed| run_battle_metrics((spec.build)(seed), MAX_TICKS))
        .collect();
    let n = runs.len().max(1) as f64;
    let wins_f0 = runs.iter().filter(|r| r.winner == Some(0)).count() as f64;
    let wins_f1 = runs.iter().filter(|r| r.winner == Some(1)).count() as f64;
    let draws = runs.iter().filter(|r| r.winner.is_none()).count() as f64;

    let mut behavior_sums: BTreeMap<String, f64> = BTreeMap::new();
    let mut item_sums: BTreeMap<String, f64> = BTreeMap::new();
    let mut suite_hash: u64 = 0xcbf2_9ce4_8422_2325;

    for r in &runs {
        suite_hash = fnv1a_update(suite_hash, &r.seed.to_le_bytes());
        suite_hash = fnv1a_update(suite_hash, &r.fingerprint.to_le_bytes());
        let f0 = r.faction(0);
        for key in [
            "searching",
            "investigating",
            "advancing",
            "engaging",
            "falling_back",
            "defending",
        ] {
            *behavior_sums.entry(key.into()).or_default() += f0.behavior_share(key);
        }
        for (item, &count) in &f0.item_uses {
            *item_sums.entry(item.clone()).or_default() += count as f64;
        }
    }

    for v in behavior_sums.values_mut() {
        *v /= n;
    }
    for v in item_sums.values_mut() {
        *v /= n;
    }

    SuiteReport {
        name: spec.name.into(),
        group: spec.group.into(),
        seeds: seeds.to_vec(),
        win_rate_f0: wins_f0 / n,
        win_rate_f1: wins_f1 / n,
        draw_rate: draws / n,
        mean_elapsed: runs.iter().map(|r| r.elapsed).sum::<f64>() / n,
        mean_shots_f0: runs
            .iter()
            .map(|r| r.faction(0).shots_fired as f64)
            .sum::<f64>()
            / n,
        mean_damage_taken_f0: runs.iter().map(|r| r.faction(0).damage_taken).sum::<f64>() / n,
        mean_cover_share_f0: runs.iter().map(|r| r.faction(0).cover_share()).sum::<f64>() / n,
        mean_protection_f0: runs
            .iter()
            .map(|r| r.faction(0).mean_protection())
            .sum::<f64>()
            / n,
        mean_veg_share_f0: runs
            .iter()
            .map(|r| r.faction(0).vegetation_share())
            .sum::<f64>()
            / n,
        mean_exposed_advancing_f0: runs
            .iter()
            .map(|r| r.faction(0).exposed_advancing_ticks as f64)
            .sum::<f64>()
            / n,
        mean_behavior_f0: behavior_sums,
        mean_item_uses_f0: item_sums,
        suite_fingerprint: format!("{suite_hash:016x}"),
        runs,
    }
}

pub fn run_standard_suite(seeds: &[u32]) -> Vec<SuiteReport> {
    standard_scenarios()
        .iter()
        .map(|spec| run_scenario(spec, seeds))
        .collect()
}

pub fn fingerprints_from_reports(reports: &[SuiteReport], seeds: &[u32]) -> FingerprintFile {
    let mut scenarios = BTreeMap::new();
    for report in reports {
        scenarios.insert(report.name.clone(), report.suite_fingerprint.clone());
    }
    FingerprintFile {
        seeds: seeds.to_vec(),
        scenarios,
    }
}

pub fn load_fingerprints(path: &Path) -> Result<FingerprintFile, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", path.display()))
}

pub fn save_fingerprints(path: &Path, file: &FingerprintFile) -> Result<(), String> {
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())? + "\n";
    fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn format_markdown_report(reports: &[SuiteReport]) -> String {
    let mut out = String::new();
    out.push_str("| Scenario | F0 Win% | Draw% | Time (s) | Shots | Dmg Taken | Cover% | Veg% | Adv/Eng/FB% | Items (G/M) | Fingerprint |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |\n");
    for r in reports {
        let adv = r.mean_behavior_f0.get("advancing").copied().unwrap_or(0.0) * 100.0;
        let eng = r.mean_behavior_f0.get("engaging").copied().unwrap_or(0.0) * 100.0;
        let fb = (r
            .mean_behavior_f0
            .get("falling_back")
            .copied()
            .unwrap_or(0.0)
            + r.mean_behavior_f0.get("defending").copied().unwrap_or(0.0))
            * 100.0;
        let gren = r
            .mean_item_uses_f0
            .get("frag-grenade")
            .copied()
            .unwrap_or(0.0);
        let med = r
            .mean_item_uses_f0
            .get("medical-supply")
            .copied()
            .unwrap_or(0.0);
        out.push_str(&format!(
            "| {} | {:5.1}% | {:5.1}% | {:5.1} | {:5.1} | {:5.1} | {:5.1}% | {:5.1}% | {:2.0}/{:2.0}/{:2.0} | {:.1}/{:.1} | `{}` |\n",
            r.name,
            r.win_rate_f0 * 100.0,
            r.draw_rate * 100.0,
            r.mean_elapsed,
            r.mean_shots_f0,
            r.mean_damage_taken_f0,
            r.mean_cover_share_f0 * 100.0,
            r.mean_veg_share_f0 * 100.0,
            adv,
            eng,
            fb,
            gren,
            med,
            r.suite_fingerprint
        ));
    }
    out
}
