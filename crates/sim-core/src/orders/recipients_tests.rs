//! Orders nobody can receive: refused when the commander knows it himself, otherwise reported back
//! with the delay of any other report (`recipients.rs`, `dispatch.rs`).

use super::*;
use crate::battle::Battle;

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Officer 1 at (10.5, 30.5), squad 10 (units 2 and 3) `squad_x` m along the map, and squad 11,
/// which has no soldiers.
fn battle(squad_x: f64) -> Battle {
    let soldier = |id, faction, def: &str, position, group| UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position,
        group,
        ..Default::default()
    };
    let group = |id, leader| GroupDefinition {
        id,
        name: format!("Squad {id}"),
        faction: 0,
        parent: None,
        leader,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let mut map = ArenaMap::flat(240, 60);
    // Screens the enemy, so nobody fights during the test.
    map.obstacles.push(Obstacle {
        x: 200,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let mut factions = crate::default_factions();
    for f in &mut factions {
        f.doctrine.mission = Some(Mission::Hold);
    }
    Battle::new(Scenario {
        seed: 3,
        factions,
        groups: vec![group(10, Some(2)), group(11, None)],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: true,
        }),
        ..crate::test_builders::scenario(
            map,
            vec![
                soldier(1, 0, "fr-officer-1914", p(10.5, 30.5), None),
                soldier(2, 0, "fr-infantry-1914", p(squad_x, 30.5), Some(10)),
                soldier(3, 0, "fr-infantry-1914", p(squad_x, 32.5), Some(10)),
                soldier(20, 1, "de-infantry-1914", p(230.5, 30.5), None),
            ],
        )
    })
    .expect("valid scenario")
}

fn hold(target: OrderTarget) -> OrderInput {
    OrderInput {
        target,
        payload: OrderPayload::Hold { position: None },
        plan: None,
    }
}

fn shout(radius_m: f64) -> OrderInput {
    hold(OrderTarget::NearbyVoice { radius_m })
}

fn to_squad(group_id: u32) -> OrderInput {
    hold(OrderTarget::Group { group_id })
}

fn lose_squad(battle: &mut Battle) {
    for u in &mut battle.units_mut_for_test()[1..3] {
        u.vitals.hp = 0.0;
    }
}

fn officer(battle: &Battle, viewer: Viewer) -> OfficerSnapshot {
    battle
        .officer_snapshot_for_viewer(&viewer)
        .expect("Officer Mode")
}

const COMMANDER: Viewer = Viewer::Commander { unit_id: 1 };

/// Steps until the commander hears that an order was not delivered, and returns the report with
/// the tick at which the order's journey ended.
fn wait_for_report(battle: &mut Battle) -> (UndeliveredOrder, u32) {
    let mut ended = None;
    for _ in 0..4000 {
        battle.step();
        let seen = officer(battle, COMMANDER);
        if seen.in_transit_orders.is_empty() {
            ended.get_or_insert(battle.tick());
        }
        // Even the all-seeing view hears of it no sooner.
        assert_eq!(
            officer(battle, Viewer::AllSeeing).recent_undelivered,
            seen.recent_undelivered
        );
        if let [report] = seen.recent_undelivered[..] {
            assert_eq!(report.tick, battle.tick());
            return (report, ended.expect("reported after the order's journey"));
        }
    }
    panic!("the commander never heard that the order was not delivered");
}

#[test]
fn a_shout_nobody_can_hear_is_refused() {
    for (squad_x, radius_m, refused) in
        [(14.5, 20.0, false), (14.5, 2.0, true), (150.5, 20.0, true)]
    {
        let mut battle = battle(squad_x);
        let checked = battle.check_order(&shout(radius_m));
        assert_eq!(checked.is_err(), refused, "{squad_x} m, {radius_m} m");
        assert_eq!(
            checked.err(),
            battle.queue_order(shout(radius_m)).err(),
            "the check and the order agree"
        );
    }
}

#[test]
fn a_shout_whose_hearers_fall_before_they_can_act_is_reported_at_once() {
    let mut battle = battle(14.5);
    let seq = battle.queue_order(shout(20.0)).expect("heard");
    battle.step();
    lose_squad(&mut battle);
    let (report, ended) = wait_for_report(&mut battle);
    assert_eq!((report.seq, report.group_id), (seq, None));
    assert_eq!(report.tick, ended);
}

#[test]
fn an_order_to_a_lost_squad_is_sent_and_the_news_comes_back_by_runner() {
    for lost_before_sending in [true, false] {
        let mut battle = battle(150.5);
        if lost_before_sending {
            lose_squad(&mut battle);
            battle.step();
        }
        assert_eq!(
            battle.check_order(&to_squad(10)),
            Ok(()),
            "a refusal would tell the commander of losses he has not heard about"
        );
        let seq = battle.queue_order(to_squad(10)).expect("sent");
        let sent = battle.tick();
        battle.step();
        let on_its_way = officer(&battle, COMMANDER).in_transit_orders;
        assert_eq!(on_its_way.len(), 1);
        assert_eq!(on_its_way[0].transport, OrderTransport::Messenger);
        lose_squad(&mut battle);

        let (report, ended) = wait_for_report(&mut battle);
        assert_eq!((report.seq, report.group_id), (seq, Some(10)));
        // 140 m at a runner's 3.1 m/s is some 45 s, or 900 ticks, each way.
        assert!(ended - sent > 800, "out: {} ticks", ended - sent);
        assert!(report.tick - ended > 800, "back: {}", report.tick - ended);
        assert!(officer(&battle, COMMANDER).active_group_orders.is_empty());
    }
}

#[test]
fn an_order_to_a_squad_that_never_had_soldiers_is_refused() {
    let mut battle = battle(14.5);
    assert!(battle.check_order(&to_squad(11)).is_err());
    assert!(battle.queue_order(to_squad(11)).is_err());
    assert!(battle.order_log().is_empty());
}

#[test]
fn a_delivered_order_is_never_reported_as_undelivered() {
    let mut battle = battle(14.5);
    battle.queue_order(to_squad(10)).expect("sent");
    for _ in 0..400 {
        battle.step();
    }
    let seen = officer(&battle, COMMANDER);
    assert!(seen.recent_undelivered.is_empty());
    assert_eq!(seen.active_group_orders.len(), 1);
}
