//! ADR 0031 §3: a squad shaking out from column into line or skirmish line takes 12–18 s by its
//! size, scaled by `deploymentInertia`; other formation changes keep their ADR 0018 times.

use super::tests::make_squad_scenario;
use super::*;
use crate::Battle;

/// A Column squad of `members` men (two files, 1.5 m apart) just ordered into `to`, after 25 ticks.
fn shaking_out(members: u32, inertia: f64, to: Formation) -> Battle {
    let mut map = ArenaMap::flat(180, 50);
    map.patrol = vec![Point { x: 160.5, y: 25.5 }];
    map.obstacles.push(Obstacle {
        x: 170,
        y: 0,
        width: 1,
        height: 50,
        height_metres: 3.0,
    });
    let f0: Vec<(u32, Point)> = (0..members)
        .map(|i| {
            let row = f64::from(i / 2);
            let side = if i % 2 == 0 { -0.75 } else { 0.75 };
            (
                i + 1,
                Point {
                    x: 30.5 - 1.5 * row,
                    y: 25.5 + side,
                },
            )
        })
        .collect();
    let f1 = vec![(100, Point { x: 175.5, y: 25.5 })];
    let sc = make_squad_scenario(
        map,
        11,
        DoctrineOverrides {
            formation: Some(Formation::Column),
            deployment_inertia: Some(inertia),
            ..Default::default()
        },
        &f0,
        &f1,
        DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
    );
    let mut battle = Battle::new(sc).unwrap();
    for _ in 0..25 {
        battle.step();
    }
    assert!(battle.set_group_formation(1, to));
    battle
}

/// Whether the squad of `shaking_out` is still reorganizing at each of `checks` seconds after the
/// order.
fn reorganizing_after(members: u32, inertia: f64, to: Formation, checks: &[f64]) -> Vec<bool> {
    let mut battle = shaking_out(members, inertia, to);
    let mut stepped = 0u32;
    checks
        .iter()
        .map(|&seconds| {
            let target = (seconds / crate::definitions::STEP).round() as u32;
            while stepped < target {
                battle.step();
                stepped += 1;
            }
            battle
                .group_snapshots_for_viewer(&Viewer::AllSeeing)
                .into_iter()
                .find(|g| g.group_id == 1)
                .unwrap()
                .reorganizing
        })
        .collect()
}

#[test]
fn a_small_squad_shakes_out_into_line_in_12_s_and_a_full_one_in_18_s() {
    assert_eq!(
        reorganizing_after(5, 1.0, Formation::Line, &[11.5, 12.5]),
        vec![true, false],
        "a 5-man squad shakes out in 12 s"
    );
    assert_eq!(
        reorganizing_after(16, 1.0, Formation::Line, &[12.5, 17.5, 18.5]),
        vec![true, true, false],
        "a 16-man squad shakes out in 18 s"
    );
}

#[test]
fn shakeout_into_skirmish_line_scales_with_deployment_inertia() {
    assert_eq!(
        reorganizing_after(16, 0.5, Formation::SkirmishLine, &[8.5, 9.5]),
        vec![true, false],
        "half the inertia halves the 18 s shakeout"
    );
}

#[test]
fn shakeout_scales_linearly_between_the_small_and_full_squad() {
    assert_eq!(slots::column_shakeout_seconds(4), 12.0);
    assert_eq!(slots::column_shakeout_seconds(11), 15.0);
    assert_eq!(slots::column_shakeout_seconds(40), 18.0);
    assert_eq!(
        slots::reorg_seconds(Formation::Line, Formation::Column, 16),
        slots::reorg_seconds(Formation::Line, Formation::Column, 5),
        "forming column is not a shakeout and does not depend on squad size"
    );
}

#[test]
fn inertia_slows_the_men_to_their_places() {
    // How far the followers have come across the column after 4 s.
    let spread = |inertia: f64| -> f64 {
        let mut battle = shaking_out(12, inertia, Formation::Line);
        for _ in 0..(4.0 / crate::definitions::STEP) as u32 {
            battle.step();
        }
        let followers = &battle.units_for_test()[1..12];
        let off = followers.iter().map(|u| (u.nav.position.y - 25.5).abs());
        off.sum::<f64>() / 11.0
    };
    let (drilled, slow) = (spread(1.0), spread(3.0));
    assert!(slow < 0.7 * drilled, "{slow:.2} m against {drilled:.2} m");
}
