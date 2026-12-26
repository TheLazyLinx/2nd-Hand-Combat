//! Fire-posture tests (ADR 0025) with the 1914 specs: a French rifleman holding against an
//! unarmed German 120 m away (so nothing pins him) takes the lowest posture that still sees the
//! German, stands where only standing sees over cover, honours a forced doctrine posture, fights
//! upright at close range, and moves into the lee of a low wall to kneel there. Behind cover he
//! crouches until his shot just clears it (ADR 0027); in the open or under a forced posture he
//! does not crouch.

use super::*;

pub(super) const FRENCH: u32 = 1;
pub(super) const GERMAN: u32 = 2;

pub(super) fn low_wall(x: u32, y: u32, height: u32, height_metres: f64) -> Obstacle {
    Obstacle {
        x,
        y,
        width: 1,
        height,
        height_metres,
    }
}

/// French rifleman at `(20.5, 10.5)` holding with a 250 m engagement distance, and an unarmed
/// German standing at `german_x` (forced upright so the target body never changes).
pub(super) fn duel(
    german_x: f64,
    obstacles: Vec<Obstacle>,
    french: impl FnOnce(&mut DoctrineOverrides),
) -> Battle {
    let mut map = ArenaMap::flat(200, 20);
    map.obstacles = obstacles;
    let mut fr = soldier(FRENCH, 0, "fr-infantry-1914", pt(20.5, 10.5), None);
    fr.doctrine.mission = Some(Mission::Hold);
    fr.doctrine.engagement_distance = Some(250.0);
    french(&mut fr.doctrine);
    let mut de = soldier(GERMAN, 1, "de-infantry-1914", pt(german_x, 10.5), None);
    de.doctrine.mission = Some(Mission::Hold);
    de.doctrine.fire_posture = Some(FirePosture::Standing);
    de.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    Battle::new(scenario(map, 7, vec![], vec![fr, de])).unwrap()
}

fn run(battle: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP) as usize {
        battle.step();
    }
}

fn french_stance(battle: &Battle) -> Stance {
    morale_of(battle, FRENCH).stance
}

#[test]
fn rifleman_on_open_ground_goes_prone_and_still_fires() {
    let mut b = duel(140.5, vec![], |_| {});
    run(&mut b, 8.0);
    assert_eq!(french_stance(&b), Stance::Prone);
    assert_eq!(unit_by_id(&b, FRENCH).combat.behavior, Behavior::Engaging);
    assert!(
        unit_by_id(&b, FRENCH).combat.shots > 0,
        "prone rifleman fires"
    );
}

#[test]
fn rifleman_behind_a_low_wall_kneels_to_fire_over_it() {
    // 0.9 m wall 2 m in front: a prone eye (0.35 m) cannot see over it; kneeling (1.15 m) can.
    let mut b = duel(140.5, vec![low_wall(22, 6, 9, 0.9)], |_| {});
    run(&mut b, 8.0);
    assert_eq!(french_stance(&b), Stance::Kneeling);
    assert!(
        unit_by_id(&b, FRENCH).combat.shots > 0,
        "kneeling rifleman fires"
    );
}

#[test]
fn rifleman_stands_where_only_standing_clears_the_cover() {
    // 1.2 m wall: a kneeling muzzle (1.0 m) is blocked, so a lower posture would lose the shot.
    let mut b = duel(140.5, vec![low_wall(22, 6, 9, 1.2)], |_| {});
    run(&mut b, 6.0);
    assert_eq!(french_stance(&b), Stance::Standing);
    assert!(
        unit_by_id(&b, FRENCH).combat.shots > 0,
        "standing rifleman fires"
    );
}

#[test]
fn forced_doctrine_posture_overrides_the_automatic_choice() {
    let mut standing = duel(140.5, vec![], |d| {
        d.fire_posture = Some(FirePosture::Standing)
    });
    let mut kneeling = duel(140.5, vec![], |d| {
        d.fire_posture = Some(FirePosture::Kneeling)
    });
    run(&mut standing, 6.0);
    run(&mut kneeling, 6.0);
    assert_eq!(french_stance(&standing), Stance::Standing);
    assert_eq!(french_stance(&kneeling), Stance::Kneeling);
}

