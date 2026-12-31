//! Native acceptance tests for Officer Mode v2 & Vanilla standing plans (ADR 0024):
//! - OfficerExperience command span, overload latency, queue/branch caps, and 2IC handover tier drop
//! - Stacked 3-step order queue progression (Column -> SkirmishLine -> AssaultCharge)
//! - Perceived-state Plan B/C triggers with zero unseen-enemy/fog leaks + Commander POV delay
//! - Vanilla Doctrine standing plans moving a squad together with its MG (ADR 0022 §7) & Plan B
//! - Cover- and stress-aware disobedience (ADR 0024 §4 amendment): danger-close refusal vs.
//!   stressed fire anyway, Shaken balk/fallback, Pinned one-roll-per-order obedience (refusal in
//!   cover vs. crawl from the open, weighted by stress, cover and leader), and
//!   `BrokeFireDiscipline` while Pinned, deterministic by seed
//! - Bit-identical `(scenario, seed, order_log)` replay for multi-step plans & contingencies

use crate::{
    battle::Battle, morale::Band, test_builders::hold_soldier as soldier, types::*,
    validation::validate_scenario,
};

pub(super) fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn factions() -> Vec<FactionDefinition> {
    vec![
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
    ]
}

fn group(id: u32, name: &str, faction: u32, leader: Option<u32>) -> GroupDefinition {
    GroupDefinition {
        id,
        name: name.into(),
        faction,
        parent: None,
        leader,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

fn officer_scenario(
    width: u32,
    height: u32,
    groups: Vec<GroupDefinition>,
    units: Vec<UnitPlacement>,
    commander_unit_id: Option<u32>,
) -> Scenario {
    let mut map = ArenaMap::flat(width, height);
    map.obstacles.push(Obstacle {
        x: width - 10,
        y: 0,
        width: 1,
        height,
        height_metres: 3.0,
    });
    Scenario {
        seed: 42,
        factions: factions(),
        groups,
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id,
            allow_all_seeing_viewer: false,
        }),
        time_limit: Some(300.0),
        ..crate::test_builders::scenario(map, units)
    }
}

pub(super) fn unit_snap(snap: &Snapshot, id: u32) -> &UnitSnapshot {
    snap.units
        .iter()
        .find(|u| u.id == id)
        .expect("unit present")
}

