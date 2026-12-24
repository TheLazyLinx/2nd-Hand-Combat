//! Tests for `recognition`: a far man is a cue until watched long enough to identify him, only
//! consecutive checks count, movement and a revealing shot speed it, an identified man is
//! recognised again within the hold window, and the perception pass lists only identified men.

use super::*;
use crate::{
    definitions::catalog,
    perception::{observe_all_with_grid, SightMarks, Sighting},
    spatial::SpatialGrid,
    terrain::TerrainCache,
    types::*,
    world::WorldView,
};

const N: u32 = TUNING.sight_far_refresh_ticks;

fn at(x: f64) -> Point {
    Point { x, y: 10.5 }
}

/// A far detection with a fixed identification time; whether he is identified.
fn seen(
    rec: &mut Recognition,
    j: usize,
    pos: Point,
    tick: u32,
    id: impl FnOnce() -> f64,
    rate: f64,
) -> bool {
    rec.detect(j, pos, tick, id, rate, || 0.1).is_some()
}

/// Detections of unit 7 at `x` on `ticks`, with a fixed identification time; returns each result.
fn watch(rec: &mut Recognition, ticks: &[u32], x: f64, id_seconds: f64, rate: f64) -> Vec<bool> {
    ticks
        .iter()
        .map(|&t| seen(rec, 7, at(x), t, || id_seconds, rate))
        .collect()
}

#[test]
fn a_far_man_is_a_cue_until_watched_for_his_identification_time() {
    let mut rec = Recognition::default();
    // 2 s to identify; samples every 0.5 s: noticed at 0, identified after four more samples.
    let seen = watch(&mut rec, &[0, N, 2 * N, 3 * N, 4 * N], 200.5, 2.0, 1.0);
    assert_eq!(seen, [false, false, false, false, true]);
    assert_eq!(rec.cue(), None, "an identified man is no longer a cue");

    let mut rec = Recognition::default();
    watch(&mut rec, &[0, N], 200.5, 2.0, 1.0);
    assert_eq!(
        rec.cue(),
        Some(Cue {
            position: at(200.5),
            tick: N
        }),
        "until then he is a cue where he was last detected"
    );
}

#[test]
fn only_consecutive_checks_count_toward_identification() {
    let mut rec = Recognition::default();
    // Out of view on every other sample: each return is a fresh notice, nothing accumulates.
    let seen = watch(
        &mut rec,
        &[0, 2 * N, 4 * N, 6 * N, 8 * N, 10 * N],
        200.5,
        1.0,
        1.0,
    );
    assert!(seen.iter().all(|&s| !s), "{seen:?}");
    // Progress already made is kept across a gap: two half-second looks of a 1 s man identify.
    let mut rec = Recognition::default();
    let seen = watch(&mut rec, &[0, N, 5 * N, 6 * N], 200.5, 1.0, 1.0);
    assert_eq!(seen, [false, false, false, true]);
}

#[test]
fn a_moving_man_or_a_revealing_shot_halves_the_time() {
    let mut still = Recognition::default();
    assert_eq!(
        watch(&mut still, &[0, N, 2 * N], 200.5, 2.0, 1.0),
        [false, false, false]
    );
    let mut revealed = Recognition::default();
    assert_eq!(
        watch(&mut revealed, &[0, N, 2 * N], 200.5, 2.0, REVEALED_ID_RATE),
        [false, false, true]
    );
    let mut moving = Recognition::default();
    let seen: Vec<bool> = [0, N, 2 * N]
        .iter()
        .enumerate()
        .map(|(k, &t)| seen(&mut moving, 7, at(200.5 + k as f64), t, || 2.0, 1.0))
        .collect();
    assert_eq!(seen, [false, false, true]);
}

#[test]
fn a_man_who_fires_as_he_moves_is_identified_faster_than_one_who_fires_standing() {
    // While his shot reveals him he is checked every tick, in which he moves only 7 cm.
    let ticks = |step: f64| {
        let mut rec = Recognition::default();
        (0..200u32)
            .find(|&t| {
                let x = 200.5 + step * f64::from(t);
                seen(&mut rec, 7, at(x), t, || 2.0, REVEALED_ID_RATE)
            })
            .expect("identified in the end")
    };
    let standing = ticks(0.0);
    let walking = ticks(0.07);
    assert!(standing.abs_diff(2 * walking) <= 2, "{standing}, {walking}");
}

