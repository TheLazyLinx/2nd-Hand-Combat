//! Movement-under-fire tests (ADR 0025 §6) with the 1914 specs: French riflemen advancing on an
//! unarmed German (so nothing but the test's own suppression is "fire") move crouched once in
//! his view, advance by alternating rushes once under fire, and keep Close Order upright; and
//! the approach choice walks upright in dead ground, crawls into a seen firing position, and
//! steps crouched onto seen ground that goes on beyond.

use super::*;
use crate::morale::approach::{choose, Approach};

const GERMAN: u32 = 9;

/// French riflemen (IDs from `french`) at `x = 20.5` advancing under the default mission on an
/// unarmed German held upright at `(140.5, 10.5)`, in full view across open ground.
fn advance(french: &[(u32, f64)], doctrine: impl Fn(&mut DoctrineOverrides)) -> Battle {
    Battle::new(advancing(french, doctrine)).unwrap()
}

fn advancing(french: &[(u32, f64)], doctrine: impl Fn(&mut DoctrineOverrides)) -> Scenario {
    let mut units: Vec<UnitPlacement> = french
        .iter()
        .map(|&(id, y)| {
            let mut fr = soldier(id, 0, "fr-infantry-1914", pt(20.5, y), None);
            doctrine(&mut fr.doctrine);
            fr
        })
        .collect();
    let mut de = soldier(GERMAN, 1, "de-infantry-1914", pt(140.5, 10.5), None);
    de.doctrine.mission = Some(Mission::Hold);
    de.doctrine.fire_posture = Some(FirePosture::Standing);
    de.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    units.push(de);
    scenario(ArenaMap::flat(200, 20), 7, vec![], units)
}

fn step_seconds(battle: &mut Battle, seconds: f64, mut each: impl FnMut(&mut Battle)) {
    for _ in 0..(seconds / STEP).round() as usize {
        each(battle);
        battle.step();
    }
}

#[test]
fn rifleman_in_view_but_not_under_fire_advances_crouched() {
    let mut b = advance(&[(1, 10.5)], |_| {});
    step_seconds(&mut b, 8.0, |_| {});
    let me = unit_by_id(&b, 1);
    assert_eq!(me.combat.behavior, Behavior::Advancing);
    assert_eq!(morale_of(&b, 1).stance, Stance::Kneeling);
    assert!(
        me.nav.position.x > 22.0,
        "still advancing, at {:?}",
        me.nav.position
    );
}

#[test]
fn close_order_marches_upright_in_view() {
    let stance_in = |formation: Formation| {
        let mut s = advancing(&[(1, 10.5)], |d| d.formation_over_cover = Some(true));
        s.units[0].group = Some(1);
        s.groups = vec![GroupDefinition {
            id: 1,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides {
                formation: Some(formation),
                ..Default::default()
            },
            standing_plan: None,
        }];
        let mut b = Battle::new(s).unwrap();
        step_seconds(&mut b, 8.0, |_| {});
        assert_eq!(unit_by_id(&b, 1).combat.behavior, Behavior::Advancing);
        morale_of(&b, 1).stance
    };
    assert_eq!(stance_in(Formation::Line), Stance::Standing);
    // In Loose there are no ranks to keep: he crouches like anyone else (ADR 0018 §3).
    assert_eq!(stance_in(Formation::Loose), Stance::Kneeling);
}

#[test]
fn riflemen_under_fire_advance_by_alternating_rushes() {
    // IDs 1 and 2 are the two halves of the squad; suppression stays below the pin threshold.
    let mut b = advance(&[(1, 8.5), (2, 12.5)], |_| {});
    let keep_under_fire = |b: &mut Battle| {
        for id in [1, 2] {
            with_morale(b, id, |m| m.suppression = m.suppression.max(10.0));
        }
    };
    step_seconds(&mut b, 3.0, keep_under_fire);
    let start: Vec<f64> = [1, 2].map(|id| unit_by_id(&b, id).nav.position.x).into();
    let (mut split, mut down_still, mut down_samples) = (0, true, 0);
    let mut prone_seen = [false; 2];
    let mut standing_seen = [false; 2];
    for _ in 0..48 {
        let before = [1, 2].map(|id| unit_by_id(&b, id).nav.position);
        step_seconds(&mut b, 0.5, keep_under_fire);
        let stances = [1, 2].map(|id| morale_of(&b, id).stance);
        for (k, id) in [1u32, 2].into_iter().enumerate() {
            let m = morale_of(&b, id);
            assert!(!m.pinned, "test suppression must not pin");
            prone_seen[k] |= stances[k] == Stance::Prone;
            standing_seen[k] |= stances[k] == Stance::Standing;
            if matches!(m.approach, Approach::Rush { .. }) && m.stance == Stance::Prone {
                down_samples += 1;
                down_still &= unit_by_id(&b, id).nav.position.distance(before[k]) < 1e-9;
            }
        }
        split += usize::from(stances[0] != stances[1]);
    }
    assert!(prone_seen == [true; 2] && standing_seen == [true; 2]);
    assert!(
        down_samples > 0 && down_still,
        "a man down between rushes lies still"
    );
    assert!(
        split >= 16,
        "the halves alternate, split in {split}/48 samples"
    );
    for (k, id) in [1u32, 2].into_iter().enumerate() {
        let x = unit_by_id(&b, id).nav.position.x;
        assert!(
            x > start[k] + 5.0,
            "unit {id} gained ground: {} -> {x}",
            start[k]
        );
    }
}

