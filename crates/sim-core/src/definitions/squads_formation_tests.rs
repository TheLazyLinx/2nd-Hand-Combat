//! Squad template nations and drill-formation layouts: every template's soldiers (and gun) share
//! its nation; each rifle squad's formation layouts match the simulation's slot spacing, validate
//! at any facing, and are where the formation system keeps a squad placed in them, so a squad
//! deployed in a formation does not shuffle when the battle starts.

use super::squads::squad_templates;
use super::squads_tests::{place, template};
use crate::{battle::Battle, test_builders, types::*, validation::validate_scenario};

/// `t` laid out in its `formation` layout, with that formation in its doctrine.
fn in_formation(t: &SquadTemplate, formation: Formation) -> SquadTemplate {
    let layout = t
        .formations
        .iter()
        .find(|l| l.formation == formation)
        .unwrap_or_else(|| panic!("{} has a {formation:?} layout", t.id));
    let mut placed = t.clone();
    for (m, o) in placed.members.iter_mut().zip(&layout.offsets) {
        m.offset = *o;
    }
    placed.doctrine.formation = Some(formation);
    placed
}

#[test]
fn templates_carry_the_nation_of_their_soldiers_and_gun() {
    let catalog = crate::catalog();
    let nation_of_unit = |id: &str| {
        catalog
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap()
            .nation
            .clone()
    };
    for t in squad_templates() {
        assert!(t.nation.is_some(), "{} has a nation", t.id);
        for m in &t.members {
            assert_eq!(nation_of_unit(&m.definition_id), t.nation, "{}", t.id);
        }
        if let Some(gun) = &t.gun {
            let def = catalog
                .emplaced_weapons
                .iter()
                .find(|d| d.id == gun.definition_id)
                .unwrap();
            assert_eq!(def.nation, t.nation, "{} gun", t.id);
        }
    }
    let generic = catalog.units.iter().find(|u| u.id == "infantry").unwrap();
    assert_eq!(generic.nation, None);
}

#[test]
fn rifle_squads_offer_each_drill_formation_at_the_simulations_spacing() {
    for id in ["fr-escouade-1914", "de-gruppe-1914"] {
        let t = template(id);
        let formations: Vec<_> = t.formations.iter().map(|l| l.formation).collect();
        assert_eq!(
            formations,
            [Formation::Line, Formation::SkirmishLine, Formation::Column],
            "{id}"
        );
        for layout in &t.formations {
            assert_eq!(layout.offsets.len(), t.members.len(), "{id}");
        }
        let followers = |f: Formation| -> Vec<Point> {
            let l = in_formation(&t, f);
            l.members
                .iter()
                .filter(|m| !m.leader)
                .map(|m| m.offset)
                .collect()
        };
        // Line and skirmish line: one rank abreast, 1.5 m and 5 m between neighbours.
        for (f, interval) in [(Formation::Line, 1.5), (Formation::SkirmishLine, 5.0)] {
            let rank = followers(f);
            for pair in rank.windows(2) {
                assert!((pair[0].x - pair[1].x).abs() < 1e-9, "{id} {f:?} one rank");
                assert!(
                    ((pair[1].y - pair[0].y) - interval).abs() < 1e-9,
                    "{id} {f:?}"
                );
            }
        }
        // Column: two files 1.5 m apart, one behind the other along the facing.
        let column = followers(Formation::Column);
        let files: std::collections::BTreeSet<i64> = column
            .iter()
            .map(|p| (p.y * 100.0).round() as i64)
            .collect();
        assert_eq!(files.len(), 2, "{id} column has two files");
        let depth = column.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max)
            - column.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        assert!(depth > 5.0, "{id} column runs back along the facing");
    }
}

#[test]
fn formation_layouts_validate_on_open_ground_at_any_facing() {
    for id in ["fr-escouade-1914", "de-gruppe-1914"] {
        for f in [Formation::Line, Formation::SkirmishLine, Formation::Column] {
            for facing in [0.0, std::f64::consts::FRAC_PI_2, 2.4] {
                let mut s = test_builders::scenario(ArenaMap::flat(128, 80), vec![]);
                let t = in_formation(&template(id), f);
                place(&mut s, &t, 0, Point { x: 64.5, y: 40.5 }, facing, (1, 1, 1));
                let issues = validate_scenario(&s, false).issues;
                assert!(issues.is_empty(), "{id} {f:?} at {facing}: {issues:?}");
            }
        }
    }
}

/// Farthest any faction-0 soldier walks in the first 40 steps when `t` is deployed facing east
/// against a holding German squad.
fn largest_first_move(mut t: SquadTemplate) -> f64 {
    let mut s = test_builders::scenario(ArenaMap::flat(128, 80), vec![]);
    t.doctrine.mission = Some(Mission::Hold);
    place(&mut s, &t, 0, Point { x: 30.5, y: 40.5 }, 0.0, (1, 1, 1));
    let mut enemy = template("de-gruppe-1914");
    enemy.doctrine.mission = Some(Mission::Hold);
    let east = std::f64::consts::PI;
    place(
        &mut s,
        &enemy,
        1,
        Point { x: 120.5, y: 40.5 },
        east,
        (2, 20, 2),
    );
    let start: Vec<(u32, Point)> = s
        .units
        .iter()
        .filter(|u| u.faction == 0)
        .map(|u| (u.id, u.position))
        .collect();
    let mut battle = Battle::new(s).expect("scenario starts");
    for _ in 0..40 {
        battle.step();
    }
    let snapshot = battle.snapshot();
    start
        .iter()
        .map(|(id, from)| {
            let now = snapshot
                .units
                .iter()
                .find(|u| u.id == *id)
                .expect("soldier")
                .position;
            now.distance(*from)
        })
        .fold(0.0, f64::max)
}

/// A squad deployed in a formation layout, holding with that formation in its doctrine, is
/// already in its slots: nobody walks more than a step in the first seconds of the battle,
/// whereas the open-order line told to form column has to reform.
#[test]
fn a_squad_deployed_in_formation_starts_in_its_slots() {
    for f in [Formation::Line, Formation::SkirmishLine, Formation::Column] {
        let moved = largest_first_move(in_formation(&template("fr-escouade-1914"), f));
        assert!(
            moved < 1.0,
            "{f:?}: a soldier moved {moved:.2} m to his slot"
        );
    }
    let mut open_order_in_column = template("fr-escouade-1914");
    open_order_in_column.doctrine.formation = Some(Formation::Column);
    let moved = largest_first_move(open_order_in_column);
    assert!(
        moved > 1.0,
        "the open-order line reforms into column ({moved:.2} m)"
    );
}
