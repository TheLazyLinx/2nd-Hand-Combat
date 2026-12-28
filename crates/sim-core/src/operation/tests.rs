//! Both battles of an operation, without a browser (#239).

use super::{fixture::*, *};
use crate::battle::platoon_scene::{edit, kill};

/// The first battle fought out, and what follows from it.
fn first(op: &Operation) -> (Battle, Regroup) {
    let mut b = op.begin().unwrap();
    fight(&mut b);
    let regroup = op.regroup(&b).unwrap();
    (b, regroup)
}

fn second(r: &Regroup) -> Battle {
    r.begin_second(&r.deployment().expect("it goes on"))
        .unwrap()
}

fn men(s: &Scenario, faction: u32) -> usize {
    s.units.iter().filter(|u| u.faction == faction).count()
}

fn german_post(s: &mut Scenario) -> &mut Option<u32> {
    &mut s.objective_zones[0].initial_owner
}

/// They drive the Germans off before the post has changed hands, and it is theirs in the defence.
/// That does not win it at once.
#[test]
fn both_battles_are_fought_on_standing_plans_alone() {
    let op = operation(1);
    let (a, regroup) = first(&op);
    assert_eq!(regroup.result().reason, ResultReason::Rout);
    assert_eq!(regroup.result(), a.result().unwrap());
    assert_eq!(regroup.verdict(), Verdict::GoesOn { secured: false });
    let own = regroup.squads().map(|s| s.fit).sum::<u32>() as usize;
    let s = regroup.second().unwrap();
    assert_eq!((men(s, FR), men(s, DE)), (own, 18));
    assert!(own < 26, "nobody was lost");
    assert_eq!(s.objective_zones[0].initial_owner, Some(FR));

    let mut b = second(&regroup);
    assert_eq!((b.tick(), b.unit_count()), (0, own + 18));
    b.step();
    assert!(!b.is_finished(), "the defence was won on arrival");
    let result = fight(&mut b);
    assert_ne!(result.reason, ResultReason::Stopped);
    // What happened in the defence does not touch the first result.
    assert_eq!(regroup.result(), a.result().unwrap());
}

#[test]
fn the_same_setup_gives_the_same_operation_and_a_retry_is_fresh() {
    let op = operation(5);
    let play = |op: &Operation| {
        let (a, regroup) = first(op);
        let mut b = second(&regroup);
        let start = format!("{:?}", b.snapshot());
        let carried = format!("{:?}", a.engagement_record().unwrap());
        fight(&mut b);
        (carried, start, format!("{:?}", b.snapshot()))
    };
    let once = play(&op);
    // Again from the same operation, and from one built anew.
    assert!(once == play(&op), "the retry went differently");
    assert!(once == play(&operation(5)), "a new operation did too");
    assert!(once != play(&operation(6)));

    let fresh = op.begin().unwrap();
    assert!(fresh.earthworks_for_test().scrapes().is_empty());
    assert_eq!(fresh.unit_count(), op.setup.first.units.len());
}

#[test]
fn the_second_seed_comes_from_the_first_alone() {
    let seeds: BTreeSet<u32> = (0..1000)
        .flat_map(|s| [stage_seed(s, 1), stage_seed(s, 2)])
        .collect();
    assert_eq!(seeds.len(), 2000);
    let (_, regroup) = first(&operation(3));
    assert_eq!(regroup.second().unwrap().seed, stage_seed(3, 1));
}

/// Two squads always come. The rest come one by one for each full 30 seconds after the third
/// minute, and all are there after five minutes.
#[test]
fn the_enemy_grows_with_the_time_the_first_battle_took() {
    let op = operation(1);
    let minute = (60.0 / crate::definitions::STEP) as u32;
    let half = minute / 2;
    let force = |ticks| {
        let s = op.second_after(ticks);
        let groups = s.groups.iter().filter(|g| g.faction == DE).count();
        assert_eq!(men(&s, DE), 9 * groups);
        men(&s, DE)
    };
    assert_eq!(force(0), 18);
    assert_eq!(force(3 * minute), 18);
    for k in 1..=4 {
        let step = 3 * minute + k * half;
        let grown = 18 + 9 * k as usize;
        assert_eq!((force(step - 1), force(step)), (grown - 9, grown), "{k}");
    }
    assert_eq!(force(5 * minute), 54);
    assert_eq!(force(60 * minute), 54);
}

/// However many groups there are, all have come after five minutes: at the cottages, 37 men become
/// at most 91.
#[test]
fn the_cottages_meet_between_37_and_91_men() {
    let late = LateGroups(vec![1, 2, 3, 4, 5, 6]);
    let men = |seconds: u32| 91 - 9 * late.absent_after(seconds * 20).len();
    let at = [120, 180, 199, 200, 220, 240, 260, 280, 299, 300, 900].map(men);
    assert_eq!(at, [37, 37, 37, 46, 55, 64, 73, 82, 82, 91, 91]);
}