#[test]
fn approach_walks_dead_ground_crawls_into_a_seen_position_and_crouches_onto_open_ground() {
    // A 2.4 m wall at x = 60 (y 3..12) hides the ground behind it from the German at y = 7.5.
    let mut map = ArenaMap::flat(200, 40);
    map.obstacles.push(wall(60, 3, 1, 9));
    let mut fr = soldier(1, 0, "fr-infantry-1914", pt(20.5, 30.5), None);
    fr.doctrine.mission = Some(Mission::Hold);
    fr.doctrine.engagement_distance = Some(250.0);
    let mut de = soldier(GERMAN, 1, "de-infantry-1914", pt(140.5, 7.5), None);
    de.doctrine.mission = Some(Mission::Hold);
    de.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    let mut b = Battle::new(scenario(map.clone(), 7, vec![], vec![fr, de])).unwrap();
    step_seconds(&mut b, 2.0, |_| {});
    assert!(
        unit_by_id(&b, 1).perception.primary().is_some(),
        "French knows the German"
    );

    let cache = TerrainCache::without_neighbors(&map);
    let terrain = cache.view(&map);
    let check_tick = 10 - 1; // (tick + id) on the 0.5 s check period
    let choose_at = |at: Point, goal: Point, current: Approach, suppressed: bool| {
        let mut u = unit_by_id(&b, 1).clone();
        u.nav.position = at;
        u.nav.goal = Some(goal);
        u.combat.behavior = Behavior::Advancing;
        choose(&u, terrain, check_tick, current, suppressed)
    };
    let behind = pt(58.5, 7.5);
    let upright = Approach::Upright;
    assert_eq!(choose_at(behind, pt(40.5, 7.5), upright, false), upright);
    assert_eq!(
        choose_at(behind, pt(58.5, 14.5), upright, false),
        Approach::Crawl,
        "a seen firing position within reach is crawled into"
    );
    assert_eq!(
        choose_at(behind, pt(58.5, 30.5), upright, false),
        Approach::Crouch,
        "seen ground that goes on beyond is stepped onto crouched"
    );
    let open = pt(58.5, 25.5);
    let goal = pt(100.5, 25.5);
    assert_eq!(choose_at(open, goal, upright, false), Approach::Crouch);
    assert_eq!(
        choose_at(open, goal, Approach::Crawl, false),
        Approach::Crawl
    );
    assert!(matches!(
        choose_at(open, goal, upright, true),
        Approach::Rush { since, .. } if since == check_tick
    ));
    let rush = Approach::Rush {
        since: 3,
        down: 100,
    };
    assert_eq!(
        choose_at(open, goal, rush, true),
        rush,
        "a rush keeps its cycle"
    );
}

#[test]
fn fire_while_rushing_doctrine_decides_whether_men_down_between_rushes_shoot() {
    let shots = |fire_while_rushing: bool| {
        let mut b = advance(&[(1, 8.5), (2, 12.5)], |d| {
            d.fire_while_rushing = Some(fire_while_rushing);
        });
        step_seconds(&mut b, 24.0, |b| {
            for id in [1, 2] {
                with_morale(b, id, |m| m.suppression = m.suppression.max(10.0));
            }
        });
        [1, 2]
            .map(|id| unit_by_id(&b, id).combat.shots)
            .iter()
            .sum::<u32>()
    };
    let (on, off) = (shots(true), shots(false));
    assert!(
        on > 0,
        "men down between rushes fire under fireWhileRushing"
    );
    assert_eq!(
        off, 0,
        "without it (and without fireWhileMoving) they hold fire"
    );
}

#[test]
fn a_man_who_fires_between_rushes_stays_down_long_enough_for_a_careful_shot() {
    let mut b = advance(&[(1, 8.5), (2, 12.5)], |d| {
        d.fire_while_rushing = Some(true);
        d.fire_tempo = Some(FireTempo::Deliberate);
        d.tempo_latitude = Some(TempoLatitude::Strict);
    });
    step_seconds(&mut b, 45.0, |b| {
        for id in [1, 2] {
            with_morale(b, id, |m| m.suppression = m.suppression.max(10.0));
        }
    });
    for id in [1, 2] {
        let shots = unit_by_id(&b, id).combat.shots;
        assert!(shots > 0, "rifleman {id} never got his shot off");
    }
}
