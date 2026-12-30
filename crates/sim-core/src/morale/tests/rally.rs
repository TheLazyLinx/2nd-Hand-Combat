//! Getting their nerve back (ADR 0014, amendment of 24 December 2026), with the 1914 French
//! infantry spec: broken men rally on any unbroken leader, a section feels the loss of its leader
//! once, and the Shaken men of a worn-down section grow Wary.

use super::*;
use crate::{decisions::Decision, morale::stay_where_rallied, morale::Band};

const FRENCH: &str = "fr-infantry-1914";
/// The man each test watches, of section 1.
const MAN: u32 = 5;
/// The leader of section 2, alone.
const OTHER_LEADER: u32 = 20;

fn section(id: u32, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Section {id}"),
        faction: 0,
        parent: None,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

/// Section 1 (men 1 to 8, led by 1) on open ground with its rear to the West, the leader of
/// section 2 at `other_x`, and the German boxed in out of sight. So is a
/// friend who leads nobody and keeps the side in the fight. Long enough has passed for
/// everyone to count as out of contact.
fn battle(other_x: f64) -> Battle {
    let mut map = ArenaMap::flat(200, 200);
    map.patrol.clear();
    box_around(&mut map, 190, 100);
    box_around(&mut map, 100, 20);
    let mut units: Vec<UnitPlacement> = (0..8)
        .map(|k| {
            let at = pt(60.5 + 2.0 * f64::from(k), 100.5);
            soldier(k + 1, 0, FRENCH, at, Some(1))
        })
        .collect();
    units.push(soldier(OTHER_LEADER, 0, FRENCH, pt(other_x, 98.5), Some(2)));
    units.push(soldier(30, 0, FRENCH, pt(100.5, 20.5), None));
    units.push(soldier(100, 1, "de-infantry-1914", pt(190.5, 100.5), None));
    let groups = vec![section(1, 1), section(2, OTHER_LEADER)];
    let mut battle = Battle::new(scenario(map, 1, groups, units)).unwrap();
    run(&mut battle, 6.0);
    battle
}

fn run(battle: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP) as usize {
        battle.step();
    }
}

fn kill(battle: &mut Battle, id: u32) {
    let units = battle.units_mut_for_test();
    let man = units.iter_mut().find(|u| u.placement.id == id).unwrap();
    man.vitals.hp = 0.0;
}

fn break_man(battle: &mut Battle, id: u32) {
    with_morale(battle, id, |m| m.morale = 5.0);
    run(battle, 1.2);
    assert!(unit_by_id(battle, id).is_broken(), "man {id} breaks");
}

/// Every man of section 1 breaks, so none can lead another.
fn break_section(battle: &mut Battle) {
    for id in 1..=8 {
        with_morale(battle, id, |m| m.morale = 5.0);
    }
    run(battle, 1.2);
    for id in 1..=8 {
        assert!(unit_by_id(battle, id).is_broken(), "man {id} breaks");
    }
}

#[test]
fn a_broken_man_stops_by_any_unbroken_leader_and_rallies_shaken() {
    let mut near = battle(62.5);
    break_section(&mut near);
    run(&mut near, 1.0);
    let stopped_at = unit_by_id(&near, MAN).nav.position;
    run(&mut near, 24.0);
    let man = unit_by_id(&near, MAN);
    assert_eq!(morale_of(&near, MAN).kind(), MoraleStateKind::Shaken);
    assert!(
        man.nav.position.distance(stopped_at) < 0.5,
        "he stopped by the leader instead of running on"
    );

    // The same rout with the leader out of earshot, on the far side of the men.
    let mut far = battle(120.5);
    break_section(&mut far);
    run(&mut far, 24.0);
    let man = unit_by_id(&far, MAN);
    assert!(man.is_broken(), "nobody steadies him");
    assert!(man.nav.position.x < stopped_at.x - 20.0, "he runs on");
}

#[test]
fn a_broken_man_in_sight_of_the_enemy_does_not_stop() {
    let mut battle = battle(62.5);
    break_section(&mut battle);
    let started_at = unit_by_id(&battle, MAN).nav.position.x;
    for _ in 0..(5.0 / STEP) as usize {
        let tick = battle.tick();
        for u in battle.units_mut_for_test() {
            u.perception.last_contact = tick;
        }
        battle.step();
        assert!(!unit_by_id(&battle, MAN).heeds_leader());
    }
    assert!(unit_by_id(&battle, MAN).nav.position.x < started_at - 5.0);
}

