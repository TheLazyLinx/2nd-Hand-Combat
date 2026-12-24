//! Audit of the near-miss and impact inputs (ADR 0014): fire passing well overhead, a round
//! landing well away, a strike on the wall a man shelters behind, one round reaching a man both
//! ways, a round fired by his own side, and a round that suppresses a man without showing him who
//! fired it.

use super::*;

fn pending(units: &[Unit], idx: usize) -> f64 {
    units[idx].morale.as_ref().unwrap().pending_suppression
}

/// The shooter at (2.5, 5.0) and one rifleman of the other side at `at`.
fn shooter_and(at: Point) -> Vec<Unit> {
    vec![
        Unit::new(soldier(1, 0, "infantry", pt(2.5, 5.0), None)),
        rifleman(2, 1, at),
    ]
}

#[test]
fn a_round_passing_well_overhead_does_not_suppress_but_one_at_body_height_does() {
    let map = ArenaMap::flat(20, 10);
    let mut low = shooter_and(pt(10.5, 5.6));
    single_shot_at(&mut low, &map, pt(18.5, 5.0), 1.0);
    assert!(pending(&low, 1) > 0.0, "0.6 m beside him at body height");
    let mut high = shooter_and(pt(10.5, 5.6));
    let (_, near) = single_shot_at(&mut high, &map, pt(18.5, 5.0), 8.0);
    let radius = high[1].morale.as_ref().unwrap().spec.suppression_radius;
    assert!(
        near.iter().all(|n| n.distance >= radius),
        "the round passes over his head, beyond his suppression radius"
    );
    assert_eq!(pending(&high, 1), 0.0);
}

#[test]
fn a_round_landing_well_away_does_not_suppress() {
    let map = ArenaMap::flat(20, 10);
    let mut units = shooter_and(pt(10.5, 9.0));
    let (trace, near) = single_shot(&mut units, &map, pt(18.5, 5.0));
    let radius = units[1].morale.as_ref().unwrap().spec.suppression_radius;
    assert!(
        near.iter().all(|n| n.distance >= radius),
        "it passes 4 m from him"
    );
    assert!(trace.impact.distance(units[1].nav.position) > radius);
    assert_eq!(pending(&units, 1), 0.0, "noise alone never suppresses");
}

/// The audit found that a round striking a man's own cover never suppressed him, since he cannot
/// see the wall's far face. A strike on an obstacle within his radius now does, seen or not.
#[test]
fn a_strike_on_the_wall_he_shelters_behind_suppresses_him_unseen() {
    let mut map = ArenaMap::flat(20, 10);
    map.obstacles.push(Obstacle {
        height_metres: 1.2,
        ..wall(8, 0, 1, 10)
    });
    let mut units = shooter_and(pt(9.3, 5.6));
    let (trace, near) = single_shot_at(&mut units, &map, pt(14.5, 5.0), 0.6);
    assert_eq!(
        trace.kind,
        ImpactKind::Obstacle,
        "the round strikes the wall"
    );
    assert!(near.is_empty(), "he is behind the stopping point");
    let radius = units[1].morale.as_ref().unwrap().spec.suppression_radius;
    assert!(
        trace.impact.distance(units[1].nav.position) < radius,
        "within his radius"
    );
    assert!(
        pending(&units, 1) > 0.0,
        "he hears and feels it though he cannot see it"
    );
}

#[test]
fn one_round_counts_once_for_a_man_it_passes_and_lands_beside() {
    let mut map = ArenaMap::flat(20, 10);
    map.obstacles.push(wall(12, 0, 1, 10));
    let mut units = shooter_and(pt(11.3, 5.5));
    let (trace, near) = single_shot(&mut units, &map, pt(14.5, 5.0));
    assert_eq!(trace.kind, ImpactKind::Obstacle);
    assert!(near.iter().any(|n| n.unit_idx == 1), "the round passed him");
    assert!(
        trace.impact.distance(units[1].nav.position) < 1.5,
        "and landed beside him"
    );
    let spec = units[1].morale.as_ref().unwrap().spec;
    let most = spec.near_miss_suppression.max(spec.impact_suppression);
    assert!(pending(&units, 1) > 0.0);
    assert!(
        pending(&units, 1) <= most + 1e-9,
        "the larger of the two, never both"
    );
}

#[test]
fn suppression_does_not_show_him_who_fired() {
    let map = ArenaMap::flat(20, 10);
    let mut units = shooter_and(pt(10.5, 5.6));
    single_shot(&mut units, &map, pt(18.5, 5.0));
    assert!(pending(&units, 1) > 0.0);
    assert!(
        units[1].perception.threats().is_empty(),
        "no memory of the shooter"
    );
    assert!(units[1].perception.cue.is_none());
}

#[test]
fn a_round_from_his_own_side_suppresses_a_man_half_as_much() {
    let map = ArenaMap::flat(20, 10);
    // Passing him at body height, then striking the ground in front of him.
    for (aim, height) in [(pt(18.5, 5.0), 1.0), (pt(9.5, 5.0), 0.0)] {
        let felt = |faction: u32| {
            let mut units = shooter_and(pt(10.5, 5.6));
            units[1].placement.faction = faction;
            single_shot_at(&mut units, &map, aim, height);
            pending(&units, 1)
        };
        let (friendly, hostile) = (felt(0), felt(1));
        assert!(hostile > 0.0, "the round at {aim:?} frightens him");
        assert!(
            (friendly - 0.5 * hostile).abs() < 1e-9,
            "{friendly} of {hostile}"
        );
    }
}
