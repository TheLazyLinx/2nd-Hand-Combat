//! ADR 0030 trajectory checks: the drag model against the period Balle D table, the size of a
//! ranging error's shift at 250 m, the cartridge contrast, pistol drop, sight settings, the
//! aim-low drill, and traced rounds that fall short or pass over a standing man.

use super::*;
use crate::{
    ballistics::{trace_shot, ShotParams, ShotTrace},
    definitions::{
        weapon_spec,
        ww1::{WEAPON_GEWEHR_98, WEAPON_LEBEL, WEAPON_M1892, WEAPON_P08},
    },
    mounts::mount_spec,
    spatial::SpatialGrid,
    terrain::TerrainCache,
    test_builders::soldier,
    types::{ArenaMap, ImpactKind, Point},
    unit::Unit,
};

fn gun(id: &str) -> Ballistics {
    mount_spec(id).expect("catalog gun").ballistics
}

fn rifle(id: crate::definitions::WeaponId) -> Ballistics {
    weapon_spec(id)
        .ballistics
        .expect("1914 weapons carry ballistics")
}

/// Height above the line of sight at `s` with the sights set for `sight_m`.
fn height(b: Ballistics, s: f64, sight_m: f64) -> f64 {
    s * b.elevation(sight_m) - b.drop(s)
}

/// Highest point of the trajectory above the line of sight, sights set for `sight_m`.
fn max_ordinate(b: Ballistics, sight_m: f64) -> f64 {
    (0..=(sight_m * 10.0) as usize)
        .map(|i| height(b, i as f64 / 10.0, sight_m))
        .fold(0.0, f64::max)
}

#[test]
fn balle_d_heights_match_the_period_table_within_five_percent() {
    // Period Balle D table: highest point of the trajectory with the sights set for the range.
    let lebel = rifle(WEAPON_LEBEL);
    for (range, table) in [(200.0, 0.12), (400.0, 0.54), (600.0, 1.43), (800.0, 3.01)] {
        let model = max_ordinate(lebel, range);
        assert!(
            (model - table).abs() / table < 0.05,
            "{range} m: model {model:.3} m, table {table} m"
        );
    }
}

#[test]
fn balle_d_remaining_velocity_matches_the_period_table_within_two_percent() {
    let lebel = rifle(WEAPON_LEBEL);
    for (range, table) in [
        (200.0, 607.0),
        (400.0, 521.0),
        (600.0, 448.0),
        (800.0, 388.0),
    ] {
        let model = lebel.muzzle_velocity * (-lebel.drag_per_metre * range).exp();
        assert!(
            (model - table).abs() / table < 0.02,
            "{range} m: model {model:.0} m/s, table {table} m/s"
        );
    }
}

#[test]
fn a_fifty_metre_ranging_error_at_250_m_shifts_the_strike_by_ten_to_seventeen_cm() {
    for (name, b, low, high) in [
        ("S-Patrone", gun("mg-08"), 0.10, 0.15),
        ("Balle D", gun("st-etienne-1907"), 0.13, 0.17),
    ] {
        let over = height(b, 250.0, 300.0);
        let under = -height(b, 250.0, 200.0);
        for shift in [over, under] {
            assert!(
                (low..high).contains(&shift),
                "{name}: ±50 m moves the strike {shift:.3} m"
            );
        }
    }
}

#[test]
fn the_s_patrone_flies_flatter_than_balle_d_at_mid_range() {
    let (s, d) = (gun("mg-08"), gun("st-etienne-1907"));
    for range in [200.0, 400.0, 600.0] {
        let (flat, curved) = (max_ordinate(s, range), max_ordinate(d, range));
        assert!(
            flat < curved,
            "{range} m: S-Patrone {flat:.3} m against Balle D {curved:.3} m"
        );
    }
}

#[test]
fn pistol_rounds_drop_sharply_past_75_m() {
    for id in [WEAPON_P08, WEAPON_M1892] {
        let b = rifle(id);
        let zero = b.sights.setting(75.0);
        assert!(height(b, zero, zero).abs() < 1e-9, "on at the fixed zero");
        let at_75 = height(b, 75.0, zero);
        let at_100 = height(b, 100.0, zero);
        assert!(at_75 < -0.15, "{at_75:.2} m at 75 m");
        assert!(
            at_100 < 2.0 * at_75,
            "the drop steepens: {at_100:.2} m at 100 m"
        );
    }
}

#[test]
fn rifle_sights_take_the_nearest_issued_setting_and_never_go_below_the_lowest() {
    let gewehr = rifle(WEAPON_GEWEHR_98).sights;
    assert_eq!(gewehr.setting(80.0), 400.0);
    assert_eq!(gewehr.setting(449.0), 400.0);
    assert_eq!(gewehr.setting(451.0), 500.0);
    assert_eq!(gewehr.setting(5_000.0), 2_000.0);
    let lebel = rifle(WEAPON_LEBEL).sights;
    assert_eq!(lebel.setting(120.0), 250.0, "battle sight at close range");
    assert_eq!(lebel.setting(320.0), 250.0);
    assert_eq!(lebel.setting(330.0), 400.0);
    assert_eq!(
        gun("mg-08").sights.setting(612.5),
        612.5,
        "laid on the ranged point"
    );
}

