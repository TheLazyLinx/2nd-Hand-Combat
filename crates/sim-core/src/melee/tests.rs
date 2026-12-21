//! Native melee, bayonet, charge, and shock-check tests (ADR 0015) using the
//! `#[cfg(test)]` `test-rifleman` (test bayonet rifle + test bayonet). In-crate because test-only
//! specs are invisible to `tests/` integration crates.

use crate::{battle::Battle, definitions::STEP, melee, types::*, unit::Unit};

const RIFLEMAN: &str = "test-rifleman";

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

/// Loadout without ammunition so soldiers can only fight hand to hand.
fn cold_steel(bayonet: bool) -> UnitLoadout {
    let mut entries = vec![LoadoutEntry {
        item_id: "test-bayonet-rifle".into(),
        quantity: 1,
    }];
    if bayonet {
        entries.push(LoadoutEntry {
            item_id: "test-bayonet".into(),
            quantity: 1,
        });
    }
    UnitLoadout::Inline { entries }
}

fn unarmed_infantry() -> UnitLoadout {
    UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "test-rifle".into(),
            quantity: 1,
        }],
    }
}

struct Soldier {
    id: u32,
    faction: u32,
    def: &'static str,
    at: Point,
    doctrine: DoctrineOverrides,
    loadout: Option<UnitLoadout>,
    group: Option<u32>,
}

fn melee_soldier(id: u32, faction: u32, at: Point, bayonet: BayonetPolicy) -> Soldier {
    Soldier {
        id,
        faction,
        def: RIFLEMAN,
        at,
        doctrine: doctrine(bayonet, 0.0, Mission::Hold),
        loadout: Some(cold_steel(bayonet != BayonetPolicy::Never)),
        group: None,
    }
}

fn battle(width: u32, seed: u32, groups: Vec<GroupDefinition>, soldiers: Vec<Soldier>) -> Battle {
    Battle::new(Scenario {
        seed,
        groups,
        ..crate::test_builders::scenario(
            ArenaMap::flat(width, 20),
            soldiers
                .into_iter()
                .map(|s| UnitPlacement {
                    id: s.id,
                    faction: s.faction,
                    definition_id: s.def.into(),
                    position: s.at,
                    doctrine: s.doctrine,
                    group: s.group,
                    loadout: s.loadout,
                    ..Default::default()
                })
                .collect(),
        )
    })
    .unwrap()
}

fn unit(b: &Battle, id: u32) -> &Unit {
    b.units_for_test()
        .iter()
        .find(|u| u.placement.id == id)
        .unwrap()
}

/// Tick of the first melee impact by `shooter`, stepping at most `limit` ticks.
fn first_strike(b: &mut Battle, shooter: u32, limit: u32) -> Option<u32> {
    while b.tick() < limit && !b.is_finished() {
        b.step();
        let tick = b.tick();
        if b.impacts_since(tick - 1)
            .iter()
            .any(|e| e.source == ImpactSource::Melee && e.shooter_id == shooter)
        {
            return Some(tick);
        }
    }
    None
}

#[test]
fn longer_reach_strikes_first_in_a_new_pairing() {
    let duel = |a: BayonetPolicy, b: BayonetPolicy| {
        let mut first = battle(
            32,
            3,
            vec![],
            vec![
                melee_soldier(1, 0, pt(10.5, 10.5), a),
                melee_soldier(2, 1, pt(11.7, 10.5), b),
            ],
        );
        let mut second = battle(
            32,
            3,
            vec![],
            vec![
                melee_soldier(1, 0, pt(10.5, 10.5), a),
                melee_soldier(2, 1, pt(11.7, 10.5), b),
            ],
        );
        (
            first_strike(&mut first, 1, 100).unwrap(),
            first_strike(&mut second, 2, 100).unwrap(),
        )
    };
    // Bayonet (1.6 m) outreaches the butt stroke (0.9 m) whichever side holds it.
    let (a, b) = duel(BayonetPolicy::Fixed, BayonetPolicy::Never);
    assert!(a < b, "bayonet side 1 struck at {a}, butt side 2 at {b}");
    let (a, b) = duel(BayonetPolicy::Never, BayonetPolicy::Fixed);
    assert!(b < a, "bayonet side 2 struck at {b}, butt side 1 at {a}");
    // Equal reach: the lower unit ID has the initiative.
    let (a, b) = duel(BayonetPolicy::Fixed, BayonetPolicy::Fixed);
    assert!(a < b, "tie broken by ID: 1 at {a}, 2 at {b}");
}

