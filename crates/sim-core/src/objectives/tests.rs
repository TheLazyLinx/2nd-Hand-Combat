//! Native unit tests for objective zones, territorial victory, fog-of-war privacy, and
//! validation (ADR 0020).

use crate::{
    definitions::default_factions,
    morale::Band,
    types::*,
    validation::{analyze_scenario, validate_scenario},
    Battle, ENGINE_MAX_OBJECTIVE_ZONES,
};

#[path = "result_tests.rs"]
mod result_tests;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn wall(x: u32, y: u32, width: u32, height: u32) -> Obstacle {
    Obstacle {
        x,
        y,
        width,
        height,
        height_metres: 2.5,
    }
}

fn unarmed_holder(id: u32, faction: u32, x: f64, y: f64, group: Option<u32>) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: pt(x, y),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            fallback_hp: Some(0.0),
            ..Default::default()
        },
        group,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    }
}

fn circle_zone(
    id: u32,
    name: &str,
    center: Point,
    radius: f64,
    hold_seconds: f64,
    initial_owner: Option<u32>,
) -> ObjectiveZoneDefinition {
    ObjectiveZoneDefinition {
        id,
        name: name.into(),
        shape: ObjectiveZoneShape::Circle { center, radius },
        hold_seconds,
        initial_owner,
    }
}

fn rect_zone(
    id: u32,
    name: &str,
    [x, y, width, height]: [f64; 4],
    hold_seconds: f64,
    initial_owner: Option<u32>,
) -> ObjectiveZoneDefinition {
    ObjectiveZoneDefinition {
        id,
        name: name.into(),
        shape: ObjectiveZoneShape::Rect {
            x,
            y,
            width,
            height,
        },
        hold_seconds,
        initial_owner,
    }
}

