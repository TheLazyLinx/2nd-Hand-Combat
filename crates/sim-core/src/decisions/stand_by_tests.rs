//! The player's officer without an order: he holds, takes cover close by and defends himself, and
//! nothing in his doctrine moves him (#316). Each rule is checked against a man nobody plays.

use crate::{
    battle::{platoon_scene::*, Battle},
    types::*,
};

/// The platoon without its wall and the officer alone in front, the German 30 m from him, whose
/// rifle is empty for the length of the test.
fn scene(edit: impl FnOnce(&mut Scenario)) -> Scenario {
    let mut s = platoon();
    s.map.obstacles.clear();
    s.units.iter_mut().for_each(|u| match u.id {
        1 => {
            u.position = pt(100.5, 60.5);
            u.doctrine = DoctrineOverrides::default();
        }
        GERMAN => u.position = pt(130.5, 60.5),
        _ => {}
    });
    edit(&mut s);
    s
}

/// Runs `seconds` without fire. How far from where he began soldier `id` got, and how he behaved.
fn watch(b: &mut Battle, id: u32, seconds: u32) -> (f64, Vec<Behavior>) {
    let from = soldier(b, id).nav.position;
    let (mut farthest, mut seen) = (0.0_f64, vec![]);
    for _ in 0..seconds * 20 {
        for u in b.units_mut_for_test() {
            u.combat.set_attack_cooldown(100);
        }
        b.step();
        let u = soldier(b, id);
        farthest = farthest.max(u.nav.position.distance(from));
        if !seen.contains(&u.combat.behavior) {
            seen.push(u.combat.behavior.clone());
        }
    }
    (farthest, seen)
}

fn player(s: &mut Scenario) {
    commanded(s, FR, 1);
}

fn charging(s: &mut Scenario) {
    s.factions[0].doctrine.charge_distance = Some(45.0);
}

#[test]
fn he_does_not_charge_with_his_side() {
    let run = |mode: fn(&mut Scenario)| {
        let s = scene(|s| {
            charging(s);
            mode(s);
        });
        watch(&mut Battle::new(s).unwrap(), 1, 8)
    };
    let (moved, seen) = run(|_| {});
    assert!(
        moved > 5.0 && seen.contains(&Behavior::Charging),
        "{seen:?}"
    );
    let (moved, seen) = run(player);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::Charging),
        "{moved} {seen:?}"
    );
}

#[test]
fn a_wound_does_not_send_him_back() {
    let run = |mode: fn(&mut Scenario)| {
        let mut b = Battle::new(scene(mode)).unwrap();
        edit(&mut b, 1, |u| {
            u.doctrine.fallback_hp = 50.0;
            u.vitals.hp = 40.0;
        });
        watch(&mut b, 1, 5)
    };
    assert!(run(|_| {}).1.contains(&Behavior::FallingBack));
    let (moved, seen) = run(player);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::FallingBack),
        "{moved} {seen:?}"
    );
}

/// Nor does he patrol or walk along with his squads; one the player does not command still does.
#[test]
fn he_does_not_set_off_on_patrol() {
    let run = |mode: fn(&mut Scenario)| {
        let mut s = platoon();
        s.map.patrol = vec![pt(10.5, 60.5), pt(140.5, 60.5)];
        for f in &mut s.factions {
            f.doctrine.mission = Some(Mission::Patrol);
        }
        s.units.iter_mut().for_each(|u| u.doctrine.mission = None);
        mode(&mut s);
        watch(&mut Battle::new(s).unwrap(), 1, 20).0
    };
    assert!(run(|_| {}) > 5.0);
    assert!(run(player) < 0.5);
}

