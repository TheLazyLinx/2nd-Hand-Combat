//! Section and Zug template tests (H6): the French section fields 61 men and the German Zug 73,
//! each squad under its officer keeps its NCO, every soldier stands clear of the others in open
//! order and in every drill formation, and the whole platoon, placed as the web screens place it
//! (the officer's group with the squads as its subgroups), validates and starts a battle.

use super::squads_tests::{place, template};
use crate::{battle::Battle, test_builders, types::*, validation::validate_scenario};

/// Every soldier of `t` and its subsquads, in placement order.
fn soldiers(t: &SquadTemplate) -> Vec<&SquadMember> {
    t.members
        .iter()
        .chain(t.subsquads.iter().flat_map(|s| s.members.iter()))
        .collect()
}

/// `t` with each member at its `formation` layout offset (the officer's and each squad's), and
/// the formation in each squad's doctrine, as the screens deploy a platoon in a formation.
fn in_formation(t: &SquadTemplate, formation: Formation) -> SquadTemplate {
    let set = |members: &mut [SquadMember], layouts: &[SquadFormationLayout]| {
        let layout = layouts
            .iter()
            .find(|l| l.formation == formation)
            .unwrap_or_else(|| panic!("{} has a {formation:?} layout", t.id));
        for (m, o) in members.iter_mut().zip(&layout.offsets) {
            m.offset = *o;
        }
    };
    let mut placed = t.clone();
    set(&mut placed.members, &t.formations);
    for squad in &mut placed.subsquads {
        set(&mut squad.members, &squad.formations.clone());
        squad.doctrine.formation = Some(formation);
    }
    placed
}

/// `squad` as a template of its own, for `place`.
fn as_template(squad: &SubSquad) -> SquadTemplate {
    SquadTemplate {
        group_name: squad.group_name.clone(),
        members: squad.members.clone(),
        doctrine: squad.doctrine.clone(),
        ..template(&squad.template_id)
    }
}

/// `t` placed facing `facing_rad` at `anchor` for `faction`: the officer's group `root`, its
/// squads as groups `root + 1..` with `root` as their parent, soldiers numbered from `first_id`.
fn place_platoon(
    s: &mut Scenario,
    t: &SquadTemplate,
    faction: u32,
    anchor: Point,
    facing_rad: f64,
    (root, first_id): (u32, u32),
) {
    place(s, t, faction, anchor, facing_rad, (root, first_id, 0));
    let mut next_id = first_id + t.members.len() as u32;
    for (k, squad) in t.subsquads.iter().enumerate() {
        let gid = root + 1 + k as u32;
        place(
            s,
            &as_template(squad),
            faction,
            anchor,
            facing_rad,
            (gid, next_id, 0),
        );
        s.groups.last_mut().unwrap().parent = Some(root);
        next_id += squad.members.len() as u32;
    }
}

#[test]
fn the_french_section_fields_61_men_and_the_german_zug_73() {
    for (id, officer, squads, squad_size, nco, strength) in [
        (
            "fr-section-1914",
            "fr-officer-1914",
            4,
            15,
            "fr-nco-1914",
            61,
        ),
        ("de-zug-1914", "de-officer-1914", 8, 9, "de-nco-1914", 73),
    ] {
        let t = template(id);
        assert_eq!(soldiers(&t).len(), strength, "{id}");
        assert_eq!(t.members.len(), 1, "{id}: the officer's own group");
        assert!(t.members[0].leader && t.members[0].definition_id == officer);
        assert_eq!(t.subsquads.len(), squads, "{id}");
        for squad in &t.subsquads {
            assert_eq!(squad.members.len(), squad_size, "{id}");
            let leaders: Vec<_> = squad.members.iter().filter(|m| m.leader).collect();
            assert_eq!(leaders.len(), 1, "{id}");
            assert_eq!(
                leaders[0].definition_id, nco,
                "{id}: each squad led by its NCO"
            );
            let rifle_squads = ["fr-escouade-1914", "de-gruppe-1914"];
            assert!(rifle_squads.contains(&squad.template_id.as_str()), "{id}");
        }
    }
}

#[test]
fn platoon_soldiers_stand_apart_in_open_order_and_every_formation() {
    for id in ["fr-section-1914", "de-zug-1914"] {
        let t = template(id);
        let formations: Vec<_> = t.formations.iter().map(|l| l.formation).collect();
        assert_eq!(
            formations,
            [Formation::Line, Formation::SkirmishLine, Formation::Column],
            "{id} offers its squads' drill formations"
        );
        let layouts =
            std::iter::once(t.clone()).chain(formations.iter().map(|&f| in_formation(&t, f)));
        for placed in layouts {
            let all = soldiers(&placed);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    assert!(
                        a.offset.distance(b.offset) >= 0.5,
                        "{id}: soldiers at {:?} and {:?} overlap",
                        a.offset,
                        b.offset
                    );
                }
            }
        }
    }
}

#[test]
fn a_placed_platoon_validates_and_starts_under_its_officer() {
    for id in ["fr-section-1914", "de-zug-1914"] {
        let t = template(id);
        let mut variants = vec![t.clone()];
        variants.extend(t.formations.iter().map(|l| in_formation(&t, l.formation)));
        for placed in variants {
            for facing in [0.0, std::f64::consts::FRAC_PI_2, 2.4] {
                let mut s = test_builders::scenario(ArenaMap::flat(384, 256), vec![]);
                place_platoon(
                    &mut s,
                    &placed,
                    0,
                    Point { x: 192.5, y: 128.5 },
                    facing,
                    (1, 1),
                );
                let issues = validate_scenario(&s, false).issues;
                assert!(issues.is_empty(), "{id} at {facing}: {issues:?}");
            }
        }
        let mut s = test_builders::scenario(ArenaMap::flat(384, 256), vec![]);
        place_platoon(&mut s, &t, 0, Point { x: 192.5, y: 128.5 }, 0.0, (1, 1));
        // An enemy Gruppe in the far corner, so the battle has two sides.
        let enemy = template("de-gruppe-1914");
        let corner = Point { x: 370.5, y: 20.5 };
        place(
            &mut s,
            &enemy,
            1,
            corner,
            std::f64::consts::PI,
            (100, 500, 0),
        );
        let battle = Battle::new(s).expect("a placed platoon starts");
        assert_eq!(
            battle.acting_leader(1),
            Some(1),
            "{id}: the officer leads the platoon"
        );
        for k in 0..t.subsquads.len() as u32 {
            let squad = 2 + k;
            let leader = battle
                .acting_leader(squad)
                .expect("each squad has a leader");
            let unit = battle
                .units_for_test()
                .iter()
                .find(|u| u.placement.id == leader)
                .unwrap();
            assert_eq!(unit.placement.group, Some(squad));
            assert!(unit.placement.definition_id.ends_with("nco-1914"));
        }
    }
}