#[test]
fn officer_experience_scales_span_overload_queue_depth_branches_and_2ic_handover() {
    let groups = vec![
        group(10, "Squad 1", 0, Some(2)),
        group(11, "Squad 2", 0, Some(3)),
        group(12, "Squad 3", 0, Some(4)),
        group(13, "Squad 4", 0, Some(5)),
    ];
    let mut cmd_green = soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None);
    cmd_green.officer_experience = Some(OfficerExperience::Green);
    let units = vec![
        cmd_green,
        soldier(2, 0, "fr-infantry-1914", p(20.5, 16.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(20.5, 19.5), Some(11)),
        soldier(4, 0, "fr-infantry-1914", p(20.5, 22.5), Some(12)),
        soldier(5, 0, "fr-infantry-1914", p(20.5, 25.5), Some(13)),
        soldier(99, 1, "de-infantry-1914", p(115.5, 20.5), None),
    ];
    let sc_green = officer_scenario(120, 40, groups.clone(), units.clone(), Some(1));
    let mut b_green = Battle::new(sc_green).unwrap();

    // Green tier caps: max 1 step, 0 contingency branches.
    let two_step = OrderPlan {
        steps: vec![
            OrderStep {
                payload: OrderPayload::MoveAdvance {
                    destination: p(35.5, 16.5),
                    route: None,
                },
                advance_when: StepCompletion::OnArrival { radius_m: 3.0 },
            },
            OrderStep {
                payload: OrderPayload::Hold { position: None },
                advance_when: StepCompletion::Immediate,
            },
        ],
        contingencies: vec![],
    };
    assert!(
        b_green
            .queue_order(OrderInput {
                target: OrderTarget::Group { group_id: 10 },
                payload: two_step.steps[0].payload,
                plan: Some(two_step.clone()),
            })
            .is_err(),
        "Green commander must reject 2-step queue"
    );
    let one_step_with_plan_b = OrderPlan {
        steps: vec![two_step.steps[0]],
        contingencies: vec![ContingencyBranch {
            label: "Plan B".into(),
            trigger: ContingencyTrigger::PinnedForSeconds { seconds: 5.0 },
            steps: vec![OrderStep {
                payload: OrderPayload::FallBackRally {
                    destination: p(5.5, 16.5),
                },
                advance_when: StepCompletion::Immediate,
            }],
        }],
    };
    assert!(
        b_green
            .queue_order(OrderInput {
                target: OrderTarget::Group { group_id: 10 },
                payload: one_step_with_plan_b.steps[0].payload,
                plan: Some(one_step_with_plan_b.clone()),
            })
            .is_err(),
        "Green commander must reject Plan B contingency"
    );

    // Issue 4 concurrent group orders: Green direct_span = 2 -> groups 3 and 4 incur +1s and +2s overload!
    for gid in [10, 11, 12, 13] {
        b_green
            .queue_order(OrderInput {
                target: OrderTarget::Group { group_id: gid },
                payload: OrderPayload::Hold { position: None },
                plan: None,
            })
            .unwrap();
    }
    b_green.step();
    let off_g = b_green.officer_snapshot().unwrap();
    assert_eq!(off_g.commander_experience, OfficerExperience::Green);
    assert_eq!(off_g.direct_span, 2);
    assert_eq!(off_g.active_direct_groups, 4);
    let d1 = off_g.in_transit_orders[0].deliver_tick;
    let d2 = off_g.in_transit_orders[1].deliver_tick;
    let d3 = off_g.in_transit_orders[2].deliver_tick;
    let d4 = off_g.in_transit_orders[3].deliver_tick;
    // Voice base = 20 ticks * 1.20 = 24 ticks -> tick 1 + 24 = 25; 3rd adds +20, 4th adds +40.
    assert_eq!(d1, 25);
    assert_eq!(d2, 25);
    assert_eq!(
        d3, 45,
        "3rd group exceeds Green span 2 by +1.0 s (+20 ticks)"
    );
    assert_eq!(
        d4, 65,
        "4th group exceeds Green span 2 by +2.0 s (+40 ticks)"
    );

    // Master commander: accepts 4-step plan + 2 branches, 0.85x friction, zero overload at 4 groups.
    let mut units_master = units.clone();
    units_master[0].officer_experience = Some(OfficerExperience::Master);
    let sc_master = officer_scenario(120, 40, groups.clone(), units_master, Some(1));
    let mut b_master = Battle::new(sc_master).unwrap();
    for gid in [10, 11, 12, 13] {
        b_master
            .queue_order(OrderInput {
                target: OrderTarget::Group { group_id: gid },
                payload: OrderPayload::Hold { position: None },
                plan: None,
            })
            .unwrap();
    }
    b_master.step();
    let off_m = b_master.officer_snapshot().unwrap();
    assert_eq!(off_m.commander_experience, OfficerExperience::Master);
    assert_eq!(off_m.max_queue_steps, 4);
    assert_eq!(off_m.max_contingencies, 2);
    // Voice base = 20 * 0.85 = 17 ticks -> tick 1 + 17 = 18 for all 4 groups (span 8).
    assert!(off_m.in_transit_orders.iter().all(|o| o.deliver_tick == 18));

    // 2IC handover from Veteran commander to unset 2IC demotes experience to Regular!
    let mut units_vet = units;
    units_vet[0].officer_experience = Some(OfficerExperience::Veteran);
    let sc_vet = officer_scenario(120, 40, groups, units_vet, Some(1));
    let mut b_vet = Battle::new(sc_vet).unwrap();
    assert_eq!(
        b_vet.officer_snapshot().unwrap().commander_experience,
        OfficerExperience::Veteran
    );
    b_vet.units_mut_for_test()[0].vitals.hp = 0.0;
    if let Some(w) = b_vet.units_mut_for_test()[0].vitals.wounds.as_mut() {
        w.injury = InjuryState::Killed;
    }
    b_vet.step();
    let off_after = b_vet.officer_snapshot().unwrap();
    assert_ne!(off_after.active_commander_id, Some(1));
    assert_eq!(
        off_after.commander_experience,
        OfficerExperience::Regular,
        "2IC without explicit experience override must demote 1 tier from Veteran -> Regular"
    );
}

#[test]
fn stacked_three_step_queue_progresses_column_to_skirmish_to_assault() {
    let mut g10 = group(10, "Assault Escouade", 0, Some(2));
    g10.doctrine.formation = Some(Formation::Column);
    g10.doctrine.deployment_inertia = Some(0.5);
    let mut cmd = soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None);
    cmd.officer_experience = Some(OfficerExperience::Veteran);
    let units = vec![
        cmd,
        soldier(2, 0, "fr-infantry-1914", p(18.5, 20.5), Some(10)),
        soldier(3, 0, "fr-infantry-1914", p(17.5, 19.5), Some(10)),
        soldier(4, 0, "fr-infantry-1914", p(17.5, 21.5), Some(10)),
        soldier(99, 1, "de-infantry-1914", p(115.5, 20.5), None),
    ];
    let mut sc = officer_scenario(120, 40, vec![g10], units, Some(1));
    sc.objective_zones.push(ObjectiveZoneDefinition {
        id: 1,
        name: "Bridge".into(),
        shape: ObjectiveZoneShape::Circle {
            center: p(65.0, 20.5),
            radius: 5.0,
        },
        hold_seconds: 5.0,
        initial_owner: None,
    });
    let mut battle = Battle::new(sc).unwrap();

    let plan = OrderPlan {
        steps: vec![
            OrderStep {
                payload: OrderPayload::MoveAdvance {
                    destination: p(34.5, 20.5),
                    route: Some(RoutePreference::Fastest),
                },
                advance_when: StepCompletion::OnArrival { radius_m: 3.0 },
            },
            OrderStep {
                payload: OrderPayload::SetFormation {
                    formation: Formation::SkirmishLine,
                },
                advance_when: StepCompletion::OnFormationReady,
            },
            OrderStep {
                payload: OrderPayload::AssaultCharge {
                    target_point: p(65.0, 20.5),
                },
                advance_when: StepCompletion::OnObjectiveCaptured { objective_id: 1 },
            },
        ],
        contingencies: vec![],
    };
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: plan.steps[0].payload,
            plan: Some(plan),
        })
        .expect("Veteran accepts 3-step queue");

    let mut saw_step0 = false;
    let mut saw_step1_reorg = false;
    let mut saw_step2_charge = false;
    for _ in 0..800 {
        battle.step();
        let snap = battle.snapshot();
        let off = snap.officer.as_ref().unwrap();
        if let Some(active) = off.active_group_orders.iter().find(|g| g.group_id == 10) {
            if active.active_step_index == 0 {
                saw_step0 = true;
            } else if active.active_step_index == 1 {
                let gsnap = snap.groups.iter().find(|g| g.group_id == 10).unwrap();
                assert_eq!(gsnap.formation, Formation::SkirmishLine);
                if gsnap.reorganizing {
                    saw_step1_reorg = true;
                }
            } else if active.active_step_index == 2
                && unit_snap(&snap, 2).behavior == Behavior::Charging
            {
                saw_step2_charge = true;
                break;
            }
        }
    }
    assert!(saw_step0, "Step 0 (MoveAdvance) must activate first");
    assert!(
        saw_step1_reorg,
        "Step 1 (SetFormation SkirmishLine) must wait through reorganization inertia"
    );
    assert!(
        saw_step2_charge,
        "Step 2 (AssaultCharge) must fire only after formation finishes reorganizing"
    );
}