/// Both within reach of his pistol and far beyond it.
#[test]
fn he_takes_cover_close_by_and_goes_no_farther() {
    for enemy_at in [130.5, 180.5] {
        let mut s = scene(player);
        let german = s.units.iter_mut().find(|u| u.id == GERMAN).unwrap();
        german.position.x = enemy_at;
        s.map.obstacles.push(Obstacle {
            x: 101,
            y: 64,
            width: 1,
            height: 6,
            height_metres: 0.9,
        });
        let mut b = Battle::new(s).unwrap();
        let (moved, seen) = watch(&mut b, 1, 30);
        let radius = soldier(&b, 1).def.tactics.reposition_radius;
        assert!(moved > 1.0 && moved <= radius, "{moved} {seen:?}");
        let at = soldier(&b, 1).nav.position;
        assert!(at.x < 101.0 && at.y > 63.0, "behind the wall: {at:?}");
    }
}

#[test]
fn a_successor_stands_by_where_command_found_him() {
    let s = scene(|s| {
        charging(s);
        player(s);
        for u in &mut s.units {
            match u.id {
                1 => u.position = pt(10.5, 58.5),
                2 => u.position = pt(100.5, 60.5),
                _ => {}
            }
        }
    });
    let mut b = Battle::new(s).unwrap();
    edit(&mut b, 1, kill);
    b.step();
    assert_eq!(b.active_commander_id(), Some(2));
    let (moved, seen) = watch(&mut b, 2, 4);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::Charging),
        "{moved} {seen:?}"
    );
}

#[test]
fn once_his_order_is_withdrawn_he_stays_where_it_took_him() {
    let mut s = platoon();
    player(&mut s);
    let mut b = Battle::new(s).unwrap();
    let order = |b: &mut Battle, payload| {
        let target = OrderTarget::CommanderSelf;
        b.queue_order(OrderInput {
            target,
            payload,
            plan: None,
        })
        .unwrap();
    };
    let destination = pt(50.5, 90.5);
    order(
        &mut b,
        OrderPayload::CommanderMove {
            destination,
            route: None,
        },
    );
    watch(&mut b, 1, 40);
    assert!(soldier(&b, 1).nav.position.distance(destination) < 3.0);
    order(&mut b, OrderPayload::CancelOrder);
    let (moved, _) = watch(&mut b, 1, 20);
    assert!(moved < 0.5, "{moved}");
}

/// Orders the officer to follow `group_id` 12 m behind its leader.
fn follow(b: &mut Battle, group_id: u32) {
    b.queue_order(OrderInput {
        target: OrderTarget::CommanderSelf,
        payload: OrderPayload::CommanderFollow {
            group_id,
            distance_m: 12.0,
        },
        plan: None,
    })
    .unwrap();
}

#[test]
fn told_to_follow_his_own_hq_he_stands_by_and_does_not_charge() {
    let mut b = Battle::new(scene(|s| {
        charging(s);
        player(s);
    }))
    .unwrap();
    follow(&mut b, HQ);
    let (moved, seen) = watch(&mut b, 1, 8);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::Charging),
        "{moved} {seen:?}"
    );
}

#[test]
fn once_the_squad_he_follows_has_nobody_to_lead_it_he_stands_by() {
    let mut b = Battle::new(scene(|s| {
        charging(s);
        player(s);
    }))
    .unwrap();
    follow(&mut b, FIRST);
    let (moved, _) = watch(&mut b, 1, 4);
    assert!(moved > 2.0, "he did not set off after the squad: {moved}");
    for id in 11..26 {
        edit(&mut b, id, kill);
    }
    let (moved, seen) = watch(&mut b, 1, 8);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::Charging),
        "{moved} {seen:?}"
    );
}

#[test]
fn he_follows_his_own_hq_under_another_and_stands_by_once_he_leads_it() {
    let mut b = Battle::new(scene(|s| {
        charging(s);
        player(s);
        // His orderly leads the HQ he is in.
        s.groups.iter_mut().find(|g| g.id == HQ).unwrap().leader = Some(2);
    }))
    .unwrap();
    follow(&mut b, HQ);
    let (moved, _) = watch(&mut b, 1, 4);
    assert!(moved > 2.0, "he did not set off after his orderly: {moved}");
    edit(&mut b, 2, kill);
    let (moved, seen) = watch(&mut b, 1, 8);
    assert!(
        moved < 0.5 && !seen.contains(&Behavior::Charging),
        "{moved} {seen:?}"
    );
}
