//! 1914 catalog behaviour tests (ADR 0016 §3, ADR 0017): magazine and reload cycles, officer
//! blades and weapon switching, and reach from real weapon lengths. In-crate so tests can read
//! loaded rounds, cooldowns, and the drawn blade directly.

use crate::{battle::Battle, definitions::STEP, melee, types::*, unit::Unit};

#[path = "ww1_h1_tests.rs"]
mod h1;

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
        ..Default::default()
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
        loadout: loadout(&[("test-rifle", 1)]),
        ..place(
            id,
            1,
            "test-dummy",
            at,
            doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
        )
    }
}

fn battle(width: u32, units: Vec<UnitPlacement>) -> Battle {
    let mut map = ArenaMap::flat(width, 20);
    map.patrol.clear();
    Battle::new(Scenario {
        seed: 3,
        ..crate::test_builders::scenario(map, units)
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
    sustained_fire_with(shooter, None, distance, seconds)
}

/// `sustained_fire` by a `shooter` carrying `kit` instead of his unit type's loadout.
fn sustained_fire_with(
    shooter: &str,
    kit: Option<UnitLoadout>,
    distance: f64,
    seconds: f64,
) -> (u32, Vec<(u32, u32, u32)>) {
    let mut b = battle(
        200,
        vec![
            UnitPlacement {
                loadout: kit,
                ..place(
                    1,
                    0,
                    shooter,
                    pt(10.5, 10.5),
                    doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
                )
            },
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
    // 120 s of fire after about 1 s to identify the man at 100 m (`recognition.rs`) and a sample.
    let (g98_shots, g98_reloads) = sustained_fire("de-infantry-1914", 100.0, 122.0);
    let (lebel_shots, lebel_reloads) = sustained_fire("fr-infantry-1914", 100.0, 122.0);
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
    // Each aimed shot at 100 m takes the cycle, a 0.4 s follow-up line-up, and about 2 s of aim
    // (ADR 0026 §1–3).
    assert_ne!(g98_shots, lebel_shots);
    assert!(
        g98_shots >= 12 && lebel_shots >= 11,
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
    // The C96 is private-purchase optional kit since ADR 0028, no longer the default sidearm.
    let kit = loadout(&[("c96", 1), ("763-mauser", 40), ("degen-1889", 1)]);
    let (_, reloads) = sustained_fire_with("de-officer-1914", kit, 30.0, 30.0);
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
    // 1914 first decisions are staggered over the first 20 ticks by unit ID (option F).
    while unit(&b, 1).combat.behavior != Behavior::Charging && b.tick() < 20 {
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

#[test]
fn officer_with_drawn_blade_does_not_reload_and_draw_clears_revolver_reload() {
    // Part 1: charging officer with drawn sabre and empty revolver does not reload pistol.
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
    // Wait until the staggered first decision triggers the charge and sabre draw.
    while unit(&b, 1).combat.blade.is_none() && b.tick() < 25 {
        b.step();
    }
    assert!(
        unit(&b, 1).combat.blade.is_some(),
        "officer should draw sabre when charging"
    );
    b.units_mut_for_test()[0].combat.weapons[0].loaded = 0;
    for _ in 0..(8.0 / STEP) as usize {
        b.step();
        let u = unit(&b, 1);
        if u.combat.blade.is_some() {
            assert_eq!(
                loaded(u),
                0,
                "officer must not reload holstered pistol while sabre is drawn"
            );
            assert!(!u.combat.weapons[0].reload_in_progress);
        }
        if b.is_finished() {
            break;
        }
    }

    // Part 2: drawing the sabre while revolver cylinder is open clears `reload_in_progress`.
    let mut b2 = battle(
        64,
        vec![
            place(
                1,
                0,
                "fr-officer-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::OnCharge, 30.0, Mission::Patrol),
            ),
            dummy(2, pt(11.7, 10.5)),
        ],
    );
    b2.units_mut_for_test()[0].combat.weapons[0].loaded = 0;
    b2.units_mut_for_test()[0].combat.weapons[0].reload_in_progress = true;
    b2.step();
    let u = unit(&b2, 1);
    assert!(
        u.combat.blade.is_some(),
        "officer draws sabre in melee reach"
    );
    assert!(
        !u.combat.weapons[0].reload_in_progress,
        "drawing blade must clear revolver reload_in_progress"
    );
}

#[test]
fn broken_rifleman_does_not_reload_empty_magazine() {
    let mut map = ArenaMap::flat(32, 20);
    map.patrol.clear();
    // Box in a friend and an enemy far away so the broken soldier routes without ending the battle.
    for (bx, by) in [(2u32, 17u32), (29u32, 2u32)] {
        map.obstacles.push(Obstacle {
            x: bx - 1,
            y: by - 1,
            width: 3,
            height: 1,
            height_metres: 2.4,
        });
        map.obstacles.push(Obstacle {
            x: bx - 1,
            y: by + 1,
            width: 3,
            height: 1,
            height_metres: 2.4,
        });
        map.obstacles.push(Obstacle {
            x: bx - 1,
            y: by,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
        map.obstacles.push(Obstacle {
            x: bx + 1,
            y: by,
            width: 1,
            height: 1,
            height_metres: 2.4,
        });
    }
    let mut b = Battle::new(Scenario {
        seed: 5,
        ..crate::test_builders::scenario(
            map,
            vec![
                place(
                    1,
                    0,
                    "fr-infantry-1914",
                    pt(16.5, 8.5),
                    doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
                ),
                place(
                    2,
                    0,
                    "infantry",
                    pt(2.5, 17.5),
                    doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
                ),
                dummy(3, pt(29.5, 2.5)),
            ],
        )
    })
    .unwrap();
    {
        let u = &mut b.units_mut_for_test()[0];
        u.morale.as_mut().unwrap().morale = 5.0;
    }
    // Wait past any 1914 hesitation delay until the soldier actually breaks.
    while !unit(&b, 1).is_broken() && b.tick() < 100 {
        b.step();
    }
    assert!(unit(&b, 1).is_broken(), "rifleman should break");
    b.units_mut_for_test()[0].combat.weapons[0].loaded = 0;
    for _ in 0..60 {
        b.step();
    }
    let u = unit(&b, 1);
    assert!(u.is_broken());
    assert_eq!(loaded(u), 0, "routing soldier must not stop to reload");
}

#[test]
fn officer_with_sheathed_blade_fires_pistol_instead_of_bogus_free_strike() {
    let mut withdrawing = dummy(2, pt(11.7, 10.5));
    withdrawing.doctrine.fallback_hp = Some(100.0);
    withdrawing.doctrine.mission = Some(Mission::Patrol);
    let mut b = battle(
        64,
        vec![
            place(
                1,
                0,
                "fr-officer-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
            ),
            withdrawing,
        ],
    );
    let mut melee_strikes = 0;
    for _ in 0..40 {
        let before = b.tick();
        b.step();
        melee_strikes += b
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee && e.shooter_id == 1)
            .count();
        if b.is_finished() {
            break;
        }
    }
    assert_eq!(
        melee_strikes, 0,
        "officer with sheathed blade must not emit melee free strikes"
    );
    assert!(
        unit(&b, 1).combat.shots > 0,
        "officer with sheathed blade must be free to fire his revolver"
    );
}

#[test]
fn weapon_status_snapshot_tracks_magazine_reload_blade_fog_and_accurate_uses() {
    let mut b = battle(
        200,
        vec![
            place(
                1,
                0,
                "fr-infantry-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
            ),
            // Within legacy dummy's 14 m spotting range so fog privacy on visible enemies is tested.
            dummy(2, pt(18.5, 10.5)),
        ],
    );
    // Tick 0: battle-start magazine fill must not inflate `uses`; bayonet and magazine show up.
    let snap0 = b.snapshot();
    let u0 = snap0.units.iter().find(|u| u.id == 1).unwrap();
    let inv0 = u0.inventory.as_ref().expect("all-seeing inventory");
    assert!(
        inv0.uses.is_empty(),
        "battle-start magazine fill must not be counted as fired uses: {:?}",
        inv0.uses
    );
    let w0 = u0.weapon.as_ref().expect("weapon status present");
    assert_eq!(w0.ready_item_id.as_deref(), Some("lebel-1886"));
    assert!(!w0.blade_drawn);
    assert_eq!(
        (w0.magazine_loaded, w0.magazine_capacity),
        (Some(8), Some(8))
    );
    assert!(!w0.reloading);
    assert_eq!(w0.fixed_bayonet.as_deref(), Some("lebel-bayonet"));
    assert!(!w0.switching);

    // Step until the rifleman fires at least one round: loaded drops and `uses` tracks shots fired.
    while unit(&b, 1).combat.shots == 0 && b.tick() < 200 {
        b.step();
    }
    let fired = unit(&b, 1).combat.shots;
    assert!(fired > 0);
    let snap_fired = b.snapshot();
    let uf = snap_fired.units.iter().find(|u| u.id == 1).unwrap();
    let wf = uf.weapon.as_ref().unwrap();
    assert_eq!(wf.magazine_loaded, Some(8 - fired));
    let ammo_uses = uf
        .inventory
        .as_ref()
        .expect("all-seeing inventory")
        .uses
        .iter()
        .find(|e| e.item_id == "8mm-lebel")
        .map_or(0, |e| e.count);
    assert_eq!(ammo_uses, fired, "uses must match actual shots fired");

    // Empty the magazine and step once so a timed reload begins and sets `reloading = true`.
    b.units_mut_for_test()[0].combat.weapons[0].loaded = 0;
    b.units_mut_for_test()[0].combat.action_cooldown = 0;
    b.units_mut_for_test()[0].combat.weapons[0].cooldown = 0;
    b.step();
    let wr = b.snapshot().units[0].weapon.clone().unwrap();
    assert!(
        wr.reloading,
        "active timed reload must surface reloading=true"
    );

    // Under enemy fog of war, private weapon/magazine status is hidden (`None`).
    let enemy_view = b.snapshot_for_viewer(&Viewer::Faction { faction_id: 1 });
    assert_eq!(
        enemy_view.units.iter().find(|u| u.id == 1).unwrap().weapon,
        None
    );
    let inspected = b
        .unit_inspection_for_viewer(&Viewer::Faction { faction_id: 1 }, 1)
        .expect("unit 1 is visible to enemy");
    assert_eq!(inspected.weapon, None);
    assert_eq!(inspected.vitals, None);

    // Charging officer shows drawn blade and switching state.
    let mut b_off = battle(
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
    while unit(&b_off, 1).combat.blade.is_none() && b_off.tick() < 25 {
        b_off.step();
    }
    let w_draw = b_off.snapshot().units[0].weapon.clone().unwrap();
    assert!(w_draw.blade_drawn);
    assert!(w_draw.switching);
    assert_eq!(w_draw.ready_item_id.as_deref(), Some("sabre-1882"));
    assert_eq!(w_draw.magazine_capacity, Some(6));
    for _ in 0..25 {
        b_off.step();
    }
    let w_ready = b_off.snapshot().units[0].weapon.clone().unwrap();
    assert!(w_ready.blade_drawn);
    assert!(!w_ready.switching);
    assert!(!w_ready.sheathing);

    // Quiet officer sheathing blade reports `sheathing = true` and `switching = true` on the
    // starting and intermediate ticks instead of falsely reporting the pistol as ready (L2).
    let mut b_sh = battle(
        64,
        vec![
            place(
                1,
                0,
                "fr-officer-1914",
                pt(10.5, 10.5),
                doctrine(BayonetPolicy::OnCharge, 30.0, Mission::Hold),
            ),
            dummy(2, pt(60.5, 1.5)),
        ],
    );
    let blade = crate::melee::carried_blade(unit(&b_sh, 1)).unwrap();
    b_sh.units_mut_for_test()[0].combat.blade = Some((blade.item, 0));
    let mut saw_sheathing_start = false;
    let mut saw_sheathing_mid = false;
    let mut sheathe_start_tick = 0u32;
    for _ in 0..200 {
        b_sh.step();
        let w = b_sh.snapshot().units[0].weapon.clone().unwrap();
        if !saw_sheathing_start && w.sheathing {
            saw_sheathing_start = true;
            sheathe_start_tick = b_sh.tick();
            assert!(w.switching);
            assert!(!w.blade_drawn);
            assert_eq!(w.ready_item_id.as_deref(), Some("sabre-1882"));
        } else if saw_sheathing_start && b_sh.tick() == sheathe_start_tick + 10 {
            assert!(w.sheathing, "mid-sheathe must still report sheathing");
            assert!(w.switching);
            assert_eq!(w.ready_item_id.as_deref(), Some("sabre-1882"));
            saw_sheathing_mid = true;
        } else if saw_sheathing_mid && !w.sheathing {
            assert!(!w.switching);
            assert!(!w.blade_drawn);
            assert_eq!(w.ready_item_id.as_deref(), Some("m1892-revolver"));
            break;
        }
    }
    assert!(
        saw_sheathing_start,
        "officer must begin sheathing after quiet spell"
    );
    assert!(
        saw_sheathing_mid,
        "intermediate sheathing tick must stay in sheathing state"
    );
}
