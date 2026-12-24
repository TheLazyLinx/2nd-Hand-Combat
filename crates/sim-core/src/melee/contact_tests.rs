//! A man in close combat uses the round he has loaded and the bayonet he has fixed (ADR 0015 §4):
//! he shoots an enemy who outreaches him, or steps in to strike if he has no round, and thrusts instead of finishing his bolt.

use crate::{battle::Battle, types::*};

/// A Frenchman with a fixed bayonet and no rounds, facing a German with a loaded rifle `gap`
/// metres away. Neither charges nor falls back.
fn duel(gap: f64, german: BayonetPolicy, seed: u32) -> Battle {
    duel_on(ArenaMap::flat(32, 20), gap, german, seed)
}

fn duel_on(map: ArenaMap, gap: f64, german: BayonetPolicy, seed: u32) -> Battle {
    let armed = [("gewehr-98", 1), ("sg-98-bayonet", 1), ("792-mauser", 60)];
    let man = |id, faction, unit: &str, x, bayonet, items: &[(&str, u32)]| UnitPlacement {
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            bayonet: Some(bayonet),
            fallback_hp: Some(0.0),
            charge_distance: Some(0.0),
            ..Default::default()
        },
        loadout: Some(UnitLoadout::Inline {
            entries: items
                .iter()
                .map(|&(id, quantity)| LoadoutEntry {
                    item_id: id.into(),
                    quantity,
                })
                .collect(),
        }),
        ..crate::test_builders::soldier(id, faction, unit, Point { x, y: 10.5 })
    };
    let french = [("lebel-1886", 1), ("lebel-bayonet", 1)];
    Battle::new(Scenario {
        seed,
        ..crate::test_builders::scenario(
            map,
            vec![
                man(
                    1,
                    0,
                    "fr-infantry-1914",
                    10.0,
                    BayonetPolicy::Fixed,
                    &french,
                ),
                man(2, 1, "de-infantry-1914", 10.0 + gap, german, &armed),
            ],
        )
    })
    .unwrap()
}

#[test]
fn a_loaded_man_shoots_an_enemy_whose_bayonet_outreaches_him() {
    // At 2 m the fixed bayonet reaches the German, whose own is still in its scabbard.
    let mut b = duel(2.0, BayonetPolicy::OnCharge, 1);
    b.step();
    let german = &b.units_for_test()[1];
    assert!(german.melee.contact && german.melee.opponent.is_none());
    assert_eq!(german.melee.outreached_by, Some(1));
    assert_eq!(german.combat.shots, 1, "he fires at once");
}

#[test]
fn a_man_with_a_fixed_bayonet_thrusts_while_his_rifle_is_uncocked() {
    let mut thrusts = 0;
    for seed in 1..=8 {
        let mut b = duel(1.6, BayonetPolicy::Fixed, seed);
        // Kept unhurt, so that each fight lasts through the bolt cycle after the first shot.
        for _ in 0..50 {
            b.bench_keep_unhurt(1, true);
            b.bench_keep_unhurt(2, true);
            let before = b.tick();
            b.step();
            thrusts += b
                .impacts_since(before)
                .iter()
                .filter(|e| e.source == ImpactSource::Melee && e.shooter_id == 2)
                .count();
        }
        assert_eq!(b.units_for_test()[1].combat.shots, 1, "2.7 s bolt cycle");
    }
    assert!(thrusts >= 8, "only {thrusts} thrusts in 8 fights");
}

/// A German with an empty magazine 2.3 m from an enemy who outreaches him, both kept unhurt: his
/// strikes in 2 s, and how far he has moved.
fn unloaded_german(map: ArenaMap) -> (usize, f64) {
    let mut b = duel_on(map, 2.3, BayonetPolicy::OnCharge, 1);
    b.units_mut_for_test()[1].combat.weapons[0].loaded = 0;
    let start = b.units_for_test()[1].nav.position;
    b.step();
    assert_eq!(b.units_for_test()[1].melee.outreached_by, Some(1));
    let mut strikes = 0;
    for _ in 0..40 {
        b.bench_keep_unhurt(1, true);
        b.bench_keep_unhurt(2, true);
        let before = b.tick();
        b.step();
        strikes += b
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee && e.shooter_id == 2)
            .count();
    }
    let german = &b.units_for_test()[1];
    assert_eq!(
        german.combat.shots, 0,
        "nobody reloads in reach of a bayonet"
    );
    (strikes, german.nav.position.distance(start))
}

#[test]
fn an_unloaded_man_steps_in_to_strike_an_enemy_who_outreaches_him() {
    let (strikes, moved) = unloaded_german(ArenaMap::flat(32, 20));
    assert!(strikes > 0, "he strikes once he is close enough");
    assert!(
        moved > 0.0 && moved < 1.5,
        "a step, not a run: {moved:.2} m"
    );
}

#[test]
fn he_does_not_step_through_a_wall() {
    let mut map = ArenaMap::flat(32, 20);
    map.obstacles.push(Obstacle {
        x: 11,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 0.9,
    });
    let (_, moved) = unloaded_german(map);
    assert_eq!(moved, 0.0);
}
