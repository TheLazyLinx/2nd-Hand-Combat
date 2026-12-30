//! What the survivors bring into the second of two linked battles (#238).

use super::*;
use crate::{
    battle::platoon_scene::*,
    definitions::STEP,
    morale::{Band, Edge},
    test_builders::{hold_soldier, scenario},
};

fn unit(b: &Battle, id: u32) -> &Unit {
    let found = b.units.iter().find(|u| u.placement.id == id);
    found.expect("man in the battle")
}

fn run(b: &mut Battle, seconds: f64) {
    for _ in 0..(seconds / STEP) as usize {
        b.step();
    }
}

/// Two lines of ten fight across open ground until three Frenchmen are down. Everything a Frenchman has at
/// the end he has at the start of the next battle, and nothing of the last fight's haste.
#[test]
fn every_man_starts_with_what_the_first_battle_left_him() {
    let line = |first: u32, side: u32, def: &'static str, x: f64| {
        (0..10).map(move |i| {
            let at = pt(x, 10.5 + 3.0 * f64::from(i));
            hold_soldier(first + i, side, def, at, (side == FR).then_some(FIRST))
        })
    };
    let units: Vec<UnitPlacement> = line(1, FR, "fr-infantry-1914", 10.5)
        .chain(line(21, DE, "de-infantry-1914", 90.5))
        .collect();
    let mut s = Scenario {
        time_limit: Some(300.0),
        ..scenario(ArenaMap::flat(110, 45), units)
    };
    s.groups = vec![group(FIRST, None, 1)];
    let mut b = Battle::new(s.clone()).expect("valid scenario");
    let down = |b: &Battle| {
        let own = b.units.iter().filter(|u| u.placement.faction == FR);
        own.filter(|u| !u.is_combat_effective()).count()
    };
    while down(&b) < 3 {
        b.step();
        assert!(!b.is_finished(), "too few fell");
    }
    b.scenario.time_limit = Some(b.elapsed());
    b.step();
    let record = b.engagement_record().unwrap();
    let next = resumed(&b, s);

    let men: Vec<&SoldierRecord> = record.fit_men(FR).collect();
    let ids: Vec<u32> = men.iter().map(|m| m.placement.id).collect();
    let own = || next.units.iter().filter(|u| u.placement.faction == FR);
    assert_eq!(own().map(|u| u.placement.id).collect::<Vec<_>>(), ids);
    assert!((1..10).contains(&ids.len()), "some fell and some did not");
    let mut rounds = (0, 0);
    let count = |s: &SoldierRecord| {
        let loose = s
            .inventory
            .count_item(crate::definitions::ww1::ITEM_8MM_LEBEL);
        loose + s.weapons.iter().map(|w| w.loaded).sum::<u32>()
    };
    for (was, u) in men.iter().zip(own()) {
        let id = u.placement.id;
        let now = SoldierRecord::of(u, 0);
        assert_eq!(format!("{:?}", now.vitals), format!("{:?}", was.vitals));
        assert_eq!(
            format!("{:?}", now.sustainment),
            format!("{:?}", was.sustainment)
        );
        assert_eq!(
            format!("{:?}", now.inventory),
            format!("{:?}", was.inventory)
        );
        assert_eq!(now.weapons, was.weapons, "man {id}");
        let (m, before) = (now.morale.unwrap(), was.morale.unwrap());
        assert_eq!(m.exertion, before.exertion);
        assert!(m.morale >= before.morale, "man {id}");
        rounds = (rounds.0 + count(was), rounds.1 + count(&now));

        let m = u.morale.as_ref().unwrap();
        assert_eq!((m.suppression, m.breaking_at), (0.0, None));
        assert!(u.combat.dressing.is_none() && u.nav.goal.is_none());
        assert!(u.perception.primary().is_none(), "man {id} knows of nobody");
    }
    assert_eq!(rounds.0, rounds.1);
    let fired = own().any(|u| u.combat.weapons[0].loaded < 9);
    assert!(fired, "nobody had fired");
    assert!(own().any(|u| u.sustainment.hydration < 100.0));
    assert!(next.units.iter().any(|u| u.placement.faction == DE));
}

/// A man caught reloading has filled his magazine from his own rounds, one who was not has the
/// magazine he had, and both can fire at once.
#[test]
fn a_reload_under_way_is_finished_before_the_next_battle() {
    let mut b = finished(platoon());
    let now = b.tick;
    for (id, until) in [(11, now + 40), (12, 0)] {
        edit(&mut b, id, |u| {
            u.combat.weapons[0].loaded = 3;
            u.combat.weapons[0].reload_until = until;
            u.combat.action_cooldown = until.saturating_sub(now);
        });
    }
    let loose = |b: &Battle, id| {
        let pack = &unit(b, id).inventory;
        pack.count_item(crate::definitions::ww1::ITEM_8MM_LEBEL)
    };
    let next = resumed(&b, second());
    for (id, loaded) in [(11, 8), (12, 3)] {
        let gun = &unit(&next, id).combat;
        assert_eq!(gun.weapons[0].loaded, loaded, "man {id}");
        assert!(gun.attack_ready() && gun.weapons[0].reload_until == 0);
        assert_eq!(loose(&next, id) + loaded, loose(&b, id) + 3, "man {id}");
    }
}