#[test]
fn an_identified_man_is_recognised_within_the_hold_and_otherwise_resumes_at_half() {
    let hold = (AIM_HOLD_SECONDS / STEP).round() as u32;
    let mut rec = Recognition::default();
    rec.identify(7, at(200.5), 0);
    // Back in view within the hold, near where he was: recognised at once.
    assert!(seen(&mut rec, 7, at(201.5), hold, || 100.0, 1.0));
    // Back in view near where he was, but after the hold: identification again, from half way.
    let later = 2 * hold + 1;
    assert!(!seen(&mut rec, 7, at(201.5), later, || 1.0, 1.0));
    assert!(!seen(&mut rec, 7, at(201.5), later + N / 2, || 1.0, 1.0));
    assert!(seen(&mut rec, 7, at(201.5), later + N, || 1.0, 1.0));
    // Showing far from where he was identified within the hold is not recognition either.
    let mut rec = Recognition::default();
    rec.identify(7, at(200.5), 0);
    assert!(!seen(
        &mut rec,
        7,
        at(200.5 + RECOGNISE_WITHIN_M + 1.0),
        N,
        || 100.0,
        1.0
    ));
}

#[test]
fn progress_is_forgotten_after_memory_expiry_and_the_freshest_cue_wins() {
    let mut rec = Recognition::default();
    seen(&mut rec, 3, at(150.5), 0, || 9.0, 1.0);
    seen(&mut rec, 7, at(250.5), N, || 9.0, 1.0);
    assert_eq!(rec.cue().map(|c| c.position), Some(at(250.5)));
    rec.forget_stale(TUNING.memory_expiry_ticks);
    assert_eq!(rec.cue().map(|c| c.position), Some(at(250.5)));
    rec.forget_stale(TUNING.memory_expiry_ticks + N + 1);
    assert_eq!(rec.cue(), None);
}

fn soldier(id: u32, faction: u32, def: &str, x: f64) -> Unit {
    Unit::new(UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: at(x),
        doctrine: catalog().default_doctrine.into(),
        group: None,
        loadout: None,
        ..Default::default()
    })
}

#[test]
fn identification_time_follows_distance_conspicuity_and_a_lowered_body() {
    let map = ArenaMap::flat(260, 20);
    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let me = soldier(1, 0, "de-infantry-1914", 10.5);
    let range = me.spotting_range();
    let time = |t: &Unit| id_seconds(terrain, &me, range, t, t.nav.position);
    let german = soldier(2, 1, "de-infantry-1914", 210.5);
    let budget = range * german.body().conspicuity();
    assert!((time(&german) - ID_SECONDS_AT_FULL_RANGE * 200.0 / budget).abs() < 1e-9);
    let nearer = soldier(2, 1, "de-infantry-1914", 110.5);
    assert!((time(&nearer) - time(&german) / 2.0).abs() < 1e-9);
    let french = soldier(2, 1, "fr-infantry-1914", 210.5);
    assert!(time(&french) < time(&german), "madder-red trousers");
    let mut prone = soldier(2, 1, "de-infantry-1914", 210.5);
    prone.def = crate::morale::posture_def(prone.standing_def, Stance::Prone);
    assert!(time(&prone) > 1.5 * time(&german), "a prone man is slower");
}

/// Seconds the observer at 10.5 m needs for a German rifleman standing at 210.5 m just behind a
/// wall `wall_m` high (none for 0).
fn time_behind_a_wall(wall_m: f64) -> f64 {
    let mut map = ArenaMap::flat(260, 20);
    if wall_m > 0.0 {
        map.obstacles.push(Obstacle {
            x: 208,
            y: 0,
            width: 1,
            height: 20,
            height_metres: wall_m,
        });
    }
    let cache = TerrainCache::without_neighbors(&map);
    let me = soldier(1, 0, "de-infantry-1914", 10.5);
    let man = soldier(2, 1, "de-infantry-1914", 210.5);
    id_seconds(
        cache.view(&map),
        &me,
        me.spotting_range(),
        &man,
        man.nav.position,
    )
}

