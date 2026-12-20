//! Rifle accuracy check against Hitchman, ORO-T-160 (1952), tables A1–A2: prone riflemen at
//! 205 yards (187.5 m) firing once at each 3 s exposure of a head-and-torso silhouette. Ordinary
//! (lowest-qualification) soldiers hit 31 of 144 (21.5%) firing individually; experts 58 of 144
//! (40.3%). Hits count on the silhouette only.
//!
//! The fixture: a 1914 rifleman lying prone, holding with aimed fire. His target stands behind a
//! 0.8 m wall, so only his head and torso show, and is out of sight behind a 2.5 m wall until he
//! appears for 3 s (or 10 s, to see when each tempo fires), moved there at once like a pop-up
//! target (`Battle::bench_place`). A man only just shown draws the hurried shot whatever the
//! tempo (ADR 0026), so steady fire at a man long in view is measured by `range1914` instead. The
//! trials' men watched known lanes and fired at repeated exposures in them. With `lane_known` the
//! target has shown once before at the same spot, 10 s earlier and uncounted, so the rifleman's
//! sights are already laid on it (ADR 0026, laid-on amendment), and he has identified the target
//! each time he appears (`Battle::bench_identify`). Otherwise he sees him for the first time and
//! must spot him unaided. One trial per seed; the first round fired during the counted exposure
//! counts, hit or miss. The target is kept unhurt and calm.
//!
//! Invariant: scenario data and two bench hooks; nothing here changes how a soldier aims or
//! shoots.

use crate::range1914::Arm;
use sim_core::*;
use std::fmt::Write as _;

const SHOOTER: u32 = 1;
const TARGET: u32 = 2;
const TICK_S: f64 = 0.05;
pub const RANGE_M: f64 = 187.5;
pub const EXPOSURE_S: f64 = 3.0;
/// The longer exposure of the diagnostic rows.
pub const LONG_S: f64 = 10.0;
/// On a known lane, the target first shows this long after the start, once the rifleman has
/// settled; the counted exposure begins at `APPEARS_AT_S`.
const LANE_SHOWN_AT_S: f64 = 10.0;
const APPEARS_AT_S: f64 = 25.0;
const SHOOTER_AT: Point = Point { x: 20.5, y: 60.5 };
/// The exposed and hidden spots, 15 m apart along the target line.
const SHOWN: Point = Point {
    x: SHOOTER_AT.x + RANGE_M,
    y: SHOOTER_AT.y,
};
const HIDDEN: Point = Point {
    x: SHOOTER_AT.x + RANGE_M,
    y: SHOOTER_AT.y + 15.0,
};

/// One exposure: whether he fired during it, after how long, and whether he hit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exposure {
    pub fired: bool,
    pub hit: bool,
    pub shot_after_s: f64,
}

fn holding(engagement: f64, posture: FirePosture, tempo: FireTempo) -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Hold),
        engagement_distance: Some(engagement),
        fire_posture: Some(posture),
        fire_tempo: Some(tempo),
        tempo_latitude: Some(TempoLatitude::Strict),
        fire_at_suspected: Some(false),
        ..Default::default()
    }
}

/// A one-cell wall `height` metres tall, 2 m in front of `at` on the rifleman's side, `span`
/// cells long across the line of fire.
fn wall_before(at: Point, span: u32, height: f64) -> Obstacle {
    Obstacle {
        x: at.x as u32 - 2,
        y: at.y as u32 - span / 2,
        width: 1,
        height: span,
        height_metres: height,
    }
}

pub fn scenario(arm: Arm, tempo: FireTempo, seed: u32) -> Scenario {
    let (own, enemy) = arm.factions();
    let infantry = |f: u32| {
        if f == 0 {
            "fr-infantry-1914"
        } else {
            "de-infantry-1914"
        }
    };
    let mut map = ArenaMap::flat(384, 256);
    map.obstacles.push(wall_before(SHOWN, 5, 0.8));
    map.obstacles.push(wall_before(HIDDEN, 9, 2.5));
    Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            UnitPlacement {
                id: SHOOTER,
                faction: own,
                definition_id: infantry(own).into(),
                position: SHOOTER_AT,
                doctrine: holding(RANGE_M + 50.0, FirePosture::Prone, tempo),
                ..Default::default()
            },
            UnitPlacement {
                id: TARGET,
                faction: enemy,
                definition_id: infantry(enemy).into(),
                position: HIDDEN,
                doctrine: holding(2.0, FirePosture::Standing, FireTempo::Aimed),
                loadout: Some(UnitLoadout::Inline { entries: vec![] }),
                ..Default::default()
            },
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    }
}

/// One trial condition: lane known or not, his fire tempo, and how long the target shows.
#[derive(Clone, Copy, Debug)]
pub struct Trial {
    pub lane_known: bool,
    pub tempo: FireTempo,
    pub exposure_s: f64,
}