#[test]
fn rifleman_fights_upright_against_an_enemy_at_close_range() {
    let mut b = duel(35.5, vec![], |_| {});
    run(&mut b, 6.0);
    assert_eq!(french_stance(&b), Stance::Standing);
}

#[test]
fn rifleman_moves_into_the_lee_of_a_low_wall_and_kneels_there() {
    // Open ground where he stands; a 0.9 m wall 2-3 m to the south-east offers a firing position.
    let mut b = duel(140.5, vec![low_wall(23, 12, 5, 0.9)], |d| {
        d.position_preference = Some(PositionPreference::Cover);
    });
    run(&mut b, 10.0);
    let me = unit_by_id(&b, FRENCH);
    assert!(
        me.nav.position.x < 23.0 && me.nav.position.y >= 12.0,
        "moved behind the wall, at {:?}",
        me.nav.position
    );
    assert_eq!(french_stance(&b), Stance::Kneeling);
}

#[test]
fn soldier_starts_the_battle_in_his_forced_doctrine_posture() {
    // Before the first step: a forced posture is already taken, and his body is that posture's;
    // `auto` starts standing and chooses once the battle runs.
    for (posture, expected) in [
        (FirePosture::Prone, Stance::Prone),
        (FirePosture::Kneeling, Stance::Kneeling),
        (FirePosture::Auto, Stance::Standing),
    ] {
        let b = duel(140.5, vec![], |d| d.fire_posture = Some(posture));
        let me = unit_by_id(&b, FRENCH);
        assert_eq!(french_stance(&b), expected, "{posture:?}");
        let lowered = me.def.eye_height < me.standing_def.eye_height;
        assert_eq!(lowered, expected != Stance::Standing, "{posture:?} body");
    }
}

#[test]
fn rifleman_behind_a_wall_crouches_until_his_shot_just_clears_it() {
    // ADR 0027 Phase 2: over a 1.2 m wall he stands, over a 0.9 m wall he kneels, and in either
    // he lowers himself (at most to the next lower posture's eye) yet keeps firing over it.
    for (wall, stance) in [(1.2, Stance::Standing), (0.9, Stance::Kneeling)] {
        let mut b = duel(140.5, vec![low_wall(22, 6, 9, wall)], |_| {});
        run(&mut b, 8.0);
        let me = unit_by_id(&b, FRENCH);
        // The fitted firing body (between shots he may be ducked below it, ADR 0027 Phase 3).
        let fit = morale_of(&b, FRENCH).fit;
        let body = fit.body(me.standing_def);
        assert_eq!(french_stance(&b), stance, "{wall} m wall");
        assert!(fit.covered && fit.crouch > 0.05, "{wall} m wall: {fit:?}");
        assert!(body.eye_height() > wall && body.muzzle_height() > wall - 0.15);
        assert!(body.body_height() < me.def.body_height);
        assert!(
            me.combat.shots > 0,
            "{wall} m wall: crouched rifleman fires"
        );
    }
}

#[test]
fn a_man_crouched_behind_a_wall_keeps_his_muzzle_clear_of_it() {
    // With his muzzle level with the top, a round a hair low strikes his own wall.
    for wall in [0.9, 1.0, 1.1, 1.2] {
        let mut b = duel(140.5, vec![low_wall(22, 6, 9, wall)], |_| {});
        run(&mut b, 8.0);
        let fit = morale_of(&b, FRENCH).fit;
        assert!(fit.covered, "{wall} m wall: {fit:?}");
        let muzzle = fit
            .body(unit_by_id(&b, FRENCH).standing_def)
            .muzzle_height();
        assert!(
            muzzle >= wall + 0.025,
            "{wall} m wall: muzzle at {muzzle:.3} m"
        );
    }
}

#[test]
fn a_man_does_not_crouch_until_his_rounds_graze_a_crest_farther_ahead() {
    // The crest stands 20 m off, where a hurried aim strays by about 5 cm.
    for crest in [0.8, 0.85, 1.1, 1.2] {
        let mut b = duel(140.5, vec![low_wall(40, 0, 20, crest)], |_| {});
        run(&mut b, 8.0);
        let fit = morale_of(&b, FRENCH).fit;
        assert!(fit.covered, "{crest} m crest: {fit:?}");
        let body = fit.body(unit_by_id(&b, FRENCH).standing_def);
        // He aims at the middle of the standing German's body, 0.9 m up.
        let passes = body.muzzle_height() + (0.9 - body.muzzle_height()) * 20.0 / 120.0;
        assert!(
            passes >= crest + 0.1,
            "{crest} m crest: his line is at {passes:.3} m"
        );
    }
}

