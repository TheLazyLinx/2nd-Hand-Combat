//! The opt-in shot log (`shot_log`) records every landed round and changes nothing: the same
//! seed plays out identically with recording on or off, and each record agrees with the public
//! impact event for the same round.

use crate::{types::*, Battle, ShotAim};

/// Three French and three German riflemen holding 150 m apart on open ground.
fn exchange(seed: u32) -> Battle {
    let hold = DoctrineOverrides {
        mission: Some(Mission::Hold),
        engagement_distance: Some(250.0),
        ..Default::default()
    };
    let units = (0..6u32)
        .map(|k| {
            let (faction, x, def) = if k < 3 {
                (0, 20.5, "fr-infantry-1914")
            } else {
                (1, 170.5, "de-infantry-1914")
            };
            UnitPlacement {
                id: k + 1,
                faction,
                definition_id: def.into(),
                position: Point {
                    x,
                    y: 15.5 + 4.0 * f64::from(k % 3),
                },
                doctrine: hold.clone(),
                ..Default::default()
            }
        })
        .collect();
    Battle::new(Scenario {
        seed,
        ..crate::test_builders::scenario(ArenaMap::flat(200, 40), units)
    })
    .unwrap()
}

const TICKS: u32 = 1200;

#[test]
fn recording_shots_does_not_change_the_battle() {
    for seed in [1, 7] {
        let mut plain = exchange(seed);
        let mut logged = exchange(seed);
        logged.record_shots(true);
        let mut records = 0;
        for _ in 0..TICKS {
            let before = plain.tick();
            plain.step();
            logged.step();
            assert_eq!(
                plain.impacts_since(before),
                logged.impacts_since(before),
                "seed {seed} tick {before}"
            );
            records += logged.take_shot_records().len();
        }
        assert_eq!(plain.snapshot(), logged.snapshot(), "seed {seed}");
        assert!(records > 0, "seed {seed}: the riflemen exchanged fire");
    }
}

#[test]
fn each_record_matches_its_impact_and_names_the_intended_man() {
    let mut battle = exchange(3);
    battle.record_shots(true);
    let (mut direct, mut total) = (0, 0);
    for _ in 0..TICKS {
        let before = battle.tick();
        battle.step();
        let shots: Vec<ImpactEvent> = battle
            .impacts_since(before)
            .into_iter()
            .filter(|e| e.source == ImpactSource::Shot)
            .collect();
        let records = battle.take_shot_records();
        assert_eq!(records.len(), shots.len(), "tick {before}");
        for (r, e) in records.iter().zip(&shots) {
            assert_eq!(
                (
                    r.tick,
                    r.shooter_id,
                    r.impact,
                    r.hit_unit_id,
                    r.friendly_fire
                ),
                (
                    e.tick,
                    e.shooter_id,
                    e.impact,
                    e.hit_unit_id,
                    e.friendly_fire
                )
            );
            assert_eq!(Some(r.origin), e.origin);
            assert!(!r.mounted);
            total += 1;
            if r.aim == ShotAim::Direct {
                direct += 1;
                let target = r.intended_target_id.expect("direct fire names its target");
                let shooter_side = u32::from(r.shooter_id > 3);
                assert_ne!(u32::from(target > 3), shooter_side, "aimed at an enemy");
            } else {
                assert_eq!(r.intended_target_id, None);
            }
        }
    }
    assert!(direct > 0 && total >= direct);
    // Recording off leaves nothing to take.
    battle.record_shots(false);
    battle.step();
    assert!(battle.take_shot_records().is_empty());
}
