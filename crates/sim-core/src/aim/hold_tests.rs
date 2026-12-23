//! Holding the aim (ADR 0026 §1, holding amendment): a rifleman whose man drops out of sight
//! keeps his rifle on him for `AIM_HOLD_SECONDS` and fires on him when he shows again, instead of
//! starting a new line-up on someone else behind cover; a man gone longer than that is given up,
//! a man in the open is taken at once, and a man still in view behind cover that stops the shot
//! is given up once the shooter has waited that long with his aim complete.

use super::*;
use crate::{
    aim::timing::AimKey,
    definitions::{STEP, TUNING},
    types::*,
    unit::Unit,
    Battle,
};

const SHOOTER: u32 = 1;
const FIRST: u32 = 50;
const SECOND: u32 = 51;
/// Behind a 1 m wall: shootable, but not in the open.
const SECOND_AT: Point = Point { x: 140.5, y: 16.5 };
/// In the open, clear of the wall.
const OPEN_AT: Point = Point { x: 140.5, y: 22.5 };
const FIRST_AT: Point = Point { x: 130.5, y: 12.5 };
/// Behind a 3 m wall, out of the shooter's sight.
const HIDDEN_AT: Point = Point { x: 160.5, y: 30.5 };
/// Behind a 1.45 m parapet: his head shows over it, his body does not.
const PARAPET_AT: Point = Point { x: 160.5, y: 6.5 };

/// A French rifleman at the west end, an unarmed man in the open 120 m east of him and another
/// behind a 1 m wall 130 m east, with a tall wall to one side that hides `HIDDEN_AT` from him and
/// a parapet to the other in front of `PARAPET_AT`.
fn battle() -> Battle {
    let hold = DoctrineOverrides {
        mission: Some(Mission::Hold),
        fire_posture: Some(FirePosture::Standing),
        fire_tempo: Some(FireTempo::Aimed),
        tempo_latitude: Some(TempoLatitude::Strict),
        engagement_distance: Some(250.0),
        ..Default::default()
    };
    let man = |id, faction, position, armed: bool| UnitPlacement {
        id,
        faction,
        definition_id: "fr-infantry-1914".into(),
        position,
        doctrine: hold.clone(),
        loadout: (!armed).then(|| UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let mut map = ArenaMap::flat(200, 40);
    map.obstacles.push(Obstacle {
        x: 150,
        y: 24,
        width: 1,
        height: 12,
        height_metres: 3.0,
    });
    map.obstacles.push(Obstacle {
        x: 158,
        y: 1,
        width: 1,
        height: 11,
        height_metres: 1.45,
    });
    map.obstacles.push(Obstacle {
        x: 138,
        y: 14,
        width: 1,
        height: 5,
        height_metres: 1.0,
    });
    let units = vec![
        man(SHOOTER, 0, Point { x: 10.5, y: 12.5 }, true),
        man(FIRST, 1, FIRST_AT, false),
        man(SECOND, 1, SECOND_AT, false),
    ];
    Battle::new(crate::test_builders::scenario(map, units)).unwrap()
}

fn unit(battle: &Battle, id: u32) -> &Unit {
    battle
        .units_for_test()
        .iter()
        .find(|u| u.placement.id == id)
        .unwrap()
}

/// Keeps everyone unhurt and calm, so only the aim decides.
fn step_calm(battle: &mut Battle) {
    for u in battle.units_mut_for_test() {
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
        if let Some(m) = u.morale.as_mut() {
            (m.morale, m.suppression) = (100.0, 0.0);
        }
    }
    battle.step();
}

fn put(battle: &mut Battle, id: u32, at: Point) {
    let u = battle
        .units_mut_for_test()
        .iter_mut()
        .find(|u| u.placement.id == id)
        .unwrap();
    u.nav.position = at;
    u.nav.goal = None;
    u.nav.route.clear();
}

/// Steps until the shooter is aiming (lined up, aim not complete) at the first man.
fn until_aiming_at_first(battle: &mut Battle) {
    for _ in 0..(20.0 / STEP) as usize {
        step_calm(battle);
        let aim = unit(battle, SHOOTER).combat.aim;
        let tick = battle.tick();
        if aim.target == Some(AimKey::Unit(FIRST))
            && tick >= aim.aim_from_tick
            && tick + 4 < aim.ready_tick
        {
            return;
        }
    }
    panic!("the shooter never aimed at the nearer man");
}

#[test]
fn a_rifleman_holds_his_aim_on_a_man_who_ducks_out_of_sight_and_fires_when_he_shows() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, HIDDEN_AT);
    for _ in 0..(2.0 / STEP) as usize {
        step_calm(&mut b);
        assert_eq!(
            unit(&b, SHOOTER).combat.aim.target,
            Some(AimKey::Unit(FIRST)),
            "he keeps his rifle on the man, not the one behind the wall"
        );
    }
    put(&mut b, FIRST, FIRST_AT);
    for _ in 0..(3.0 / STEP) as usize {
        step_calm(&mut b);
        if let Some((id, _)) = unit(&b, SHOOTER).combat.fire_target {
            assert_eq!(id, FIRST, "his first shot goes at the man he held on");
            return;
        }
    }
    panic!("he never fired once the man showed again");
}

