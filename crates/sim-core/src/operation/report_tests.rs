//! What leaves the simulation between two linked battles (#240).

use super::{fixture::*, *};
use crate::{
    battle::{
        platoon_scene::{band, edit, kill},
        Fate,
    },
    morale::Band,
};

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

/// Two men are prisoners when the first battle ends. They are gone, whoever holds the ground, and the
/// player is told of the two who come for them. A man freed before the end goes on himself.
#[test]
fn prisoners_are_sent_away_and_replaced() {
    let op = operation(1);
    let mut b = op.begin().unwrap();
    for id in 901..=904 {
        edit(&mut b, id, kill);
    }
    for id in [12, 13, 14] {
        edit(&mut b, id, |u| {
            let m = u.morale.as_mut().unwrap();
            (m.surrendered, m.band) = (true, crate::morale::Band::Broken);
        });
    }
    edit(&mut b, 14, |u| {
        u.morale.as_mut().unwrap().surrendered = false
    });
    edit(&mut b, 14, |u| {
        u.morale.as_mut().unwrap().band = crate::morale::Band::Shaken
    });
    b.step();
    assert!(b.is_finished());
    let regroup = op.regroup(&b).unwrap();
    let report = regroup.report(&Viewer::AllSeeing);
    let fate = |id| report.men.iter().find(|m| m.id == id).unwrap().fate;
    assert_eq!([12, 13].map(fate), [Fate::Surrendered; 2]);
    assert_eq!(report.men.len(), 26, "the new men did not fight the first");
    assert_eq!(report.replacements, [43, 44]);
    assert!(report.reinforcements.is_empty());
    let deployment = regroup.deployment().unwrap();
    let ids: Vec<u32> = deployment.units.iter().map(|u| u.id).collect();
    assert_eq!(ids.len(), 26);
    assert!(ids.contains(&14) && !ids.contains(&12) && !ids.contains(&13));
    regroup.begin_second(&deployment).unwrap();
}

/// Every man who started is there once, and the counts of his squad come out of the same men.
#[test]
fn every_man_can_be_accounted_for() {
    let op = operation(1);
    let mut b = op.begin().unwrap();
    edit(&mut b, 11, kill);
    fight(&mut b);
    let report = op.regroup(&b).unwrap().report(&Viewer::AllSeeing);
    let ids: Vec<u32> = report.men.iter().map(|m| m.id).collect();
    let started: Vec<u32> = (1..=2).chain(11..=22).chain(31..=42).collect();
    assert_eq!(ids, started);
    for squad in &report.squads {
        let count = |test: &dyn Fn(&ManReport) -> bool| {
            let men = report.men.iter().filter(|m| m.group == squad.group);
            men.filter(|m| test(m)).count() as u32
        };
        assert_eq!(count(&|_| true), squad.started);
        assert_eq!(count(&|m| m.fate == Fate::Fit), squad.fit);
        assert_eq!(count(&|m| m.fate == Fate::Killed), squad.killed);
        assert_eq!(count(&|m| m.walking_wounded), squad.fit_wounded);
    }
    let led: Vec<_> = (report.men.iter())
        .filter_map(|m| Some((m.led?, m.id)))
        .collect();
    // The first man of a squad with no leader listed leads it, and each who takes over from him
    // is said to have led it too (#312): #12 after #11 is killed, and two in the second squad.
    assert_eq!(
        led,
        [
            (HQ, 1),
            (FIRST, 11),
            (FIRST, 12),
            (SECOND, 31),
            (SECOND, 32),
            (SECOND, 33)
        ]
    );
    let lost = report.men.iter().find(|m| m.id == 11).unwrap();
    assert_eq!(lost.fate, Fate::Killed);
    let first = report.squads.iter().find(|s| s.group == Some(FIRST));
    assert!(first.unwrap().leader.is_some_and(|id| id != 11));
}

/// The leader of the first squad breaks and stays behind, so his deputy takes the squad into the
/// second battle, and the fresh squad comes with its own leader (#312).
#[test]
fn the_second_battle_is_led_by_the_men_who_start_it() {
    let mut setup = setup();
    setup.second.units.extend(line(71, 4, 4, pt(88.5, 45.5)));
    let mut fresh = setup.second.groups[1].clone();
    fresh.id = 4;
    setup.second.groups.push(fresh);
    let op = Operation::new(setup).unwrap();
    let mut b = op.begin().unwrap();
    for id in 901..=904 {
        edit(&mut b, id, kill);
    }
    edit(&mut b, 11, |u| band(u, Band::Broken, 5.0));
    b.step();
    assert!(b.is_finished());
    let report = op.regroup(&b).unwrap().report(&Viewer::AllSeeing);
    let fate = report.men.iter().find(|m| m.id == 11).unwrap().fate;
    assert_eq!(fate, Fate::Broken);
    // The first battle's own tally still has him: he led the squad to its end.
    let first = report.squads.iter().find(|s| s.group == Some(FIRST));
    assert_eq!(first.unwrap().leader, Some(11));
    let leaders: Vec<_> = (report.leaders.iter())
        .map(|l| (l.group, l.leader))
        .collect();
    assert_eq!(leaders, [(HQ, 1), (FIRST, 12), (SECOND, 31), (4, 71)]);

    // Nobody leads into a battle that is not fought.
    let mut lost = super::fixture::setup();
    lost.first.time_limit = Some(1.0);
    assert!(after_first(lost)
        .report(&Viewer::AllSeeing)
        .leaders
        .is_empty());
}

/// Whoever dug them.
#[test]
fn the_finished_pits_on_held_ground_are_reported() {
    let own = after_first(holding(60.0)).report(&Viewer::AllSeeing);
    assert!(own.pits.len() > 10);
    // The Germans dug as well, but outside the area.
    assert!(own.pits.iter().all(|p| p.x < 130.0));

    let mut s = holding(60.0);
    // Now the Germans' own ground is where the French will deploy too.
    s.deployment_areas.0.push(between(178.0, 183.0));
    for u in s.second.units.iter_mut().filter(|u| u.faction == DE) {
        u.position.x += 6.0;
    }
    let taken = after_first(s).report(&Viewer::AllSeeing);
    assert_eq!(taken.pits.iter().filter(|p| p.x > 130.0).count(), 9);
}