#[test]
fn soldier_with_no_cover_to_fit_or_a_forced_posture_does_not_crouch() {
    let mut open = duel(140.5, vec![], |_| {});
    let mut forced = duel(140.5, vec![low_wall(22, 6, 9, 0.9)], |d| {
        d.fire_posture = Some(FirePosture::Kneeling)
    });
    run(&mut open, 6.0);
    run(&mut forced, 6.0);
    assert_eq!(french_stance(&open), Stance::Prone);
    assert_eq!(unit_by_id(&open, FRENCH).crouch, 0.0);
    assert!(!morale_of(&open, FRENCH).fit.covered);
    assert_eq!(french_stance(&forced), Stance::Kneeling);
    assert_eq!(unit_by_id(&forced, FRENCH).crouch, 0.0);
    assert!(!morale_of(&forced, FRENCH).fit.covered);
}

#[test]
fn a_man_whose_enemy_ducks_out_of_sight_does_not_stand_up() {
    use crate::{
        morale::posture,
        terrain::TerrainCache,
        unit::{Body, Unit},
    };
    let kneeling = posture::Fit::upright(Stance::Kneeling);
    // Down behind a low wall he would show himself by standing up; behind a high one he would not.
    for (wall, seen_if_he_stands) in [(0.9, true), (3.0, false)] {
        let mut map = ArenaMap::flat(200, 20);
        map.obstacles = vec![low_wall(130, 0, 20, wall)];
        let cache = TerrainCache::without_neighbors(&map);
        let mut u = Unit::new(soldier(FRENCH, 0, "fr-infantry-1914", pt(20.5, 10.5), None));
        u.combat.behavior = Behavior::Defending;
        let prone = &u.standing_def.prone.as_ref().expect("low postures").posture;
        let ducked = (GERMAN, 1, pt(132.5, 10.5), Body::upright(prone), 0);
        u.perception.update_observations(0, &[ducked]);
        let fits: Vec<posture::Fit> = (1..=20)
            .map(|tick| posture::fire_fit(&u, cache.view(&map), tick, kneeling))
            .collect();
        assert!(fits.iter().all(|f| f.stance != Stance::Standing));
        assert_eq!(
            fits.iter().any(|f| *f != kneeling),
            seen_if_he_stands,
            "behind {wall} m: {fits:?}"
        );
    }
}

#[test]
fn a_man_lying_down_shifts_aside_without_getting_up() {
    let mut battle = duel(140.5, vec![], |_| {});
    run(&mut battle, 5.0);
    assert_eq!(french_stance(&battle), Stance::Prone);
    let at = battle.units_for_test()[0].nav.position;
    battle.units_mut_for_test()[0].nav.side_step = Some(pt(at.x, at.y + 0.6));
    for _ in 0..(3.0 / STEP) as usize {
        battle.step();
        assert_eq!(french_stance(&battle), Stance::Prone);
    }
    let moved = battle.units_for_test()[0].nav.position.distance(at);
    assert!((moved - 0.6).abs() < 1e-9, "shifted {moved} m");
}

#[test]
fn a_man_waiting_for_fire_superiority_to_charge_stays_down() {
    let stance = |trigger| {
        let mut b = duel(70.5, vec![], |d| {
            d.charge_distance = Some(60.0);
            d.charge_trigger = Some(trigger);
        });
        // The standing German is not down, so the charge does not come yet.
        run(&mut b, 5.0);
        let me = unit_by_id(&b, FRENCH);
        assert_eq!(
            me.combat.behavior == Behavior::Charging,
            trigger == ChargeTrigger::Distance
        );
        french_stance(&b)
    };
    assert_eq!(stance(ChargeTrigger::EnemySuppressed), Stance::Prone);
    assert_eq!(stance(ChargeTrigger::Distance), Stance::Standing);
}
