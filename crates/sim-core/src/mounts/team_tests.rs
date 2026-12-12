//! Five-man 1914 MG teams and deliberate setup (ADR 0029): each role's kit and training, the order
//! in which a team replaces its gunner and loader, and uprooting a gun taking far longer than
//! turning it.

use super::spec::{mount_spec, MG_08, ST_ETIENNE_1907};
use super::tests::{crew_unit, mg_scenario};
use crate::{
    definitions::{
        ww1::{DE_MG_TEAM, FR_MG_TEAM, ITEM_792_MAUSER, ITEM_8MM_LEBEL, ITEM_BINOCULARS},
        STEP,
    },
    types::*,
    unit::Unit,
    Battle,
};

fn soldier(def: &str) -> Unit {
    Unit::new(crew_unit(
        1,
        0,
        def,
        Point { x: 10.5, y: 10.5 },
        None,
        vec![],
    ))
}

fn held(def: &str) -> Option<&'static str> {
    soldier(def).inventory.held_weapon_spec().map(|w| w.id)
}

/// Authored kit, before any rounds are loaded into a held weapon's magazine.
fn carries(def: &str, item: crate::inventory::ItemId, n: u32) -> bool {
    soldier(def).def.default_loadout.contains(&(item, n))
}

fn trained(def: &str) -> bool {
    soldier(def).has_proficiency(WeaponProficiency::HeavyMg)
}

#[test]
fn the_german_team_carries_the_pistole_08_and_its_leader_the_glasses() {
    for def in DE_MG_TEAM {
        assert_eq!(held(def), Some("p08-luger"), "{def}");
    }
    let [leader, gunner, helper, ammo, _] = DE_MG_TEAM;
    assert_eq!(soldier(leader).inventory.count_item(ITEM_BINOCULARS), 1);
    assert!(
        !trained(leader),
        "the Gewehrführer observes; gunner and helper serve the gun"
    );
    assert!(trained(gunner) && trained(helper));
    assert!(!trained(ammo));
    assert!(carries(ammo, ITEM_792_MAUSER, 500));
}

#[test]
fn the_french_team_carries_revolvers_forward_and_carbines_behind() {
    let [chef, tireur, chargeur, aide, pourvoyeur] = FR_MG_TEAM;
    for def in [chef, tireur, chargeur] {
        assert_eq!(held(def), Some("m1892-revolver"), "{def}");
    }
    for def in [aide, pourvoyeur] {
        assert_eq!(held(def), Some("berthier-1892"), "{def}");
    }
    assert!(trained(tireur) && trained(chargeur) && trained(aide));
    assert!(!trained(chef) && !trained(pourvoyeur));
    assert!(carries(pourvoyeur, ITEM_8MM_LEBEL, 288));
}

/// A team (`team`, leader first) on `gun` at the presets' spots, facing +x, and an enemy kept
/// alive behind a wall so the battle runs on.
fn team_battle(team: [&str; 5], gun: &str) -> Battle {
    let mut map = ArenaMap::flat(140, 60);
    map.obstacles.push(Obstacle {
        x: 100,
        y: 0,
        width: 1,
        height: 60,
        height_metres: 3.0,
    });
    let gun_at = Point { x: 40.5, y: 30.5 };
    let spots = [
        (-1.8, -1.6),
        (0.0, 0.0),
        (-0.9, 0.8),
        (-0.9, -0.8),
        (-2.34, 0.0),
    ];
    let mut units: Vec<UnitPlacement> = team
        .iter()
        .zip(spots)
        .enumerate()
        .map(|(k, (def, (dx, dy)))| {
            let at = Point {
                x: gun_at.x + dx,
                y: gun_at.y + dy,
            };
            crew_unit(1 + k as u32, 0, def, at, Some(1), vec![])
        })
        .collect();
    units.push(crew_unit(
        20,
        1,
        "fr-officer-1914",
        Point { x: 130.5, y: 30.5 },
        None,
        vec![],
    ));
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        standing_plan: None,
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 7,
        definition_id: gun.into(),
        position: gun_at,
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 250,
        assigned_group: Some(1),
        ranged_in: None,
    }];
    let mut sc = mg_scenario(map, 5, units, groups, mounts, None);
    sc.factions[1].doctrine.mission = Some(Mission::Hold);
    Battle::new(sc).expect("team scenario starts")
}

/// Unit IDs of the gun's gunner and loader.
fn gun_crew(battle: &Battle) -> (Option<u32>, Option<u32>) {
    let m = &battle.mounts_for_test()[0];
    let id = |i: Option<usize>| i.map(|i| battle.units_for_test()[i].placement.id);
    (id(m.gunner), id(m.loader))
}

fn kill(battle: &mut Battle, id: u32) {
    let u = battle
        .units_mut_for_test()
        .iter_mut()
        .find(|u| u.placement.id == id)
        .expect("unit");
    u.vitals.hp = 0.0;
    u.combat.behavior = Behavior::Dead;
}

