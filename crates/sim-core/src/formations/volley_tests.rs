//! Leader-timed volley tests (ADR 0026 §6): fire orders come `drill + aim + 1.0 s` apart on a
//! repeated target, with one drill cadence whatever the rifle, whether or not every man is ready; a
//! new-target command lengthens only the interval it does not fit; a reloading man misses orders;
//! unready men hold at full drill and break step when poorly drilled, more so under suppression.

use super::volley::{break_step_probability, VOLLEY_DRILL_CYCLE_SECONDS, VOLLEY_MARGIN_SECONDS};
use super::*;
use crate::{
    aim::timing,
    definitions::{
        weapon_spec,
        ww1::{DE_INFANTRY, FR_INFANTRY, WEAPON_GEWEHR_98, WEAPON_LEBEL},
        UnitSpec, STEP, TUNING,
    },
    Battle,
};

const SQUAD: u32 = 8;
const WINDOW_TICKS: u32 = 8;

/// An 8-man `Volley` squad (`definitions[i]` for man `i + 1`, the leader first) in Line, holding
/// 120 m from one unarmed, standing target (20) and 130 m from another (21).
fn squad_battle(definitions: &[&str]) -> Battle {
    squad_battle_on(ArenaMap::flat(180, 40), definitions)
}

fn squad_battle_on(map: ArenaMap, definitions: &[&str]) -> Battle {
    let squad = (1..=SQUAD).map(|id| UnitPlacement {
        id,
        faction: 0,
        definition_id: definitions[(id as usize - 1).min(definitions.len() - 1)].into(),
        position: Point {
            x: 20.5,
            y: 14.5 + f64::from(id),
        },
        group: Some(1),
        ..Default::default()
    });
    let targets = [(20, 140.5, 19.5), (21, 150.5, 21.5)].map(|(id, x, y)| UnitPlacement {
        id,
        faction: 1,
        definition_id: "test-instant-infantry".into(),
        position: Point { x, y },
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            engagement_distance: Some(10.0),
            fire_posture: Some(FirePosture::Standing),
            ..Default::default()
        },
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    });
    Battle::new(Scenario {
        seed: 11,
        groups: vec![GroupDefinition {
            id: 1,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(true),
                fire_discipline: Some(FireDiscipline::Volley),
                mission: Some(Mission::Hold),
                engagement_distance: Some(200.0),
                fire_posture: Some(FirePosture::Standing),
                ..Default::default()
            },
            standing_plan: None,
        }],
        ..crate::test_builders::scenario(map, squad.chain(targets).collect())
    })
    .unwrap()
}

/// Gives the squad a `drill` (a test-only spec that stays standing, so no posture swaps it back).
fn set_drill(battle: &mut Battle, base: UnitSpec, drill: f64) {
    let spec: &'static UnitSpec = Box::leak(Box::new(UnitSpec {
        drill,
        prone: None,
        ..base
    }));
    for u in battle.units_mut_for_test() {
        if u.placement.faction == 0 {
            (u.def, u.standing_def) = (spec, spec);
        }
    }
}

#[derive(Default)]
struct Record {
    /// Ticks at which a fire order opened its window.
    orders: Vec<u32>,
    /// `(tick, unit ID)` for every shot by the squad.
    shots: Vec<(u32, u32)>,
}

impl Record {
    fn in_window(&self, tick: u32) -> bool {
        self.orders
            .iter()
            .any(|&o| tick >= o && tick < o + WINDOW_TICKS)
    }
    fn out_of_turn(&self) -> usize {
        self.shots
            .iter()
            .filter(|&&(t, _)| !self.in_window(t))
            .count()
    }
    fn gaps(&self) -> Vec<u32> {
        self.orders.windows(2).map(|w| w[1] - w[0]).collect()
    }
    fn shooters_at(&self, order: u32) -> usize {
        self.shots
            .iter()
            .filter(|&&(t, _)| t >= order && t < order + WINDOW_TICKS)
            .count()
    }
}

