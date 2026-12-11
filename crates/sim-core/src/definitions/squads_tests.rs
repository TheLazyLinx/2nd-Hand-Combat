//! Squad template tests: every template names known definitions and one leader, a placed template
//! passes scenario validation on open ground at any facing, rifle squads keep their historical
//! strength, a placed heavy MG team crews its own gun once the battle starts, and a rifle squad
//! crews a gun assigned to it.

use super::squads::squad_templates;
use crate::{
    battle::Battle, definitions::unit_spec, mounts::mount_spec, test_builders, types::*,
    validation::validate_scenario,
};

/// `template` placed as the web screens place it: anchored at `anchor`, rotated to `facing_rad`,
/// as group `group_id` of `faction` with soldiers numbered from `first_id` and its gun as `gun_id`.
pub(super) fn place(
    scenario: &mut Scenario,
    template: &SquadTemplate,
    faction: u32,
    anchor: Point,
    facing_rad: f64,
    ids: (u32, u32, u32),
) {
    let (group_id, first_id, gun_id) = ids;
    let (sin, cos) = facing_rad.sin_cos();
    let local = |o: Point| Point {
        x: anchor.x + o.x * cos - o.y * sin,
        y: anchor.y + o.x * sin + o.y * cos,
    };
    let mut leader = None;
    for (k, m) in template.members.iter().enumerate() {
        let id = first_id + k as u32;
        if m.leader {
            leader = Some(id);
        }
        scenario.units.push(UnitPlacement {
            id,
            faction,
            definition_id: m.definition_id.clone(),
            position: local(m.offset),
            group: Some(group_id),
            ..Default::default()
        });
    }
    scenario.groups.push(GroupDefinition {
        id: group_id,
        name: template.group_name.clone(),
        faction,
        leader,
        doctrine: template.doctrine.clone(),
        ..Default::default()
    });
    if let Some(gun) = &template.gun {
        scenario.emplaced_weapons.push(EmplacedWeaponPlacement {
            id: gun_id,
            definition_id: gun.definition_id.clone(),
            position: local(gun.offset),
            facing_rad,
            initial_state: MountStateKind::Emplaced,
            initial_faction: Some(faction),
            ammo_rounds: gun.ammo_rounds,
            assigned_group: Some(group_id),
            ranged_in: Some(false),
        });
    }
}

pub(super) fn template(id: &str) -> SquadTemplate {
    squad_templates()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| panic!("template {id} exists"))
}

#[test]
fn templates_name_known_definitions_one_leader_and_spaced_soldiers() {
    let templates = squad_templates();
    assert!(!templates.is_empty());
    for t in &templates {
        assert_eq!(t.members.iter().filter(|m| m.leader).count(), 1, "{}", t.id);
        for m in &t.members {
            assert!(
                unit_spec(&m.definition_id).is_some(),
                "{}: {}",
                t.id,
                m.definition_id
            );
        }
        if let Some(gun) = &t.gun {
            assert!(mount_spec(&gun.definition_id).is_some(), "{}", t.id);
            assert!(gun.ammo_rounds > 0, "{}", t.id);
        }
        for (i, a) in t.members.iter().enumerate() {
            for b in &t.members[i + 1..] {
                assert!(
                    a.offset.distance(b.offset) >= 0.5,
                    "{} soldiers overlap",
                    t.id
                );
            }
        }
    }
    let ids: std::collections::HashSet<_> = templates.iter().map(|t| &t.id).collect();
    assert_eq!(ids.len(), templates.len(), "template ids are unique");
}

#[test]
fn rifle_squads_keep_their_1914_strength() {
    assert_eq!(template("fr-escouade-1914").members.len(), 15);
    assert_eq!(template("de-gruppe-1914").members.len(), 9);
}

#[test]
fn every_template_placed_on_open_ground_validates_at_any_facing() {
    for (k, t) in squad_templates().iter().enumerate() {
        for facing in [0.0, std::f64::consts::FRAC_PI_2, 2.4] {
            let mut s = test_builders::scenario(ArenaMap::flat(128, 80), vec![]);
            place(&mut s, t, 0, Point { x: 64.5, y: 40.5 }, facing, (1, 1, 1));
            let issues = validate_scenario(&s, false).issues;
            assert!(issues.is_empty(), "{} #{k} at {facing}: {issues:?}", t.id);
        }
    }
}

#[test]
fn placed_mg_team_crews_its_gun_when_the_battle_starts() {
    let mut s = test_builders::scenario(ArenaMap::flat(128, 80), vec![]);
    place(
        &mut s,
        &template("fr-mg-team-1914"),
        0,
        Point { x: 20.5, y: 40.5 },
        0.0,
        (1, 1, 1),
    );
    place(
        &mut s,
        &template("de-gruppe-1914"),
        1,
        Point { x: 110.5, y: 40.5 },
        std::f64::consts::PI,
        (2, 10, 2),
    );
    let mut battle = Battle::new(s).expect("template scenario starts");
    for _ in 0..40 {
        battle.step();
    }
    let gun = &battle.snapshot().emplaced_weapons[0];
    assert_eq!(gun.faction, Some(0));
    assert_eq!(gun.assigned_group, Some(1));
    let gunner = gun.gunner_id.expect("the team mans its gun");
    assert!(
        (1..=3).contains(&gunner),
        "gunner {gunner} is one of the team"
    );
}

/// A heavy MG set down for a rifle squad (Skirmish "Heavy weapons"): the squad's soldiers within
/// `Catalog::gun_crew_radius` walk to it and crew it, though none is a trained gunner.
#[test]
fn rifle_squad_crews_a_gun_assigned_to_it_within_the_crew_radius() {
    let mut s = test_builders::scenario(ArenaMap::flat(128, 80), vec![]);
    place(
        &mut s,
        &template("fr-escouade-1914"),
        0,
        Point { x: 20.5, y: 40.5 },
        0.0,
        (1, 1, 1),
    );
    let radius = crate::catalog().gun_crew_radius;
    s.emplaced_weapons.push(EmplacedWeaponPlacement {
        id: 1,
        definition_id: "st-etienne-1907".into(),
        // East of the squad's line, nearer to it than the crew radius.
        position: Point {
            x: 20.5 + radius - 4.0,
            y: 40.5,
        },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 1200,
        assigned_group: Some(1),
        ranged_in: Some(false),
    });
    place(
        &mut s,
        &template("de-gruppe-1914"),
        1,
        Point { x: 110.5, y: 40.5 },
        std::f64::consts::PI,
        (2, 20, 2),
    );
    let issues = validate_scenario(&s, true).issues;
    assert!(issues.is_empty(), "{issues:?}");
    let mut battle = Battle::new(s).expect("scenario starts");
    for _ in 0..200 {
        battle.step();
    }
    let gun = &battle.snapshot().emplaced_weapons[0];
    let gunner = gun.gunner_id.expect("the rifle squad mans the gun");
    assert!(
        (1..=15).contains(&gunner),
        "gunner {gunner} is a soldier of the escouade"
    );
}
