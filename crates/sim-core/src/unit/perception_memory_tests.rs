//! Unit tests for contact memory investigation marks: an unreachable contact is not re-armed by
//! reports near the spot it was judged from (PERF-1), and new information still re-arms it.

use super::*;
use crate::definitions::default_unit_spec;

const ENEMY: u32 = 7;

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn report(position: Point, observed_tick: u32) -> ContactReport {
    ContactReport {
        enemy_id: ENEMY,
        enemy_faction: 1,
        position,
        body: Body::upright(default_unit_spec()),
        observed_tick,
        hops: 1,
        error_radius: 3.0,
    }
}

/// A memory reported at (100, 50) on tick 10 and found unreachable.
fn unreachable_memory() -> PerceptionMemory {
    let mut memory = PerceptionMemory::default();
    assert!(memory.receive_report(10, &report(point(100.0, 50.0), 10)));
    memory.mark_primary_unreachable();
    memory
}

fn primary(memory: &PerceptionMemory) -> ThreatMemory {
    *memory
        .primary()
        .expect("the reported enemy is the primary contact")
}

#[test]
fn a_report_near_the_unreachable_spot_keeps_it_investigated() {
    let mut memory = unreachable_memory();
    let near = TUNING.search.unreachable_rearm_m - 0.5;
    memory.receive_report(11, &report(point(100.0 + near, 50.0), 11));
    let threat = primary(&memory);
    assert!(threat.investigated);
    assert_eq!(threat.unreachable_at, Some(point(100.0, 50.0)));
    // The memory still carries the newest report.
    assert_eq!(threat.position, point(100.0 + near, 50.0));
    assert_eq!(threat.tick, 11);
}

#[test]
fn drift_is_measured_from_the_unreachable_spot_not_the_last_report() {
    let mut memory = unreachable_memory();
    let step = TUNING.search.unreachable_rearm_m * 0.6;
    memory.receive_report(11, &report(point(100.0 + step, 50.0), 11));
    assert!(primary(&memory).investigated);
    // Two small steps add up past the re-arm distance from where it was judged unreachable.
    memory.receive_report(12, &report(point(100.0 + 2.0 * step, 50.0), 12));
    let threat = primary(&memory);
    assert!(!threat.investigated);
    assert_eq!(threat.unreachable_at, None);
}

#[test]
fn a_report_beyond_the_rearm_distance_rearms_the_investigation() {
    let mut memory = unreachable_memory();
    let far = TUNING.search.unreachable_rearm_m + 0.5;
    memory.receive_report(11, &report(point(100.0, 50.0 + far), 11));
    let threat = primary(&memory);
    assert!(!threat.investigated);
    assert_eq!(threat.unreachable_at, None);
}

#[test]
fn a_direct_sighting_rearms_an_unreachable_contact() {
    let mut memory = unreachable_memory();
    let body = Body::upright(default_unit_spec());
    memory.update_observations(11, &[(ENEMY, 1, point(100.0, 50.0), body, 11)]);
    let threat = primary(&memory);
    assert!(!threat.investigated);
    assert_eq!(threat.unreachable_at, None);
}

#[test]
fn a_contact_investigated_on_arrival_is_rearmed_by_any_newer_report() {
    let mut memory = PerceptionMemory::default();
    memory.receive_report(10, &report(point(100.0, 50.0), 10));
    memory.mark_primary_investigated();
    memory.receive_report(11, &report(point(100.5, 50.0), 11));
    assert!(!primary(&memory).investigated);
}