#[test]
fn contingency_plan_b_respects_perceived_state_no_fog_leak_and_commander_pov_delay() {
    let groups = vec![group(10, "Forward Squad", 0, Some(2))];
    let mut cmd = soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None);
    cmd.officer_experience = Some(OfficerExperience::Veteran);
    // Squad 10 is 70 m east of commander (Messenger range -> delayed Commander POV report).
    // Objective #1 is behind a tall wall at x=105, captured by unit 3 (same faction, different group)
    // out of sight of squad 10 -> ObjectiveCaptured Plan B must NOT leak unseen capture!
    let mut sc = officer_scenario(
        140,
        40,
        groups,
        vec![
            cmd,
            soldier(2, 0, "fr-infantry-1914", p(80.5, 20.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(82.5, 22.5), Some(10)),
            soldier(4, 0, "fr-infantry-1914", p(134.5, 20.5), None),
            soldier(99, 1, "de-infantry-1914", p(60.5, 1.5), None),
        ],
        Some(1),
    );
    sc.map.obstacles.push(Obstacle {
        x: 115,
        y: 0,
        width: 1,
        height: 40,
        height_metres: 3.0,
    });
    // German 99 sits sealed behind this wall, seen by no one, so unit 4 captures objective #1
    // unopposed; objective #2 is never taken, so the battle runs on past that capture.
    sc.map.obstacles.push(Obstacle {
        x: 40,
        y: 4,
        width: 40,
        height: 1,
        height_metres: 3.0,
    });
    sc.objective_zones.push(ObjectiveZoneDefinition {
        id: 1,
        name: "Hidden Depot".into(),
        shape: ObjectiveZoneShape::Circle {
            center: p(134.5, 20.5),
            radius: 3.0,
        },
        hold_seconds: 45.0,
        initial_owner: None,
    });
    sc.objective_zones.push(ObjectiveZoneDefinition {
        id: 2,
        name: "Far Copse".into(),
        shape: ObjectiveZoneShape::Circle {
            center: p(30.5, 35.5),
            radius: 2.0,
        },
        hold_seconds: 45.0,
        initial_owner: None,
    });
    let mut battle = Battle::new(sc).unwrap();
    let plan = OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::Hold { position: None },
            advance_when: StepCompletion::Immediate,
        }],
        contingencies: vec![
            ContingencyBranch {
                label: "Plan B (Objective)".into(),
                trigger: ContingencyTrigger::ObjectiveCaptured { objective_id: 1 },
                steps: vec![OrderStep {
                    payload: OrderPayload::MoveAdvance {
                        destination: p(95.5, 20.5),
                        route: None,
                    },
                    advance_when: StepCompletion::Immediate,
                }],
            },
            ContingencyBranch {
                label: "Plan C (Pinned Fallback)".into(),
                trigger: ContingencyTrigger::PinnedForSeconds { seconds: 1.0 },
                steps: vec![OrderStep {
                    payload: OrderPayload::FallBackRally {
                        destination: p(20.5, 20.5),
                    },
                    advance_when: StepCompletion::Immediate,
                }],
            },
        ],
    };
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: plan.steps[0].payload,
            plan: Some(plan),
        })
        .unwrap();

    // Advance well past messenger delivery (~25 s = 500 ticks) and objective #1 capture (45 s by
    // unit 4, the floor hold of ADR 0031 §4).
    for _ in 0..1000 {
        battle.step();
    }
    assert!(!battle.is_finished());
    let depot_owner = battle
        .objectives_for_viewer(&Viewer::AllSeeing)
        .into_iter()
        .find(|z| z.id == 1)
        .and_then(|z| z.owner);
    assert_eq!(depot_owner, Some(0), "unit 4 captures objective #1");
    assert!(
        battle.recent_contingencies().is_empty(),
        "Squad 10 cannot see objective #1 behind wall -> ObjectiveCaptured Plan B must NOT leak!"
    );

    // Now pin both squad 10 soldiers for > 1.0 s -> Plan C fires one-shot!
    let mut fired_tick = None;
    for _ in 0..40 {
        for idx in [1, 2] {
            if let Some(m) = battle.units_mut_for_test()[idx].morale.as_mut() {
                m.pinned = true;
                m.suppression = 85.0;
            }
        }
        battle.step();
        if !battle.recent_contingencies().is_empty() && fired_tick.is_none() {
            fired_tick = Some(battle.tick());
            break;
        }
    }
    assert!(fired_tick.is_some(), "Plan C (PinnedForSeconds) must fire");
    assert_eq!(
        battle.recent_contingencies()[0].label,
        "Plan C (Pinned Fallback)"
    );
    // All-seeing snapshot sees contingency immediately; Commander POV (70 m away) has NOT received report yet!
    let all_off = battle
        .officer_snapshot_for_viewer(&Viewer::AllSeeing)
        .unwrap();
    let cmd_off = battle
        .officer_snapshot_for_viewer(&Viewer::Commander { unit_id: 1 })
        .unwrap();
    assert_eq!(all_off.recent_contingencies.len(), 1);
    assert!(
        cmd_off.recent_contingencies.is_empty(),
        "Commander POV must delay distant squad contingency report via messenger"
    );
    // Advance until messenger report arrives (~25 s = 500 ticks).
    for _ in 0..550 {
        battle.step();
    }
    let cmd_off_later = battle
        .officer_snapshot_for_viewer(&Viewer::Commander { unit_id: 1 })
        .unwrap();
    assert_eq!(
        cmd_off_later.recent_contingencies.len(),
        1,
        "Commander POV must receive contingency notice after physical messenger delay"
    );
}

