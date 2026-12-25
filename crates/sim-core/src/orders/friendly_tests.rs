//! Friendly fog in Commander view (`friendly.rs`): his own soldiers, guns and squads are live only
//! in his line of sight, otherwise as last seen or reported.

use super::*;
use crate::battle::Battle;

const COMMANDER: Viewer = Viewer::Commander { unit_id: 1 };
/// The routine report interval, in ticks.
const INTERVAL: u32 = 300;
/// Long enough for the commander to look round again.
const LOOK: u32 = 6;

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Officer 1 at (10.5, 30.5) with runner 2 beside him in his own squad 9; squad 10 (soldiers 3 to
/// 6, with machine gun 1) at `squad_x`; a wall across the map at x = 40; the enemy walled off.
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
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    let mut map = ArenaMap::flat(240, 60);
    for x in [40, 200] {
        map.obstacles.push(Obstacle {
            x,
            y: 0,
            width: 1,
            height: 60,
            height_metres: 4.0,
        });
    }
    let mut factions = crate::default_factions();
    for f in &mut factions {
        f.doctrine.mission = Some(Mission::Hold);
    }
    let squad = |id, y| soldier(id, 0, "fr-infantry-1914", p(squad_x, y), Some(10));
    Battle::new(Scenario {
        seed: 3,
        factions,
        groups: vec![group(9, 1), group(10, 3)],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: true,
        }),
        emplaced_weapons: vec![EmplacedWeaponPlacement {
            id: 1,
            definition_id: "mg-08".into(),
            position: p(squad_x, 40.5),
            facing_rad: 0.0,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(0),
            ammo_rounds: 250,
            assigned_group: Some(10),
            ranged_in: None,
        }],
        ..crate::test_builders::scenario(
            map,
            vec![
                soldier(1, 0, "fr-officer-1914", p(10.5, 30.5), Some(9)),
                soldier(2, 0, "fr-infantry-1914", p(12.5, 30.5), Some(9)),
                squad(3, 28.5),
                squad(4, 30.5),
                squad(5, 32.5),
                squad(6, 34.5),
                soldier(20, 1, "de-infantry-1914", p(230.5, 30.5), None),
            ],
        )
    })
    .expect("valid scenario")
}

fn run(battle: &mut Battle, ticks: u32) {
    for _ in 0..ticks {
        battle.step();
    }
}

fn kill(battle: &mut Battle, ids: std::ops::RangeInclusive<u32>) {
    for u in battle.units_mut_for_test() {
        if ids.contains(&u.placement.id) {
            u.vitals.hp = 0.0;
        }
    }
}

/// How many of squad 10 `viewer` believes dead.
fn dead_seen(battle: &Battle, viewer: &Viewer) -> usize {
    let units = battle.snapshot_for_viewer(viewer).units;
    let squad: Vec<_> = units.iter().filter(|u| (3..=6).contains(&u.id)).collect();
    assert_eq!(squad.len(), 4, "he always has a picture of his squad");
    squad.iter().filter(|u| u.hp == Some(0.0)).count()
}

/// The tick soldier `id`'s compact record describes in Commander view.
fn known_tick(battle: &Battle, id: u32) -> u32 {
    let mut bytes = Vec::new();
    battle.write_compact_units_for_viewer(&COMMANDER, &mut bytes);
    let at = |rec: &[u8], o: usize| u32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
    bytes
        .chunks(crate::compact_layout::COMPACT_UNIT_BYTES)
        .find(|rec| at(rec, 24) == id)
        .map(|rec| at(rec, 44))
        .expect("soldier in the frame")
}

#[test]
fn a_loss_out_of_sight_is_unknown_until_the_report_of_it_arrives() {
    let mut b = battle(110.5);
    assert_eq!(known_tick(&b, 3), 0, "deployed there himself");
    run(&mut b, 20);
    kill(&mut b, 6..=6);
    b.step();
    let sent = b.tick();
    assert_eq!(dead_seen(&b, &Viewer::Faction { faction_id: 0 }), 1);
    assert_eq!(dead_seen(&b, &COMMANDER), 0);

    // A quarter lost: a runner leaves at once and needs about 34 s for the 100 m.
    let mut arrived = None;
    for _ in 0..900 {
        b.step();
        if dead_seen(&b, &COMMANDER) == 1 {
            arrived = Some(b.tick());
            break;
        }
        assert!(known_tick(&b, 6) < sent);
    }
    let arrived = arrived.expect("the runner arrives");
    assert!((650..750).contains(&(arrived - sent)), "{}", arrived - sent);
    assert_eq!(known_tick(&b, 6), sent, "the state when the runner left");
    assert!(b
        .unit_inspection_for_viewer(&COMMANDER, 6)
        .is_some_and(|i| i.contacts.is_empty()));
}