/// One undispersed round from a standing man at x = 2.5 m toward `aim` at `aim_height`, at a
/// standing man `range` metres away (when `target` is set).
fn traced(b: Ballistics, range: f64, aim_x: f64, aim_height: f64, target: bool) -> ShotTrace {
    let map = ArenaMap::flat(520, 8);
    let cache = TerrainCache::without_neighbors(&map);
    let mut units = vec![Unit::new(soldier(
        1,
        0,
        "infantry",
        Point { x: 2.5, y: 4.5 },
    ))];
    if target {
        units.push(Unit::new(soldier(
            2,
            1,
            "infantry",
            Point {
                x: 2.5 + range,
                y: 4.5,
            },
        )));
    }
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    trace_shot(
        &units,
        &spatial,
        cache.view(&map),
        ShotParams {
            shooter_idx: 0,
            aim_pos: Point { x: aim_x, y: 4.5 },
            aim_height,
            max_range: 1_000.0,
            sigma_rad: 0.0,
            suppression_pad: 0.0,
            ballistics: Some(b),
            range_factor: 1.0,
        },
        &mut 1,
        &mut Vec::new(),
    )
}

#[test]
fn a_gun_ranged_long_misses_over_a_man_it_still_hits_when_ranged_short() {
    // Balle D at 380 m with a 120 m error: about 0.7 m high or 0.6 m low at the target. Aimed
    // at 1.2 m, the high round clears his head; the low one still strikes his legs.
    let b = gun("st-etienne-1907");
    let (range, error, aim) = (380.0, 120.0, 1.2);
    let target_x = 2.5 + range;
    let long = traced(b, range, target_x + error, aim, true);
    assert_ne!(long.kind, ImpactKind::Soldier, "ranged long: over his head");
    let short = traced(b, range, target_x - error, aim, true);
    assert_eq!(short.kind, ImpactKind::Soldier, "ranged short: still a hit");
    let struck = short.hit_height_above_ground.unwrap();
    assert!(struck < 0.9, "low on the body: {struck:.2} m");
}

#[test]
fn a_revolver_round_aimed_past_its_reach_falls_to_the_ground_where_the_arc_says() {
    let b = rifle(WEAPON_M1892);
    let trace = traced(b, 0.0, 302.5, 1.0, false);
    assert_eq!(trace.kind, ImpactKind::Ground);
    // Muzzle 1.4 m up, line of sight to 1.0 m at 300 m: the arc reaches the ground where
    // 1.4 − 0.4·s/300 + height(s) = 0.
    let ground = (0..3_000)
        .map(|i| i as f64 / 10.0)
        .find(|&s| 1.4 - 0.4 * s / 300.0 + height(b, s, 25.0) <= 0.0)
        .unwrap();
    let landed = trace.impact.x - 2.5;
    assert!(
        (landed - ground).abs() < 0.2,
        "landed at {landed:.2} m, the arc meets the ground at {ground:.1} m"
    );
    assert!(landed < 300.0, "short of the aim point");
}

#[test]
fn riflemen_hold_under_by_their_sights_rise_and_never_over() {
    let gewehr = rifle(WEAPON_GEWEHR_98);
    // Below 400 m the Gewehr 98 shoots high, and the drill takes exactly that rise off.
    for range in [50.0, 150.0, 250.0, 350.0] {
        let rise = height(gewehr, range, 400.0);
        assert!(rise > 0.0);
        assert!((gewehr.hold_under(range) - rise).abs() < 1e-12);
    }
    // At a leaf setting he holds (almost) nothing; past it the round drops and he never holds
    // over.
    assert!(gewehr.hold_under(500.0) < 1e-9);
    assert_eq!(gewehr.hold_under(530.0), 0.0);
    // Pistols and guns do not hold at all.
    assert_eq!(rifle(WEAPON_P08).hold_under(15.0), 0.0);
    assert_eq!(gun("mg-08").hold_under(200.0), 0.0);
}

#[test]
fn with_the_drill_a_gewehr_98_round_strikes_where_it_was_aimed_under_400_m() {
    // Without the drill the 400 m setting would carry the round about 0.44 m high at 200 m,
    // over a prone man. Holding under, it arrives at the 1.0 m point of aim.
    for range in [100.0, 200.0, 300.0] {
        let trace = traced(rifle(WEAPON_GEWEHR_98), range, 2.5 + range, 1.0, true);
        assert_eq!(trace.kind, ImpactKind::Soldier, "{range} m");
        let struck = trace.hit_height_above_ground.unwrap();
        assert!(
            (struck - 1.0).abs() < 0.03,
            "{range} m: struck at {struck:.3} m"
        );
    }
}

#[test]
fn a_misjudged_range_sets_sights_and_hold_for_it_while_the_round_flies_the_true_distance() {
    // BAL-1's figure: a 200 m shot judged at 150 or 250 m strikes `200 × min(D(S)/S, D(R)/R)
    // − D(200)` from the point of aim, where S is the sight set for the judged range R.
    for id in [WEAPON_GEWEHR_98, WEAPON_LEBEL] {
        let b = rifle(id);
        let strike = |judged: f64| Arc::new(Some(b), judged, 200.0).offset(1.0);
        assert!(
            strike(200.0).abs() < 1e-9,
            "a known range lands on the aim point"
        );
        for judged in [150.0, 250.0] {
            let s = b.sights.setting(judged);
            let expected = 200.0 * (b.drop(s) / s).min(b.drop(judged) / judged) - b.drop(200.0);
            assert!(
                (strike(judged) - expected).abs() < 1e-9,
                "{id:?} judged {judged}"
            );
        }
        assert!(
            strike(150.0) < -0.05 && strike(250.0) > 0.05,
            "{id:?}: short low, long high"
        );
        assert!(
            strike(150.0) > -0.15 && strike(250.0) < 0.15,
            "{id:?}: about a hand's breadth"
        );
    }
}
