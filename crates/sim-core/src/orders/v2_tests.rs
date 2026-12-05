//! Native acceptance tests for Officer Mode v2 & Vanilla standing plans (ADR 0024):
//! - OfficerExperience command span, overload latency, queue/branch caps, and 2IC handover tier drop
//! - Stacked 3-step order queue progression (Column -> SkirmishLine -> AssaultCharge)
//! - Perceived-state Plan B/C triggers with zero unseen-enemy/fog leaks + Commander POV delay
//! - Vanilla Doctrine standing plans executing queues & Plan B without Officer Mode
//! - All four active disobedience behaviors (`RefusedDangerCloseFire`, `BalkedCharge`,
//!   `UnauthorizedFallback`, `BrokeFireDiscipline`) deterministic by seed
//! - Bit-identical `(scenario, seed, order_log)` replay for multi-step plans & contingencies

use crate::{battle::Battle, types::*, validation::validate_scenario};

fn p(x: f64, y: f64) -> Point {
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

fn soldier(id: u32, faction: u32, def_id: &str, pos: Point, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: def_id.into(),
        position: pos,
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        group,
        loadout: None,
        ..Default::default()
    }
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
        map,
        seed: 42,
        factions: factions(),
        groups,
        units,
        loadouts: vec![],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id,
            allow_all_seeing_viewer: false,
        }),
        time_limit: Some(300.0),
    }
}