#[test]
fn vanilla_standing_plan_moves_squad_with_its_mg_and_plan_b_fires_on_jam() {
    let dest = p(45.5, 20.5);
    let mut g10 = group(10, "MG Support", 0, Some(1));
    g10.standing_plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::MoveAdvance {
                destination: dest,
                route: Some(RoutePreference::Fastest),
            },
            advance_when: StepCompletion::OnArrival { radius_m: 3.0 },
        }],
        contingencies: vec![ContingencyBranch {
            label: "Plan B (MG Lost)".into(),
            trigger: ContingencyTrigger::HeavyMgJammedOrLost,
            steps: vec![OrderStep {
                payload: OrderPayload::FallBackRally {
                    destination: p(6.5, 20.5),
                },
                advance_when: StepCompletion::Immediate,
            }],
        }],
    });
    let mut sc = officer_scenario(
        100,
        40,
        vec![g10],
        vec![
            soldier(1, 0, "fr-infantry-1914", p(20.5, 20.5), Some(10)),
            soldier(2, 0, "fr-infantry-1914", p(22.5, 20.5), Some(10)),
            // Rifleman 14 m ahead of the gun: outside crew recruit range, 14 m closer to the
            // destination than the gun -> must wait for it (ADR 0022 §7 pacing).
            soldier(3, 0, "fr-infantry-1914", p(36.5, 20.5), Some(10)),
            soldier(99, 1, "de-infantry-1914", p(95.5, 20.5), None),
        ],
        None,
    );
    sc.officer_mode = None; // Vanilla Doctrine Skirmish!
    sc.emplaced_weapons.push(EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: p(22.5, 20.5),
        facing_rad: std::f64::consts::FRAC_PI_2,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(10),
        ranged_in: None,
    });
    assert!(validate_scenario(&sc, true).valid);
    let mut battle = Battle::new(sc).unwrap();
    assert!(battle.officer_snapshot().is_none());

    // The group MoveAdvance packs the gun; the rifleman ahead waits while it packs. Untrained
    // riflemen take 1.8x the MG 08's 25 s pack and 30 s setup (ADR 0029).
    let mut packed_seen = false;
    let mut set_up_again = false;
    for _ in 0..3000 {
        battle.step();
        let m = &battle.mounts_for_test()[0];
        let kind = m.state.kind();
        if !packed_seen {
            let x3 = unit_snap(&battle.snapshot(), 3).position.x;
            assert!(
                (x3 - 36.5).abs() < 0.3,
                "rifleman ahead of the gun must wait while it packs (x = {x3:.2}, state {kind:?})"
            );
        }
        if kind == MountStateKind::Packed {
            packed_seen = true;
        }
        if packed_seen && kind == MountStateKind::Emplaced {
            set_up_again = true;
            break;
        }
    }
    assert!(packed_seen, "group MoveAdvance must pack the squad's MG");
    assert!(
        set_up_again,
        "the MG must be set up again at the destination"
    );
    let m = &battle.mounts_for_test()[0];
    assert!(
        m.position.distance(dest) <= 1.5,
        "MG must arrive at the group destination, got {:?}",
        m.position
    );
    assert!(
        m.facing_rad.abs() < 0.05,
        "MG must face the direction of travel (east), got {:.3} rad",
        m.facing_rad
    );
    let snap = battle.snapshot();
    for id in [1, 2, 3] {
        let d = unit_snap(&snap, id).position.distance(m.position);
        assert!(
            d <= 8.0,
            "squad member {id} must arrive with the gun ({d:.1} m away)"
        );
    }
    assert!(battle.recent_contingencies().is_empty());

    // Jam the MG while crewed by untrained riflemen (no HeavyMg proficiency) -> Plan B.
    battle.mounts_mut_for_test()[0].jammed = true;
    battle.step();
    battle.step();
    assert_eq!(battle.recent_contingencies().len(), 1);
    assert_eq!(battle.recent_contingencies()[0].label, "Plan B (MG Lost)");
    assert_eq!(
        unit_snap(&battle.snapshot(), 1).behavior,
        Behavior::FallingBack,
        "Plan B must order squad into FallBackRally"
    );
}