#[test]
fn a_man_of_a_shattered_section_still_rallies_but_comes_back_fragile() {
    let mut battle = battle(62.5);
    for id in [1, 2, 3, 4, 6, 7, 8] {
        kill(&mut battle, id);
    }
    run(&mut battle, 1.2);
    assert!(unit_by_id(&battle, MAN).is_broken(), "seven of eight lost");
    // The sight of it broke the other leader too; he is the one who has kept his head.
    with_morale(&mut battle, OTHER_LEADER, |m| {
        m.morale = m.spec.base_morale;
        m.band = Band::Steady;
    });
    run(&mut battle, 30.0);
    let man = morale_of(&battle, MAN);
    assert_eq!(man.kind(), MoraleStateKind::Shaken);
    assert!(
        man.morale <= man.spec.rally_morale + 1e-9,
        "no more than it takes to rally: {}",
        man.morale
    );
}

#[test]
fn a_rallied_man_stays_until_he_is_calmer_or_gets_a_new_order() {
    let mut battle = battle(62.5);
    break_section(&mut battle);
    run(&mut battle, 24.0);
    let forward = || Decision::move_to(Behavior::Advancing, pt(100.5, 100.5), None, 0, None);
    let goes = |battle: &Battle, delivered| {
        stay_where_rallied(forward(), unit_by_id(battle, MAN), delivered)
            .goal
            .is_some()
    };
    let rallied = morale_of(&battle, MAN).rallied.expect("he rallied").tick;
    assert!(!goes(&battle, None), "not of his own accord");
    assert!(!goes(&battle, Some(rallied - 1)), "nor on an old order");
    assert!(goes(&battle, Some(rallied + 1)), "but on a new one");
    with_morale(&mut battle, MAN, |m| m.band = Band::Steady);
    assert!(goes(&battle, None), "and once he is steady again");
}

/// Morale man `MAN` loses when man `id` dies.
fn loss_when_killed(battle: &mut Battle, id: u32) -> f64 {
    let before = morale_of(battle, MAN).morale;
    kill(battle, id);
    battle.step();
    battle.step();
    before - morale_of(battle, MAN).morale
}

#[test]
fn a_section_feels_the_loss_of_a_leader_who_ran_only_once() {
    let mut led = battle(120.5);
    break_man(&mut led, 1);
    let leader_who_ran = loss_when_killed(&mut led, 1);

    let mut other = battle(120.5);
    break_man(&mut other, 1);
    break_man(&mut other, 2);
    let man_who_ran = loss_when_killed(&mut other, 2);
    assert!(
        (leader_who_ran - man_who_ran).abs() < 1.0,
        "his death costs what any man's does: {leader_who_ran:.2} against {man_who_ran:.2}"
    );

    // A leader who rallied leads again, and is lost again.
    let mut back = battle(62.5);
    break_man(&mut back, 1);
    run(&mut back, 24.0);
    assert!(!unit_by_id(&back, 1).is_broken(), "he rallied");
    let leader_who_came_back = loss_when_killed(&mut back, 1);
    assert!(
        leader_who_came_back > leader_who_ran + 3.0,
        "{leader_who_came_back:.2} against {leader_who_ran:.2}"
    );
}

#[test]
fn shaken_men_of_a_worn_section_grow_wary_but_never_steady() {
    let mut battle = battle(120.5);
    kill(&mut battle, 7);
    kill(&mut battle, 8);
    with_morale(&mut battle, MAN, |m| m.morale = 45.0);
    battle.step();
    battle.step();
    assert_eq!(morale_of(&battle, MAN).kind(), MoraleStateKind::Shaken);
    run(&mut battle, 30.0);
    assert_eq!(morale_of(&battle, MAN).kind(), MoraleStateKind::Wary);
    run(&mut battle, 60.0);
    assert_eq!(morale_of(&battle, MAN).kind(), MoraleStateKind::Wary);

    let aim = |battle: &Battle| shooter_modifiers(unit_by_id(battle, MAN), 1.0, 0).morale;
    let spec = morale_of(&battle, MAN).spec;
    assert!(aim(&battle) > 1.0 && aim(&battle) < spec.shaken_aim_multiplier);
    let refuses = |battle: &Battle| {
        crate::orders::compliance::charge_balk_event(unit_by_id(battle, MAN), true).0
    };
    assert!(!refuses(&battle), "he still charges when told to");

    // Losing his nerve again shakes him again.
    with_morale(&mut battle, MAN, |m| m.morale -= 15.0);
    battle.step();
    assert_eq!(morale_of(&battle, MAN).kind(), MoraleStateKind::Shaken);
    assert!(refuses(&battle), "but not once he is shaken");
}

#[test]
fn a_shaken_man_of_an_unworn_section_recovers_to_steady() {
    let mut battle = battle(120.5);
    with_morale(&mut battle, MAN, |m| m.morale = 45.0);
    let mut states = vec![];
    for _ in 0..(30.0 / STEP) as usize {
        battle.step();
        let kind = morale_of(&battle, MAN).kind();
        if states.last() != Some(&kind) {
            states.push(kind);
        }
    }
    assert_eq!(states, [MoraleStateKind::Shaken, MoraleStateKind::Steady]);
}
