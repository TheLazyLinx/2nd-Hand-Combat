//! Sections worn down by their losses, however slowly they come, and broken men who give up
//! under fire (ADR 0014, amendments of 23 December 2026), with the 1914 French infantry spec.

use super::*;

const FRENCH: &str = "fr-infantry-1914";

fn section(id: u32, leader: Option<u32>) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Section {id}"),
        faction: 0,
        parent: None,
        leader,
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

/// Men `1..=n` of section 1 in a line, the German boxed in out of sight.
fn line(n: u32) -> Battle {
    let mut map = ArenaMap::flat(160, 20);
    map.patrol.clear();
    box_around(&mut map, 150, 10);
    let mut units: Vec<UnitPlacement> = (0..n)
        .map(|k| {
            let at = pt(10.5 + 2.0 * f64::from(k), 10.5);
            soldier(k + 1, 0, FRENCH, at, Some(1))
        })
        .collect();
    units.push(soldier(100, 1, "de-infantry-1914", pt(150.5, 10.5), None));
    Battle::new(scenario(map, 1, vec![section(1, Some(1))], units)).unwrap()
}

/// Kills man `id`, then lets the shock of it pass: half a minute, six half-lives.
fn lose(battle: &mut Battle, id: u32) {
    let units = battle.units_mut_for_test();
    let man = units.iter_mut().find(|u| u.placement.id == id).unwrap();
    man.vitals.hp = 0.0;
    for _ in 0..(30.0 / STEP) as usize {
        battle.step();
        if battle.is_finished() {
            break;
        }
    }
}

/// Men of the section still up who have not broken.
fn holding(battle: &Battle) -> usize {
    let up = |u: &&Unit| u.placement.faction == 0 && u.is_combat_effective();
    battle.units_for_test().iter().filter(up).count()
}

#[test]
fn a_section_losing_its_men_one_by_one_gives_way_before_the_last() {
    let mut battle = line(10);
    let mut held = vec![];
    for id in 1..=9 {
        lose(&mut battle, id);
        held.push(holding(&battle));
        if battle.is_finished() {
            break;
        }
    }
    assert_eq!(held[..3], [9, 8, 7], "three of ten lost: the rest hold");
    let gone = held.iter().position(|&h| h == 0).expect("they give way");
    assert!(gone < 8, "with at least two still alive: {held:?}");
}

#[test]
fn a_pair_without_a_section_is_not_worn_down() {
    let mut battle = line(3);
    lose(&mut battle, 1);
    lose(&mut battle, 2);
    assert_eq!(holding(&battle), 1);
}

/// Whether a man who has broken 40 m in front of a German, the way to his rear open, gives up
/// with `suppression` on him.
fn gives_up(suppression: f64) -> bool {
    let mut map = ArenaMap::flat(160, 20);
    map.patrol.clear();
    box_around(&mut map, 2, 10);
    let units = vec![
        soldier(1, 0, FRENCH, pt(60.5, 10.5), None),
        // A boxed-in friend keeps their side in the fight, and its rear to the West.
        soldier(2, 0, FRENCH, pt(2.5, 10.5), None),
        soldier(100, 1, "de-infantry-1914", pt(100.5, 10.5), None),
    ];
    let mut battle = Battle::new(scenario(map, 1, vec![], units)).unwrap();
    for u in battle.units_mut_for_test() {
        u.combat.set_attack_cooldown(1_000);
    }
    // Long enough to see the German.
    for _ in 0..(3.0 / STEP) as usize {
        battle.step();
    }
    with_morale(&mut battle, 1, |m| {
        m.morale = 5.0;
        m.suppression = suppression;
    });
    for _ in 0..(1.5 / STEP) as usize {
        battle.step();
    }
    assert!(unit_by_id(&battle, 1).is_broken());
    unit_by_id(&battle, 1).is_surrendered()
}

#[test]
fn a_broken_man_held_down_by_fire_gives_up_to_an_enemy_nearby() {
    assert!(gives_up(90.0), "under fire he cannot get away");
    assert!(!gives_up(0.0), "with nobody firing at him he runs");
}
