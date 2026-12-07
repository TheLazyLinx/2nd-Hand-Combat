//! Native tests for "another squad has reached its position" (ADR 0024 §2a): a squad waiting on
//! another squad's completed step acts only once the delayed report reaches it, a destroyed
//! squad's condition never fires (Plan B takes over), branch triggers use the same report, a
//! squad ordered to wait after the arrival still hears of it (the runner passes the word on), and
//! the same seed gives identical outcomes.

use crate::{battle::Battle, types::*, validation::validate_scenario};

pub(super) fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

const BOUND: u32 = 20;
const BASE: u32 = 10;
const BASE_LEADER: u32 = 11;
/// The base of fire stands 40 m south of the bounding squad's line: outside the 30 m voice
/// range of 1914 infantry, so word of the arrival goes by runner.
const BASE_Y: f64 = 50.5;
const BOUND_Y: f64 = 10.5;

pub(super) fn soldier(id: u32, faction: u32, pos: Point, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: if faction == 0 {
            "fr-infantry-1914"
        } else {
            "de-infantry-1914"
        }
        .into(),
        position: pos,
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        group,
        ..Default::default()
    }
}

pub(super) fn group(id: u32, name: &str, faction: u32, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: name.into(),
        faction,
        parent: None,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

pub(super) fn step(payload: OrderPayload, advance_when: StepCompletion) -> OrderStep {
    OrderStep {
        payload,
        advance_when,
    }
}

pub(super) fn advance(x: f64, y: f64) -> OrderStep {
    step(
        OrderPayload::MoveAdvance {
            destination: p(x, y),
            route: Some(RoutePreference::Fastest),
        },
        StepCompletion::OnArrival { radius_m: 3.0 },
    )
}

pub(super) fn after_bound(step_index: u32) -> StepCompletion {
    StepCompletion::OnGroupStepCompleted {
        group_id: BOUND,
        step_index,
    }
}

/// Vanilla Skirmish on a flat 160 × 60 m field: a bounding squad (group 20) and a base of fire
/// (group 10) of two French soldiers each, and one German behind a wall at the east edge.
pub(super) fn scenario(groups: Vec<GroupDefinition>, extra: Vec<UnitPlacement>) -> Scenario {
    let mut map = ArenaMap::flat(160, 60);
    map.obstacles.push(Obstacle {
        x: 150,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let mut units = vec![
        soldier(BASE_LEADER, 0, p(10.5, BASE_Y), Some(BASE)),
        soldier(12, 0, p(12.5, BASE_Y), Some(BASE)),
        soldier(21, 0, p(10.5, BOUND_Y), Some(BOUND)),
        soldier(22, 0, p(12.5, BOUND_Y), Some(BOUND)),
        soldier(99, 1, p(155.5, 30.5), None),
    ];
    units.extend(extra);
    Scenario {
        map,
        seed: 7,
        factions: vec![
            FactionDefinition {
                id: 0,
                name: "France".into(),
                color: 0x315f62,
                patrol_direction: PatrolDirection::Forward,
                doctrine: DoctrineOverrides::default(),
            },
            FactionDefinition {
                id: 1,
                name: "Germany".into(),
                color: 0xa24f32,
                patrol_direction: PatrolDirection::Reverse,
                doctrine: DoctrineOverrides::default(),
            },
        ],
        groups,
        units,
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(600.0),
    }
}

/// Fire and manoeuvre: the bounding squad moves to `bound_x`; the base of fire suppresses the
/// enemy until word of that arrival reaches it, then bounds forward itself.
fn fire_and_manoeuvre(bound_x: f64) -> Scenario {
    let mut bound = group(BOUND, "Bound", 0, 21);
    bound.standing_plan = Some(OrderPlan {
        steps: vec![advance(bound_x, BOUND_Y)],
        contingencies: vec![],
    });
    let mut base = group(BASE, "Base of fire", 0, BASE_LEADER);
    base.standing_plan = Some(OrderPlan {
        steps: vec![
            step(
                OrderPayload::FireOnBeatenZone {
                    center: p(140.5, 30.5),
                    radius: 5.0,
                },
                after_bound(0),
            ),
            advance(60.5, BASE_Y),
        ],
        contingencies: vec![],
    });
    scenario(vec![base, bound], vec![])
}

pub(super) fn base_leader_x(battle: &Battle) -> f64 {
    battle
        .snapshot()
        .units
        .iter()
        .find(|u| u.id == BASE_LEADER)
        .expect("base leader")
        .position
        .x
}

struct BoundRun {
    report: StepReport,
    /// The step (`Battle::tick` after it) in which the base of fire's leader first moved.
    bound_tick: u32,
}

fn run_until_base_bounds(sc: Scenario) -> BoundRun {
    assert!(validate_scenario(&sc, true).valid);
    let mut battle = Battle::new(sc).unwrap();
    let start_x = base_leader_x(&battle);
    for _ in 0..4000 {
        battle.step();
        if (base_leader_x(&battle) - start_x).abs() > 0.05 {
            let report = *battle
                .recent_step_reports()
                .iter()
                .find(|r| r.from_group_id == BOUND && r.to_group_id == BASE)
                .expect("the base of fire moved without word of the bound");
            return BoundRun {
                report,
                bound_tick: battle.tick(),
            };
        }
    }
    panic!("the base of fire never bounded");
}

#[test]
fn waiting_squad_does_not_move_before_the_arrival_plus_the_report_delay() {
    let run = run_until_base_bounds(fire_and_manoeuvre(40.5));
    let r = run.report;
    assert_eq!(r.step_index, 0);
    // 50 m apart at the arrival: a runner, at least 2 s dispatch + 48 m at 3.1 m/s.
    let runner_ticks = ((2.0 + 48.0 / 3.1) / crate::definitions::STEP) as u32;
    assert!(
        r.deliver_tick >= r.completed_tick + runner_ticks,
        "word must travel by runner: completed {} delivered {}",
        r.completed_tick,
        r.deliver_tick
    );
    assert!(
        run.bound_tick >= r.deliver_tick,
        "the base of fire moved at tick {} before word arrived at tick {}",
        run.bound_tick,
        r.deliver_tick
    );
    assert!(
        run.bound_tick <= r.deliver_tick + 40,
        "the base of fire must move soon after word arrives (tick {} vs {})",
        run.bound_tick,
        r.deliver_tick
    );
}

#[test]
fn fire_and_manoeuvre_bounds_only_after_the_other_squad_arrives() {
    let near = run_until_base_bounds(fire_and_manoeuvre(40.5));
    let far = run_until_base_bounds(fire_and_manoeuvre(90.5));
    // The bounding squad needs longer to reach the farther position, and the base waits for it.
    assert!(far.report.completed_tick > near.report.completed_tick + 200);
    assert!(
        far.bound_tick > near.bound_tick + 200,
        "the base must bound later when the other squad arrives later (near {}, far {})",
        near.bound_tick,
        far.bound_tick
    );
    for run in [&near, &far] {
        assert!(run.bound_tick >= run.report.deliver_tick);
    }
}

#[test]
fn a_destroyed_squads_condition_never_fires_and_plan_b_takes_over() {
    let mut sc = fire_and_manoeuvre(40.5);
    // The base belongs to a section whose leader stands 90 m off (and far from the casualties):
    // out of his voice from the start, so "no officer contact for 20 s" is the base's Plan B.
    sc.groups.push(group(1, "Section", 0, 1));
    sc.units.push(soldier(1, 0, p(100.5, BASE_Y), Some(1)));
    for g in &mut sc.groups {
        if g.id == BASE {
            g.parent = Some(1);
            g.standing_plan.as_mut().unwrap().contingencies = vec![ContingencyBranch {
                label: "Plan B (no word: hold the flank)".into(),
                trigger: ContingencyTrigger::OfficerContactLostSeconds { seconds: 20.0 },
                steps: vec![step(
                    OrderPayload::FallBackRally {
                        destination: p(4.5, BASE_Y),
                    },
                    StepCompletion::Immediate,
                )],
            }];
        }
    }
    assert!(validate_scenario(&sc, true).valid);
    let mut battle = Battle::new(sc).unwrap();
    for u in battle.units_mut_for_test() {
        if u.placement.group == Some(BOUND) {
            u.vitals.hp = 0.0;
        }
    }
    let start_x = base_leader_x(&battle);
    for _ in 0..1200 {
        battle.step();
        assert!(
            base_leader_x(&battle) <= start_x + 0.05,
            "the base of fire bounded although the other squad was destroyed"
        );
    }
    assert!(battle.recent_step_reports().is_empty());
    let fired = battle.recent_contingencies();
    assert_eq!(fired.len(), 1, "Plan B must take over: {fired:?}");
    assert_eq!(fired[0].group_id, BASE);
    assert!(
        (399..=401).contains(&fired[0].tick),
        "Plan B at {}",
        fired[0].tick
    );
    assert!(base_leader_x(&battle) < start_x - 1.0, "Plan B pulls back");
}

#[test]
fn a_plan_b_trigger_fires_once_word_of_the_step_arrives() {
    let mut sc = fire_and_manoeuvre(40.5);
    for g in &mut sc.groups {
        if g.id == BASE {
            g.standing_plan = Some(OrderPlan {
                steps: vec![step(
                    OrderPayload::Hold { position: None },
                    StepCompletion::Immediate,
                )],
                contingencies: vec![ContingencyBranch {
                    label: "Plan B (bound arrived: follow)".into(),
                    trigger: ContingencyTrigger::GroupStepCompleted {
                        group_id: BOUND,
                        step_index: 0,
                    },
                    steps: vec![advance(60.5, BASE_Y)],
                }],
            });
        }
    }
    assert!(validate_scenario(&sc, true).valid);
    let mut battle = Battle::new(sc).unwrap();
    for _ in 0..4000 {
        battle.step();
        if !battle.recent_contingencies().is_empty() {
            break;
        }
    }
    let fired = battle.recent_contingencies()[0].clone();
    let report = battle.recent_step_reports()[0];
    assert_eq!(fired.group_id, BASE);
    assert_eq!(
        fired.tick, report.deliver_tick,
        "Plan B fires when word arrives, not when the step completes ({})",
        report.completed_tick
    );
    assert!(report.deliver_tick > report.completed_tick);
}

#[test]
fn the_same_seed_gives_identical_coordinated_outcomes() {
    let run = || {
        let mut battle = Battle::new(fire_and_manoeuvre(40.5)).unwrap();
        for _ in 0..1500 {
            battle.step();
        }
        (
            serde_json::to_string(&battle.snapshot()).unwrap(),
            battle.recent_step_reports().to_vec(),
        )
    };
    let (snap1, reports1) = run();
    let (snap2, reports2) = run();
    assert!(!reports1.is_empty());
    assert_eq!(reports1, reports2);
    assert_eq!(snap1, snap2);
}

#[test]
fn a_squad_ordered_to_wait_after_the_arrival_still_hears_of_it() {
    let mut bound = group(BOUND, "Bound", 0, 21);
    bound.standing_plan = Some(OrderPlan {
        steps: vec![advance(40.5, BOUND_Y)],
        contingencies: vec![],
    });
    let mut commander = soldier(1, 0, p(8.5, BASE_Y), None);
    commander.definition_id = "fr-officer-1914".into();
    let mut sc = scenario(
        vec![group(BASE, "Base of fire", 0, BASE_LEADER), bound],
        vec![commander],
    );
    sc.officer_mode = Some(OfficerModeConfig {
        player_faction: 0,
        commander_unit_id: Some(1),
        allow_all_seeing_viewer: false,
    });
    let mut battle = Battle::new(sc).unwrap();
    // The bound arrives and its runner passes the word on (about 18 s) while nobody waits.
    for _ in 0..1500 {
        battle.step();
    }
    assert!(battle.recent_step_reports().is_empty());
    let issued = battle.tick();
    let wait_then_bound = OrderPlan {
        steps: vec![
            step(OrderPayload::Hold { position: None }, after_bound(0)),
            advance(60.5, BASE_Y),
        ],
        contingencies: vec![],
    };
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: BASE },
            payload: wait_then_bound.steps[0].payload,
            plan: Some(wait_then_bound),
        })
        .unwrap();
    let start_x = base_leader_x(&battle);
    let mut bound_tick = None;
    for _ in 0..400 {
        battle.step();
        if (base_leader_x(&battle) - start_x).abs() > 0.05 {
            bound_tick = Some(battle.tick());
            break;
        }
    }
    let report = battle.recent_step_reports()[0];
    assert_eq!((report.from_group_id, report.to_group_id), (BOUND, BASE));
    assert!(
        report.deliver_tick < issued,
        "the word reached the base before the order (completed {}, delivered {}, issued {issued})",
        report.completed_tick,
        report.deliver_tick
    );
    let bound_tick = bound_tick.expect("the base must bound on hearing the bound already arrived");
    assert!(
        bound_tick <= issued + 80,
        "the base bounds once the order reaches it by voice (issued {issued}, moved {bound_tick})"
    );
}