#[test]
fn a_friends_report_of_the_hidden_man_does_not_end_the_hold() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, HIDDEN_AT);
    step_calm(&mut b);
    let now = b.tick();
    let shooter = b
        .units_mut_for_test()
        .iter_mut()
        .find(|u| u.placement.id == SHOOTER)
        .unwrap();
    shooter.perception.receive_report(
        now,
        &crate::unit::ContactReport {
            enemy_id: FIRST,
            enemy_faction: 1,
            position: HIDDEN_AT,
            body: crate::unit::Body::upright(crate::definitions::default_unit_spec()),
            observed_tick: now,
            hops: 1,
            error_radius: 1.0,
        },
    );
    assert!(
        unit(&b, SHOOTER)
            .perception
            .threats_slice()
            .iter()
            .any(|t| t.id == FIRST && t.source == ContactSource::Reported),
        "the report replaces his own sighting"
    );
    for _ in 0..(2.0 / STEP) as usize {
        step_calm(&mut b);
        assert_eq!(
            unit(&b, SHOOTER).combat.aim.target,
            Some(AimKey::Unit(FIRST)),
            "he keeps his rifle on the man he was aiming at"
        );
    }
}

#[test]
fn a_man_out_of_sight_longer_than_the_hold_is_given_up_for_one_in_sight() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, HIDDEN_AT);
    let hold_steps = (AIM_HOLD_SECONDS / STEP) as usize;
    for _ in 0..hold_steps + (2.0 / STEP) as usize {
        step_calm(&mut b);
    }
    assert_eq!(
        unit(&b, SHOOTER).combat.aim.target,
        Some(AimKey::Unit(SECOND)),
        "after the hold he lines up on the man he can see"
    );
}

#[test]
fn a_man_in_view_behind_a_parapet_is_given_up_after_the_hold() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, PARAPET_AT);
    let ready = unit(&b, SHOOTER).combat.aim.ready_tick;
    let hold_ticks = (AIM_HOLD_SECONDS / STEP) as u32;
    while b.tick() <= ready + hold_ticks + (2.0 / STEP) as u32 {
        step_calm(&mut b);
        assert_eq!(
            unit(&b, SHOOTER).combat.fire_target.map(|(id, _)| id),
            None,
            "the parapet stops every shot at the first man, and the hold keeps him off the second"
        );
        if unit(&b, SHOOTER).combat.aim.target == Some(AimKey::Unit(SECOND)) {
            break;
        }
    }
    let shooter = unit(&b, SHOOTER);
    assert!(
        shooter
            .perception
            .threats_slice()
            .iter()
            .any(|t| t.id == FIRST
                && t.source == ContactSource::Seen
                && t.tick + TUNING.sight_far_refresh_ticks >= b.tick()),
        "he still sees the man's head over the parapet (at 150 m, on the far-sight refresh)"
    );
    assert_eq!(
        shooter.combat.aim.target,
        Some(AimKey::Unit(SECOND)),
        "after waiting out the hold he lines up on the man he can shoot"
    );
}

#[test]
fn a_holding_rifleman_takes_a_man_in_the_open() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, HIDDEN_AT);
    put(&mut b, SECOND, OPEN_AT);
    for _ in 0..(1.0 / STEP) as usize {
        step_calm(&mut b);
        if unit(&b, SHOOTER).combat.aim.target == Some(AimKey::Unit(SECOND)) {
            return;
        }
    }
    panic!("he kept holding on a hidden man while another stood in the open");
}

#[test]
fn a_man_back_from_a_lapsed_aim_does_not_hold_it_on_a_hidden_man() {
    let lapse = TUNING.sight_far_refresh_ticks;
    // Whom the shooter aims at when he is back, `left` ticks after he left his aim.
    let back_after = |left: u32| {
        let mut b = battle();
        until_aiming_at_first(&mut b);
        // He knows the man behind the wall too, who takes longer to make out (`recognition.rs`).
        b.identify_for_test(SHOOTER, SECOND);
        put(&mut b, FIRST, HIDDEN_AT);
        // Until his next look shows him that the man is gone.
        for _ in 0..=lapse {
            step_calm(&mut b);
        }
        let tick = b.tick() + 1;
        let aim = &mut b.units_mut_for_test()[0].combat.aim;
        assert_eq!(aim.target, Some(AimKey::Unit(FIRST)), "holding");
        aim.on_tick = tick - left;
        step_calm(&mut b);
        unit(&b, SHOOTER).combat.aim.target
    };
    assert_eq!(back_after(lapse), Some(AimKey::Unit(FIRST)));
    assert_eq!(back_after(lapse + 1), Some(AimKey::Unit(SECOND)));
}

#[test]
fn a_man_who_shows_again_is_lined_up_again_before_the_shot() {
    let mut b = battle();
    until_aiming_at_first(&mut b);
    put(&mut b, FIRST, HIDDEN_AT);
    // His aim is complete while the man is out of sight.
    while b.tick() <= unit(&b, SHOOTER).combat.aim.ready_tick {
        step_calm(&mut b);
    }
    assert_eq!(
        unit(&b, SHOOTER).combat.aim.target,
        Some(AimKey::Unit(FIRST)),
        "holding"
    );
    put(&mut b, FIRST, FIRST_AT);
    let shown = b.tick();
    for _ in 0..(4.0 / STEP) as usize {
        step_calm(&mut b);
        let shooter = unit(&b, SHOOTER);
        if let Some((_, fired)) = shooter.combat.fire_target {
            let began = shooter.combat.aim.laid.expect("he aimed at him").tick;
            assert!(began >= shown, "a new line-up once the man shows");
            let waited = f64::from(fired - began) * STEP;
            assert!(
                (0.5..=2.0).contains(&waited),
                "a quick line-up and a hurried shot, not {waited:.2} s"
            );
            return;
        }
    }
    panic!("he never fired once the man showed again");
}