fn out_of_fight(u: &Unit) -> bool {
    !u.can_act()
}

#[test]
fn outnumbered_defender_loses_more_often() {
    let mut defender_lost = 0;
    for seed in 1..=10 {
        let mut b = battle(
            32,
            seed,
            vec![],
            vec![
                melee_soldier(1, 0, pt(10.5, 10.5), BayonetPolicy::Fixed),
                melee_soldier(10, 1, pt(11.6, 10.5), BayonetPolicy::Fixed),
                melee_soldier(11, 1, pt(9.4, 10.5), BayonetPolicy::Fixed),
            ],
        );
        while b.tick() < (60.0 / STEP) as u32 && !b.is_finished() {
            b.step();
        }
        let attackers_out = out_of_fight(unit(&b, 10)) && out_of_fight(unit(&b, 11));
        if out_of_fight(unit(&b, 1)) && !attackers_out {
            defender_lost += 1;
        }
    }
    assert!(
        defender_lost >= 8,
        "lone defender lost in only {defender_lost}/10 seeds"
    );
}

#[test]
fn disengaging_gives_the_adjacent_enemy_a_free_strike() {
    let mut withdrawing = melee_soldier(2, 1, pt(11.7, 10.5), BayonetPolicy::Never);
    withdrawing.doctrine.fallback_hp = Some(100.0);
    withdrawing.doctrine.mission = Some(Mission::Patrol);
    let mut b = battle(
        32,
        5,
        vec![],
        vec![
            melee_soldier(1, 0, pt(10.5, 10.5), BayonetPolicy::Fixed),
            withdrawing,
        ],
    );
    // Block ordinary strikes for the whole test: only a free strike can land.
    b.units_mut_for_test()[0].melee.strike_cooldown = 10_000;
    let mut free_at = None;
    for _ in 0..80 {
        b.step();
        let tick = b.tick();
        if b.impacts_since(tick - 1)
            .iter()
            .any(|e| e.source == ImpactSource::Melee && e.shooter_id == 1)
        {
            free_at = Some(tick);
            break;
        }
    }
    let tick = free_at.expect("the withdrawing soldier draws a free strike");
    let gap = unit(&b, 1).nav.position.distance(unit(&b, 2).nav.position) - 0.5;
    let reach = melee::reach(unit(&b, 1), tick).expect("bayonet reach");
    assert!(
        gap > reach,
        "the strike came as it left reach (edge gap {gap:.2} m > reach {reach:.2} m at tick {tick})"
    );
}

