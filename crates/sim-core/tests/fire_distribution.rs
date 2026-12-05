//! `maxShootersPerTarget` (schema v5, Sprint D Phase 17): with a limit, a firing line spreads
//! its fire once enough friends are engaging a target; with `0` (the default) every soldier
//! keeps firing at the nearest valid target, exactly as before.

use sim_core::*;

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn doctrine(max_shooters: u32) -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(120.0),
        fallback_hp: Some(0.0),
        grenades: Some(GrenadeDoctrine {
            policy: GrenadePolicy::Never,
            ..Default::default()
        }),
        medical: Some(MedicalDoctrine {
            policy: MedicalPolicy::Never,
            ..Default::default()
        }),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        mission: Some(Mission::Hold),
        max_shooters_per_target: Some(max_shooters),
        ..Default::default()
    }
}

fn place(id: u32, faction: u32, at: Point, d: DoctrineOverrides, armed: bool) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: "infantry".into(),
        position: at,
        doctrine: d,
        group: None,
        loadout: (!armed).then(|| UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    }
}

/// Hits on the near (10) and far (11) unarmed targets from four riflemen over the opening volley.
fn hits(max_shooters: u32, seed: u32) -> (usize, usize) {
    let mut map = ArenaMap::flat(90, 20);
    map.patrol.clear();
    let mut units: Vec<UnitPlacement> = (1..=4)
        .map(|id| {
            place(
                id,
                0,
                pt(4.5, 5.5 + id as f64),
                doctrine(max_shooters),
                true,
            )
        })
        .collect();
    // Place targets at 65 m / 68 m so realistic rifle accuracy does not wipe out target 10 before the volley finishes.
    units.push(place(10, 1, pt(69.5, 7.5), doctrine(0), false));
    units.push(place(11, 1, pt(72.5, 13.5), doctrine(0), false));
    let mut battle = Battle::new(Scenario {
        map,
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    })
    .unwrap();
    let mut counts = (0, 0);
    // 25 ticks covers the staggered opening shot from every shooter without killing target 10 first.
    for _ in 0..25 {
        let before = battle.tick();
        battle.step();
        for e in battle.impacts_since(before) {
            match e.hit_unit_id {
                Some(10) => counts.0 += 1,
                Some(11) => counts.1 += 1,
                _ => {}
            }
        }
        if battle.result().is_some() {
            break;
        }
    }
    counts
}

#[test]
fn a_shooter_limit_spreads_fire_across_targets() {
    let (mut near_open, mut far_open, mut far_limited) = (0, 0, 0);
    for seed in 1..=10 {
        let (n, f) = hits(0, seed);
        near_open += n;
        far_open += f;
        far_limited += hits(1, seed).1;
    }
    assert!(near_open > 0, "the near target is engaged");
    assert!(
        far_limited > far_open,
        "a limit of one spreads fire to the far target: {far_open} hits without, {far_limited} with"
    );
}

#[test]
fn shooter_limit_must_be_within_its_rule() {
    let mut s = Scenario {
        map: ArenaMap::flat(20, 14),
        seed: 1,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units: vec![
            place(1, 0, pt(4.5, 5.5), doctrine(17), true),
            place(2, 1, pt(12.5, 6.5), doctrine(0), true),
        ],
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    };
    assert!(
        !validate_scenario(&s, true).valid,
        "17 exceeds the 0–16 rule"
    );
    s.units[0].doctrine.max_shooters_per_target = Some(16);
    assert!(validate_scenario(&s, true).valid);
}