/// Steps `seconds`, keeping everyone unhurt (10 000 HP, no wound model) and calm, unless `each`
/// kills someone.
fn run(battle: &mut Battle, seconds: f64, mut each: impl FnMut(&mut Battle, &Record)) -> Record {
    let mut rec = Record::default();
    let mut shots: Vec<u32> = vec![0; battle.units_for_test().len()];
    let mut was_active = false;
    for _ in 0..(seconds / STEP) as usize {
        for u in battle.units_mut_for_test().iter_mut() {
            if u.vitals.hp > 0.0 {
                u.vitals.wounds = None;
                (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
            }
            if let Some(m) = u.morale.as_mut() {
                (m.morale, m.suppression) = (100.0, 0.0);
            }
        }
        each(battle, &rec);
        battle.step();
        let t = battle.tick();
        let active = battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .iter()
            .any(|g| g.group_id == 1 && g.volley_active);
        if active && !was_active {
            rec.orders.push(t);
        }
        was_active = active;
        for (i, u) in battle.units_for_test().iter().enumerate() {
            if u.placement.faction == 0 && u.combat.shots > shots[i] {
                rec.shots.push((t, u.placement.id));
            }
            shots[i] = u.combat.shots;
        }
    }
    rec
}

/// The drill interval in ticks for the squad's leader on target `target_id`.
fn drill_ticks(battle: &Battle, target_id: u32) -> u32 {
    let units = battle.units_for_test();
    let leader = units.iter().find(|u| u.placement.id == 1).unwrap();
    let target = units.iter().find(|u| u.placement.id == target_id).unwrap();
    let skill = leader.def.aim.unwrap();
    let weapon = leader.inventory.held_weapon_spec().unwrap();
    let distance = leader.nav.position.distance(target.nav.position);
    let aim = timing::doctrine_aim_seconds(
        leader,
        skill,
        weapon,
        distance,
        target.def.body_height,
        false,
    );
    timing::seconds_to_ticks(VOLLEY_DRILL_CYCLE_SECONDS + aim + VOLLEY_MARGIN_SECONDS)
}

fn assert_near(gap: u32, expected: u32, what: &str) {
    assert!(
        gap.abs_diff(expected) <= 1,
        "{what}: gap {gap}, expected {expected}"
    );
}

#[test]
fn volley_orders_come_drill_plus_aim_plus_a_second_apart_whether_or_not_men_are_ready() {
    let mut battle = squad_battle(&["fr-infantry-1914"]);
    let rec = run(&mut battle, 60.0, |_, _| {});
    let expected = drill_ticks(&battle, 20);
    assert!(rec.orders.len() >= 8, "orders {:?}", rec.orders);
    for gap in rec.gaps() {
        assert_near(gap, expected, "Lebel repeat order");
    }
    // The Lebel tube runs dry and men reload one round at a time: some orders find men unready,
    // yet the orders keep coming on the drill interval.
    let counts: Vec<usize> = rec.orders.iter().map(|&o| rec.shooters_at(o)).collect();
    assert!(
        counts.contains(&(SQUAD as usize)),
        "shooters per order {counts:?}"
    );
    assert!(
        counts.iter().any(|&c| c < SQUAD as usize),
        "shooters per order {counts:?}"
    );
}

#[test]
fn the_drill_cadence_not_the_rifle_sets_the_volley_interval() {
    // The Lebel cycles 0.8 s slower than the Gewehr 98, yet both squads volley on one cadence, and
    // the slower bolt is still ready for the order.
    let lebel_cycle = weapon_spec(WEAPON_LEBEL).cooldown;
    let g98_cycle = weapon_spec(WEAPON_GEWEHR_98).cooldown;
    assert!(lebel_cycle > g98_cycle);
    // Each squad has identified the targets from the opening, so no man misses an order for
    // having made them out a sample later than his mates (`recognition.rs`).
    let mut g98 = squad_battle(&["de-infantry-1914"]);
    g98.identify_all_for_test();
    let g98_rec = run(&mut g98, 30.0, |_, _| {});
    let mut lebel = squad_battle(&["fr-infantry-1914"]);
    lebel.identify_all_for_test();
    let lebel_rec = run(&mut lebel, 30.0, |_, _| {});
    let (g98_drill, lebel_drill) = (drill_ticks(&g98, 20), drill_ticks(&lebel, 20));
    assert_eq!(g98_drill, lebel_drill, "same aim on the same target");
    assert!(g98_rec.gaps().len() >= 2 && lebel_rec.gaps().len() >= 2);
    for gap in g98_rec.gaps() {
        assert_near(gap, g98_drill, "all Gewehr 98");
    }
    for gap in lebel_rec.gaps() {
        assert_near(gap, lebel_drill, "all Lebel");
    }
    // After the first order (most men still lining up on first contact), every man of either
    // rifle makes every order: the slower Lebel bolt is ready within the drill interval.
    for (rec, rifle) in [(&lebel_rec, "Lebel"), (&g98_rec, "Gewehr 98")] {
        let later: Vec<usize> = rec.orders[1..]
            .iter()
            .map(|&o| rec.shooters_at(o))
            .collect();
        assert!(
            later.iter().all(|&c| c == SQUAD as usize),
            "{rifle} shooters per later order {later:?}"
        );
    }
}

/// Orders on the target nearest the leader, which dies just after the third order; the squad
/// turns on the other. Returns the order gaps and the drill interval on the new target.
fn switch_target(noisy_leader: bool) -> (Vec<u32>, u32) {
    let mut battle = squad_battle(&["fr-infantry-1914"]);
    let mut killed: Option<u32> = None;
    let rec = run(&mut battle, 60.0, |b, rec| {
        if killed.is_none() && rec.orders.len() >= 3 {
            let units = b.units_for_test();
            let leader = units[0].nav.position;
            let nearest = units
                .iter()
                .filter(|u| u.placement.faction == 1)
                .min_by(|x, y| {
                    leader
                        .distance(x.nav.position)
                        .total_cmp(&leader.distance(y.nav.position))
                })
                .unwrap();
            killed = Some(nearest.placement.id);
        }
        for u in b.units_mut_for_test() {
            if Some(u.placement.id) == killed {
                u.vitals.hp = 0.0;
            }
            if u.placement.id == 1 && noisy_leader {
                u.local_noise = 100.0;
            }
        }
    });
    let other = if killed == Some(20) { 21 } else { 20 };
    (rec.gaps(), drill_ticks(&battle, other))
}

#[test]
fn a_new_target_command_lengthens_only_the_interval_it_does_not_fit() {
    // A 2.0 s command fits in the drill interval: the switch costs no time.
    let (quiet, drill) = switch_target(false);
    assert!(quiet.len() >= 4, "gaps {quiet:?}");
    assert_near(quiet[2], drill, "quiet switch");
    assert_near(quiet[3], drill, "quiet repeat");
    // In the din, the leader's new-target command no longer fits: that one interval lengthens,
    // and the repeat order after it is back on the drill interval.
    let (noisy, drill) = switch_target(true);
    assert!(noisy.len() >= 4, "gaps {noisy:?}");
    assert!(
        noisy[2] >= drill + (1.0 / STEP) as u32,
        "noisy switch {noisy:?}, drill {drill}"
    );
    assert_eq!(noisy[1], quiet[1], "repeat before the switch");
    assert_near(noisy[3], drill, "noisy repeat after the switch");
}

#[test]
fn a_man_reloading_an_empty_magazine_misses_orders_until_he_is_loaded() {
    const RELOADER: u32 = 3;
    let mut battle = squad_battle(&["de-infantry-1914"]);
    set_drill(&mut battle, DE_INFANTRY, 1.0);
    let mut emptied_at = None;
    let rec = run(&mut battle, 30.0, |b, rec| {
        // Empty his clip once the second order's window has closed.
        let Some(&second) = rec.orders.get(1) else {
            return;
        };
        if emptied_at.is_none() && b.tick() >= second + WINDOW_TICKS {
            let u = b
                .units_mut_for_test()
                .iter_mut()
                .find(|u| u.placement.id == RELOADER)
                .unwrap();
            u.combat.weapons[0].loaded = 0;
            emptied_at = Some(b.tick());
        }
    });
    let emptied = emptied_at.expect("two orders were given");
    let next = *rec.orders.iter().find(|&&o| o > emptied).unwrap();
    let his: Vec<u32> = rec
        .shots
        .iter()
        .filter(|&&(t, id)| id == RELOADER && t > emptied)
        .map(|&(t, _)| t)
        .collect();
    // A 4.5 s clip after his 2.7 s cycle outlasts the ~5 s interval: he misses the next order,
    // fires with a later one, and never on his own.
    assert!(
        his.first().is_some_and(|&t| t >= next + WINDOW_TICKS),
        "{his:?}, next order {next}"
    );
    assert!(
        his.iter().all(|&t| rec.in_window(t)),
        "{his:?}, orders {:?}",
        rec.orders
    );
    assert!(rec.shooters_at(next) >= SQUAD as usize - 1);
}

/// Desynchronized weapon cycles at the start (up to 14 s), so men are unready at the first orders.
fn desynchronized(battle: &mut Battle) {
    for (i, u) in battle.units_mut_for_test().iter_mut().enumerate() {
        if u.placement.faction == 0 {
            u.combat.set_attack_cooldown(i as u32 * 40);
        }
    }
}

#[test]
fn unready_men_hold_for_the_next_order_at_full_drill_and_break_step_without_drill() {
    let mut drilled = squad_battle(&["fr-infantry-1914"]);
    set_drill(&mut drilled, FR_INFANTRY, 1.0);
    desynchronized(&mut drilled);
    let drilled = run(&mut drilled, 60.0, |_, _| {});
    assert!(drilled.shots.len() >= 20, "shots {}", drilled.shots.len());
    assert_eq!(
        drilled.out_of_turn(),
        0,
        "shots {:?}, orders {:?}",
        drilled.shots,
        drilled.orders
    );

    let mut raw = squad_battle(&["fr-infantry-1914"]);
    set_drill(&mut raw, FR_INFANTRY, 0.0);
    desynchronized(&mut raw);
    let raw = run(&mut raw, 60.0, |_, _| {});
    assert!(raw.out_of_turn() >= 3, "out of turn {}", raw.out_of_turn());
}

#[test]
fn poorly_drilled_men_break_step_more_often_under_suppression() {
    let mut battle = squad_battle(&["fr-infantry-1914"]);
    let mut probability = |drill: f64, suppression: f64| {
        set_drill(&mut battle, FR_INFANTRY, drill);
        let u = &mut battle.units_mut_for_test()[1];
        u.morale.as_mut().unwrap().suppression = suppression;
        break_step_probability(u)
    };
    assert_eq!(probability(1.0, 80.0), 0.0);
    assert!((probability(0.5, 0.0) - 0.5).abs() < 1e-9);
    assert!((probability(0.5, 60.0) - 0.8).abs() < 1e-9);
    assert!((probability(0.85, 0.0) - 0.15).abs() < 1e-9);
    assert_eq!(probability(0.0, 50.0), 1.0);
}

#[test]
fn a_man_whose_aim_has_lapsed_is_not_ready_for_the_order() {
    const MAN: u32 = 3;
    let raw_squad = || {
        let mut battle = squad_battle(&["fr-infantry-1914"]);
        set_drill(&mut battle, FR_INFANTRY, 0.0);
        battle
    };
    let orders = run(&mut raw_squad(), 30.0, |_, _| {}).orders;
    let (order, next) = (orders[2], orders[3]);
    // Without drill, a man who is not ready always breaks step and fires on his own.
    let breaks_step = |left_for: u32| {
        let mut battle = raw_squad();
        let rec = run(&mut battle, f64::from(next - 1) * STEP, |b, _| {
            if b.tick() + 1 == order {
                let units = b.units_mut_for_test();
                let man = units.iter_mut().find(|u| u.placement.id == MAN).unwrap();
                assert!(man.combat.aim.target.is_some() && order >= man.combat.aim.aim_from_tick);
                man.combat.aim.on_tick = order - left_for;
            }
        });
        let mut his = rec.shots.iter().filter(|s| s.1 == MAN && s.0 >= order);
        his.any(|&(t, _)| !rec.in_window(t))
    };
    let lapse = TUNING.sight_far_refresh_ticks;
    assert!(!breaks_step(1), "he is lined up");
    assert!(!breaks_step(lapse), "an aim lasts a far sample interval");
    assert!(breaks_step(lapse + 1), "he has to line up again");
}

#[test]
fn a_squad_still_volleys_at_men_who_keep_ducking_and_showing_elsewhere() {
    // The two targets take turns to show for 2.5 s, with half a second when neither does: less
    // than the leader needs to command a new target and have it aimed at.
    let mut map = ArenaMap::flat(180, 40);
    map.obstacles.push(Obstacle {
        x: 155,
        y: 1,
        width: 1,
        height: 38,
        height_metres: 3.0,
    });
    let mut battle = squad_battle_on(map, &["fr-infantry-1914"]);
    let rec = run(&mut battle, 60.0, |b, _| {
        let phase = b.tick() % 121;
        for u in b.units_mut_for_test() {
            let shows = match u.placement.id {
                20 => phase < 50,
                21 => (60..110).contains(&phase),
                _ => continue,
            };
            u.nav.position = if shows {
                u.placement.position
            } else {
                Point { x: 165.5, y: 20.5 }
            };
        }
    });
    assert!(rec.orders.len() >= 5, "orders {:?}", rec.orders);
    assert!(rec.shots.len() >= 10, "{} rounds", rec.shots.len());
    // A new target lengthens an interval once: the 2.0 s command and the aim, no more, and then
    // the wait for a man to show.
    let longest = drill_ticks(&battle, 21) + timing::seconds_to_ticks(2.0 + 4.0 + 2.0);
    let gaps = rec.gaps();
    assert!(gaps.iter().all(|&g| g <= longest), "{gaps:?} v {longest}");
}

#[test]
fn an_order_worked_out_for_men_long_gone_is_dropped() {
    let mut map = ArenaMap::flat(180, 40);
    map.obstacles.push(Obstacle {
        x: 155,
        y: 1,
        width: 1,
        height: 38,
        height_metres: 3.0,
    });
    let mut battle = squad_battle_on(map, &["fr-infantry-1914"]);
    // Both show until the second order, then hide for 20 s.
    let mut hidden_at = None;
    let mut back_at = 0;
    let rec = run(&mut battle, 60.0, |b, rec| {
        if rec.orders.len() >= 2 && hidden_at.is_none() {
            hidden_at = Some(b.tick());
            back_at = b.tick() + timing::seconds_to_ticks(20.0);
        }
        let hide = hidden_at.is_some() && b.tick() < back_at;
        for u in b.units_mut_for_test() {
            if u.placement.faction == 1 {
                u.nav.position = if hide {
                    Point { x: 165.5, y: 20.5 }
                } else {
                    u.placement.position
                };
            }
        }
    });
    assert!(rec.orders.len() >= 3, "orders {:?}", rec.orders);
    // The leader commands the target anew: no order the moment a man shows again.
    let command = timing::seconds_to_ticks(2.0);
    assert!(
        rec.orders[2] >= back_at + command,
        "order at {}, men back at {back_at}",
        rec.orders[2]
    );
}
