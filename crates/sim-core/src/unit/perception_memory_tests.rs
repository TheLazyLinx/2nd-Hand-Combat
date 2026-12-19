//! Unit tests for contact memory: investigation marks (an unreachable contact is not re-armed by
//! reports near the spot it was judged from, and new information still re-arms it), and the
//! judged position kept beside the one he saw.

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

#[test]
fn he_keeps_where_he_saw_a_man_beside_where_he_judges_him() {
    let mut memory = PerceptionMemory::default();
    let body = Body::upright(default_unit_spec());
    let seen = point(200.0, 50.0);
    memory.update_observations(20, &[(ENEMY, 1, seen, body, 20)]);
    assert_eq!(
        primary(&memory).judged,
        seen,
        "judged where seen until he estimates"
    );
    memory.judge(ENEMY, 20, point(240.0, 50.0));
    let threat = primary(&memory);
    assert_eq!(
        threat.position, seen,
        "morale and cover read where he saw him"
    );
    assert_eq!(threat.judged, point(240.0, 50.0));
    let shown = memory.contacts_snapshot(20);
    assert_eq!(
        shown[0].position,
        point(240.0, 50.0),
        "shown where he judges him"
    );
    // A stale estimate never lands on a newer sighting.
    memory.update_observations(21, &[(ENEMY, 1, seen, body, 21)]);
    memory.judge(ENEMY, 20, point(260.0, 50.0));
    assert_eq!(primary(&memory).judged, seen);
    // A newer report carries the reporter's estimate as both.
    memory.receive_report(30, &report(point(230.0, 50.0), 30));
    let threat = primary(&memory);
    assert_eq!(
        (threat.position, threat.judged),
        (point(230.0, 50.0), point(230.0, 50.0))
    );
}
