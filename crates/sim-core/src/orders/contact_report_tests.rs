//! Tests for `contact_reports`: however many squads report at once, every enemy they know of reaches
//! the commander, and a report that would tell him nothing new is not sent.

use super::*;
use crate::{
    battle::Battle,
    test_builders::{hold_soldier, scenario},
    unit::{Body, ContactReport},
};

fn contact(enemy_id: u32, observed_tick: u32) -> ContactReport {
    let at = Point { x: 30.5, y: 30.5 };
    ContactReport {
        enemy_id,
        enemy_faction: 1,
        position: at,
        body: Body::upright(crate::definitions::unit_spec("de-infantry-1914").unwrap()),
        observed_tick,
        hops: 1,
        error_radius: 0.0,
    }
}

/// What a man told of `enemies` at `tick` remembers.
fn memory(enemies: &[u32], tick: u32) -> crate::unit::PerceptionMemory {
    let mut memory = crate::unit::PerceptionMemory::default();
    for &id in enemies {
        memory.receive_report(tick, &contact(id, tick));
    }
    memory
}

#[test]
fn the_last_of_many_squads_to_report_is_heard_too() {
    // Officer 1, and ten squads of one leader each some 150 m away, far from any enemy.
    let mut map = ArenaMap::flat(200, 200);
    map.patrol.clear();
    let mut units = vec![hold_soldier(1, 0, "fr-officer-1914", pt(10.5, 10.5), None)];
    let mut groups = vec![];
    for k in 0..10u32 {
        let at = pt(160.5, 10.5 + 10.0 * f64::from(k));
        units.push(hold_soldier(2 + k, 0, "fr-infantry-1914", at, Some(10 + k)));
        groups.push(GroupDefinition {
            id: 10 + k,
            name: format!("Squad {k}"),
            faction: 0,
            parent: None,
            leader: Some(2 + k),
            doctrine: DoctrineOverrides::default(),
            standing_plan: None,
        });
    }
    units.push(hold_soldier(
        99,
        1,
        "de-infantry-1914",
        pt(10.5, 199.0),
        None,
    ));
    map.obstacles.push(Obstacle {
        x: 0,
        y: 150,
        width: 200,
        height: 1,
        height_metres: 4.0,
    });
    let mut b = Battle::new(Scenario {
        groups,
        officer_mode: Some(OfficerModeConfig {
            player_faction: 0,
            commander_unit_id: Some(1),
            allow_all_seeing_viewer: false,
        }),
        ..scenario(map, units)
    })
    .unwrap();
    // Every squad knows the same thirty enemies, and the last one a man nobody else has seen.
    let tick = b.tick();
    for (i, u) in b.units_mut_for_test()[1..11].iter_mut().enumerate() {
        for id in (1000..1030).chain((i == 9).then_some(2000)) {
            u.perception.receive_report(tick, &contact(id, tick));
        }
    }
    for _ in 0..1400 {
        b.step();
    }
    let told: Vec<u32> = b
        .viewer_contacts(&Viewer::Commander { unit_id: 1 })
        .iter()
        .map(|c| c.enemy_id)
        .collect();
    assert_eq!(told.len(), 31, "{told:?}");
    assert!(told.contains(&2000));
}

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[test]
fn only_a_report_that_adds_something_travels() {
    let mut reports = ContactReports::default();
    reports.send(memory(&[7], 10).threats_slice(), 100);
    reports.send(memory(&[7], 10).threats_slice(), 120);
    assert_eq!(reports.pending.len(), 1, "the same news, later");
    reports.send(memory(&[7], 10).threats_slice(), 60);
    assert_eq!(reports.pending.len(), 2, "the same news, sooner");
    reports.send(memory(&[7], 11).threats_slice(), 140);
    assert_eq!(reports.pending.len(), 3, "newer news");

    let observed = |reports: &ContactReports| reports.viewer_contacts(200)[0].observed_tick;
    reports.deliver(60);
    assert_eq!(observed(&reports), 10);
    reports.deliver(140);
    assert_eq!(observed(&reports), 11);
    assert!(!reports.on_the_way());
}