/// Spread puts some rounds into a friend locked in melee beside the target, and each takes a full
/// rifle hit (ADR 0019 §4: a friend off the line of aim is a risk the shooter takes).
#[test]
fn firing_into_a_melee_can_hit_a_friend() {
    let mut friendly_hits = 0;
    let mut checked_wounds = 0;
    let mut shots = 0;
    for seed in 1..=10 {
        let mut b = battle(
            32,
            seed,
            vec![],
            vec![
                Soldier {
                    id: 1,
                    faction: 0,
                    def: "test-dummy",
                    at: pt(4.5, 10.5),
                    doctrine: doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
                    loadout: None,
                    group: None,
                },
                melee_soldier(2, 0, pt(12.5, 11.1), BayonetPolicy::Never),
                melee_soldier(10, 1, pt(12.5, 10.5), BayonetPolicy::Never),
            ],
        );
        let damage = b.units_for_test()[0]
            .inventory
            .held_weapon_spec()
            .expect("the shooter carries a rifle")
            .damage;
        let mut last = 0;
        while b.tick() < (20.0 / STEP) as u32 && !b.is_finished() {
            let before = b.units_for_test()[1].vitals.hp;
            b.step();
            let events = b.impacts_since(last);
            for e in &events {
                if e.source == ImpactSource::Shot && e.shooter_id == 1 {
                    shots += 1;
                    if e.hit_unit_id == Some(2) {
                        friendly_hits += 1;
                        assert!(e.friendly_fire);
                    }
                }
            }
            // A shot that alone struck the friend this tick costs him the rifle's full damage.
            let on_friend: Vec<_> = events.iter().filter(|e| e.hit_unit_id == Some(2)).collect();
            if let [e] = on_friend[..] {
                if e.source == ImpactSource::Shot && e.shooter_id == 1 {
                    let after = b.units_for_test()[1].vitals.hp;
                    assert!(
                        (after - (before - damage).max(0.0)).abs() < 1e-9,
                        "seed {seed}: hp {before} -> {after}, rifle damage {damage}"
                    );
                    checked_wounds += 1;
                }
            }
            last = b.tick();
        }
    }
    assert!(
        shots >= 20,
        "the shooter fired into the melee ({shots} shots)"
    );
    assert!(
        friendly_hits >= 1,
        "no friendly hit in {shots} shots into the melee"
    );
    assert!(checked_wounds >= 1, "no friendly hit came alone to check");
}

#[test]
fn fixing_a_bayonet_takes_its_time_and_blocks_other_actions() {
    let mut charger = melee_soldier(1, 0, pt(4.5, 10.5), BayonetPolicy::OnCharge);
    charger.doctrine = doctrine(BayonetPolicy::OnCharge, 14.0, Mission::Patrol);
    charger.loadout = None; // full loadout, including ammunition
    let target = Soldier {
        id: 2,
        faction: 1,
        def: "test-dummy",
        at: pt(18.0, 10.5),
        doctrine: doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
        loadout: Some(unarmed_infantry()),
        group: None,
    };
    let mut b = battle(32, 7, vec![], vec![charger, target]);
    b.step();
    assert_eq!(unit(&b, 1).combat.behavior, Behavior::Charging);
    let start = b.tick();
    let fix_ticks = (4.0 / STEP).round() as u32;
    let mut walk_step = 0.0;
    while b.tick() < start + fix_ticks - 1 {
        let before = unit(&b, 1).nav.position;
        b.step();
        let u = unit(&b, 1);
        walk_step = u.nav.position.distance(before);
        assert!(
            melee::fixed_bayonet(u, b.tick()).is_none(),
            "not fixed at {}",
            b.tick()
        );
        assert!(
            u.combat.action_cooldown > 0,
            "fixing occupies the action cooldown"
        );
        assert_eq!(u.combat.shots, 0, "no other action while fixing");
    }
    b.step();
    b.step();
    let u = unit(&b, 1);
    assert!(
        melee::fixed_bayonet(u, b.tick()).is_some(),
        "fixed after {fix_ticks} ticks"
    );
    let before = u.nav.position;
    b.step();
    let run_step = unit(&b, 1).nav.position.distance(before);
    assert!(
        run_step > 1.5 * walk_step,
        "the charge run starts once fixed (walk {walk_step:.3}, run {run_step:.3})"
    );
}

fn closest_approach(charge_distance: f64) -> (f64, bool) {
    let mut attacker = melee_soldier(1, 0, pt(4.5, 10.5), BayonetPolicy::Fixed);
    attacker.doctrine = doctrine(BayonetPolicy::Fixed, charge_distance, Mission::Patrol);
    attacker.loadout = None;
    let target = Soldier {
        id: 2,
        faction: 1,
        def: "test-dummy",
        at: pt(13.5, 10.5),
        doctrine: doctrine(BayonetPolicy::Never, 0.0, Mission::Hold),
        loadout: Some(unarmed_infantry()),
        group: None,
    };
    let mut b = battle(32, 9, vec![], vec![attacker, target]);
    let mut min_gap = f64::INFINITY;
    let mut fought = false;
    while b.tick() < (12.0 / STEP) as u32 && !b.is_finished() {
        b.step();
        let gap = unit(&b, 1).nav.position.distance(unit(&b, 2).nav.position);
        min_gap = min_gap.min(gap);
        fought |= matches!(
            unit(&b, 1).combat.behavior,
            Behavior::Charging | Behavior::Melee
        );
    }
    (min_gap, fought)
}

