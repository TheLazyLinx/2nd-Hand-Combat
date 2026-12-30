//! Which enemies flank a man, by where they lie about his front.

use super::*;
use std::f64::consts::{FRAC_PI_2, TAU};

const EAST: (f64, f64) = (1.0, 0.0);

fn flanked(front: (f64, f64), enemies: &[(f64, f64)]) -> bool {
    let spread = Spread::about(front, enemies.iter().copied());
    let reversed = Spread::about(front, enemies.iter().rev().copied());
    let answer = spread.flanks(FRAC_PI_2);
    assert_eq!(answer, reversed.flanks(FRAC_PI_2), "the order matters");
    answer
}

/// An enemy 50 m off at `degrees` from east.
fn at(degrees: f64) -> (f64, f64) {
    let (y, x) = degrees.to_radians().sin_cos();
    (50.0 * x, 50.0 * y)
}

#[test]
fn a_line_straight_ahead_never_flanks_however_wide_or_near() {
    for distance in [1.0, 10.0, 20.0, 40.0, 100.0] {
        for (from, to) in [(-36, 36), (-150, 150), (-10, 150), (-150, 10)] {
            let line: Vec<_> = (from..=to).map(|y| (distance, f64::from(y))).collect();
            assert!(!flanked(EAST, &line), "{distance} m off, {from} to {to} m");
        }
    }
}

#[test]
fn an_enemy_beside_or_behind_flanks_a_man_who_has_one_ahead() {
    for beside in [95.0, 120.0, 180.0, -120.0, -95.0] {
        assert!(flanked(EAST, &[at(0.0), at(beside)]), "{beside}°");
    }
    assert!(!flanked(EAST, &[at(0.0), at(80.0)]), "off to his front");
    assert!(!flanked(EAST, &[at(80.0), at(100.0)]), "one knot of them");
    let behind = [at(150.0), at(180.0), at(-150.0)];
    assert!(!flanked(EAST, &behind), "he can turn to face them all");
    assert!(!flanked(EAST, &[at(180.0)]) && !flanked(EAST, &[]));
}

#[test]
fn the_angle_between_them_must_exceed_a_right_angle() {
    // An enemy dead ahead and one square on his flank lie exactly a right angle apart.
    assert!(!flanked(EAST, &[(30.0, 0.0), (0.0, 30.0)]));
    assert!(flanked(EAST, &[(30.0, -0.001), (0.0, 30.0)]));
}

/// The rule agrees with the smallest arc round the enemies, worked out the long way, wherever he
/// faces: also across the bearing where angles wrap round.
#[test]
fn the_extremes_give_the_arc_round_the_enemies() {
    let mut state = 7_u64;
    let mut degrees = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as f64 % 360.0
    };
    let mut flanks = 0;
    for case in 0..20_000 {
        let front = at(degrees());
        let enemies: Vec<_> = (0..2 + case % 4).map(|_| at(degrees())).collect();
        let mut bearings: Vec<f64> = enemies.iter().map(|e| e.1.atan2(e.0)).collect();
        bearings.sort_by(f64::total_cmp);
        let round = bearings[0] + TAU - bearings[bearings.len() - 1];
        let gap = bearings.windows(2).fold(round, |g, w| g.max(w[1] - w[0]));
        let along = |e: &(f64, f64)| e.0 * front.0 + e.1 * front.1;
        // Whole degrees: leave out the cases that hang on rounding.
        if ((TAU - gap) - FRAC_PI_2).abs() < 1e-6 || enemies.iter().any(|e| along(e).abs() < 1e-6) {
            continue;
        }
        let both = enemies.iter().any(|e| along(e) > 0.0) && enemies.iter().any(|e| along(e) < 0.0);
        let expected = both && TAU - gap > FRAC_PI_2;
        assert_eq!(flanked(front, &enemies), expected, "{front:?} {enemies:?}");
        flanks += u32::from(expected);
    }
    assert!((2_000..18_000).contains(&flanks), "{flanks} of 20000 flank");
}
