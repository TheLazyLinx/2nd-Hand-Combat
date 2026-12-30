//! Who sees to a wounded man (ADR 0023, ADR 0031): prisoners to their own wounds, and idle men to
//! comrades who lie bleeding near them.

use super::*;

/// Makes unit `idx` a prisoner, as a broken man caught in close combat.
fn give_up(battle: &mut Battle, idx: usize) {
    let u = &mut battle.units_mut_for_test()[idx];
    let m = u.morale.as_mut().unwrap();
    m.band = crate::morale::Band::Broken;
    m.surrendered = true;
    u.combat.behavior = Behavior::Surrendered;
}

/// A prisoner, with a friend at `friend` on the same row, once he has bandaged his wound.
fn bandaged_prisoner(friend: f64) -> Battle {
    // He used to bleed until he collapsed, with the dressing in his pocket.
    let mut battle = walled_battle(&[
        (5.5, MedicalPolicy::OutOfContact),
        (friend, MedicalPolicy::Never),
    ]);
    give_up(&mut battle, 0);
    // The enemy who guards him is no reason to wait, nor is the reload he was in.
    let u = &mut battle.units_mut_for_test()[0];
    u.perception.last_contact = 1;
    u.combat.set_attack_cooldown(10);
    let done = dressing_started_within(&mut battle, 0, 1.0);
    while battle.tick() < done {
        battle.step();
    }
    battle
}

#[test]
fn a_prisoner_bandages_his_own_wound() {
    let battle = bandaged_prisoner(18.5);
    let u = &battle.units_for_test()[0];
    assert!(!u.is_bleeding() && u.is_surrendered());
    assert_eq!(u.inventory.count("field-dressing"), 0);
}

/// His friend frees him before he is done (ADR 0014, amendment of 30 December 2026).
#[test]
fn a_man_freed_while_he_bandages_himself_finishes_it() {
    let battle = bandaged_prisoner(9.5);
    let u = &battle.units_for_test()[0];
    assert!(!u.is_bleeding() && !u.is_surrendered());
    assert_eq!(u.inventory.count("field-dressing"), 0);
}

/// A man lying bleeding at 5.5 m, and sound men at `xs` along the same row, out of sight of the
/// enemy. Neither the fallen man nor his dressing helps himself.
fn fallen_and_idle(xs: &[f64]) -> Battle {
    let men: Vec<(f64, MedicalPolicy)> = std::iter::once((5.5, MedicalPolicy::Never))
        .chain(xs.iter().map(|&x| (x, MedicalPolicy::OutOfContact)))
        .collect();
    let mut battle = walled_battle(&men);
    lay_low(&mut battle);
    battle
}

/// Man 0 is down and bleeding.
fn lay_low(battle: &mut Battle) {
    let u = &mut battle.units_mut_for_test()[0];
    u.vitals.hp = 40.0;
    let w = u.vitals.wounds.as_mut().unwrap();
    w.injury = InjuryState::Incapacitated;
    w.bleeding_rate = 0.2;
    w.incapacitated_tick = Some(0);
    u.combat.behavior = Behavior::Incapacitated;
}

/// Which man, if any, starts to bandage the fallen one within 20 s.
fn helper(battle: &mut Battle) -> Option<usize> {
    (0..(20.0 / STEP) as u32).find_map(|_| {
        battle.step();
        let units = battle.units_for_test();
        (0..units.len()).find(|&i| {
            units[i]
                .combat
                .dressing
                .is_some_and(|d| d.patient == Some(0))
        })
    })
}

#[test]
fn the_nearest_idle_man_walks_to_a_bleeding_comrade_and_uses_the_mans_own_dressing() {
    let mut battle = fallen_and_idle(&[14.5, 12.5]);
    assert_eq!(helper(&mut battle), Some(2), "the nearer of the two");
    let start = battle.units_for_test()[1].nav.position;
    assert!(start.x > 14.0, "the other stays where he is: {start:?}");
    for _ in 0..(6.0 / STEP) as u32 {
        battle.step();
    }
    let units = battle.units_for_test();
    assert!(!units[0].is_bleeding() && units[0].vitals.wounds.unwrap().stabilized);
    assert_eq!(units[0].inventory.count("field-dressing"), 0);
    assert_eq!(units[2].inventory.count("field-dressing"), 1);
    assert!(units[2].combat.aiding.is_none());
}