#[test]
fn charge_distance_changes_behaviour_with_the_same_seed() {
    let (gap_charge, charged) = closest_approach(10.0);
    let (gap_none, charged_none) = closest_approach(0.0);
    assert!(
        charged && gap_charge < 2.2,
        "charging soldier closes to contact ({gap_charge:.2} m)"
    );
    assert!(!charged_none, "chargeDistance 0 never charges");
    assert!(
        gap_none > 5.0,
        "without a charge it fights from range ({gap_none:.2} m)"
    );
}

/// Six defenders (plus their leader near or far) receive a charge from three attackers.
/// Returns how many defenders broke or surrendered within 8 s.
fn defenders_broken(seed: u32, steady_with_leader: bool) -> usize {
    let leader_x = if steady_with_leader { 6.5 } else { 60.5 };
    let mut soldiers = vec![Soldier {
        group: Some(1),
        ..melee_soldier(1, 0, pt(leader_x, 10.5), BayonetPolicy::Fixed)
    }];
    for k in 0..6u32 {
        soldiers.push(Soldier {
            group: Some(1),
            ..melee_soldier(2 + k, 0, pt(10.5, 7.5 + k as f64), BayonetPolicy::Fixed)
        });
    }
    for k in 0..3u32 {
        let mut a = melee_soldier(20 + k, 1, pt(21.5, 9.5 + k as f64), BayonetPolicy::Fixed);
        a.doctrine = doctrine(BayonetPolicy::Fixed, 14.0, Mission::Patrol);
        soldiers.push(a);
    }
    let groups = vec![GroupDefinition {
        id: 1,
        name: "Section".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }];
    let mut b = battle(64, seed, groups, soldiers);
    if !steady_with_leader {
        for u in b
            .units_mut_for_test()
            .iter_mut()
            .filter(|u| (2..=7).contains(&u.placement.id))
        {
            u.morale.as_mut().unwrap().morale = 45.0;
        }
    }
    let mut broke = [false; 6];
    while b.tick() < (8.0 / STEP) as u32 && !b.is_finished() {
        b.step();
        for (k, flag) in broke.iter_mut().enumerate() {
            let u = unit(&b, 2 + k as u32);
            *flag |= u.is_broken() || u.is_surrendered();
        }
    }
    broke.iter().filter(|&&f| f).count()
}

#[test]
fn steady_defenders_with_their_leader_hold_against_a_charge_more_often() {
    let mut better = 0;
    for seed in 1..=10 {
        let steady = defenders_broken(seed, true);
        let shaken = defenders_broken(seed, false);
        if steady < shaken {
            better += 1;
        }
    }
    assert!(
        better >= 8,
        "steady, led defenders held better in only {better}/10 seeds"
    );
}

#[test]
fn melee_is_deterministic_for_the_same_scenario_and_seed() {
    let build = || {
        battle(
            32,
            13,
            vec![],
            vec![
                melee_soldier(1, 0, pt(10.5, 10.5), BayonetPolicy::Fixed),
                melee_soldier(10, 1, pt(11.6, 10.5), BayonetPolicy::Fixed),
                melee_soldier(11, 1, pt(9.4, 10.5), BayonetPolicy::Never),
            ],
        )
    };
    let mut a = build();
    let mut b = build();
    let mut strikes = 0;
    for _ in 0..(30.0 / STEP) as usize {
        a.step();
        b.step();
        assert_eq!(a.snapshot(), b.snapshot(), "diverged at tick {}", a.tick());
        strikes += a
            .impacts_since(a.tick() - 1)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
        if a.is_finished() {
            break;
        }
    }
    assert!(strikes > 0, "the scenario exercises melee strikes");
}