#[test]
fn cancel_while_packed_sets_the_mg_up_where_it_stands() {
    let mut sc = officer_scenario(
        100,
        40,
        vec![group(10, "MG Section", 0, Some(2))],
        vec![
            soldier(1, 0, "fr-officer-1914", p(18.5, 20.5), None),
            soldier(2, 0, "fr-infantry-1914", p(22.5, 20.5), Some(10)),
            soldier(99, 1, "de-infantry-1914", p(95.5, 20.5), None),
        ],
        Some(1),
    );
    sc.emplaced_weapons.push(EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: p(22.5, 20.5),
        facing_rad: 0.0,
        initial_state: MountStateKind::Packed,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(10),
        ranged_in: None,
    });
    let mut battle = Battle::new(sc).unwrap();
    let order = |payload| OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload,
        plan: None,
    };
    // On its way to a destination it does not reach: a packed gun with no orders sets itself up.
    let (destination, route) = (p(62.5, 20.5), None);
    let advance = OrderPayload::MoveAdvance { destination, route };
    battle.queue_order(order(advance)).unwrap();
    for _ in 0..1200 {
        battle.step();
        if battle.mounts_for_test()[0].position.x > 26.5 {
            break;
        }
    }
    let gun = &battle.mounts_for_test()[0];
    assert_eq!(gun.state.kind(), MountStateKind::Packed);
    let stopped_at = gun.position;
    battle
        .queue_order(order(OrderPayload::CancelOrder))
        .unwrap();
    // An untrained rifleman takes 1.8x the MG 08's 30 s setup (ADR 0029).
    let mut emplaced = false;
    for _ in 0..1200 {
        battle.step();
        if battle.mounts_for_test()[0].state.kind() == MountStateKind::Emplaced {
            emplaced = true;
            break;
        }
    }
    assert!(
        emplaced,
        "a cancelled packed MG must set up in place, not stay packed"
    );
    assert!(battle.mounts_for_test()[0].position.distance(stopped_at) <= 1.5);
}

/// Forces `idx`'s morale each tick: `pinned` latches Pinned, otherwise Shaken (below the
/// `STANDARD_MORALE` pin threshold of 40 unless `suppression` says otherwise).
fn force_morale(battle: &mut Battle, idx: usize, band: Band, pinned: bool, suppression: f64) {
    if let Some(m) = battle.units_mut_for_test()[idx].morale.as_mut() {
        m.morale = if band == Band::Shaken { 40.0 } else { 90.0 };
        m.band = band;
        m.pinned = pinned;
        m.suppression = suppression;
    }
}

pub(super) fn has_event(battle: &Battle, unit_id: u32, kind: ComplianceEventKind) -> bool {
    battle
        .recent_compliance()
        .iter()
        .any(|e| e.unit_id == unit_id && e.kind == kind)
}

/// Fire base (unit 2) ordered onto a beaten zone holding known friendly unit 3.
fn danger_close_battle() -> Battle {
    let sc = officer_scenario(
        100,
        40,
        vec![group(10, "Fire Base", 0, Some(2))],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
            soldier(2, 0, "fr-infantry-1914", p(14.5, 20.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(34.5, 20.5), None), // visible friendly inside beaten zone!
            soldier(99, 1, "de-infantry-1914", p(95.5, 20.5), None),
        ],
        Some(1),
    );
    let mut b = Battle::new(sc).unwrap();
    b.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::FireOnBeatenZone {
            center: p(34.5, 20.5),
            radius: 5.0,
        },
        plan: None,
    })
    .unwrap();
    b
}

#[test]
fn calm_soldier_refuses_danger_close_fire_but_stressed_soldier_fires_anyway() {
    let mut calm = danger_close_battle();
    for _ in 0..60 {
        calm.step();
    }
    assert_eq!(unit_snap(&calm.snapshot(), 2).shots_fired, 0);
    assert!(
        has_event(&calm, 2, ComplianceEventKind::RefusedDangerCloseFire),
        "a calm soldier must refuse ordered fire onto a known friendly"
    );
    assert!(!has_event(
        &calm,
        2,
        ComplianceEventKind::FiredDespiteFriendlies
    ));

    let run_stressed =
        || {
            let mut b = danger_close_battle();
            let mut fired_tick = None;
            for _ in 0..400 {
                force_morale(&mut b, 1, Band::Shaken, true, 90.0);
                b.step();
                if let Some(e) = b.recent_compliance().iter().find(|e| {
                    e.unit_id == 2 && e.kind == ComplianceEventKind::FiredDespiteFriendlies
                }) {
                    fired_tick = Some(e.tick);
                    break;
                }
            }
            (fired_tick, unit_snap(&b.snapshot(), 2).shots_fired)
        };
    let (tick_a, shots_a) = run_stressed();
    assert!(
        tick_a.is_some() && shots_a >= 1,
        "a heavily suppressed soldier must eventually fire on the ordered zone despite friendlies"
    );
    assert_eq!(
        (tick_a, shots_a),
        run_stressed(),
        "the danger-close stress roll must be bit-identical across runs"
    );
}