#[test]
fn a_helper_uses_his_own_dressing_when_the_wounded_man_has_none() {
    let spend = |battle: &mut Battle, i: usize| {
        let inventory = &mut battle.units_mut_for_test()[i].inventory;
        let item = inventory
            .find_usable_category(ItemCategory::Medical)
            .unwrap();
        inventory.use_item_by_id(item).unwrap();
    };
    let mut battle = fallen_and_idle(&[12.5]);
    spend(&mut battle, 0);
    assert_eq!(helper(&mut battle), Some(1));
    for _ in 0..(6.0 / STEP) as u32 {
        battle.step();
    }
    let units = battle.units_for_test();
    assert!(!units[0].is_bleeding());
    assert_eq!(units[1].inventory.count("field-dressing"), 0);
    // With none between them he stays at his post.
    let mut battle = fallen_and_idle(&[12.5]);
    spend(&mut battle, 0);
    spend(&mut battle, 1);
    assert_eq!(helper(&mut battle), None);
    assert_eq!(battle.units_for_test()[1].nav.position.x, 12.5);
}

#[test]
fn nobody_goes_far_or_leaves_a_fight_for_a_comrade() {
    assert_eq!(helper(&mut fallen_and_idle(&[16.5])), None, "11 m away");

    let mut unwilling = fallen_and_idle(&[12.5]);
    unwilling.units_mut_for_test()[1]
        .doctrine
        .medical
        .aid_comrades = false;
    assert_eq!(helper(&mut unwilling), None);

    // A report of an enemy near him, or his own last shot, keeps him there for 10 s.
    let idle = || fallen_and_idle(&[12.5]).units_for_test()[1].clone();
    let free = |u: &crate::unit::Unit, tick: u32| crate::wounds::aid::free_to_help(u, &[], tick);
    assert!(free(&idle(), 100));
    let mut told = idle();
    let enemy = |metres: f64| Point {
        x: 12.5 + metres,
        y: 5.5,
    };
    told.perception.remember_for_test(enemy(120.0), 100);
    assert!(free(&told, 101), "an enemy 120 m off is no reason to stay");
    told.perception.remember_for_test(enemy(80.0), 100);
    assert!(!free(&told, 101) && free(&told, 300));
    let mut firing = idle();
    firing.combat.revealed_until = 100 + crate::definitions::REVEAL_TICKS;
    assert!(!free(&firing, 101) && free(&firing, 300));
    let mut under_fire = idle();
    under_fire.morale.as_mut().unwrap().suppression = 1.0;
    assert!(!free(&under_fire, 100));
}

#[test]
fn a_man_does_not_go_round_a_wall_to_a_comrade() {
    // The comrade lies just behind the wall at 20 m, his enemies' side of it.
    let mut battle = fallen_and_idle(&[18.5]);
    battle.units_mut_for_test()[0].nav.position.x = 22.5;
    assert_eq!(helper(&mut battle), None);
    assert_eq!(battle.units_for_test()[1].nav.position.x, 18.5);
}

#[test]
fn a_squad_leader_leaves_the_wounded_to_his_men() {
    // Men 1 to 3 are a squad: the fallen man, then two sound ones, the nearer of them leading.
    let squad = |leader: u32| {
        let mut units = vec![
            place(1, 0, 5.5, MedicalPolicy::Never),
            place(2, 0, 11.5, MedicalPolicy::OutOfContact),
            place(3, 0, 13.5, MedicalPolicy::OutOfContact),
        ];
        for u in &mut units {
            u.group = Some(1);
        }
        units.push(place(10, 1, 35.5, MedicalPolicy::Never));
        let mut battle = Battle::new(Scenario {
            time_limit: Some(120.0),
            groups: vec![GroupDefinition {
                id: 1,
                name: "Escouade".into(),
                faction: 0,
                parent: None,
                leader: Some(leader),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            ..crate::test_builders::scenario(walled_map(), units)
        })
        .unwrap();
        lay_low(&mut battle);
        helper(&mut battle)
    };
    assert_eq!(squad(3), Some(1), "the nearer man goes");
    assert_eq!(squad(2), Some(2), "unless he leads the squad");
}