fn run(battle: &mut Battle, ticks: u32) {
    for _ in 0..ticks {
        battle.step();
    }
}

#[test]
fn a_french_team_hands_the_gun_down_its_trained_men_before_the_rest() {
    let mut battle = team_battle(FR_MG_TEAM, "st-etienne-1907");
    run(&mut battle, 2);
    // IDs 1–5: chef de pièce, tireur, chargeur, aide-chargeur, pourvoyeur.
    assert_eq!(
        gun_crew(&battle),
        (Some(2), Some(3)),
        "tireur lays, chargeur loads"
    );
    kill(&mut battle, 2);
    run(&mut battle, 40);
    assert_eq!(
        gun_crew(&battle),
        (Some(3), Some(4)),
        "the chargeur steps up"
    );
    kill(&mut battle, 3);
    run(&mut battle, 40);
    let (gunner, loader) = gun_crew(&battle);
    assert_eq!(
        gunner,
        Some(4),
        "the aide-chargeur, the last trained man, takes the gun"
    );
    assert!(
        matches!(loader, Some(1 | 5)),
        "then anyone of the team loads: {loader:?}"
    );
}

#[test]
fn a_german_team_with_both_trained_men_down_still_serves_its_gun() {
    let mut battle = team_battle(DE_MG_TEAM, "mg-08");
    run(&mut battle, 2);
    // IDs 1–5: Gewehrführer, gunner, helper, two ammunition bearers.
    assert_eq!(gun_crew(&battle), (Some(2), Some(3)));
    kill(&mut battle, 2);
    run(&mut battle, 40);
    let (gunner, loader) = gun_crew(&battle);
    assert_eq!(gunner, Some(3), "the helper takes the gun");
    assert!(matches!(loader, Some(1 | 4 | 5)), "{loader:?}");
    kill(&mut battle, 3);
    run(&mut battle, 40);
    let (gunner, _) = gun_crew(&battle);
    assert!(
        matches!(gunner, Some(1 | 4 | 5)),
        "an untrained man takes the gun: {gunner:?}"
    );
}

#[test]
fn uprooting_a_gun_is_a_commitment_and_turning_it_is_quick() {
    for (spec, setup, pack) in [
        (&MG_08, 25.0..=30.0, 25.0..=30.0),
        (&ST_ETIENNE_1907, 20.0..=25.0, 20.0..=25.0),
    ] {
        assert!(setup.contains(&spec.setup_seconds), "{} setup", spec.id);
        assert!(pack.contains(&spec.pack_seconds), "{} pack", spec.id);
        assert!(
            (3.5..=4.0).contains(&spec.pivot_seconds),
            "{} pivot",
            spec.id
        );
        assert!(spec.pack_seconds >= 5.0 * spec.pivot_seconds, "{}", spec.id);
    }
    assert!(mount_spec("mg-08").is_some_and(|s| s.cyclic_rpm == 480));
    assert!(mount_spec("st-etienne-1907").is_some_and(|s| s.cyclic_rpm == 400));
}

#[test]
fn a_trained_team_takes_its_spec_times_to_turn_pack_and_set_up_the_mg_08() {
    let mut battle = team_battle(DE_MG_TEAM, "mg-08");
    run(&mut battle, 2);
    let state_ticks = |battle: &mut Battle, until: MountStateKind, limit: u32| {
        let mut counts = [0u32; 3]; // pivoting, packing, setting up
        for _ in 0..limit {
            battle.step();
            match battle.mounts_for_test()[0].state.kind() {
                MountStateKind::Pivoting => counts[0] += 1,
                MountStateKind::Packing => counts[1] += 1,
                MountStateKind::SettingUp => counts[2] += 1,
                kind if kind == until && counts.iter().any(|&c| c > 0) => return counts,
                _ => {}
            }
        }
        panic!("the mount never reached {until:?}: {counts:?}");
    };
    let ticks = |s: f64| (s / STEP).round() as u32;
    battle.mounts_mut_for_test()[0].orient_order = Some(std::f64::consts::FRAC_PI_2);
    let [pivot, _, _] = state_ticks(&mut battle, MountStateKind::Emplaced, 400);
    assert!(
        pivot.abs_diff(ticks(MG_08.pivot_seconds)) <= 1,
        "pivot {pivot}"
    );
    let to = Point { x: 50.5, y: 30.5 };
    battle.mounts_mut_for_test()[0].relocate_order = Some((to, 0.0));
    let [_, pack, setup] = state_ticks(&mut battle, MountStateKind::Emplaced, 3000);
    assert!(pack.abs_diff(ticks(MG_08.pack_seconds)) <= 1, "pack {pack}");
    assert!(
        setup.abs_diff(ticks(MG_08.setup_seconds)) <= 1,
        "setup {setup}"
    );
}