/// Squad 10 (leader 2) with unit 3 far out of the leader's voice range; unarmed enemy 99 in
/// sight of unit 3, a known threat that never closes or shoots. Everyone is unarmed (and keeps
/// to doctrine), so no shot settles the outcome and the squad never fires down unit 3's row. `wall` adds a 1.4 m wall just east of unit 3.
fn rattled_squad_battle(wall: bool) -> Battle {
    rattled_squad_battle_with(42, wall, false)
}

/// `rattled_squad_battle` with an explicit seed; `leader_near` puts leader 2 beside unit 3.
pub(super) fn rattled_squad_battle_with(seed: u32, wall: bool, leader_near: bool) -> Battle {
    let leader_pos = if leader_near {
        p(58.5, 20.5)
    } else {
        p(14.5, 20.5)
    };
    let mut sc = officer_scenario(
        120,
        40,
        vec![group(10, "Rattled Squad", 0, Some(2))],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
            soldier(2, 0, "fr-infantry-1914", leader_pos, Some(10)), // leader
            soldier(3, 0, "fr-infantry-1914", p(60.5, 20.5), Some(10)), // 46 m away -> out of voice!
            soldier(99, 1, "de-infantry-1914", p(100.5, 20.5), None),
        ],
        Some(1),
    );
    sc.seed = seed;
    for u in &mut sc.units {
        u.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    }
    for f in &mut sc.factions {
        f.doctrine.out_of_ammo_behavior = Some(OutOfAmmoBehavior::ContinueDoctrine);
    }
    sc.factions[1].doctrine.engagement_distance = Some(5.0);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    if wall {
        sc.map.obstacles.push(Obstacle {
            x: 61,
            y: 16,
            width: 1,
            height: 9,
            height_metres: 1.4,
        });
    }
    Battle::new(sc).unwrap()
}

pub(super) fn order_group_10(battle: &mut Battle, payload: OrderPayload) {
    battle
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload,
            plan: None,
        })
        .unwrap();
}

#[test]
fn shaken_leaderless_soldier_balks_at_charge_and_wounded_one_falls_back_from_hold() {
    let mut b = rattled_squad_battle(false);
    order_group_10(
        &mut b,
        OrderPayload::AssaultCharge {
            target_point: p(90.5, 20.5),
        },
    );
    for _ in 0..40 {
        force_morale(&mut b, 2, Band::Shaken, false, 30.0);
        b.step();
    }
    assert_ne!(unit_snap(&b.snapshot(), 3).behavior, Behavior::Charging);
    assert!(
        has_event(&b, 3, ComplianceEventKind::BalkedCharge),
        "leaderless Shaken soldier must emit BalkedCharge"
    );

    let mut b = rattled_squad_battle(false);
    order_group_10(&mut b, OrderPayload::Hold { position: None });
    for _ in 0..40 {
        force_morale(&mut b, 2, Band::Shaken, false, 30.0);
        if let Some(w) = b.units_mut_for_test()[2].vitals.wounds.as_mut() {
            w.injury = InjuryState::LightlyWounded;
        }
        b.step();
    }
    assert_eq!(
        unit_snap(&b.snapshot(), 3).behavior,
        Behavior::FallingBack,
        "leaderless Shaken+Wounded soldier must disobey Hold with FallingBack"
    );
    assert!(has_event(&b, 3, ComplianceEventKind::UnauthorizedFallback));
}

/// Runs `rattled_squad_battle` with unit 3 forced Pinned at `suppression` and `band` for `ticks`
/// after a group-10 order; returns the battle and unit 3's settled verdict, asserting it never changes.
pub(super) fn run_pinned(
    seed: u32,
    wall: bool,
    leader_near: bool,
    band: Band,
    payload: OrderPayload,
    suppression: f64,
    ticks: usize,
) -> (Battle, bool) {
    let mut b = rattled_squad_battle_with(seed, wall, leader_near);
    order_group_10(&mut b, payload);
    let mut verdict = None;
    for _ in 0..ticks {
        force_morale(&mut b, 2, band, true, suppression);
        b.step();
        if let Some(v) = b.pinned_verdict_for_test(2) {
            assert_eq!(
                *verdict.get_or_insert(v),
                v,
                "one roll per order: seed {seed} changed its verdict mid-order"
            );
        }
    }
    let v = verdict.expect("a pinned soldier given a conflicting order must settle a verdict");
    (b, v)
}

/// Unit 3's verdict on a group-10 `MoveAdvance`, stepping only until the order arrives and the
/// verdict settles.
fn settled_advance_verdict(seed: u32, wall: bool, leader_near: bool, suppression: f64) -> bool {
    let mut b = rattled_squad_battle_with(seed, wall, leader_near);
    order_group_10(&mut b, advance());
    for _ in 0..1200 {
        force_morale(&mut b, 2, Band::Shaken, true, suppression);
        b.step();
        if let Some(v) = b.pinned_verdict_for_test(2) {
            return v;
        }
    }
    panic!("seed {seed}: no verdict settled within 60 s");
}

