//! Pure aiming-time rules (ADR 0026 §1–3): tempo latitude, the time-dependent shooter term, the
//! tempo aim times, and line-up growth with range.

use super::*;
use crate::definitions::{
    weapon_spec,
    ww1::{WEAPON_GEWEHR_98, WEAPON_LEBEL, WEAPON_M1892},
    LINE_INFANTRY_AIM,
};

const ALL_TEMPOS: [FireTempo; 3] = [FireTempo::Rapid, FireTempo::Aimed, FireTempo::Deliberate];

#[test]
fn strict_latitude_never_departs_from_the_doctrine_tempo() {
    for base in ALL_TEMPOS {
        for (distance, charging) in [(20.0, true), (40.0, false), (150.0, false), (450.0, false)] {
            assert_eq!(
                effective_tempo(base, TempoLatitude::Strict, distance, charging, true),
                base
            );
        }
    }
}

#[test]
fn limited_latitude_moves_one_step_only_when_close_charged_or_far() {
    use FireTempo::*;
    let limited =
        |base, d, charging| effective_tempo(base, TempoLatitude::Limited, d, charging, true);
    // Between 50 and 300 m, and not charged, the doctrine tempo stands (even on a small target).
    for base in ALL_TEMPOS {
        assert_eq!(limited(base, 51.0, false), base);
        assert_eq!(limited(base, 300.0, false), base);
    }
    // One step faster within 50 m or against a charge, one step slower beyond 300 m.
    assert_eq!(limited(Deliberate, 50.0, false), Aimed);
    assert_eq!(limited(Aimed, 50.0, false), Rapid);
    assert_eq!(limited(Deliberate, 200.0, true), Aimed);
    assert_eq!(limited(Rapid, 30.0, false), Rapid);
    assert_eq!(limited(Rapid, 301.0, false), Aimed);
    assert_eq!(limited(Aimed, 301.0, false), Deliberate);
    assert_eq!(limited(Deliberate, 500.0, false), Deliberate);
}

#[test]
fn free_latitude_chooses_from_range_and_target_size_whatever_the_doctrine() {
    use FireTempo::*;
    for base in ALL_TEMPOS {
        let free =
            |d, charging, small| effective_tempo(base, TempoLatitude::Free, d, charging, small);
        assert_eq!(free(40.0, false, false), Rapid);
        assert_eq!(free(200.0, true, true), Rapid);
        assert_eq!(free(150.0, false, false), Aimed);
        assert_eq!(free(150.0, false, true), Deliberate);
        assert_eq!(free(350.0, false, false), Deliberate);
    }
}

#[test]
fn shooter_spread_narrows_from_snap_to_the_higher_of_training_and_sight_floor() {
    let g98 = weapon_spec(WEAPON_GEWEHR_98);
    let revolver = weapon_spec(WEAPON_M1892);
    let skill = &LINE_INFANTRY_AIM;
    let (snap, floor) = (skill.snap_moa, skill.floor_moa);
    assert!((shooter_moa(skill, g98, 0.0) - snap).abs() < 1e-9);
    // One time constant: floor + (snap - floor) · e^-1.
    let one_tau = floor + (snap - floor) * (-1.0f64).exp();
    assert!((shooter_moa(skill, g98, skill.tau_s) - one_tau).abs() < 1e-9);
    // The rifle's sights allow the training floor; the revolver's hold it at 30 MOA.
    assert!(g98.sight_floor_moa <= floor);
    assert!((shooter_moa(skill, g98, 60.0) - floor).abs() < 1e-6);
    assert!((shooter_moa(skill, revolver, 60.0) - 30.0).abs() < 1e-6);
    assert!(shooter_moa(skill, revolver, skill.tau_s) > shooter_moa(skill, g98, skill.tau_s));
}

