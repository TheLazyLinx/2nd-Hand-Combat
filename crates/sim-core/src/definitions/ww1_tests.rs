//! 1914 catalog behaviour tests (ADR 0016 §3, ADR 0017): magazine and reload cycles, officer
//! blades and weapon switching, and reach from real weapon lengths. In-crate so tests can read
//! loaded rounds, cooldowns, and the drawn blade directly.

use crate::{
    battle::Battle,
    definitions::{default_factions, STEP},
    melee,
    types::*,
    unit::Unit,
};

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn doctrine(bayonet: BayonetPolicy, charge_distance: f64, mission: Mission) -> DoctrineOverrides {
    DoctrineOverrides {
        engagement_distance: Some(8.0),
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
        mission: Some(mission),
        charge_distance: Some(charge_distance),
        bayonet: Some(bayonet),
        ..DoctrineOverrides::default()
    }
}

fn place(id: u32, faction: u32, def: &str, at: Point, d: DoctrineOverrides) -> UnitPlacement {
    UnitPlacement {
        id,
        faction,
        definition_id: def.into(),
        position: at,
        doctrine: d,
        group: None,
        loadout: None,
    }
}

fn loadout(entries: &[(&str, u32)]) -> Option<UnitLoadout> {
    Some(UnitLoadout::Inline {
        entries: entries
            .iter()
            .map(|&(item, quantity)| LoadoutEntry {
                item_id: item.into(),
                quantity,
            })
            .collect(),
    })
}

/// A legacy, morale-free, unarmed target that holds its ground.
fn dummy(id: u32, at: Point) -> UnitPlacement {
    UnitPlacement {
        loadout: loadout(&[("rifle", 1)]),
        ..place(
            id,
            1,
            "infantry",
            at,
            doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
        )
    }
}

fn battle(width: u32, units: Vec<UnitPlacement>) -> Battle {
    let mut map = ArenaMap::flat(width, 20);
    map.patrol.clear();
    Battle::new(Scenario {
        map,
        seed: 3,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        time_limit: None,
    })
    .unwrap()
}

fn unit(b: &Battle, id: u32) -> &Unit {
    b.units_for_test()
        .iter()
        .find(|u| u.placement.id == id)
        .unwrap()
}

fn loaded(u: &Unit) -> u32 {
    u.combat.weapons[0].loaded
}

/// Steps while keeping the dummy alive; returns (shots, reload starts as (tick, rounds added,
/// action cooldown set)).
fn sustained_fire(shooter: &str, distance: f64, seconds: f64) -> (u32, Vec<(u32, u32, u32)>) {
    let mut b = battle(
        200,
        vec![
            place(
                1,
                0,
                shooter,
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
            ),
            dummy(2, pt(10.5 + distance, 10.5)),
        ],
    );
    let mut reloads = Vec::new();
    let mut last = loaded(unit(&b, 1));
    for _ in 0..(seconds / STEP) as usize {
        b.step();
        let u = unit(&b, 1);
        let now = loaded(u);
        if now > last {
            reloads.push((b.tick(), now - last, u.combat.action_cooldown));
        }
        last = now;
        for t in b
            .units_mut_for_test()
            .iter_mut()
            .filter(|t| t.placement.id == 2)
        {
            t.vitals.hp = t.vitals.max_hp;
        }
    }
    (unit(&b, 1).combat.shots, reloads)
}

#[test]
fn gewehr_98_clip_reloads_after_five_and_lebel_loads_round_by_round() {
    let (g98_shots, g98_reloads) = sustained_fire("de-infantry-1914", 100.0, 60.0);
    let (lebel_shots, lebel_reloads) = sustained_fire("fr-infantry-1914", 100.0, 60.0);
    // Gewehr 98: whole 5-round chargers, 4.5 s each.
    assert!(!g98_reloads.is_empty());
    assert!(
        g98_reloads.iter().all(|&(_, n, cd)| n == 5 && cd == 90),
        "{g98_reloads:?}"
    );
    // Lebel: single rounds, 2 s each, only after the 8-round tube is empty.
    assert!(!lebel_reloads.is_empty());
    assert!(
        lebel_reloads.iter().all(|&(_, n, cd)| n == 1 && cd == 40),
        "{lebel_reloads:?}"
    );
    // The first reload comes only after the full magazine has been fired.
    let first_g98 = g98_reloads[0].0;
    let first_lebel = lebel_reloads[0].0;
    assert!(
        first_lebel > first_g98,
        "8-round Lebel empties later than 5-round G98"
    );
    // Sustained fire differs: the G98's charger keeps it firing faster once magazines run dry.
    assert_ne!(g98_shots, lebel_shots);
    assert!(
        g98_shots >= 14 && lebel_shots >= 12,
        "g98 {g98_shots}, lebel {lebel_shots}"
    );
}

