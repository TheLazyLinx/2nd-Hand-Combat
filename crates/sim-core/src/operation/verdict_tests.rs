//! When an operation goes on after its first battle (#239).

use super::*;
use crate::battle::{platoon_scene::*, Battle};

/// The platoon's battle with one zone for each of `owners`, far from anybody.
fn over_zones(owners: &[u32], limit: Option<f64>) -> Scenario {
    let mut s = platoon();
    s.time_limit = limit;
    s.objective_zones = (1..)
        .zip(owners)
        .map(|(id, &owner)| ObjectiveZoneDefinition {
            id,
            name: format!("Zone {id}"),
            shape: ObjectiveZoneShape::Circle {
                center: pt(100.5, 20.0 * f64::from(id)),
                radius: 5.0,
            },
            hold_seconds: 45.0,
            initial_owner: Some(owner),
        })
        .collect();
    s
}

fn ended(reason: EndReason) -> Verdict {
    Verdict::Ends { reason }
}

fn verdict(b: &Battle, officer: bool) -> Verdict {
    judge(&b.engagement_record().unwrap(), FR, officer)
}

/// `s` until its time runs out.
fn timed_out(s: Scenario) -> Verdict {
    let mut b = Battle::new(s).unwrap();
    while !b.is_finished() {
        b.step();
    }
    verdict(&b, false)
}

#[test]
fn it_goes_on_after_driving_the_enemy_off_or_holding_everything() {
    for (owners, secured) in [(vec![DE], false), (vec![FR, DE], false), (vec![FR], true)] {
        let b = finished(over_zones(&owners, None));
        assert_eq!(
            verdict(&b, false),
            Verdict::GoesOn { secured },
            "{owners:?}"
        );
    }
    let secured = true;
    assert_eq!(
        timed_out(over_zones(&[FR, FR], Some(1.0))),
        Verdict::GoesOn { secured }
    );
}

#[test]
fn it_ends_after_a_draw_a_defeat_or_a_win_that_took_only_part() {
    let limit = Some(1.0);
    for (owners, reason) in [
        (vec![], EndReason::Drawn),
        (vec![FR, DE], EndReason::Drawn),
        (vec![DE], EndReason::Lost),
        (vec![FR, FR, DE], EndReason::NotSecured),
    ] {
        let verdict = timed_out(over_zones(&owners, limit));
        assert_eq!(verdict, ended(reason), "{owners:?}");
    }
}

#[test]
fn it_ends_when_nobody_is_left_to_fight_or_command() {
    let mut b = finished(over_zones(&[FR], None));
    for id in (11..=25).chain(31..=45).filter(|&id| id != 45) {
        edit(&mut b, id, kill);
    }
    let secured = true;
    assert_eq!(verdict(&b, false), Verdict::GoesOn { secured }, "one man");
    // The lieutenant, his orderly and a man of no squad are left.
    edit(&mut b, 45, kill);
    assert_eq!(verdict(&b, false), ended(EndReason::NoSquad));

    for id in [1, 2, 60] {
        edit(&mut b, id, kill);
    }
    assert_eq!(verdict(&b, true), ended(EndReason::NoCommander));
}