/// The morale state soldier 4's compact record gives `viewer`; `None` when it tells nothing.
fn morale_told(battle: &Battle, viewer: &Viewer) -> Option<MoraleStateKind> {
    use crate::compact_layout as layout;
    let mut bytes = Vec::new();
    battle.write_compact_units_for_viewer(viewer, &mut bytes);
    let record = bytes
        .chunks(layout::COMPACT_UNIT_BYTES)
        .find(|rec| rec[layout::COMPACT_OFFSET_ID] == 4)
        .expect("soldier in the frame");
    let code = record[layout::COMPACT_OFFSET_MORALE] & layout::COMPACT_MORALE_STATE_MASK;
    (code > 0).then(|| layout::MORALE_STATE_CODES[code as usize - 1])
}

fn shake(battle: &mut Battle) {
    for u in battle.units_mut_for_test() {
        if u.placement.id == 4 {
            let morale = u.morale.as_mut().expect("morale");
            morale.morale = 45.0;
            morale.band = crate::morale::Band::Shaken;
        }
    }
}

#[test]
fn how_a_man_holds_up_shows_at_once_in_sight_and_otherwise_with_the_next_report() {
    let mut near = battle(20.5);
    assert_eq!(
        morale_told(&near, &COMMANDER),
        Some(MoraleStateKind::Steady)
    );
    run(&mut near, LOOK);
    shake(&mut near);
    run(&mut near, LOOK);
    assert_eq!(
        morale_told(&near, &COMMANDER),
        Some(MoraleStateKind::Shaken)
    );
    // His comrades of another squad do not see how he feels.
    let runner = Viewer::Group { group_id: 9 };
    assert_eq!(morale_told(&near, &runner), None);

    // Squad 10 behind the wall: he knows how it started, then nothing until it sends word.
    let mut far = battle(60.5);
    run(&mut far, 1);
    let mut told = None;
    while told.is_none() && far.tick() < 3 * INTERVAL {
        shake(&mut far);
        far.step();
        if morale_told(&far, &COMMANDER) == Some(MoraleStateKind::Shaken) {
            told = Some(far.tick());
        }
    }
    assert!(told.expect("the report arrives") > INTERVAL);
}

#[test]
fn the_reports_are_never_shown_to_an_enemy_viewer() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    let enemy = Viewer::Commander { unit_id: 20 };
    let units = b.snapshot_for_viewer(&enemy).units;
    assert_eq!(units.iter().map(|u| u.id).collect::<Vec<_>>(), [20]);
    assert!(b.mounts_for_viewer(&enemy).is_empty());
}

#[test]
fn a_quiet_squad_reports_every_interval() {
    let mut b = battle(110.5);
    run(&mut b, INTERVAL + 800);
    let first = known_tick(&b, 3);
    assert_eq!(first, INTERVAL + 1);
    run(&mut b, INTERVAL);
    assert_eq!(known_tick(&b, 3), first + INTERVAL);
}

#[test]
fn in_line_of_sight_a_loss_shows_at_once() {
    let mut b = battle(25.5);
    run(&mut b, 20);
    assert_eq!(known_tick(&b, 6), b.tick());
    kill(&mut b, 6..=6);
    b.step();
    assert_eq!(dead_seen(&b, &COMMANDER), 1);
}

#[test]
fn out_of_sight_again_the_squad_stays_as_he_last_saw_it() {
    let mut b = battle(25.5);
    run(&mut b, 20);
    // He steps behind the wall; the squad is then lost.
    b.units_mut_for_test()[0].nav.position = p(60.5, 30.5);
    run(&mut b, LOOK);
    kill(&mut b, 3..=6);
    b.step();
    assert_eq!(dead_seen(&b, &COMMANDER), 0);
    let last_seen = known_tick(&b, 6);
    assert!(last_seen < b.tick() && last_seen >= 15, "{last_seen}");
    // Nobody is left to send word of it.
    run(&mut b, 3 * INTERVAL);
    assert_eq!(dead_seen(&b, &COMMANDER), 0);
    assert_eq!(known_tick(&b, 6), last_seen);
    // Back in sight, he sees for himself.
    b.units_mut_for_test()[0].nav.position = p(10.5, 30.5);
    run(&mut b, LOOK);
    assert_eq!(dead_seen(&b, &COMMANDER), 4);
}

