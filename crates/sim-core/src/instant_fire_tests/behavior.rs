//! Fallback and target-choice behaviour that counts shots in a fixed number of ticks. Moved from
//! `tests/behavior.rs` in remediation PR 4a.

use crate::*;

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn obstacle(x: u32, y: u32, height_metres: f64) -> Obstacle {
    Obstacle {
        x,
        y,
        width: 1,
        height: 1,
        height_metres,
    }
}

/// Both duellists' doctrine: patrol, engage at 8 m, and never fall back.
fn duel_doctrine() -> DoctrineOverrides {
    Doctrine {
        engagement_distance: 8.0,
        fallback_hp: 0.0,
        position_preference: PositionPreference::Balanced,
        route_preference: RoutePreference::Fastest,
        grenades: Default::default(),
        medical: Default::default(),
        out_of_ammo_behavior: Default::default(),
        fire_while_moving: false,
        mission: Mission::Patrol,
        charge_distance: 0.0,
        bayonet: BayonetPolicy::OnCharge,
        max_shooters_per_target: 0,
        fire_at_suspected: false,
        formation: Formation::Loose,
        formation_spacing: 0.0,
        formation_over_cover: false,
        fire_discipline: FireDiscipline::AtWill,
        initiative: Initiative::High,
        deployment_inertia: 1.0,
        fire_tempo: Default::default(),
        tempo_latitude: Default::default(),
        fire_posture: FirePosture::Auto,
        fire_while_rushing: true,
        charge_trigger: ChargeTrigger::Distance,
        entrench_on_hold: true,
    }
    .into()
}

fn scenario(a: Point, b: Point) -> Scenario {
    let duellist = |id, faction, at| UnitPlacement {
        doctrine: duel_doctrine(),
        ..crate::test_builders::soldier(id, faction, "test-instant-infantry", at)
    };
    Scenario {
        time_limit: Some(180.0),
        ..crate::test_builders::scenario(
            ArenaMap::flat(32, 20),
            vec![duellist(1, 0, a), duellist(2, 1, b)],
        )
    }
}

fn run(b: &mut Battle, n: usize) {
    for _ in 0..n {
        b.step();
    }
}

#[test]
fn fallback_can_fire_at_a_visible_enemy() {
    let mut s = scenario(p(8.5, 10.5), p(18.5, 10.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Default fire_while_moving is off: falling back does not fire while moving.
    let mut off = Battle::new(s.clone()).unwrap();
    run(&mut off, 20);
    assert_eq!(off.snapshot().units[0].behavior, Behavior::FallingBack);
    assert_eq!(off.snapshot().units[0].shots_fired, 0);

    // Explicitly enabling fire_while_moving allows firing while falling back.
    s.units[0].doctrine.fire_while_moving = Some(true);
    let mut on = Battle::new(s).unwrap();
    run(&mut on, 20);
    assert_eq!(on.snapshot().units[0].behavior, Behavior::FallingBack);
    assert_eq!(on.snapshot().units[0].shots_fired, 1);
}

#[test]
fn fallback_holds_when_no_safer_position_exists() {
    let mut s = scenario(p(2.5, 2.5), p(10.5, 2.5));
    s.units[0].doctrine.fallback_hp = Some(100.0);
    s.units[1].loadout = Some(UnitLoadout::Inline { entries: vec![] });
    // Low 0.9 m ring traps unit 0 in its cell with no reachable fallback while keeping line of sight/fire.
    s.map.obstacles = vec![
        obstacle(1, 2, 0.9),
        obstacle(3, 2, 0.9),
        obstacle(2, 1, 0.9),
        obstacle(2, 3, 0.9),
    ];
    let mut b = Battle::new(s).unwrap();
    run(&mut b, 20);
    assert_eq!(b.snapshot().units[0].behavior, Behavior::Defending);
    assert_eq!(b.snapshot().units[0].position, p(2.5, 2.5));
    assert_eq!(b.snapshot().units[0].shots_fired, 1);
}

#[test]
fn engaging_soldier_fires_at_exposed_enemy_when_nearest_enemy_is_behind_shot_blocking_cover() {
    let mut map = ArenaMap::flat(16, 14);
    // 1.45 m parapet preserves eye-to-eye sight (1.6 m) while blocking all rifle shot rays (<= 1.4 m).
    map.obstacles.push(Obstacle {
        x: 5,
        y: 4,
        width: 1,
        height: 1,
        height_metres: 1.45,
    });
    let mut d = catalog().default_doctrine;
    d.engagement_distance = 12.0;
    d.fallback_hp = 0.0;
    d.grenades.policy = GrenadePolicy::Never;
    d.medical.policy = MedicalPolicy::Never;

    let shooter = UnitPlacement {
        id: 1,
        faction: 0,
        definition_id: "test-instant-infantry".into(),
        position: p(2.5, 4.5),
        doctrine: d.clone().into(),
        group: None,
        loadout: None,
        ..Default::default()
    };
    let covered = UnitPlacement {
        id: 2,
        faction: 1,
        definition_id: "test-instant-infantry".into(),
        position: p(7.5, 4.5),
        doctrine: d.clone().into(),
        group: None,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };
    let exposed = UnitPlacement {
        id: 3,
        faction: 1,
        definition_id: "test-instant-infantry".into(),
        position: p(2.5, 11.5),
        doctrine: d.into(),
        group: None,
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    };

    let mut battle = Battle::new(Scenario {
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(map, vec![shooter, covered, exposed])
    })
    .unwrap();

    run(&mut battle, 90);
    let snap = battle.snapshot();
    assert_eq!(snap.units[0].behavior, Behavior::Engaging);
    assert_eq!(
        snap.units[0].shots_fired, 2,
        "engaging soldier should fire 2 rifle shots in 90 ticks (stagger + 3.5 s cycle) at the exposed enemy"
    );
    assert_eq!(
        snap.units[1].hp.unwrap(),
        100.0,
        "nearer enemy behind shot-blocking cover must remain undamaged"
    );
    assert!(
        snap.units[2].hp.unwrap() < 100.0,
        "farther exposed enemy must receive fire and take damage"
    );
}