/// It is the first battle's own clock that counts, to the tick, and not whom it cost.
#[test]
fn the_first_battle_brings_the_force_its_length_calls_for() {
    for (seconds, lost, germans) in [(209.95, 0, 18), (210.0, 0, 27), (210.0, 9, 27)] {
        let op = Operation::new(holding(seconds)).unwrap();
        let mut a = op.begin().unwrap();
        for id in 11..11 + lost {
            edit(&mut a, id, kill);
        }
        let result = fight(&mut a);
        assert!((result.elapsed - seconds).abs() < 1e-6, "{result:?}");
        let regroup = op.regroup(&a).unwrap();
        assert_eq!(regroup.verdict(), Verdict::GoesOn { secured: true });
        let s = regroup.second().unwrap();
        assert_eq!((men(s, FR), men(s, DE)), (26 - lost as usize, germans));
    }
}

/// Hold a post, then attack from it: the second objective stays the enemy's, and the men are told
/// what the second battle tells them.
#[test]
fn a_defence_can_come_first() {
    let mut setup = holding(20.0);
    let mut next = setup.second.objective_zones[0].clone();
    next.id = POST + 1;
    next.initial_owner = Some(DE);
    next.shape = ObjectiveZoneShape::Circle {
        center: pt(170.0, 45.0),
        radius: 8.0,
    };
    setup.second.objective_zones.push(next);
    // The post itself is authored as the enemy's by mistake; they held it, so it is theirs.
    *german_post(&mut setup.second) = Some(DE);
    setup.second.factions[0].doctrine.mission = Some(Mission::Patrol);
    setup.second.factions[0].doctrine.charge_distance = Some(45.0);
    let (_, regroup) = first(&Operation::new(setup).unwrap());
    let s = regroup.second().unwrap();
    let owners: Vec<_> = s.objective_zones.iter().map(|z| z.initial_owner).collect();
    assert_eq!(owners, [Some(FR), Some(DE)]);
    let orders = &s.faction(FR).unwrap().doctrine;
    assert_eq!(orders.mission, Some(Mission::Patrol));
    assert_eq!(orders.charge_distance, Some(45.0));
    second(&regroup).step();
}

/// Germans stand in the post beside its holders when time runs out: it is still French.
#[test]
fn a_post_still_disputed_at_the_deadline_is_held() {
    let mut setup = setup();
    // Their own ground is on both sides of the Germans.
    setup.deployment_areas = DeploymentAreas(vec![between(90.0, 93.0), between(99.0, 102.0)]);
    setup.second.time_limit = Some(1.0);
    for (i, u) in (0..).zip(setup.second.units.iter_mut().filter(|u| u.faction == DE)) {
        u.position = pt(94.5 + f64::from(i / 14), 31.5 + 2.0 * f64::from(i % 14));
    }
    let (_, regroup) = first(&Operation::new(setup).unwrap());
    let result = fight(&mut second(&regroup));
    assert_eq!(result.winner, Some(FR));
    assert_eq!(result.reason, ResultReason::ObjectiveHeld);
}

/// The French are put behind a wall, out of the way. The Germans walk in, and that ends it.
#[test]
fn an_enemy_who_takes_the_post_wins_at_once() {
    let mut setup = holding(5.0);
    setup.deployment_areas = DeploymentAreas(vec![between(160.0, 180.0)]);
    for u in &mut setup.second.units {
        // The detachment stands in the post, the platoon beyond the wall.
        u.position.x += if u.faction == DE { -86.0 } else { 70.0 };
    }
    let (_, regroup) = first(&Operation::new(setup).unwrap());
    let result = fight(&mut second(&regroup));
    assert_eq!(result.winner, Some(DE));
    assert_eq!(result.reason, ResultReason::Objective);
    assert!(result.elapsed < 60.0, "it took {:.0} s", result.elapsed);
}

