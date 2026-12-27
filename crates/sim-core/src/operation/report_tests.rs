//! What leaves the simulation between two linked battles (#240).

use super::{fixture::*, *};
use crate::battle::platoon_scene::{edit, kill};

fn after_first(setup: OperationSetup) -> Regroup {
    let op = Operation::new(setup).unwrap();
    let mut b = op.begin().unwrap();
    fight(&mut b);
    op.regroup(&b).unwrap()
}

const RESTRICTED: [Viewer; 4] = [
    Viewer::Faction { faction_id: FR },
    Viewer::Faction { faction_id: DE },
    Viewer::Group { group_id: FIRST },
    Viewer::Commander { unit_id: 1 },
];

/// Whatever the viewer, the report has nobody but the French in it. The result says who won, and
/// only All-seeing gets the numbers.
#[test]
fn a_report_says_nothing_of_the_enemy() {
    let regroup = after_first(setup());
    let everything = regroup.report(&Viewer::AllSeeing);
    assert_eq!(everything.result, *regroup.result());
    for viewer in RESTRICTED {
        let report = regroup.report(&viewer);
        assert_eq!(report.result.winner, Some(FR));
        assert_eq!(report.result.reason, ResultReason::Rout);
        assert_eq!(report.result.elapsed, regroup.result().elapsed);
        assert!(report.result.factions.is_empty(), "{viewer:?}");
        assert!(report.squads.iter().all(|s| s.faction == FR));
        let deployment = report.deployment.as_ref().unwrap();
        assert!(deployment.units.iter().all(|u| u.faction == FR));
        assert!(deployment.groups.iter().all(|g| g.faction == FR));
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("de-infantry"), "{json}");
    }
}

/// Once there is no second battle to spoil, the result is shown as after any other.
#[test]
fn a_finished_operation_has_no_secrets() {
    let mut lost = setup();
    lost.first.time_limit = Some(1.0);
    let regroup = after_first(lost);
    let reason = EndReason::Lost;
    assert_eq!(regroup.verdict(), Verdict::Ends { reason });
    for viewer in RESTRICTED {
        let report = regroup.report(&viewer);
        assert_eq!(report.result, *regroup.result());
        assert_eq!(report.result.factions.len(), 2);
        assert!(report.deployment.is_none());
        assert_eq!(report.squads.len(), 3);
    }
}

/// The browser sends back the report's own deployment, through JSON.
#[test]
fn a_deployment_survives_the_trip_through_the_browser() {
    let regroup = after_first(setup());
    let report = regroup.report(&Viewer::AllSeeing);
    let json = serde_json::to_string(&report).unwrap();
    let back: RegroupReport = serde_json::from_str(&json).unwrap();
    let direct = regroup.begin_second(&regroup.deployment().unwrap());
    let returned = regroup.begin_second(&back.deployment.unwrap());
    assert_eq!(
        format!("{:?}", direct.unwrap().snapshot()),
        format!("{:?}", returned.unwrap().snapshot())
    );
}

#[test]
fn reinforcements_are_named_apart_from_the_squads_that_fought() {
    let mut setup = setup();
    setup.second.units.extend(line(71, 4, 4, pt(88.5, 45.5)));
    let mut squad = setup.second.groups[1].clone();
    squad.id = 4;
    setup.second.groups.push(squad);
    let op = Operation::new(setup).unwrap();
    let mut b = op.begin().unwrap();
    for id in (31..=42).chain(901..=904) {
        edit(&mut b, id, kill);
    }
    fight(&mut b);
    let regroup = op.regroup(&b).unwrap();
    let report = regroup.report(&Viewer::AllSeeing);
    assert_eq!(report.verdict, Verdict::GoesOn { secured: false });
    assert_eq!(report.reinforcements, [4]);
    let fought: Vec<_> = report.squads.iter().map(|s| s.group).collect();
    assert_eq!(fought, [Some(HQ), Some(FIRST), Some(SECOND)]);
}
