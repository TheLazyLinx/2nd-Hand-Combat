//! Built-in preset tests: *La Ferté Ridge* fields crewed MG 08s and a
//! St-Étienne section whose guns fire on the assault, and *Château-Bois* starts in fog and
//! carries out its pre-authored squad plans. Both validate in Officer Mode for either side.

use super::*;
use crate::{analyze_skirmish_scenario, battle::Battle};

fn preset(id: &str) -> Scenario {
    scenario_presets()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("{id} preset"))
        .scenario
}

fn count(s: &Scenario, faction: u32) -> usize {
    s.units.iter().filter(|u| u.faction == faction).count()
}

fn assert_officer_mode_starts_for_both_sides(s: &Scenario) {
    for player_faction in [0, 1] {
        let mut officer = s.clone();
        officer.officer_mode = Some(OfficerModeConfig {
            player_faction,
            commander_unit_id: None,
            allow_all_seeing_viewer: false,
        });
        let battle = Battle::new(officer).expect("Officer Mode starts");
        assert!(battle.active_commander_id().is_some());
    }
}

#[test]
fn la_ferte_mg_08s_fire_grazing_bursts_into_the_french_assault() {
    let s = preset("la-ferte-1914");
    assert_eq!((s.map.width, s.map.height), (384, 256));
    // Five-man MG teams (ADR 0029): the St-Étienne's and each MG 08's.
    assert_eq!((count(&s, 0), count(&s, 1)), (66, 47));
    let guns: Vec<_> = s
        .emplaced_weapons
        .iter()
        .map(|m| (m.definition_id.as_str(), m.initial_faction))
        .collect();
    assert_eq!(
        guns,
        [
            ("mg-08", Some(1)),
            ("mg-08", Some(1)),
            ("st-etienne-1907", Some(0))
        ]
    );
    let analysis = analyze_skirmish_scenario(&s);
    assert!(analysis.can_start, "{:?}", analysis.issues);

    let mut battle = Battle::new(s.clone()).unwrap();
    // The attack comes when the flank is down the sunken lane (issue #155); the St-Étienne's
    // first rounds open it, and the MG 08s have 80 s from then.
    let attack_opened = |battle: &Battle| {
        battle
            .snapshot()
            .emplaced_weapons
            .iter()
            .any(|m| m.definition_id == "st-etienne-1907" && m.shots_fired > 0)
    };
    while !attack_opened(&battle) {
        assert!(battle.elapsed() < 300.0, "the St-Étienne never opened fire");
        battle.step();
    }
    let mut french_pinned = false;
    for tick in 0..1600 {
        battle.step();
        french_pinned |= battle
            .units_for_test()
            .iter()
            .any(|u| u.placement.faction == 0 && u.morale.as_ref().is_some_and(|m| m.pinned));
        if tick % 20 != 0 {
            continue;
        }
        let mg08_rounds: u32 = battle
            .snapshot()
            .emplaced_weapons
            .iter()
            .filter(|m| m.definition_id == "mg-08")
            .map(|m| m.shots_fired)
            .sum();
        if (mg08_rounds >= 30 && french_pinned) || battle.is_finished() {
            break;
        }
    }
    let snap = battle.snapshot();
    let rounds = |id: &str| -> u32 {
        snap.emplaced_weapons
            .iter()
            .filter(|m| m.definition_id == id)
            .map(|m| m.shots_fired)
            .sum()
    };
    assert!(
        rounds("mg-08") >= 30,
        "MG 08s should sweep the slope, fired {}",
        rounds("mg-08")
    );
    assert!(
        rounds("st-etienne-1907") > 0,
        "St-Étienne should open its beaten zone"
    );
    assert!(french_pinned, "MG fire should pin French attackers");
    assert_officer_mode_starts_for_both_sides(&s);
}

#[test]
fn chateau_bois_starts_in_fog_and_squads_carry_out_their_standing_plans() {
    let s = preset("chateau-bois-1914");
    // The park MG 08's team of five (ADR 0029).
    assert_eq!((count(&s, 0), count(&s, 1)), (61, 42));
    assert_eq!(s.objective_zones.len(), 2);
    assert!(s.objective_zones.iter().all(|z| z.initial_owner == Some(1)));
    let planned: Vec<u32> = s
        .groups
        .iter()
        .filter(|g| g.standing_plan.is_some())
        .map(|g| g.id)
        .collect();
    assert_eq!(planned, [2, 3, 4, 5], "every escouade carries a plan");
    assert!(s
        .groups
        .iter()
        .filter_map(|g| g.standing_plan.as_ref())
        .all(|p| p.contingencies.len() == 2));
    let analysis = analyze_skirmish_scenario(&s);
    assert!(analysis.can_start, "{:?}", analysis.issues);

    let mut battle = Battle::new(s.clone()).unwrap();
    for faction_id in [0, 1] {
        assert!(
            battle
                .viewer_contacts(&Viewer::Faction { faction_id })
                .is_empty(),
            "faction {faction_id} should start in fog of war"
        );
    }
    // Step 2 of each plan sets the squad's formation once it reaches the hedgerow / avenue.
    let formation_of = |battle: &Battle, gid: u32| {
        battle
            .group_snapshots_for_viewer(&Viewer::AllSeeing)
            .into_iter()
            .find(|g| g.group_id == gid)
            .map(|g| g.formation)
    };
    let (mut assault_deployed, mut support_deployed) = (false, false);
    // 300 s: a support escouade under fire short of the avenue goes down and fires before going
    // on (ADR 0018, a leader stays with his men; owner-approved 17 December 2026).
    for _ in 0..6000 {
        battle.step();
        assault_deployed |= formation_of(&battle, 2) == Some(Formation::SkirmishLine);
        support_deployed |= formation_of(&battle, 3) == Some(Formation::Line);
        if (assault_deployed && support_deployed) || battle.is_finished() {
            break;
        }
    }
    assert!(
        assault_deployed,
        "1re escouade should deploy into Skirmish Line"
    );
    assert!(support_deployed, "3e escouade should form its Line base");
    assert_officer_mode_starts_for_both_sides(&s);
}