#[test]
fn a_wall_slows_identification_by_the_share_of_the_man_it_hides() {
    // His body samples stand at 0.4, 0.9 and 1.4 m, his eyes at about 1.6 m.
    let open = time_behind_a_wall(0.0);
    let times = |wall_m: f64| time_behind_a_wall(wall_m) / open;
    assert!((times(0.2) - 1.0).abs() < 1e-9, "a kerb hides nothing");
    assert!(
        (times(0.7) - 1.5).abs() < 1e-9,
        "legs hidden: {}",
        times(0.7)
    );
    assert!(
        (times(1.1) - 3.0).abs() < 1e-9,
        "to the chest: {}",
        times(1.1)
    );
    assert!(
        (times(1.5) - MAX_WALL_COVER).abs() < 1e-9,
        "eyes only: {}",
        times(1.5)
    );
}

#[test]
fn a_far_man_behind_a_wall_is_listed_later_than_one_in_the_open() {
    let samples = |wall: bool| {
        let mut map = ArenaMap::flat(260, 20);
        if wall {
            map.obstacles.push(Obstacle {
                x: 208,
                y: 0,
                width: 1,
                height: 20,
                height_metres: 1.1,
            });
        }
        let units = [
            soldier(1, 0, "de-infantry-1914", 10.5),
            soldier(2, 1, "de-infantry-1914", 210.5),
        ];
        let mut marks = SightMarks::default();
        (0..40u32)
            .find(|k| !pass(&map, &units, &mut marks, k * N).is_empty())
            .expect("identified in the end")
    };
    let (open, walled) = (samples(false), samples(true));
    assert!(walled >= 2 * open, "open {open}, behind a wall {walled}");
}