#[test]
fn revolver_reload_opens_once_then_loads_all_six_before_firing() {
    let mut b = battle(
        200,
        vec![
            place(
                1,
                0,
                "fr-officer-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
            ),
            dummy(2, pt(25.5, 10.5)),
        ],
    );
    let mut sequence = Vec::new();
    let mut last = loaded(unit(&b, 1));
    let mut shots_during_reload = 0;
    for _ in 0..(30.0 / STEP) as usize {
        let shots_before = unit(&b, 1).combat.shots;
        b.step();
        let u = unit(&b, 1);
        let now = loaded(u);
        if u.combat.weapons[0].reload_in_progress && u.combat.shots > shots_before {
            shots_during_reload += 1;
        }
        if now > last {
            sequence.push((now - last, u.combat.action_cooldown));
        }
        last = now;
        for t in b
            .units_mut_for_test()
            .iter_mut()
            .filter(|t| t.placement.id == 2)
        {
            t.vitals.hp = t.vitals.max_hp;
        }
    }
    assert!(sequence.len() >= 6, "{sequence:?}");
    // Open + eject + first round (2.0 + 1.5 s), then five single rounds (1.5 s).
    assert_eq!(sequence[0], (1, 70));
    assert!(sequence[1..6].iter().all(|&s| s == (1, 30)), "{sequence:?}");
    assert_eq!(shots_during_reload, 0, "no firing with the cylinder open");
}

#[test]
fn c96_reloads_a_ten_round_charger() {
    let (_, reloads) = sustained_fire("de-officer-1914", 30.0, 30.0);
    assert!(!reloads.is_empty());
    assert!(
        reloads.iter().all(|&(_, n, cd)| n == 10 && cd == 120),
        "{reloads:?}"
    );
}

#[test]
fn officer_draws_the_sabre_for_a_charge_and_cuts_with_it() {
    let mut b = battle(
        64,
        vec![
            place(
                1,
                0,
                "fr-officer-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::OnCharge, 30.0, Mission::Patrol),
            ),
            dummy(2, pt(25.5, 10.5)),
        ],
    );
    // 1914 first decisions are staggered over the first 10 ticks by unit ID (option F).
    while unit(&b, 1).combat.behavior != Behavior::Charging && b.tick() < 10 {
        b.step();
    }
    let start = b.tick();
    assert_eq!(unit(&b, 1).combat.behavior, Behavior::Charging);
    let (_, ready) = unit(&b, 1).combat.blade.expect("drawing the sabre");
    assert_eq!(ready, start + 20, "draw takes 1.0 s");
    let mut cut = false;
    for _ in 0..(15.0 / STEP) as usize {
        let before = b.tick();
        b.step();
        let u = unit(&b, 1);
        if b.tick() < ready {
            assert_eq!(u.combat.shots, 0, "no firing while drawing");
            assert!(melee::drawn_blade(u, b.tick()).is_none());
        }
        cut |= b
            .impacts_since(before)
            .iter()
            .any(|e| e.source == ImpactSource::Melee && e.shooter_id == 1);
        if b.is_finished() {
            break;
        }
    }
    assert!(cut, "the officer reached the enemy and cut with the sabre");
    assert_eq!(
        unit(&b, 1).combat.shots,
        0,
        "a drawn sabre holsters the revolver"
    );
}