pub(super) fn advance() -> OrderPayload {
    OrderPayload::MoveAdvance {
        destination: p(90.5, 20.5),
        route: None,
    }
}

pub(super) fn charge() -> OrderPayload {
    OrderPayload::AssaultCharge {
        target_point: p(90.5, 20.5),
    }
}

#[test]
fn pinned_soldier_in_cover_obeys_or_refuses_by_one_roll_and_refusing_never_leaves_cover() {
    for (payload, kind) in [
        (advance(), ComplianceEventKind::RefusedAdvance),
        (charge(), ComplianceEventKind::BalkedCharge),
    ] {
        let (mut obeyed, mut refused) = (0, 0);
        for seed in 1..=24 {
            let (b, obeys) = run_pinned(seed, true, false, Band::Steady, payload, 60.0, 300);
            let snap = b.snapshot();
            let u3 = unit_snap(&snap, 3);
            assert!(!has_event(&b, 3, ComplianceEventKind::UnauthorizedFallback));
            if obeys {
                obeyed += 1;
                assert!(
                    u3.position.distance(p(60.5, 20.5)) > 2.0 && u3.behavior != Behavior::Pinned,
                    "seed {seed}: a pinned soldier who obeys must crawl off on the order \
                     (not log {kind:?}), got {:?} at {:?}",
                    u3.behavior,
                    u3.position
                );
                assert!(
                    !has_event(&b, 3, kind),
                    "seed {seed}: obeyed yet logged {kind:?}"
                );
            } else {
                refused += 1;
                assert!(
                    u3.position.distance(p(60.5, 20.5)) < 1.0,
                    "seed {seed}: a refusing soldier in cover must stay there, moved to {:?}",
                    u3.position
                );
                assert!(has_event(&b, 3, kind), "seed {seed}: expected {kind:?}");
            }
        }
        assert!(
            obeyed > 0 && refused > 0,
            "being pinned shapes and weights disobedience but never guarantees it: \
             {obeyed} obeyed, {refused} refused {kind:?}"
        );
    }
}

#[test]
fn pinned_soldier_in_the_open_obeys_hold_or_crawls_to_cover_by_one_roll() {
    let (mut obeyed, mut crawled) = (0, 0);
    for seed in 1..=24 {
        let (b, obeys) = run_pinned(
            seed,
            false,
            false,
            Band::Shaken,
            OrderPayload::Hold { position: None },
            60.0,
            80,
        );
        let snap = b.snapshot();
        let u3 = unit_snap(&snap, 3);
        if obeys {
            obeyed += 1;
            assert!(
                u3.position.distance(p(60.5, 20.5)) < 1.0
                    && u3.behavior != Behavior::FallingBack
                    && !has_event(&b, 3, ComplianceEventKind::UnauthorizedFallback),
                "seed {seed}: an obeying soldier holds where ordered, got {:?} at {:?}",
                u3.behavior,
                u3.position
            );
        } else {
            crawled += 1;
            assert_eq!(
                u3.behavior,
                Behavior::FallingBack,
                "seed {seed}: a disobeying soldier caught in the open must crawl toward cover"
            );
            assert!(has_event(&b, 3, ComplianceEventKind::UnauthorizedFallback));
        }
    }
    assert!(
        obeyed > 0 && crawled > 0,
        "{obeyed} held, {crawled} crawled"
    );
}

#[test]
fn pinned_disobedience_grows_with_stress_and_leaving_cover_and_shrinks_with_a_leader_near() {
    let refusals = |wall: bool, leader_near: bool, suppression: f64| {
        (1..=100)
            .filter(|&seed| !settled_advance_verdict(seed, wall, leader_near, suppression))
            .count()
    };
    let calm_cover = refusals(true, false, 30.0);
    let stressed_cover = refusals(true, false, 95.0);
    let stressed_open = refusals(false, false, 95.0);
    let stressed_cover_led = refusals(true, true, 95.0);
    assert!(
        stressed_cover > calm_cover,
        "heavier suppression must raise refusals: {calm_cover} -> {stressed_cover} of 100"
    );
    assert!(
        stressed_cover > stressed_open,
        "orders that take a soldier out of cover must be refused more often: \
         cover {stressed_cover} vs open {stressed_open} of 100"
    );
    assert!(
        stressed_cover_led < stressed_cover,
        "a leader in voice range must lower refusals: {stressed_cover_led} vs {stressed_cover}"
    );
    assert_eq!(
        settled_advance_verdict(7, true, false, 60.0),
        settled_advance_verdict(7, true, false, 60.0),
        "the per-order roll must be reproducible for one seed"
    );
}