/// One perception pass at `tick` for observer index 0, keeping `marks` across passes.
fn pass(map: &ArenaMap, units: &[Unit], marks: &mut SightMarks, tick: u32) -> Vec<Sighting> {
    let cache = TerrainCache::without_neighbors(map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(units);
    let mut out = Vec::new();
    observe_all_with_grid(
        WorldView {
            units,
            spatial: &spatial,
            terrain: cache.view(map),
            tick,
        },
        0,
        &[],
        true,
        marks,
        &mut out,
    );
    out
}

#[test]
fn sight_lists_a_far_man_only_once_identified_and_a_near_man_at_once() {
    let map = ArenaMap::flat(260, 20);
    let units = [
        soldier(1, 0, "de-infantry-1914", 10.5),
        soldier(2, 1, "de-infantry-1914", 210.5),
        soldier(3, 1, "de-infantry-1914", 40.5),
    ];
    let range = units[0].spotting_range();
    let samples_needed = (ID_SECONDS_AT_FULL_RANGE * 200.0
        / (range * units[1].body().conspicuity())
        / (N as f64 * STEP))
        .ceil() as u32;
    let mut marks = SightMarks::default();
    for k in 0..=samples_needed {
        let seen: Vec<usize> = pass(&map, &units, &mut marks, k * N)
            .iter()
            .map(|s| s.index)
            .collect();
        if k < samples_needed {
            assert_eq!(seen, [2], "sample {k}: only the near man");
            assert_eq!(
                marks.cue(0).map(|c| c.position),
                Some(units[1].nav.position),
                "sample {k}: the far man is a cue"
            );
        } else {
            assert_eq!(seen, [2, 1], "identified after {samples_needed} samples");
            assert_eq!(marks.cue(0), None);
        }
    }
}

#[test]
fn a_cue_permits_only_suspected_area_fire_under_the_existing_doctrine_and_recency_rules() {
    use crate::aim::{select_fire, AimContext, AimTarget, BeatenZoneSource};
    let map = ArenaMap::flat(260, 20);
    let cache = TerrainCache::without_neighbors(&map);
    let cue = Cue {
        position: at(200.5),
        tick: 10,
    };
    let choose = |fire_at_suspected: bool, tick: u32| {
        let mut u = soldier(1, 0, "test-instant-infantry", 10.5);
        u.combat.behavior = Behavior::Defending;
        u.doctrine.engagement_distance = 350.0;
        u.doctrine.fire_at_suspected = fire_at_suspected;
        u.perception.cue = Some(cue);
        let units = vec![u];
        let mut spatial = SpatialGrid::new(map.width, map.height);
        spatial.rebuild(&units);
        let weapon =
            crate::definitions::weapon_spec(units[0].inventory.held_weapon_entry().unwrap().1);
        select_fire(
            &AimContext {
                unit_idx: 0,
                unit: &units[0],
                units: &units,
                spatial: &spatial,
                terrain: cache.view(&map),
                tick,
                observed: &[],
            },
            weapon,
            1.0,
            true,
            false,
        )
    };
    assert!(
        choose(false, 20).is_none(),
        "no direct fire at a cue, and no area fire without the doctrine"
    );
    match choose(true, 20) {
        Some(AimTarget::BeatenZone {
            center,
            radius,
            source: BeatenZoneSource::SuspectedContact,
        }) => {
            assert_eq!(center, cue.position);
            assert!((radius - crate::aim::SUSPECTED_BASE_RADIUS_M).abs() < 1e-9);
        }
        other => panic!("expected area fire on the cue, got {other:?}"),
    }
    let max_age = (crate::aim::SUSPECTED_FIRE_MAX_AGE_SECONDS / STEP).round() as u32;
    assert!(choose(true, cue.tick + max_age).is_some());
    assert!(choose(true, cue.tick + max_age + 1).is_none(), "too old");
}

#[test]
fn the_range_estimate_is_bounded_deterministic_and_kept_while_he_stays_identified() {
    let errors: Vec<f64> = (0..200)
        .map(|k| range_error(7, 1, 100 + k, 40, false))
        .collect();
    assert!(errors.iter().all(|e| e.abs() <= RANGE_ERROR_MAX));
    assert!(errors.iter().any(|&e| e > 0.1) && errors.iter().any(|&e| e < -0.1));
    let mean = errors.iter().sum::<f64>() / errors.len() as f64;
    assert!(mean.abs() < 0.03, "unbiased, mean {mean}");
    assert_eq!(
        range_error(7, 1, 2, 40, false),
        range_error(7, 1, 2, 40, false)
    );
    assert_ne!(
        range_error(7, 1, 2, 40, false),
        range_error(8, 1, 2, 40, false),
        "another battle seed, another estimate"
    );
    assert_eq!(
        range_error(7, 1, 2, 40, true),
        0.5 * range_error(7, 1, 2, 40, false)
    );

    // Identified with one estimate, he keeps it while recognised; afresh, he judges anew.
    let hold = (AIM_HOLD_SECONDS / STEP).round() as u32;
    let mut rec = Recognition::default();
    let mut look = |tick: u32, error: f64| rec.detect(7, at(200.5), tick, || 0.5, 1.0, || error);
    assert_eq!(look(0, 0.2), None);
    assert_eq!(look(N, 0.2), Some(0.2));
    assert_eq!(
        look(2 * N, -0.1),
        Some(0.2),
        "repeated shots keep the estimate"
    );
    assert_eq!(
        look(2 * N + hold + 1, -0.1),
        None,
        "lost too long: identify afresh"
    );
    assert_eq!(look(3 * N + hold + 1, -0.1), Some(-0.1));
    // A man identified within near sight is judged exactly.
    let mut near = Recognition::default();
    near.identify(7, at(40.5), 0);
    assert_eq!(near.detect(7, at(41.5), N, || 9.0, 1.0, || 0.2), Some(0.0));
}

#[test]
fn time_in_view_runs_across_samples_and_restarts_after_a_break() {
    let mut rec = Recognition::default();
    watch(&mut rec, &[100, 100 + N, 100 + 2 * N], 200.5, 2.0, 1.0);
    assert_eq!(
        rec.in_view_since(7),
        Some(100),
        "in view since first noticed"
    );
    // He drops from view for longer than a sample interval, then shows again.
    watch(&mut rec, &[100 + 4 * N], 200.5, 2.0, 1.0);
    assert_eq!(
        rec.in_view_since(7),
        Some(100 + 4 * N),
        "in view again since he showed"
    );
    assert_eq!(rec.in_view_since(8), None, "never detected");

    // Near sight: identified each pass, in view since the first.
    let mut rec = Recognition::default();
    for t in [5, 6, 7] {
        rec.identify(3, at(30.5), t);
    }
    assert_eq!(rec.in_view_since(3), Some(5));
    rec.identify(3, at(30.5), 7 + N + 1);
    assert_eq!(rec.in_view_since(3), Some(7 + N + 1));
}