#[test]
fn an_order_that_finds_nobody_brings_back_how_the_squad_was_found() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    kill(&mut b, 3..=6);
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::Hold { position: None },
        plan: None,
    })
    .expect("sent");
    for _ in 0..4000 {
        b.step();
        let told = !b
            .officer_snapshot_for_viewer(&COMMANDER)
            .expect("Officer Mode")
            .recent_undelivered
            .is_empty();
        assert_eq!(dead_seen(&b, &COMMANDER), if told { 4 } else { 0 });
        if told {
            return;
        }
    }
    panic!("the undelivered order was never reported");
}

#[test]
fn a_man_of_his_own_squad_behind_cover_sends_word_too() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    b.units_mut_for_test()[1].nav.position = p(48.5, 30.5);
    run(&mut b, LOOK);
    assert!(known_tick(&b, 2) < b.tick(), "hidden by the wall");
    run(&mut b, INTERVAL + 400);
    assert!(known_tick(&b, 2) > INTERVAL);
}

#[test]
fn guns_and_squad_cues_out_of_sight_are_as_last_reported() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    let gun = |b: &Battle, v: &Viewer| b.mounts_for_viewer(v).remove(0);
    let leader = |b: &Battle, v: &Viewer| {
        let cues = b.group_snapshots_for_viewer(v);
        cues.iter().find(|c| c.group_id == 10).unwrap().leader_id
    };
    b.mounts_mut_for_test()[0].destroyed = true;
    kill(&mut b, 3..=3);
    b.step();
    let sent = b.tick();
    assert!(gun(&b, &Viewer::AllSeeing).destroyed);
    assert_eq!(leader(&b, &Viewer::AllSeeing), Some(4));
    assert!(!gun(&b, &COMMANDER).destroyed);
    assert_eq!(leader(&b, &COMMANDER), Some(3));
    run(&mut b, 800);
    assert!(gun(&b, &COMMANDER).destroyed);
    assert_eq!(gun(&b, &COMMANDER).known_tick, sent);
    assert_eq!(leader(&b, &COMMANDER), Some(4));
}

#[test]
fn a_gun_taken_by_the_enemy_stays_his_until_the_squad_reports_it_lost() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    b.mounts_mut_for_test()[0].faction = Some(1);
    b.mounts_mut_for_test()[0].assigned_group = None;
    run(&mut b, 10);
    let held = |b: &Battle| b.mounts_for_viewer(&COMMANDER).first().map(|g| g.faction);
    assert_eq!(held(&b), Some(Some(0)));
    run(&mut b, INTERVAL + 800);
    assert_eq!(held(&b), None, "no longer his, and out of sight");
}

/// Squad 10's orders as `viewer` is shown them.
fn orders_seen(battle: &Battle, viewer: &Viewer) -> Option<ActiveGroupOrderSnapshot> {
    let officer = battle
        .officer_snapshot_for_viewer(viewer)
        .expect("Officer Mode");
    let mut orders = officer.active_group_orders.into_iter();
    orders.find(|o| o.group_id == 10)
}

fn send(battle: &mut Battle, payload: OrderPayload, plan: Option<OrderPlan>) {
    let order = OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload,
        plan,
    };
    battle.queue_order(order).expect("sent");
}

/// Steps to the tick on which the order on its way should have reached its squad.
fn until_received(battle: &mut Battle) {
    for _ in 0..4000 {
        battle.step();
        let officer = battle.officer_snapshot_for_viewer(&COMMANDER).unwrap();
        if officer.in_transit_orders.is_empty() {
            return;
        }
    }
    panic!("the order never arrived");
}

const HOLD: OrderPayload = OrderPayload::Hold { position: None };

fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

/// Hold for 5 s, then hold on.
fn two_holds() -> OrderPlan {
    OrderPlan {
        steps: vec![
            step(HOLD, StepCompletion::AfterSeconds { seconds: 5.0 }),
            step(HOLD, StepCompletion::Immediate),
        ],
        contingencies: vec![],
    }
}