/// Two bleeding men, one of whom is bandaging himself, and a third at work on a comrade who is
/// out of the fight. What was begun is finished and uses up its bandage; nobody starts another.
#[test]
fn a_dressing_under_way_is_finished_before_the_next_battle() {
    use crate::definitions::ww1::ITEM_FIELD_DRESSING;
    let mut b = finished(platoon());
    let now = b.tick;
    let bleed = |u: &mut Unit, injury| {
        injure(u, injury);
        u.vitals.wounds.as_mut().unwrap().bleeding_rate = 0.5;
        u.vitals.hp = 50.0;
    };
    for id in [11, 12] {
        edit(&mut b, id, |u| bleed(u, InjuryState::LightlyWounded));
    }
    edit(&mut b, 14, |u| bleed(u, InjuryState::Incapacitated));
    let patient = b.units.iter().position(|u| u.placement.id == 14);
    let beside = unit(&b, 14).nav.position;
    edit(&mut b, 13, |u| u.nav.position = beside);
    for (id, on) in [(11, None), (13, patient)] {
        edit(&mut b, id, |u| {
            crate::wounds::dressing::begin(u, ITEM_FIELD_DRESSING, on, now);
        });
    }
    let next = resumed(&b, second());
    let bandages = |b: &Battle, id| unit(b, id).inventory.count_item(ITEM_FIELD_DRESSING);
    let bleeding = |id| unit(&next, id).is_bleeding();
    assert!(!bleeding(11) && unit(&next, 11).vitals.hp > 50.0);
    assert!(unit(&next, 11).combat.attack_ready());
    assert_eq!(bandages(&next, 11), bandages(&b, 11) - 1);
    assert!(bleeding(12) && unit(&next, 12).vitals.hp == 50.0);
    assert_eq!(bandages(&next, 12), bandages(&b, 12));

    // The third man used his comrade's own bandage, as he does in battle.
    assert_eq!(bandages(&next, 13), bandages(&b, 13));
    let record = b.engagement_record().unwrap();
    let fallen = record.soldiers.iter().find(|s| s.placement.id == 14);
    let fallen = fallen.unwrap();
    assert_eq!(fallen.vitals.wounds.unwrap().bleeding_rate, 0.0);
    assert_eq!(
        fallen.inventory.count_item(ITEM_FIELD_DRESSING),
        bandages(&b, 14) - 1
    );
}

/// Nine of 15 lost weigh as 4.5: the squad starts at 30%, and one more man is a whole fifteenth.
/// A squad cut down to three still counts against its 15.
#[test]
fn a_squads_earlier_losses_weigh_half_and_new_ones_in_full() {
    let mut b = finished(platoon());
    for id in (11..=19).chain(31..=42) {
        edit(&mut b, id, kill);
    }
    let mut next = resumed(&b, second());
    let share = |b: &Battle, id| b.morale.share_fallen_for_test(id);
    assert!((share(&next, FIRST) - 0.3).abs() < 1e-12);
    assert!((share(&next, SECOND) - 0.4).abs() < 1e-12);
    for id in [20, 43] {
        edit(&mut next, id, kill);
    }
    next.step();
    next.step();
    assert!((share(&next, FIRST) - 5.5 / 15.0).abs() < 1e-12);
    assert!((share(&next, SECOND) - 7.0 / 15.0).abs() < 1e-12);
}

/// Three men come out of the first battle within a hair of breaking. One squad lost nobody, one lost
/// nine of 15, and the third man had run and rallied in a squad all but wiped out.
#[test]
fn the_break_calms_the_men_as_far_as_their_losses_let_them() {
    // 23 has the weakest nerve of his squad.
    let frightened = |lost: usize, rallied: bool| {
        let mut b = finished(platoon());
        for id in (11..=25).filter(|&id| id != 23).take(lost) {
            edit(&mut b, id, kill);
        }
        edit(&mut b, 23, |u| {
            band(u, Band::Shaken, 21.0);
            u.morale.as_mut().unwrap().rallied = rallied.then_some(Rallied {
                tick: 900,
                share_fallen: 14.0 / 15.0,
            });
        });
        let mut next = resumed(&b, second());
        let m = unit(&next, 23).morale.as_ref().unwrap();
        let calm = (m.band, m.morale);
        // Nothing has happened yet, so nobody runs.
        run(&mut next, 2.0);
        assert!(next.units.iter().all(|u| !u.is_broken()));
        calm
    };
    assert_eq!(frightened(0, false), (Band::Steady, 80.0));
    let (worn, morale) = frightened(9, false);
    assert_eq!(worn, Band::Wary);
    assert!((40.0..70.0).contains(&morale), "{morale:.0}");
    let (spent, morale) = frightened(14, true);
    assert_eq!(spent, Band::Shaken);
    assert!((39.0..60.0).contains(&morale), "{morale:.0}");
}