#[test]
fn tempo_aim_times_follow_the_adr_rules() {
    let g98 = weapon_spec(WEAPON_GEWEHR_98);
    let skill = &LINE_INFANTRY_AIM;
    let man_at = |d: f64| angular_moa(1.75, d);
    assert!((tempo_aim_seconds(FireTempo::Rapid, skill, g98, man_at(200.0)) - 0.3).abs() < 1e-9);
    assert!(
        (tempo_aim_seconds(FireTempo::Deliberate, skill, g98, man_at(200.0)) - 3.0 * skill.tau_s)
            .abs()
            < 1e-9
    );
    // Aimed: until the spread is half the target's angular height (at 100 m; at 200 m half a man
    // lies below the 20 MOA field floor, so the cap applies).
    let t = tempo_aim_seconds(FireTempo::Aimed, skill, g98, man_at(100.0));
    assert!(
        (shooter_moa(skill, g98, t) - 0.5 * man_at(100.0)).abs() < 1e-6,
        "100 m: {t} s"
    );
    // A target too small for the floor is capped at 4 s; a huge one needs no aim.
    for d in [200.0, 600.0] {
        assert!((tempo_aim_seconds(FireTempo::Aimed, skill, g98, man_at(d)) - 4.0).abs() < 1e-9);
    }
    assert_eq!(tempo_aim_seconds(FireTempo::Aimed, skill, g98, 500.0), 0.0);
    assert!(
        tempo_aim_seconds(FireTempo::Aimed, skill, g98, man_at(100.0))
            < tempo_aim_seconds(FireTempo::Aimed, skill, g98, man_at(200.0))
    );
}

#[test]
fn line_up_grows_with_range_from_half_the_100_m_value_and_follow_ups_are_quick() {
    let g98 = weapon_spec(WEAPON_GEWEHR_98);
    let lebel = weapon_spec(WEAPON_LEBEL);
    let skill = &LINE_INFANTRY_AIM;
    let new = |w, d| line_up_seconds(skill, w, d, false, 1.0, 1.0);
    let at_100 = skill.line_up_new_s;
    let at_300 = at_100 + 2.0 * skill.line_up_per_100m_s;
    assert!((new(g98, 100.0) - at_100).abs() < 1e-9);
    assert!((new(g98, 300.0) - at_300).abs() < 1e-9);
    // Close in it never drops below half the 100 m value.
    assert!((new(g98, 0.0) - 0.5 * at_100).abs() < 1e-9);
    assert!(new(g98, 50.0) >= 0.5 * at_100 && new(g98, 50.0) < at_100);
    assert!((new(lebel, 300.0) - at_300 * lebel.line_up_factor).abs() < 1e-9);
    assert!(lebel.line_up_factor < g98.line_up_factor);
    let follow = line_up_seconds(skill, g98, 300.0, true, 1.0, 1.0);
    assert!((follow - skill.line_up_follow_s).abs() < 1e-9 && follow < 0.5 * at_100);
    // A half-hidden man in woodland takes longer to find in the sights.
    assert!(line_up_difficulty(1.0, 1.0) == 1.0);
    assert!(line_up_difficulty(1.0 / 3.0, 3.0) > 1.5);
}

#[test]
fn a_man_only_just_in_view_gets_the_hurried_shot() {
    let fleeting = seconds_to_ticks(FLEETING_SECONDS);
    // Seen for less than the fleeting time: aimed and deliberate aims are cut to the hurried aim.
    for aim in [4.0, 3.0 * LINE_INFANTRY_AIM.tau_s] {
        assert_eq!(hurried(aim, 100, 100), HURRIED_AIM_SECONDS);
        assert_eq!(hurried(aim, 100, 100 + fleeting - 1), HURRIED_AIM_SECONDS);
        // In view long enough: the full aim.
        assert_eq!(hurried(aim, 100, 100 + fleeting), aim);
    }
    // A shorter aim is never lengthened.
    assert_eq!(hurried(RAPID_AIM_SECONDS, 100, 100), RAPID_AIM_SECONDS);
}

#[test]
fn every_weapon_cycles_for_its_full_catalog_time() {
    for weapon in crate::definitions::ww1::WEAPONS {
        let seconds = f64::from(crate::aim::cycle_ticks(weapon.cooldown)) * STEP;
        assert!(
            (seconds - weapon.cooldown).abs() < 1e-9,
            "{}: {seconds} s, not {} s",
            weapon.id,
            weapon.cooldown
        );
    }
}