fn unit_snap(snap: &Snapshot, id: u32) -> &UnitSnapshot {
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
            soldier(99, 1, "de-infantry-1914", p(138.5, 36.5), None),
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
    sc.objective_zones.push(ObjectiveZoneDefinition {
        id: 1,
        name: "Hidden Depot".into(),
        shape: ObjectiveZoneShape::Circle {
            center: p(134.5, 20.5),
            radius: 3.0,
        },
        hold_seconds: 1.0,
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

    // Advance well past messenger delivery (~25 s = 500 ticks) and objective #1 capture (1 s by unit 4).
    for _ in 0..600 {
        battle.step();
    }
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
fn vanilla_doctrine_standing_plan_executes_queue_and_plan_b_without_officer_mode() {
    let mut g10 = group(10, "MG Support", 0, Some(1));
    g10.standing_plan = Some(OrderPlan {
        steps: vec![OrderStep {
            payload: OrderPayload::MoveAdvance {
                destination: p(45.5, 20.5),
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
            soldier(99, 1, "de-infantry-1914", p(95.5, 20.5), None),
        ],
        None,
    );
    sc.officer_mode = None; // Vanilla Doctrine Skirmish!
    sc.emplaced_weapons.push(EmplacedWeaponPlacement {
        id: 1,
        definition_id: "mg-08".into(),
        position: p(22.5, 20.5),
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(10),
    });
    assert!(validate_scenario(&sc, true).valid);
    let mut battle = Battle::new(sc).unwrap();
    assert!(battle.officer_snapshot().is_none());

    // Step 1: standing plan begins advancing unit 1 in Vanilla Doctrine Mode.
    for _ in 0..40 {
        battle.step();
    }
    assert!(
        unit_snap(&battle.snapshot(), 1).position.x > 21.5,
        "Vanilla standing plan must advance squad leader autonomously"
    );
    assert!(battle.recent_contingencies().is_empty());

    // Jam the MG while crewed by untrained riflemen (no HeavyMg proficiency) -> triggers HeavyMgJammedOrLost Plan B!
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
fn active_disobedience_triggers_all_four_cases_deterministically() {
    // 1. RefusedDangerCloseFire: beaten-zone order over a known friendly withholds fire & logs refusal.
    let sc_dc = officer_scenario(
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
    let mut b_dc = Battle::new(sc_dc).unwrap();
    b_dc.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::FireOnBeatenZone {
            center: p(34.5, 20.5),
            radius: 5.0,
        },
        plan: None,
    })
    .unwrap();
    for _ in 0..35 {
        b_dc.step();
    }
    assert_eq!(unit_snap(&b_dc.snapshot(), 2).shots_fired, 0);
    assert!(
        b_dc.recent_compliance()
            .iter()
            .any(|e| e.kind == ComplianceEventKind::RefusedDangerCloseFire),
        "must log RefusedDangerCloseFire when known friendly is inside ordered beaten zone"
    );

    // 2. BalkedCharge & 3. UnauthorizedFallback (leaderless Shaken + LightlyWounded).
    let sc_dis = officer_scenario(
        120,
        40,
        vec![group(10, "Rattled Squad", 0, Some(2))],
        vec![
            soldier(1, 0, "fr-officer-1914", p(10.5, 20.5), None),
            soldier(2, 0, "fr-infantry-1914", p(14.5, 20.5), Some(10)), // leader
            soldier(3, 0, "fr-infantry-1914", p(60.5, 20.5), Some(10)), // 46 m away -> out of voice!
            soldier(99, 1, "de-infantry-1914", p(115.5, 20.5), None),
        ],
        Some(1),
    );
    let mut b_dis = Battle::new(sc_dis.clone()).unwrap();
    b_dis
        .queue_order(OrderInput {
            target: OrderTarget::Group { group_id: 10 },
            payload: OrderPayload::AssaultCharge {
                target_point: p(90.5, 20.5),
            },
            plan: None,
        })
        .unwrap();
    for _ in 0..25 {
        if let Some(m) = b_dis.units_mut_for_test()[2].morale.as_mut() {
            m.morale = 40.0;
            m.band = crate::morale::Band::Shaken;
            m.suppression = 50.0;
        }
        b_dis.step();
    }
    assert_ne!(unit_snap(&b_dis.snapshot(), 3).behavior, Behavior::Charging);
    assert!(
        b_dis
            .recent_compliance()
            .iter()
            .any(|e| e.unit_id == 3 && e.kind == ComplianceEventKind::BalkedCharge),
        "leaderless Shaken soldier must emit BalkedCharge"
    );

    // UnauthorizedFallback on Hold: Shaken + LightlyWounded + no leader in voice range.
    let mut b_fb = Battle::new(sc_dis).unwrap();
    b_fb.queue_order(OrderInput {
        target: OrderTarget::Group { group_id: 10 },
        payload: OrderPayload::Hold { position: None },
        plan: None,
    })
    .unwrap();
    for _ in 0..30 {
        let u = &mut b_fb.units_mut_for_test()[2];
        if let Some(m) = u.morale.as_mut() {
            m.morale = 40.0;
            m.band = crate::morale::Band::Shaken;
            m.suppression = 70.0;
        }
        if let Some(w) = u.vitals.wounds.as_mut() {
            w.injury = InjuryState::LightlyWounded;
        }
        b_fb.step();
    }
    assert_eq!(
        unit_snap(&b_fb.snapshot(), 3).behavior,
        Behavior::FallingBack,
        "leaderless Shaken+Wounded soldier must disobey Hold with FallingBack"
    );
    assert!(b_fb
        .recent_compliance()
        .iter()
        .any(|e| e.unit_id == 3 && e.kind == ComplianceEventKind::UnauthorizedFallback));

    // 4. BrokeFireDiscipline: Volley squad holding fire while Shaken (suppression >= 40) with
    // visible enemy <= 40 m breaks fire discipline deterministically by seed.
    let make_volley_battle = || {
        let mut g10 = group(10, "Volley Section", 0, Some(1));
        g10.doctrine.fire_discipline = Some(FireDiscipline::Volley);
        let mut sc = Scenario {
            map: ArenaMap::flat(80, 40),
            seed: 123,
            factions: factions(),
            groups: vec![g10],
            units: vec![
                soldier(1, 0, "fr-infantry-1914", p(20.5, 20.5), Some(10)), // leader (blocked from seeing enemy so volley holds!)
                soldier(2, 0, "fr-infantry-1914", p(22.5, 16.5), Some(10)), // rattled soldier seeing enemy at 30 m
                soldier(3, 0, "fr-infantry-1914", p(20.5, 22.5), Some(10)),
                soldier(4, 0, "fr-infantry-1914", p(20.5, 24.5), Some(10)),
                soldier(99, 1, "de-infantry-1914", p(50.5, 16.5), None),
            ],
            loadouts: vec![],
            objective_zones: vec![],
            emplaced_weapons: vec![],
            officer_mode: None,
            time_limit: Some(120.0),
        };
        // Wall shields leader & units 3-4 from enemy 99 so only unit 2 has LOS (< 60% ready -> Volley holds!).
        sc.map.obstacles.push(Obstacle {
            x: 26,
            y: 19,
            width: 1,
            height: 15,
            height_metres: 3.0,
        });
        // Prevent enemy 99 from killing unit 2 by giving enemy Hold + 5 m engagement distance.
        sc.factions[1].doctrine.engagement_distance = Some(5.0);
        sc.factions[1].doctrine.mission = Some(Mission::Hold);
        Battle::new(sc).unwrap()
    };

    let run_volley = || {
        let mut b = make_volley_battle();
        let mut broke_tick = None;
        for _ in 0..200 {
            if let Some(m) = b.units_mut_for_test()[1].morale.as_mut() {
                m.morale = 40.0;
                m.band = crate::morale::Band::Shaken;
                m.pinned = false;
                m.suppression = 45.0;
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
        "Shaken Volley soldier with visible enemy <= 40 m must break fire discipline and shoot"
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
