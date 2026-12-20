//! The fire collector's books balance on a small exchange: every round lands in one weapon row
//! and one range band, enemy hits agree between the two tables, each soldier fired on is
//! sighted, already sighted, or never sighted, and the same seed gives the same tallies.

use crate::fire1914::{band, run_fire, FireStats, RANGE_BANDS};
use crate::report1914_variants::Variant;
use sim_core::*;

/// Three French and three German riflemen holding 150 m apart on open ground for a minute.
fn exchange() -> Scenario {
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
                doctrine: DoctrineOverrides {
                    mission: Some(Mission::Hold),
                    engagement_distance: Some(250.0),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .collect();
    Scenario {
        map: ArenaMap::flat(200, 40),
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(60.0),
    }
}

const AS_IS: Variant = Variant {
    name: "as is",
    apply: |_| {},
};

fn summary(s: &FireStats) -> Vec<u32> {
    let mut v: Vec<u32> = s
        .by_fire
        .values()
        .flat_map(|t| [t.shots, t.intended_hits, t.other_enemy_hits, t.casualties])
        .collect();
    v.extend(s.by_range.values().flat_map(|b| [b.shots, b.enemy_hits]));
    v.extend(s.ident.values().flat_map(|i| [i.pairs, i.never_identified]));
    v
}

#[test]
fn the_fire_books_balance_and_repeat() {
    let stats = run_fire(exchange(), 2, &AS_IS);
    let shots: u32 = stats.by_fire.values().map(|t| t.shots).sum();
    assert!(shots > 0, "the riflemen exchanged fire");
    assert_eq!(shots, stats.by_range.values().map(|b| b.shots).sum::<u32>());
    for side in [0, 1] {
        let fire: u32 = stats
            .by_fire
            .iter()
            .filter(|((s, ..), _)| *s == side)
            .map(|(_, t)| t.intended_hits + t.other_enemy_hits)
            .sum();
        let range: u32 = stats
            .by_range
            .iter()
            .filter(|((s, ..), _)| *s == side)
            .map(|(_, b)| b.enemy_hits)
            .sum();
        assert_eq!(fire, range, "side {side}");
    }
    // Every round here is aimed from about 150 m.
    assert!(stats
        .by_range
        .keys()
        .all(|&(_, mounted, b)| !mounted && b == 3));
    let casualties: u32 = stats.by_fire.values().map(|t| t.casualties).sum();
    assert!(casualties <= 6);
    for id in stats.ident.values() {
        assert_eq!(
            id.pairs,
            id.already_identified + id.delays.len() as u32 + id.never_identified
        );
    }
    assert!(stats
        .eyes
        .values()
        .all(|&(seen, polls)| seen <= polls && polls > 0));
    assert_eq!(summary(&stats), summary(&run_fire(exchange(), 2, &AS_IS)));
}

#[test]
fn group_outcomes_reconcile_with_the_battle_result() {
    let stats = run_fire(exchange(), 2, &AS_IS);
    for f in &stats.factions {
        let g = &stats.groups[&(f.faction, None)];
        assert_eq!(
            (g.kia, g.wia, g.fled, g.surrendered),
            (f.kia, f.wia, f.fled, f.surrendered)
        );
        assert_eq!(g.effective + g.broken, f.survivors);
        assert_eq!(g.before_last_down.is_empty(), f.kia + f.wia == 0);
    }
}

#[test]
fn range_bands_are_half_open() {
    assert_eq!(band(0.0), 0);
    assert_eq!(band(49.9), 0);
    assert_eq!(band(50.0), 1);
    assert_eq!(band(199.9), 3);
    assert_eq!(band(200.0), 4);
    assert_eq!(band(1_000.0), RANGE_BANDS.len());
}