#[test]
fn holding_neutral_objective_uncontested_wins_by_objective() {
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(wall(20, 0, 1, 20));
    let scenario = Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![circle_zone(1, "Crossroads", pt(10.0, 10.0), 4.0, 5.0, None)],
        units: vec![
            unarmed_holder(1, 0, 10.0, 10.0, None),
            unarmed_holder(2, 1, 30.0, 10.0, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let mut battle = Battle::new(scenario).unwrap();
    // After 50 ticks (2.5 s of 5.0 s), progress should be ~0.5 and battle still active.
    for _ in 0..50 {
        battle.step();
    }
    assert!(!battle.is_finished());
    let mid = battle.snapshot();
    assert_eq!(mid.objectives.len(), 1);
    assert_eq!(mid.objectives[0].owner, None);
    assert_eq!(mid.objectives[0].capturing_faction, Some(0));
    assert!((mid.objectives[0].progress - 0.5).abs() < 1e-6);
    assert!(!mid.objectives[0].contested);

    // After 50 more ticks (total 100 ticks = 5.0 s), faction 0 captures and wins by Objective.
    for _ in 0..50 {
        battle.step();
    }
    let result = battle.result().expect("battle should finish at 5.0 s");
    assert_eq!(result.reason, ResultReason::Objective);
    assert_eq!(result.winner, Some(0));
    assert!((result.elapsed - 5.0).abs() < 1e-6);
    let fin = battle.snapshot();
    assert_eq!(fin.objectives[0].owner, Some(0));
    assert_eq!(fin.objectives[0].progress, 0.0);
    assert_eq!(fin.objectives[0].capturing_faction, None);
}

#[test]
fn contested_zone_pauses_progress_and_unoccupied_decays_at_half_rate() {
    let map = ArenaMap::flat(40, 20);
    let scenario = Scenario {
        map,
        seed: 2,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![rect_zone(1, "Orchard", [8.0, 6.0, 8.0, 8.0], 10.0, None)],
        units: vec![
            unarmed_holder(1, 0, 10.0, 10.0, None),
            unarmed_holder(2, 1, 30.0, 10.0, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let mut battle = Battle::new(scenario).unwrap();
    // Faction 0 holds for 4.0 s (80 ticks) -> progress = 0.4.
    for _ in 0..80 {
        battle.step();
    }
    let before_contest = battle.snapshot().objectives[0].clone();
    assert!((before_contest.progress - 0.4).abs() < 1e-6);
    assert!(!before_contest.contested);

    // Move faction 1 unit inside zone -> contested; progress must pause for 2.0 s (40 ticks).
    battle.units_mut_for_test()[1].nav.position = pt(14.0, 10.0);
    for _ in 0..40 {
        battle.step();
    }
    let during_contest = battle.snapshot().objectives[0].clone();
    assert!(during_contest.contested);
    assert!((during_contest.progress - 0.4).abs() < 1e-6);
    assert_eq!(during_contest.capturing_faction, Some(0));

    // Move both units outside -> unoccupied; decays at 0.5x rate over 4.0 s (80 ticks -> -0.2).
    battle.units_mut_for_test()[0].nav.position = pt(2.0, 10.0);
    battle.units_mut_for_test()[1].nav.position = pt(30.0, 10.0);
    for _ in 0..80 {
        battle.step();
    }
    let after_decay = battle.snapshot().objectives[0].clone();
    assert!(!after_decay.contested);
    assert!((after_decay.progress - 0.2).abs() < 1e-6);
    assert_eq!(after_decay.capturing_faction, Some(0));

    // Move faction 1 inside alone -> drains faction 0's 0.2 progress in 2.0 s (40 ticks),
    // then climbs to 0.3 over the next 3.0 s (60 ticks).
    battle.units_mut_for_test()[1].nav.position = pt(12.0, 10.0);
    for _ in 0..100 {
        battle.step();
    }
    let rival = battle.snapshot().objectives[0].clone();
    assert_eq!(rival.capturing_faction, Some(1));
    assert!((rival.progress - 0.3).abs() < 1e-6);
}

#[test]
fn non_combat_effective_units_cannot_capture_or_contest() {
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(wall(20, 0, 1, 20));
    let scenario = Scenario {
        map,
        seed: 3,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![circle_zone(1, "Bridge", pt(10.0, 10.0), 4.0, 5.0, None)],
        units: vec![
            unarmed_holder(1, 0, 10.0, 10.0, None),
            unarmed_holder(2, 0, 2.0, 10.0, None),
            unarmed_holder(3, 1, 11.0, 10.0, None),
            unarmed_holder(4, 1, 30.0, 10.0, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let mut battle = Battle::new(scenario).unwrap();
    // Mark unit 3 (faction 1 inside zone) Broken -> cannot contest; unit 1 captures uncontested!
    if let Some(m) = battle.units_mut_for_test()[2].morale.as_mut() {
        m.band = Band::Broken;
        m.morale = 0.0;
    }
    for _ in 0..20 {
        // Keep unit 3 inside zone and Broken to isolate objective eligibility.
        battle.units_mut_for_test()[2].nav.position = pt(11.0, 10.0);
        if let Some(m) = battle.units_mut_for_test()[2].morale.as_mut() {
            m.band = Band::Broken;
            m.morale = 0.0;
        }
        battle.step();
    }
    let snap = battle.snapshot();
    assert!(!snap.objectives[0].contested);
    assert_eq!(snap.objectives[0].capturing_faction, Some(0));
    assert!(snap.objectives[0].progress > 0.15);

    // Now mark unit 3 Surrendered and unit 1 Dead/Fled -> neither captures nor contests; decays.
    battle.units_mut_for_test()[0].vitals.hp = 0.0;
    if let Some(m) = battle.units_mut_for_test()[2].morale.as_mut() {
        m.surrendered = true;
    }
    let prog_before = snap.objectives[0].progress;
    for _ in 0..20 {
        battle.step();
    }
    let after = battle.snapshot();
    assert!(!after.objectives[0].contested);
    assert!(
        after.objectives[0].progress < prog_before,
        "dead and surrendered units inside zone must allow decay, not capture/contest"
    );
}

#[test]
fn pre_owned_zone_does_not_auto_win_and_awards_defensive_or_attacker_objective_victory() {
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(wall(20, 0, 1, 20));
    let base = Scenario {
        map,
        seed: 4,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![circle_zone(1, "Village", pt(30.0, 10.0), 4.0, 5.0, Some(1))],
        units: vec![
            unarmed_holder(1, 0, 5.0, 10.0, None),
            unarmed_holder(2, 1, 30.0, 10.0, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(10.0),
    };

    // Case A: Defender (faction 1) starts owning the only zone -> does NOT auto-win at tick 1,
    // and holding until time_limit yields an objective victory (not Timeout!), reported as held
    // because the zone was its own from the start and never changed hands (BAL-4).
    let mut defense = Battle::new(base.clone()).unwrap();
    defense.step();
    assert!(
        !defense.is_finished(),
        "pre-owned zone must not trigger tick-1 auto-win"
    );
    for _ in 1..200 {
        defense.step();
    }
    let def_res = defense.result().expect("should finish at 10 s time limit");
    assert_eq!(def_res.reason, ResultReason::ObjectiveHeld);
    assert_eq!(def_res.winner, Some(1));

    // Case B: Attacker (faction 0) pushes into the pre-owned zone and holds for 5 s -> wins immediately!
    let mut attack = Battle::new(base).unwrap();
    attack.units_mut_for_test()[0].nav.position = pt(30.0, 10.0);
    attack.units_mut_for_test()[1].nav.position = pt(38.0, 10.0);
    for _ in 0..100 {
        attack.step();
    }
    let atk_res = attack
        .result()
        .expect("attacker should win immediately upon flipping pre-owned zone");
    assert_eq!(atk_res.reason, ResultReason::Objective);
    assert_eq!(atk_res.winner, Some(0));
    assert!((atk_res.elapsed - 5.0).abs() < 1e-6);
}

#[test]
fn non_omniscient_viewer_hides_unobserved_enemy_capture_and_preserves_viewer_invariance() {
    // Wall at x=20 blocks faction 0 (at x=5) from observing zone 2 at (30, 10).
    let mut map = ArenaMap::flat(40, 20);
    map.obstacles.push(wall(20, 0, 1, 20));
    let scenario = Scenario {
        map,
        seed: 5,
        factions: default_factions(),
        groups: vec![GroupDefinition {
            id: 1,
            name: "Watch".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        }],
        loadouts: vec![],
        objective_zones: vec![
            circle_zone(1, "West", pt(10.0, 10.0), 3.0, 10.0, Some(0)),
            circle_zone(2, "East", pt(30.0, 10.0), 3.0, 5.0, None),
        ],
        units: vec![
            unarmed_holder(1, 0, 5.0, 10.0, Some(1)),
            unarmed_holder(2, 1, 30.0, 10.0, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };
    let mut baseline = Battle::new(scenario.clone()).unwrap();
    let mut observed = Battle::new(scenario).unwrap();

    // Advance 60 ticks (3.0 s): faction 1 is 60% through capturing East behind the wall.
    for _ in 0..60 {
        baseline.step();
        observed.step();
        let _ = observed.snapshot_for_viewer(&Viewer::Faction { faction_id: 0 });
        let _ = observed.snapshot_for_viewer(&Viewer::Group { group_id: 1 });
        assert_eq!(baseline.snapshot(), observed.snapshot());
    }

    // AllSeeing sees faction 1 capturing East at 0.6.
    let all = observed.snapshot_for_viewer(&Viewer::AllSeeing);
    assert_eq!(all.objectives[1].capturing_faction, Some(1));
    assert!((all.objectives[1].progress - 0.6).abs() < 1e-6);

    // Faction 0 and Group 1 cannot observe East -> must hide capture progress & faction!
    for viewer in [
        Viewer::Faction { faction_id: 0 },
        Viewer::Group { group_id: 1 },
    ] {
        let view = observed.snapshot_for_viewer(&viewer);
        assert_eq!(view.objectives[1].owner, None);
        assert_eq!(view.objectives[1].capturing_faction, None);
        assert_eq!(view.objectives[1].progress, 0.0);
        assert!(!view.objectives[1].contested);
        // West is observed -> exposes live owner Some(0).
        assert_eq!(view.objectives[0].owner, Some(0));
    }

    // Complete capture of East (40 more ticks -> 5.0 s). Because West is still owned by faction 0,
    // battle continues; East is now owned by faction 1, still hidden from faction 0!
    for _ in 0..40 {
        observed.step();
    }
    assert_eq!(observed.snapshot().objectives[1].owner, Some(1));
    assert_eq!(
        observed
            .snapshot_for_viewer(&Viewer::Faction { faction_id: 0 })
            .objectives[1]
            .owner,
        None,
        "unseen ownership flip must not leak before observation"
    );

    // Move unit 1 east of the wall (24, 10) -> observes East; then move back behind wall (5, 10).
    // Faction 0 must now remember East is owned by faction 1!
    observed.units_mut_for_test()[0].nav.position = pt(24.0, 10.0);
    observed.step();
    assert_eq!(
        observed
            .snapshot_for_viewer(&Viewer::Faction { faction_id: 0 })
            .objectives[1]
            .owner,
        Some(1)
    );
    observed.units_mut_for_test()[0].nav.position = pt(5.0, 10.0);
    observed.step();
    assert_eq!(
        observed
            .snapshot_for_viewer(&Viewer::Faction { faction_id: 0 })
            .objectives[1]
            .owner,
        Some(1),
        "last observed owner must be retained after losing sight"
    );
}

#[test]
fn objective_validation_rejects_malformed_and_blocked_zones() {
    let mut map = ArenaMap::flat(32, 20);
    map.obstacles.push(wall(10, 6, 4, 4)); // fully covers Rect(10, 6, 4, 4)
    let base = Scenario {
        map,
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        objective_zones: vec![],
        units: vec![
            unarmed_holder(1, 0, 4.5, 4.5, None),
            unarmed_holder(2, 1, 24.5, 4.5, None),
        ],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    };

    // Valid zone passes.
    let mut s = base.clone();
    s.objective_zones = vec![circle_zone(1, "Hill", pt(18.0, 10.0), 3.0, 15.0, Some(0))];
    assert!(validate_scenario(&s, true).valid);
    assert!(analyze_scenario(&s).can_start);

    // Duplicate IDs rejected.
    s.objective_zones
        .push(circle_zone(1, "Dup", pt(25.0, 10.0), 3.0, 15.0, None));
    let v = validate_scenario(&s, true);
    assert!(!v.valid);
    assert!(v
        .issues
        .iter()
        .any(|i| i.code == IssueCode::DuplicateObjectiveId));

    // Out-of-bounds, too-small, and bad hold_seconds rejected.
    for bad in [
        circle_zone(2, "OOB", pt(1.0, 10.0), 3.0, 15.0, None),
        circle_zone(2, "Tiny", pt(18.0, 10.0), 1.5, 15.0, None),
        rect_zone(2, "TooFast", [2.0, 2.0, 4.0, 4.0], 2.0, None),
        rect_zone(2, "   ", [2.0, 2.0, 4.0, 4.0], 15.0, None),
    ] {
        let mut t = base.clone();
        t.objective_zones = vec![bad];
        let v = validate_scenario(&t, true);
        assert!(!v.valid);
        assert!(v
            .issues
            .iter()
            .any(|i| i.code == IssueCode::InvalidObjectiveZone));
    }

    // Unknown initial_owner rejected.
    let mut unknown = base.clone();
    unknown.objective_zones = vec![circle_zone(
        1,
        "BadOwner",
        pt(18.0, 10.0),
        3.0,
        15.0,
        Some(99),
    )];
    assert!(validate_scenario(&unknown, true)
        .issues
        .iter()
        .any(|i| i.code == IssueCode::UnknownObjectiveFaction));

    // Fully blocked zone rejected.
    let mut blocked = base.clone();
    blocked.objective_zones = vec![rect_zone(1, "Solid", [10.0, 6.0, 4.0, 4.0], 15.0, None)];
    assert!(validate_scenario(&blocked, true)
        .issues
        .iter()
        .any(|i| i.code == IssueCode::BlockedObjectiveZone));

    // Non-finite and > ENGINE_MAX_OBJECTIVE_ZONES rejected by structural gate.
    let mut non_finite = base.clone();
    non_finite.objective_zones = vec![circle_zone(1, "NaN", pt(18.0, 10.0), f64::NAN, 15.0, None)];
    assert!(validate_scenario(&non_finite, true)
        .issues
        .iter()
        .any(|i| i.code == IssueCode::NonFiniteValue));

    let mut too_many = base;
    too_many.objective_zones = (0..=ENGINE_MAX_OBJECTIVE_ZONES as u32)
        .map(|id| circle_zone(id, "Z", pt(18.0, 10.0), 2.0, 10.0, None))
        .collect();
    assert!(validate_scenario(&too_many, true)
        .issues
        .iter()
        .any(|i| i.code == IssueCode::ExcessiveScenarioElements));
}