#[test]
fn withdrawing_soldier_in_melee_keeps_falling_back_behavior() {
    let mut withdrawing = melee_soldier(2, 1, pt(11.7, 10.5), BayonetPolicy::Never);
    withdrawing.doctrine.fallback_hp = Some(100.0);
    withdrawing.doctrine.mission = Some(Mission::Patrol);
    let mut b = battle(
        32,
        5,
        vec![],
        vec![
            melee_soldier(1, 0, pt(10.5, 10.5), BayonetPolicy::Fixed),
            withdrawing,
        ],
    );
    let start_dist = unit(&b, 1).nav.position.distance(unit(&b, 2).nav.position);
    let mut saw_falling_back_in_contact = false;
    for _ in 0..40 {
        b.step();
        let u2 = unit(&b, 2);
        if u2.melee.opponent.is_some() && u2.combat.behavior == Behavior::FallingBack {
            saw_falling_back_in_contact = true;
        }
    }
    let end_dist = unit(&b, 1).nav.position.distance(unit(&b, 2).nav.position);
    assert!(
        saw_falling_back_in_contact,
        "withdrawing unit must keep FallingBack while disengaging from melee"
    );
    assert!(
        end_dist > start_dist + 0.5,
        "withdrawing unit must actually move away ({start_dist:.2} -> {end_dist:.2})"
    );
}

#[test]
fn solid_wall_blocks_melee_while_short_wall_and_open_gap_allow_standing_reach() {
    let build = |obstacles: Vec<Obstacle>| {
        let mut map = ArenaMap::flat(16, 16);
        map.obstacles = obstacles;
        Battle::new(Scenario {
            seed: 13,
            time_limit: Some(30.0),
            ..crate::test_builders::scenario(
                map,
                vec![
                    UnitPlacement {
                        id: 1,
                        faction: 0,
                        definition_id: "fr-infantry-1914".into(),
                        position: pt(5.65, 8.5),
                        doctrine: doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
                        group: None,
                        loadout: Some(UnitLoadout::Inline {
                            entries: vec![
                                LoadoutEntry {
                                    item_id: "lebel-1886".into(),
                                    quantity: 1,
                                },
                                LoadoutEntry {
                                    item_id: "lebel-bayonet".into(),
                                    quantity: 1,
                                },
                            ],
                        }),
                        ..Default::default()
                    },
                    UnitPlacement {
                        id: 2,
                        faction: 1,
                        definition_id: "de-infantry-1914".into(),
                        position: pt(7.35, 8.5),
                        doctrine: doctrine(BayonetPolicy::Fixed, 0.0, Mission::Hold),
                        group: None,
                        loadout: Some(UnitLoadout::Inline {
                            entries: vec![
                                LoadoutEntry {
                                    item_id: "gewehr-98".into(),
                                    quantity: 1,
                                },
                                LoadoutEntry {
                                    item_id: "sg-98-bayonet".into(),
                                    quantity: 1,
                                },
                            ],
                        }),
                        ..Default::default()
                    },
                ],
            )
        })
        .unwrap()
    };

    // 1. Solid 4 m wall between x=5.65 and x=7.35: zero melee contact, strikes, or damage.
    let mut tall = build(vec![Obstacle {
        x: 6,
        y: 4,
        width: 1,
        height: 9,
        height_metres: 4.0,
    }]);
    let mut tall_strikes = 0;
    for _ in 0..80 {
        let before = tall.tick();
        tall.step();
        tall_strikes += tall
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
        assert!(!unit(&tall, 1).melee.contact);
        assert!(!unit(&tall, 2).melee.contact);
        assert!(unit(&tall, 1).melee.reach_contacts.is_empty());
        assert!(unit(&tall, 2).melee.reach_contacts.is_empty());
    }
    assert_eq!(
        tall_strikes, 0,
        "soldiers must not strike through a solid wall"
    );
    assert_eq!(unit(&tall, 1).vitals.hp, 100.0);
    assert_eq!(unit(&tall, 2).vitals.hp, 100.0);

    // 2. Short 0.9 m wall at the same coordinates: standing soldiers can reach over it.
    let mut short = build(vec![Obstacle {
        x: 6,
        y: 4,
        width: 1,
        height: 9,
        height_metres: 0.9,
    }]);
    let mut short_strikes = 0;
    for _ in 0..80 {
        let before = short.tick();
        short.step();
        short_strikes += short
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
    }
    assert!(
        short_strikes > 0,
        "standing soldiers should be able to reach over a 0.9 m wall"
    );

    // 3. Open doorway gap in a tall wall at the exact same distance: normal melee.
    let mut gap = build(vec![
        Obstacle {
            x: 6,
            y: 4,
            width: 1,
            height: 4,
            height_metres: 4.0,
        },
        Obstacle {
            x: 6,
            y: 9,
            width: 1,
            height: 4,
            height_metres: 4.0,
        },
    ]);
    let mut gap_strikes = 0;
    for _ in 0..80 {
        let before = gap.tick();
        gap.step();
        gap_strikes += gap
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
    }
    assert!(
        gap_strikes > 0,
        "soldiers must still engage through an open doorway gap"
    );

    // 4. Unobstructed control at identical distance: normal melee.
    let mut open = build(vec![]);
    let mut open_strikes = 0;
    for _ in 0..80 {
        let before = open.tick();
        open.step();
        open_strikes += open
            .impacts_since(before)
            .iter()
            .filter(|e| e.source == ImpactSource::Melee)
            .count();
    }
    assert!(
        open_strikes > 0,
        "unobstructed control at same distance must engage"
    );
}