fn blade_after_quiet(policy: BayonetPolicy) -> Option<(crate::inventory::ItemId, u32)> {
    let mut b = battle(
        64,
        vec![
            place(
                1,
                0,
                "de-officer-1914",
                pt(10.5, 10.5),
                doctrine(policy, 30.0, Mission::Hold),
            ),
            // Far beyond sight and charge distance: a quiet spell.
            dummy(2, pt(60.5, 1.5)),
        ],
    );
    let blade = crate::melee::carried_blade(unit(&b, 1)).unwrap();
    b.units_mut_for_test()[0].combat.blade = Some((blade.item, 0));
    for _ in 0..(10.0 / STEP) as usize {
        b.step();
    }
    unit(&b, 1).combat.blade
}

#[test]
fn on_charge_sheathes_after_a_quiet_spell_but_fixed_never_does() {
    assert!(
        blade_after_quiet(BayonetPolicy::OnCharge).is_none(),
        "sheathed after 5 s quiet"
    );
    assert!(
        blade_after_quiet(BayonetPolicy::Fixed).is_some(),
        "fixed keeps the blade drawn"
    );
}

#[test]
fn fixed_blade_officer_never_fires_and_never_officer_never_draws() {
    let run = |policy: BayonetPolicy| {
        let mut b = battle(
            64,
            vec![
                place(
                    1,
                    0,
                    "de-officer-1914",
                    pt(10.5, 10.5),
                    doctrine(policy, 0.0, Mission::Hold),
                ),
                dummy(2, pt(25.5, 10.5)),
            ],
        );
        let mut ever_drawn = false;
        for _ in 0..(10.0 / STEP) as usize {
            b.step();
            ever_drawn |= unit(&b, 1).combat.blade.is_some();
            for t in b
                .units_mut_for_test()
                .iter_mut()
                .filter(|t| t.placement.id == 2)
            {
                t.vitals.hp = t.vitals.max_hp;
            }
        }
        (unit(&b, 1).combat.shots, ever_drawn)
    };
    let (fixed_shots, fixed_drawn) = run(BayonetPolicy::Fixed);
    assert!(
        fixed_drawn && fixed_shots == 0,
        "fixed: blade out, pistol holstered"
    );
    let (never_shots, never_drawn) = run(BayonetPolicy::Never);
    assert!(!never_drawn && never_shots > 0, "never: pistol only");
}

#[test]
fn derived_reach_follows_real_weapon_lengths() {
    let b = battle(
        64,
        vec![
            place(
                1,
                0,
                "fr-infantry-1914",
                pt(5.5, 5.5),
                doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
            ),
            place(
                2,
                1,
                "de-infantry-1914",
                pt(15.5, 5.5),
                doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
            ),
            place(
                3,
                0,
                "fr-officer-1914",
                pt(5.5, 15.5),
                doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
            ),
            place(
                4,
                1,
                "de-officer-1914",
                pt(15.5, 15.5),
                doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
            ),
        ],
    );
    let reach = |id| melee::reach(unit(&b, id), 0).unwrap();
    // ADR 0017 §8 table: Lebel + épée 1.97, G98 + long S98 1.92, sabre 1.80, Degen 1.77.
    for (id, expected) in [(1, 1.973), (2, 1.92), (3, 1.80), (4, 1.77)] {
        assert!(
            (reach(id) - expected).abs() < 1e-9,
            "unit {id}: {} vs {expected}",
            reach(id)
        );
    }
}

#[test]
fn rifleman_with_fixed_bayonet_takes_initiative_over_an_officers_sword() {
    let first_strike = |shooter: u32| {
        let mut b = battle(
            64,
            vec![
                UnitPlacement {
                    loadout: loadout(&[("lebel-1886", 1), ("lebel-bayonet", 1)]),
                    ..place(
                        1,
                        0,
                        "fr-infantry-1914",
                        pt(10.5, 10.5),
                        doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
                    )
                },
                UnitPlacement {
                    loadout: loadout(&[("c96", 1), ("degen-1889", 1)]),
                    ..place(
                        2,
                        1,
                        "de-officer-1914",
                        pt(11.7, 10.5),
                        doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
                    )
                },
            ],
        );
        for _ in 0..100 {
            b.step();
            let t = b.tick();
            if b.impacts_since(t - 1)
                .iter()
                .any(|e| e.source == ImpactSource::Melee && e.shooter_id == shooter)
            {
                return t;
            }
        }
        u32::MAX
    };
    assert!(
        first_strike(1) < first_strike(2),
        "the longer Lebel and bayonet strike first"
    );
}