#[test]
fn how_a_squad_out_of_sight_gets_on_with_its_orders_waits_for_its_report() {
    let mut b = battle(110.5);
    send(&mut b, HOLD, Some(two_holds()));
    until_received(&mut b);
    let given = orders_seen(&b, &COMMANDER).expect("the plan he sent");
    assert_eq!((given.active_step_index, given.known_tick), (0, b.tick()));

    let mut advanced = None;
    for _ in 0..1500 {
        b.step();
        let live = orders_seen(&b, &Viewer::AllSeeing).unwrap();
        if live.active_step_index == 1 {
            advanced.get_or_insert(b.tick());
        }
        let known = orders_seen(&b, &COMMANDER).unwrap();
        if known.active_step_index == 1 {
            let advanced = advanced.expect("he never knows before it happens");
            assert!(known.known_tick >= advanced, "a report sent after it");
            // The runner needs some 34 s for the 100 m.
            assert!(b.tick() - known.known_tick > 600);
            return;
        }
    }
    panic!("no report of the squad's progress arrived");
}

#[test]
fn a_squad_in_sight_shows_how_it_gets_on_with_its_orders_at_once() {
    let mut b = battle(25.5);
    send(&mut b, HOLD, Some(two_holds()));
    until_received(&mut b);
    while orders_seen(&b, &Viewer::AllSeeing)
        .unwrap()
        .active_step_index
        == 0
    {
        b.step();
    }
    run(&mut b, LOOK);
    assert_eq!(orders_seen(&b, &COMMANDER).unwrap().active_step_index, 1);
}

#[test]
fn an_order_shows_as_given_from_the_moment_it_should_arrive() {
    let mut b = battle(110.5);
    let beaten = OrderPayload::FireOnBeatenZone {
        center: p(190.5, 30.5),
        radius: 6.0,
    };
    let formation = OrderPayload::SetFormation {
        formation: Formation::SkirmishLine,
    };
    let mut plan = two_holds();
    plan.steps.swap(0, 1);
    plan.steps[0].payload = formation;
    let orders = [
        (HOLD, None),
        (beaten, None),
        (formation, Some(plan)),
        (formation, None),
        (OrderPayload::CancelOrder, None),
        (beaten, None),
    ];
    for (payload, plan) in orders {
        send(&mut b, payload, plan);
        until_received(&mut b);
        let live = orders_seen(&b, &Viewer::AllSeeing);
        assert_eq!(orders_seen(&b, &COMMANDER), live, "{payload:?}");
        assert_eq!(live.is_none(), payload == OrderPayload::CancelOrder);
        // Long enough for every report on its way to come in.
        run(&mut b, INTERVAL + 800);
    }
}

#[test]
fn an_order_nobody_took_looks_received_until_the_word_of_it_comes_back() {
    let mut b = battle(110.5);
    run(&mut b, 20);
    kill(&mut b, 3..=6);
    send(&mut b, HOLD, None);
    until_received(&mut b);
    assert_eq!(orders_seen(&b, &Viewer::AllSeeing), None);
    for _ in 0..4000 {
        let officer = b.officer_snapshot_for_viewer(&COMMANDER).unwrap();
        let told = !officer.recent_undelivered.is_empty();
        assert_eq!(orders_seen(&b, &COMMANDER).is_none(), told);
        if told {
            return;
        }
        b.step();
    }
    panic!("the undelivered order was never reported");
}

#[test]
fn a_squad_that_turns_to_plan_b_sends_word_of_it_at_once() {
    let mut b = battle(110.5);
    let mut plan = two_holds();
    plan.contingencies.push(ContingencyBranch {
        label: "Plan B".into(),
        trigger: ContingencyTrigger::OfficerContactLostSeconds { seconds: 7.0 },
        steps: vec![step(HOLD, StepCompletion::Immediate)],
    });
    send(&mut b, HOLD, Some(plan));
    until_received(&mut b);
    for _ in 0..1500 {
        b.step();
        let officer = b.officer_snapshot_for_viewer(&COMMANDER).unwrap();
        let known = orders_seen(&b, &COMMANDER).unwrap();
        assert_eq!(
            known.active_branch.is_some(),
            !officer.recent_contingencies.is_empty(),
            "the squad's orders change with the report of it"
        );
        if known.active_branch.is_some() {
            return;
        }
    }
    panic!("the turn to Plan B was never reported");
}