/// He rallied when 13 of 15 had fallen, too many for the break to calm him, and nobody has fallen
/// since. After the regroup that is still so,
/// and the next man to fall counts against him in full.
#[test]
fn a_rallied_man_still_feels_later_losses() {
    let mut b = finished(platoon());
    for id in (11..=16).chain(19..=25) {
        edit(&mut b, id, kill);
    }
    edit(&mut b, 17, |u| {
        band(u, Band::Shaken, 40.0);
        u.morale.as_mut().unwrap().rallied = Some(Rallied {
            tick: 900,
            share_fallen: 13.0 / 15.0,
        });
    });
    let mut next = resumed(&b, second());
    let since = |b: &Battle| {
        let rallied = unit(b, 17).morale.as_ref().unwrap().rallied.unwrap();
        b.morale.share_fallen_for_test(FIRST) - rallied.share_fallen
    };
    assert!(since(&next).abs() < 1e-12);
    edit(&mut next, 18, kill);
    next.step();
    next.step();
    assert!((since(&next) - 1.0 / 15.0).abs() < 1e-12);
}

/// They stand near the east edge now, but the enemy is between them and it. A man who breaks runs
/// west, and a pit dug with no enemy known faces east.
#[test]
fn a_side_past_the_middle_of_the_map_still_runs_from_the_enemy() {
    let mut next = resumed(&finished(platoon()), second());
    assert_eq!(next.morale.retreat_edge(FR), Edge::MinX);
    assert_eq!(next.morale.retreat_edge(DE), Edge::MaxX);

    let start = unit(&next, 11).nav.position.x;
    edit(&mut next, 11, |u| band(u, Band::Broken, 0.0));
    run(&mut next, 10.0);
    let x = unit(&next, 11).nav.position.x;
    assert!(x < start - 5.0, "he went from {start:.1} to {x:.1}");

    run(&mut next, 50.0);
    let own = next.units.iter().filter(|u| u.placement.faction == FR);
    let pits: Vec<_> = own.filter_map(|u| u.combat.scrape).collect();
    assert!(!pits.is_empty(), "nobody dug in");
    for pit in pits {
        let (east, _) = pit.facing.expect("a facing");
        assert!(east > 0.9, "a pit faces {east:.2} east");
    }
}

/// The enemy comes from the other side in the second battle, so the way back is the other way too.
#[test]
fn the_side_chooses_its_way_back_anew() {
    let first = finished(platoon());
    assert_eq!(first.morale.retreat_edge(FR), Edge::MinX);
    let mut s = second();
    s.map.obstacles[0].x = 20;
    let german = s.units.iter_mut().find(|u| u.id == GERMAN).unwrap();
    german.position = pt(5.5, 60.5);
    let next = resumed(&first, s);
    assert_eq!(next.morale.retreat_edge(FR), Edge::MaxX);
    assert_eq!(next.morale.retreat_edge(DE), Edge::MinX);
    assert_eq!(next.morale.front(FR), (-1.0, 0.0));
}

/// Germans in the open within charging distance. The French attacked on Patrol with a charge
/// distance of 45 m. The survivors hold where they are put.
#[test]
fn nobody_leaves_a_defence_on_patrol_or_to_charge() {
    let mut first = platoon();
    first.map.patrol = vec![pt(60.5, 60.5), pt(100.5, 60.5)];
    first.factions[0].doctrine.mission = Some(Mission::Patrol);
    first.factions[0].doctrine.charge_distance = Some(45.0);
    for u in first.units.iter_mut().filter(|u| u.faction == FR) {
        u.doctrine = DoctrineOverrides::default();
    }
    let b = finished(first);
    let farthest = |mission: Mission, charge: f64| {
        let mut s = second();
        s.map.obstacles.clear();
        s.map.patrol = vec![pt(60.5, 60.5), pt(100.5, 60.5)];
        s.factions[0].doctrine.mission = Some(mission);
        s.factions[0].doctrine.charge_distance = Some(charge);
        let mut next = resumed(&b, s);
        let mut most: f64 = 0.0;
        for _ in 0..(20.0 / STEP) as usize {
            next.step();
            for u in next.units.iter().filter(|u| u.placement.faction == FR) {
                let (at, from) = (u.nav.position, u.placement.position);
                most = most.max((at.x - from.x).hypot(at.y - from.y));
            }
        }
        most
    };
    let held = farthest(Mission::Hold, 0.0);
    assert!(held < 3.0, "a man holding went {held:.1} m");
    let attacked = farthest(Mission::Patrol, 45.0);
    assert!(attacked > 10.0, "attackers went only {attacked:.1} m");
}

