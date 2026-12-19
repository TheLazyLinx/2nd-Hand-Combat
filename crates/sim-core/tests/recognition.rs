//! Three-state spotting through the public API (BAL-1 step 2): a far man the observer has
//! detected but not identified reaches neither the viewer nor the observer's contact memory,
//! while a near man is identified at once.

mod common;

use common::builders::passive_unit as unit;
use sim_core::*;

fn holding(id: u32, faction: u32, def: &str, x: f64) -> UnitPlacement {
    let mut u = UnitPlacement {
        definition_id: def.into(),
        ..unit(id, faction, x, 10.5, None)
    };
    u.doctrine.mission = Some(Mission::Hold);
    u
}

/// Ticks until faction 0's view first shows the German at `x`, checking each tick before then
/// that the French observer's contact memory holds nothing of him.
fn ticks_until_seen(x: f64) -> u32 {
    let mut battle = Battle::new(Scenario {
        seed: 3,
        ..common::builders::scenario(
            ArenaMap::flat(260, 30),
            vec![
                holding(1, 0, "fr-infantry-1914", 10.5),
                holding(2, 1, "de-infantry-1914", x),
            ],
        )
    })
    .unwrap();
    let viewer = Viewer::Faction { faction_id: 0 };
    for _ in 0..400 {
        battle.step();
        if battle
            .snapshot_for_viewer(&viewer)
            .units
            .iter()
            .any(|u| u.id == 2)
        {
            return battle.tick();
        }
        let contacts = battle.unit_contacts(1).unwrap();
        assert!(
            contacts.iter().all(|c| c.enemy_id != 2),
            "contact memory knew him unseen at tick {}",
            battle.tick()
        );
    }
    panic!("never identified the man at x {x}");
}

#[test]
fn a_far_man_reaches_the_viewer_and_memory_only_once_identified() {
    // A man standing in the open at 200 m takes about 2 s (40 ticks) to identify.
    let far = ticks_until_seen(210.5);
    assert!(
        (40..=60).contains(&far),
        "identified at tick {far}, expected about 2 s plus a half-second sample"
    );
    assert_eq!(
        ticks_until_seen(40.5),
        1,
        "a man at 30 m is identified at once"
    );
}

#[test]
fn a_far_man_is_remembered_where_the_observer_judges_him() {
    // Over several seeds the observer at x 10.5 remembers the man 200 m off on his line of sight,
    // at his judged range: within the ±25% bound, and not always exactly right.
    let mut misjudged = false;
    for seed in 1..=8 {
        let mut battle = Battle::new(Scenario {
            seed,
            ..common::builders::scenario(
                ArenaMap::flat(300, 30),
                vec![
                    holding(1, 0, "fr-infantry-1914", 10.5),
                    holding(2, 1, "de-infantry-1914", 210.5),
                ],
            )
        })
        .unwrap();
        for _ in 0..80 {
            battle.step();
        }
        let contacts = battle.unit_contacts(1).unwrap();
        let c = contacts
            .iter()
            .find(|c| c.enemy_id == 2)
            .expect("identified");
        assert!((c.position.y - 10.5).abs() < 1e-9, "on his line of sight");
        let judged = c.position.x - 10.5;
        assert!((150.0..=250.0).contains(&judged), "judged {judged} m");
        misjudged |= (judged - 200.0).abs() > 1.0;
    }
    assert!(misjudged, "some observers misjudge the range");
}

/// Each section member's remembered range to the enemy (`None` if he has no contact).
fn judged_ranges(battle: &Battle, members: &[u32], enemy: u32) -> Vec<Option<f64>> {
    let snap = battle.snapshot();
    members
        .iter()
        .map(|&id| {
            let me = snap.units.iter().find(|u| u.id == id).unwrap().position;
            battle
                .unit_contacts(id)
                .unwrap()
                .iter()
                .find(|c| c.enemy_id == enemy)
                .map(|c| (c.position.x - me.x).hypot(c.position.y - me.y))
        })
        .collect()
}

#[test]
fn a_section_fires_on_its_leaders_called_range_and_misses_do_not_change_it() {
    const ENEMY: u32 = 20;
    let members = [1, 2, 3, 4];
    let mut shared_wrong = false;
    for seed in 1..=4 {
        let mut units: Vec<UnitPlacement> = members
            .iter()
            .map(|&id| UnitPlacement {
                group: Some(1),
                ..holding(id, 0, "fr-infantry-1914", 10.5)
            })
            .collect();
        for (k, u) in units.iter_mut().enumerate() {
            u.position.y = 8.5 + 2.0 * k as f64;
        }
        units.push(UnitPlacement {
            loadout: Some(UnitLoadout::Inline { entries: vec![] }),
            ..holding(ENEMY, 1, "de-infantry-1914", 210.5)
        });
        let mut battle = Battle::new(Scenario {
            seed,
            groups: vec![GroupDefinition {
                id: 1,
                name: "Escouade".into(),
                faction: 0,
                parent: None,
                leader: Some(1),
                doctrine: DoctrineOverrides::default(),
                standing_plan: None,
            }],
            ..common::builders::scenario(ArenaMap::flat(300, 30), units)
        })
        .unwrap();
        let step = |battle: &mut Battle, ticks: u32| {
            for _ in 0..ticks {
                battle.bench_keep_unhurt(ENEMY, true);
                battle.step();
            }
        };
        step(&mut battle, 100);
        let called = judged_ranges(&battle, &members, ENEMY);
        let leader = called[0].expect("the leader has identified him");
        assert!(
            (150.0..=250.0).contains(&leader),
            "seed {seed}: called {leader} m"
        );
        shared_wrong |= (leader - 200.0).abs() > 5.0;
        for (id, r) in members.iter().zip(&called) {
            let r = r.unwrap_or_else(|| panic!("seed {seed}: member {id} has identified him"));
            assert!(
                (r - leader).abs() < 1e-6,
                "seed {seed}: member {id} judges {r}, called {leader}"
            );
        }
        // Fifteen seconds of fire, most of it misses he cannot see: the called range stands.
        let shots_before: u32 = battle.snapshot().units.iter().map(|u| u.shots_fired).sum();
        step(&mut battle, 300);
        let shots: u32 = battle.snapshot().units.iter().map(|u| u.shots_fired).sum();
        assert!(shots > shots_before + 4, "seed {seed}: the section fired");
        assert_eq!(
            judged_ranges(&battle, &members, ENEMY),
            called,
            "seed {seed}"
        );
    }
    assert!(
        shared_wrong,
        "on some seed the whole section shares a wrong range"
    );
}