#[test]
fn pinned_volley_soldier_breaks_fire_discipline_deterministically() {
    // Volley squad holding fire while unit 2 is Pinned (suppression >= 40) with a visible enemy
    // <= 40 m: firing early never leaves cover, so the seeded 25%/s roll applies. Teammates 1, 3, 4
    // are boxed in 0.5 m from a 3 m wall with a standing beaten-zone task: ready to fire (even
    // while shuffling) but muzzle-blocked, so the volley holds (needs 3 of 4 ready) for up to 5 s at
    // a time and only unit 2 has a shot. The enemy is unarmed so unit 2 survives the wait.
    let make_volley_battle = || {
        let mut g10 = group(10, "Volley Section", 0, Some(1));
        g10.doctrine.fire_discipline = Some(FireDiscipline::Volley);
        g10.doctrine.fire_while_moving = Some(true);
        let mut sc = Scenario {
            seed: 123,
            factions: factions(),
            groups: vec![g10],
            time_limit: Some(120.0),
            ..crate::test_builders::scenario(
                ArenaMap::flat(80, 40),
                vec![
                    soldier(1, 0, "fr-infantry-1914", p(21.5, 20.5), Some(10)), // leader
                    soldier(2, 0, "fr-infantry-1914", p(22.5, 16.5), Some(10)), // rattled soldier, enemy at 28 m
                    soldier(3, 0, "fr-infantry-1914", p(21.5, 22.5), Some(10)),
                    soldier(4, 0, "fr-infantry-1914", p(21.5, 24.5), Some(10)),
                    UnitPlacement {
                        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
                        ..soldier(99, 1, "de-infantry-1914", p(50.5, 16.5), None)
                    },
                ],
            )
        };
        // One-cell-wide box (x = 21) around the teammates: east, west, north, and south walls.
        for (x, y, width, height) in [
            (22, 19, 1, 8),
            (20, 19, 1, 8),
            (20, 18, 3, 1),
            (20, 27, 3, 1),
        ] {
            sc.map.obstacles.push(Obstacle {
                x,
                y,
                width,
                height,
                height_metres: 3.0,
            });
        }
        sc.factions[1].doctrine.mission = Some(Mission::Hold);
        Battle::new(sc).unwrap()
    };

    let run_volley = || {
        let mut b = make_volley_battle();
        let mut broke_tick = None;
        for _ in 0..600 {
            force_morale(&mut b, 1, Band::Shaken, true, 45.0);
            for idx in [0usize, 2, 3] {
                b.units_mut_for_test()[idx].combat.beaten_zone_order = Some((p(40.5, 22.5), 3.0));
            }
            b.step();
            if let Some(ev) = b
                .recent_compliance()
                .iter()
                .find(|e| e.kind == ComplianceEventKind::BrokeFireDiscipline)
            {
                broke_tick = Some(ev.tick);
                break;
            }
        }
        (broke_tick, unit_snap(&b.snapshot(), 2).shots_fired)
    };
    let (tick_a, shots_a) = run_volley();
    let (tick_b, shots_b) = run_volley();
    assert!(
        tick_a.is_some() && shots_a >= 1,
        "Pinned Volley soldier with visible enemy <= 40 m must break fire discipline and shoot"
    );
    assert_eq!(
        (tick_a, shots_a),
        (tick_b, shots_b),
        "BrokeFireDiscipline seeded roll must be bit-identical across runs"
    );
}

#[test]
fn v2_plan_replay_from_scenario_seed_and_order_log_is_bit_identical() {
    let mut cmd = soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None);
    cmd.officer_experience = Some(OfficerExperience::Veteran);
    let sc = officer_scenario(
        120,
        40,
        vec![group(10, "1re Escouade", 0, Some(2))],
        vec![
            cmd,
            soldier(2, 0, "fr-infantry-1914", p(18.5, 20.5), Some(10)),
            soldier(3, 0, "fr-infantry-1914", p(18.5, 22.5), Some(10)),
            soldier(99, 1, "de-infantry-1914", p(115.5, 20.5), None),
        ],
        Some(1),
    );
    let plan = OrderPlan {
        steps: vec![
            OrderStep {
                payload: OrderPayload::MoveAdvance {
                    destination: p(35.5, 20.5),
                    route: Some(RoutePreference::Fastest),
                },
                advance_when: StepCompletion::AfterSeconds { seconds: 3.0 },
            },
            OrderStep {
                payload: OrderPayload::Hold {
                    position: Some(p(35.5, 20.5)),
                },
                advance_when: StepCompletion::Immediate,
            },
        ],
        contingencies: vec![ContingencyBranch {
            label: "Plan B".into(),
            trigger: ContingencyTrigger::OfficerContactLostSeconds { seconds: 8.0 },
            steps: vec![OrderStep {
                payload: OrderPayload::FallBackRally {
                    destination: p(12.5, 20.5),
                },
                advance_when: StepCompletion::Immediate,
            }],
        }],
    };

    let mut b1 = Battle::new(sc.clone()).unwrap();
    b1.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: plan.steps[0].payload,
        plan: Some(plan),
    })
    .unwrap();
    for _ in 0..300 {
        b1.step();
    }
    let log = b1.order_log().to_vec();
    let snap1 = b1.snapshot();

    let mut b2 = Battle::new(sc).unwrap();
    let mut next_order = 0usize;
    for _ in 0..300 {
        while next_order < log.len() && log[next_order].issued_tick == b2.tick() {
            let o = &log[next_order];
            b2.queue_order(OrderInput {
                target: o.target,
                payload: o.payload,
                plan: o.plan.clone(),
            })
            .unwrap();
            next_order += 1;
        }
        b2.step();
    }
    let snap2 = b2.snapshot();
    assert_eq!(
        serde_json::to_string(&snap1).unwrap(),
        serde_json::to_string(&snap2).unwrap(),
        "(scenario, seed, order_log) replay with v2 OrderPlan must be bit-identical"
    );
}