/// The lieutenant, a Veteran, falls, and his orderly takes over one tier lower. The orderly
/// commands the second battle, and is no Veteran or default Regular in it.
#[test]
fn whoever_took_over_command_keeps_it_with_the_experience_he_has() {
    use OfficerExperience::{Green, Regular, Veteran};
    let officers = |mut s: Scenario| {
        s.officer_mode = Some(OfficerModeConfig {
            player_faction: FR,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        });
        s
    };
    let command = |b: &Battle| b.orders.commander_now(&b.scenario, &b.units);
    for (tier, next_tier) in [(Veteran, Regular), (Regular, Green)] {
        let mut first = officers(platoon());
        first.units[0].officer_experience = Some(tier);
        let mut b = finished(first);
        let whole = resumed(&b, officers(second()));
        assert_eq!(command(&whole), Some((1, tier)));

        edit(&mut b, 1, kill);
        let mut next = resumed(&b, officers(second()));
        assert_eq!(command(&next), Some((2, next_tier)));
        assert_eq!(next.active_commander_id(), Some(2));
        next.step();
        assert_eq!(command(&next), Some((2, next_tier)));
    }
}

#[test]
fn one_squad_alone_can_fight_on() {
    let mut b = finished(platoon());
    for id in [1, 2, 60].into_iter().chain(31..=45) {
        edit(&mut b, id, kill);
    }
    let mut next = resumed(&b, second());
    assert_eq!(next.unit_count(), 16);
    run(&mut next, 5.0);
    assert!(!next.is_finished());
}

/// Every deployment that is not the survivors on good ground is refused, and the player can put it
/// right and start.
#[test]
fn a_bad_deployment_is_refused_and_the_record_can_still_be_used() {
    let mut b = finished(platoon());
    edit(&mut b, 12, kill);
    let record = b.engagement_record().unwrap();
    let before = format!("{record:?}");
    let good = record.muster(FR, second()).unwrap();
    let refused = |change: &dyn Fn(&mut Scenario)| {
        let mut s = good.clone();
        change(&mut s);
        Battle::resume(s, &record, FR).err().expect("refused")
    };
    let at = good.units.iter().position(|u| u.id == 11).unwrap();

    refused(&|s| s.units[at].position = pt(180.5, 60.5));
    refused(&|s| s.units[at].position = pt(-3.0, 60.5));
    refused(&|s| s.units[at].position = s.units[at + 1].position);
    refused(&|s| s.units.push(s.units[at].clone()));
    let missing = refused(&|s| {
        s.units.remove(at);
    });
    assert!(missing.contains("#11"), "{missing}");
    let returned = refused(&|s| {
        let mut dead = s.units[at].clone();
        dead.id = 12;
        s.units.push(dead);
    });
    assert!(returned.contains("#12"), "{returned}");

    assert_eq!(format!("{record:?}"), before);
    Battle::resume(good.clone(), &record, FR).expect("the good one starts");
}

/// A deployment cannot hand a man a new rifle, another squad or a rest.
#[test]
fn a_deployment_changes_only_a_mans_place_and_doctrine() {
    let mut b = finished(platoon());
    edit(&mut b, 11, |u| u.sustainment.hydration = 40.0);
    let record = b.engagement_record().unwrap();
    let mut s = record.muster(FR, second()).unwrap();
    let u = s.units.iter_mut().find(|u| u.id == 11).unwrap();
    u.group = Some(SECOND);
    u.definition_id = "fr-officer-1914".into();
    u.doctrine.engagement_distance = Some(77.0);
    u.position.x += 1.0;
    let position = u.position;
    let next = Battle::resume(s, &record, FR).unwrap();
    let man = unit(&next, 11);
    assert_eq!(man.placement.group, Some(FIRST));
    assert_eq!(man.placement.definition_id, "fr-infantry-1914");
    assert_eq!(man.sustainment.hydration, 40.0);
    assert_eq!(man.doctrine.engagement_distance, 77.0);
    assert_eq!(man.nav.position, position);
}

#[test]
fn the_same_survivors_fight_the_same_battle_again() {
    let b = finished(platoon());
    let fight = || {
        let mut s = second();
        s.map.obstacles.clear();
        let mut next = resumed(&b, s);
        run(&mut next, 10.0);
        format!("{:?}", next.snapshot())
    };
    assert_eq!(fight(), fight());
}