pub fn run_exposure(arm: Arm, trial: Trial, seed: u32) -> Exposure {
    let mut battle =
        Battle::new(scenario(arm, trial.tempo, seed)).expect("Hitchman fixture starts");
    battle.record_shots(true);
    let lane_known = trial.lane_known;
    let appears = (APPEARS_AT_S / TICK_S) as u32;
    let gone = appears + (trial.exposure_s / TICK_S) as u32;
    let lane_from = (LANE_SHOWN_AT_S / TICK_S) as u32;
    let lane_until = lane_from + (EXPOSURE_S / TICK_S) as u32;
    let mut out = Exposure::default();
    for tick in 0..gone + 20 {
        let shown = (appears..gone).contains(&tick);
        let lane = lane_known && (lane_from..lane_until).contains(&tick);
        battle.bench_place(TARGET, if shown || lane { SHOWN } else { HIDDEN });
        battle.bench_keep_unhurt(TARGET, true);
        if lane_known && (tick == appears || tick == lane_from) {
            battle.bench_identify(SHOOTER, TARGET);
        }
        battle.step();
        for r in battle.take_shot_records() {
            if r.shooter_id != SHOOTER || out.fired || !shown {
                continue;
            }
            out.fired = true;
            out.hit = r.hit_unit_id == Some(TARGET);
            out.shot_after_s = f64::from(r.tick.saturating_sub(appears)) * TICK_S;
        }
    }
    out
}

/// Runs one exposure per seed on worker threads, in seed order.
fn run_seeds(arm: Arm, trial: Trial, seeds: &[u32]) -> Vec<Exposure> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let chunk = seeds.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = seeds
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|&s| run_exposure(arm, trial, s))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    })
}

/// The markdown report: per rifle and lane condition, hits per round fired over `seeds`.
pub fn format_report(seeds: &[u32]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Hitchman check: one shot per 3 s head-and-torso exposure at 187.5 m\n\n\
         Hitchman, ORO-T-160 (1952), tables A1–A2: prone riflemen, individual fire. Ordinary soldiers hit 31/144 (21.5%), experts 58/144 (40.3%). \
         Here a 1914 rifleman lies prone with aimed fire; the target shows head and torso over a 0.8 m wall for 3 s, once per trial (seeds {}–{}). \
         *Known lane*: as in the trials, the target has shown once before at the same spot (10 s earlier, uncounted), so his sights are laid on it, and he identifies the target where he appears. *Unaided*: he sees him for the first time and must spot him. \
         The rows below the trial protocol show the target for {LONG_S:.0} s instead, at each fire tempo. A man only just shown draws the hurried shot whatever the tempo (ADR 0026), so aimed and deliberate fire the same first shot; `range1914` measures steady fire at a man long in view.\n\n\
         | Rifle | Lane | Tempo | Exposure (s) | Exposures | Fired | Hits / rounds | Median shot after (s) |\n\
         | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |",
        seeds.first().copied().unwrap_or(0),
        seeds.last().copied().unwrap_or(0),
    );
    let trial = |lane_known, tempo, exposure_s| Trial {
        lane_known,
        tempo,
        exposure_s,
    };
    let trials = [
        trial(true, FireTempo::Aimed, EXPOSURE_S),
        trial(false, FireTempo::Aimed, EXPOSURE_S),
        trial(true, FireTempo::Rapid, LONG_S),
        trial(true, FireTempo::Aimed, LONG_S),
        trial(true, FireTempo::Deliberate, LONG_S),
    ];
    for arm in [Arm::Lebel, Arm::Gewehr] {
        for t in trials {
            let runs = run_seeds(arm, t, seeds);
            let fired = runs.iter().filter(|e| e.fired).count();
            let hits = runs.iter().filter(|e| e.hit).count();
            let mut after: Vec<f64> = runs
                .iter()
                .filter(|e| e.fired)
                .map(|e| e.shot_after_s)
                .collect();
            after.sort_by(f64::total_cmp);
            let median = after
                .get(after.len() / 2)
                .map_or("–".to_string(), |m| format!("{m:.2}"));
            let rate = if fired > 0 {
                format!(
                    "{hits}/{fired} ({:.1}%)",
                    100.0 * hits as f64 / fired as f64
                )
            } else {
                "–".into()
            };
            let _ = writeln!(
                out,
                "| {} | {} | {:?} | {:.0} | {} | {} | {} | {} |",
                arm.label(),
                if t.lane_known {
                    "known lane"
                } else {
                    "unaided"
                },
                t.tempo,
                t.exposure_s,
                runs.len(),
                fired,
                rate,
                median
            );
        }
    }
    out
}