/// The lieutenant falls in the assault. His orderly commands the defence, and from the same state
/// the same men go on as in Skirmish.
#[test]
fn officer_mode_goes_on_under_whoever_took_over() {
    let mut officer = setup();
    officer.first.officer_mode = Some(OfficerModeConfig {
        player_faction: FR,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    let close = |setup: OperationSetup| {
        let op = Operation::new(setup).unwrap();
        let mut a = op.begin().unwrap();
        for id in [1, 11, 12].into_iter().chain(901..=904) {
            edit(&mut a, id, kill);
        }
        a.step();
        op.regroup(&a).unwrap()
    };
    let (led, unled) = (close(officer), close(setup()));
    assert_eq!(led.verdict(), Verdict::GoesOn { secured: false });
    assert_eq!(led.verdict(), unled.verdict());
    let mut same = led.second().unwrap().clone();
    let config = same.officer_mode.take().expect("still Officer Mode");
    assert_eq!(config.commander_unit_id, Some(2));
    let same = format!("{same:?}");
    assert_eq!(same, format!("{:?}", unled.second().unwrap()));

    // The player is told who took over. In Skirmish nobody commands.
    let commander = |r: &Regroup| r.report(&Viewer::Commander { unit_id: 2 }).commander;
    assert_eq!((commander(&led), commander(&unled)), (Some(2), None));

    let mut b = second(&led);
    assert_eq!(b.active_commander_id(), Some(2));
    let hold = OrderInput {
        target: OrderTarget::Group { group_id: FIRST },
        payload: OrderPayload::Hold { position: None },
        plan: None,
    };
    b.queue_order(hold).expect("he can give orders");
    fight(&mut b);
}

#[test]
fn a_stopped_battle_ends_the_operation_and_a_running_one_does_not() {
    let op = operation(1);
    let mut a = op.begin().unwrap();
    a.step();
    assert!(op.regroup(&a).is_err());
    let result = a.stop();
    let regroup = op.regroup(&a).unwrap();
    assert_eq!(
        regroup.verdict(),
        Verdict::Ends {
            reason: EndReason::Stopped
        }
    );
    assert_eq!(regroup.result(), &result);
    assert!(regroup.deployment().is_none());
    let (_, other) = first(&op);
    let anything = &other.deployment().unwrap();
    assert!(regroup.begin_second(anything).is_err());
}

/// The player moves a man, gives him his own doctrine and his squad a new plan. Whatever else he
/// sends is not listened to.
#[test]
fn only_places_plans_and_doctrine_can_be_changed_in_the_break() {
    let (_, regroup) = first(&operation(1));
    let good = regroup.deployment().unwrap();
    let man = good.units.iter().position(|u| u.group == Some(FIRST));
    let man = man.unwrap();
    let mut chosen = good.clone();
    chosen.units[man].position.x += 1.0;
    chosen.units[man].doctrine.engagement_distance = Some(77.0);
    chosen.doctrine.charge_distance = Some(12.0);
    let squad = chosen.groups.iter_mut().find(|g| g.id == FIRST).unwrap();
    squad.standing_plan = None;
    let honest = regroup.begin_second(&chosen).unwrap();
    let unit = |b: &Battle| b.units_for_test()[man].clone();
    let id = good.units[man].id;
    assert_eq!(unit(&honest).placement.id, id);
    assert_eq!(unit(&honest).nav.position, chosen.units[man].position);
    assert_eq!(unit(&honest).doctrine.engagement_distance, 77.0);
    assert_eq!(unit(&honest).doctrine.charge_distance, 12.0);

    let mut sly = chosen.clone();
    sly.units[man].definition_id = "fr-officer-1914".into();
    sly.units[man].group = Some(SECOND);
    sly.units[man].faction = DE;
    sly.groups[1].leader = Some(id);
    sly.groups[1].parent = None;
    let sly = regroup.begin_second(&sly).unwrap();
    assert_eq!(
        format!("{:?}", sly.snapshot()),
        format!("{:?}", honest.snapshot())
    );

    let mut short = chosen.clone();
    short.units.remove(man);
    assert!(regroup.begin_second(&short).is_err());
    let mut twice = chosen.clone();
    twice.units[man] = twice.units[man + 1].clone();
    assert!(regroup.begin_second(&twice).is_err());
    let mut off = chosen.clone();
    off.units[man].position.x = -5.0;
    assert!(regroup.begin_second(&off).is_err());
    regroup.begin_second(&chosen).expect("he can try again");
}

#[test]
fn an_unsound_setup_is_refused() {
    type Change = fn(&mut OperationSetup);
    let cases: [(&str, Change); 9] = [
        ("same ground", |s| {
            s.second.map.surfaces[0] = Surface::Mud;
        }),
        ("no place for soldier #11", |s| {
            s.second.units.retain(|u| u.id != 11);
        }),
        ("two different men", |s| {
            let german = s.second.units.iter_mut().find(|u| u.id == 1001);
            german.unwrap().id = 901;
        }),
        ("new squad", |s| {
            s.second.units.extend(line(51, 1, FIRST, pt(85.5, 45.5)));
        }),
        ("Late group #2", |s| s.late_groups.0.push(FIRST)),
        ("Late group #103", |s| s.late_groups.0.push(103)),
        ("command the side", |s| {
            s.first.officer_mode = Some(OfficerModeConfig {
                player_faction: DE,
                commander_unit_id: None,
                allow_all_seeing_viewer: false,
            });
        }),
        ("First battle:", |s| {
            s.first.units[0].position = pt(-4.0, 1.0);
        }),
        // Nobody would come if the first battle were quick.
        ("Second battle:", |s| {
            s.late_groups = LateGroups(DETACHMENT.to_vec());
        }),
    ];
    for (expected, change) in cases {
        let mut s = setup();
        change(&mut s);
        let error = Operation::new(s).expect_err(expected);
        assert!(error.contains(expected), "{expected}: {error}");
    }
}