#[test]
fn broken_soldier_newly_contacted_on_movement_surrenders_without_attacking() {
    // Unit 1 (faction 0, Charging) starts just outside melee reach behind unit 2 (faction 1,
    // Broken) on a 40x40 map where unit 2's nearest retreat edge is East (x=40, 180 deg away from
    // unit 1, so unit 2 is NOT cornered before contact). Movement brings unit 1 into reach.
    let mut charger = melee_soldier(1, 0, pt(25.0, 20.5), BayonetPolicy::Fixed);
    charger.doctrine.charge_distance = Some(30.0);
    charger.doctrine.mission = Some(Mission::Patrol);
    let mut broken = melee_soldier(2, 1, pt(26.9, 20.5), BayonetPolicy::Fixed);
    // Give unit 2 loaded ammo as well to verify it neither fires point-blank nor strikes.
    broken.loadout = Some(UnitLoadout::Inline {
        entries: vec![
            LoadoutEntry {
                item_id: "test-bayonet-rifle".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "test-bayonet".into(),
                quantity: 1,
            },
            LoadoutEntry {
                item_id: "rifle-ammo".into(),
                quantity: 10,
            },
        ],
    });
    let mut b = Battle::new(Scenario {
        seed: 19,
        time_limit: Some(60.0),
        ..crate::test_builders::scenario(
            ArenaMap::flat(40, 40),
            [charger, broken]
                .into_iter()
                .map(|s| UnitPlacement {
                    id: s.id,
                    faction: s.faction,
                    definition_id: s.def.into(),
                    position: s.at,
                    doctrine: s.doctrine,
                    group: s.group,
                    loadout: s.loadout,
                    ..Default::default()
                })
                .collect(),
        )
    })
    .unwrap();
    // Put unit 2 into Broken morale with an open east retreat edge before contact occurs.
    {
        let u2 = b
            .units_mut_for_test()
            .iter_mut()
            .find(|u| u.placement.id == 2)
            .unwrap();
        let m = u2.morale.as_mut().unwrap();
        m.morale = 0.0;
        m.band = crate::morale::Band::Broken;
    }

    let mut surrendered_tick = None;
    let mut broken_attacks = 0usize;
    for _ in 0..80 {
        let before = b.tick();
        b.step();
        broken_attacks += b
            .impacts_since(before)
            .iter()
            .filter(|e| e.shooter_id == 2)
            .count();
        if unit(&b, 2).is_surrendered() {
            surrendered_tick = Some(b.tick());
            break;
        }
    }
    assert!(
        surrendered_tick.is_some(),
        "Broken soldier must surrender immediately upon melee contact"
    );
    assert_eq!(
        broken_attacks, 0,
        "Broken soldier entering melee contact must not get a shot or strike before surrendering"
    );
    assert_eq!(unit(&b, 2).combat.shots, 0);
}
