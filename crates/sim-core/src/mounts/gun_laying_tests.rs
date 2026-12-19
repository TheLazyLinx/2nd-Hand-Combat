//! Gun-laying bodies (ADR 0027 Phase 2): a seated gunner keeps his eye at his gun's sight line,
//! `muzzle_height + 0.10 m`, so he shows exactly that much above a parapet, and a gunner pinned
//! flat below the sights cannot lay the gun, which falls silent until he is back on it. A crew
//! holding fire lies concealed below its sights (Phase 3).

use super::tests::{crew_unit, mg_scenario};
use super::*;
use crate::{types::*, Battle};

/// An MG 08 with two German crewmen at `(20.5, 20.5)` and French riflemen `enemy_x` metres east.
fn mg_08_against(enemy_x: f64) -> Battle {
    gun_team(Gun::Mg08, enemy_x, DoctrineOverrides::default(), None)
}

#[derive(Clone, Copy, PartialEq)]
enum Gun {
    /// German MG 08 crew against French riflemen, in the open.
    Mg08,
    /// French St-Étienne crew against German riflemen, behind a 0.6 m parapet 1.5 m ahead.
    StEtienneDugIn,
}

/// A two-man gun team at `(20.5, 20.5)` facing east under doctrine `team`, and four enemy
/// riflemen `enemy_x` metres east carrying `enemy_loadout` (their own if `None`).
fn gun_team(
    gun: Gun,
    enemy_x: f64,
    team: DoctrineOverrides,
    enemy_loadout: Option<UnitLoadout>,
) -> Battle {
    let (gun_id, crew, enemy) = match gun {
        Gun::Mg08 => ("mg-08", "de-mg-crew-1914", "fr-infantry-1914"),
        Gun::StEtienneDugIn => ("st-etienne-1907", "fr-mg-crew-1914", "de-infantry-1914"),
    };
    let mut units = vec![
        crew_unit(1, 0, crew, pt(20.5, 20.5), Some(1), vec![]),
        crew_unit(2, 0, crew, pt(19.5, 21.3), Some(1), vec![]),
    ];
    for k in 0..4u32 {
        let y = 16.5 + k as f64 * 2.5;
        let mut rifleman = crew_unit(10 + k, 1, enemy, pt(enemy_x, y), None, vec![]);
        rifleman.loadout = enemy_loadout.clone();
        units.push(rifleman);
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Gun team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: team,
        standing_plan: None,
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: gun_id.into(),
        position: pt(20.5, 20.5),
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let mut map = ArenaMap::flat(260, 40);
    if gun == Gun::StEtienneDugIn {
        map.obstacles.push(Obstacle {
            x: 22,
            y: 16,
            width: 1,
            height: 9,
            height_metres: 0.6,
        });
    }
    let sc = mg_scenario(map, 7, units, groups, mounts, None);
    Battle::new(sc).expect("gun scenario starts")
}

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Keeps every soldier unhurt and the French steady, so only the test's own pressure acts.
fn step_unhurt(battle: &mut Battle) {
    for u in battle.units_mut_for_test() {
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
    }
    battle.step();
}

fn gunner(battle: &Battle) -> &Unit {
    &battle.units_for_test()[battle.mounts_for_test()[0].gunner.expect("gun crewed")]
}

#[test]
fn seated_gunner_lays_the_gun_with_his_eye_at_its_sights() {
    let mut battle = mg_08_against(200.5);
    // Time to lay the gun, identify the man at 180 m (`recognition.rs`), and fire.
    for _ in 0..140 {
        step_unhurt(&mut battle);
    }
    let sight = spec::MG_08.muzzle_height + spec::GUN_SIGHT_ABOVE_BORE_M;
    let g = gunner(&battle);
    let body = g.body();
    assert_eq!(g.combat.gun_sight, Some(sight));
    assert_eq!(g.morale.as_ref().unwrap().stance, Stance::Kneeling);
    assert!(
        (body.eye_height() - sight).abs() < 1e-9,
        "eye {}",
        body.eye_height()
    );
    assert!((body.body_height() - (sight + 0.10)).abs() < 1e-9);
    assert!(
        battle.mounts_for_test()[0].shots_fired > 0,
        "laid gun fires"
    );
}

#[test]
fn a_pinned_gunner_drops_below_the_sights_and_the_gun_falls_silent() {
    let mut battle = mg_08_against(200.5);
    while battle.mounts_for_test()[0].shots_fired == 0 {
        step_unhurt(&mut battle);
        assert!(battle.tick() < 400, "gun opens fire");
    }
    // Pin the gunner: he goes prone, below the 0.55 m sights, and the gun stops.
    let g_idx = battle.mounts_for_test()[0].gunner.unwrap();
    let pin = |battle: &mut Battle| {
        let m = battle.units_mut_for_test()[g_idx].morale.as_mut().unwrap();
        m.suppression = 100.0;
    };
    for _ in 0..60 {
        pin(&mut battle);
        step_unhurt(&mut battle);
    }
    let g = gunner(&battle);
    assert_eq!(g.morale.as_ref().unwrap().stance, Stance::Prone);
    assert!(g.body().eye_height() < g.combat.gun_sight.unwrap());
    let silent_from = battle.mounts_for_test()[0].shots_fired;
    for _ in 0..100 {
        pin(&mut battle);
        step_unhurt(&mut battle);
    }
    assert_eq!(
        gunner(&battle).placement.id,
        1,
        "the pinned gunner keeps his seat"
    );
    assert_eq!(battle.mounts_for_test()[0].shots_fired, silent_from);
}

#[test]
fn a_crew_holding_fire_lies_concealed_below_its_sights() {
    // Unarmed riflemen 180 m off: nothing releases the held gun, and the 0.6 m parapet hides the
    // ducked gunner.
    let hold = DoctrineOverrides {
        fire_discipline: Some(FireDiscipline::HoldFire),
        ..Default::default()
    };
    let unarmed = Some(UnitLoadout::Inline { entries: vec![] });
    let mut battle = gun_team(Gun::StEtienneDugIn, 200.5, hold, unarmed);
    let mut down = 0;
    for _ in 0..200 {
        step_unhurt(&mut battle);
        let g = gunner(&battle);
        if g.combat.duck.ducked {
            down += 1;
            assert!(g.body().eye_height() < g.combat.gun_sight.unwrap());
        }
    }
    assert!(down >= 150, "down {down} of 200 ticks");
    assert!(gunner(&battle).combat.duck.gun_holding_fire);
    assert_eq!(battle.mounts_for_test()[0].shots_fired, 0);
}
