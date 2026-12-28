//! The wire contract of linked battles (#240).

use super::*;
use crate::{
    operation::fixture, EndReason, Fate, Operation, OperationPlan, OperationPreset, SquadPlan,
    Verdict,
};

#[test]
fn an_operation_and_its_report_match_the_exported_typescript_contract() {
    let decls = ts_declarations();
    let setup = fixture::setup();
    assert_json_keys_match_ts(&decls, "OperationSetup", &setup, false);
    let preset = OperationPreset {
        id: "fixture".into(),
        name: "Fixture".into(),
        description: String::new(),
        setup: setup.clone(),
        plans: vec![OperationPlan {
            name: "Straight in".into(),
            description: String::new(),
            squads: vec![SquadPlan {
                group: 2,
                plan: setup.first.groups[1].standing_plan.clone().unwrap(),
            }],
        }],
        second_plans: vec![],
    };
    assert_json_keys_match_ts(&decls, "OperationPreset", &preset, false);
    assert_json_keys_match_ts(&decls, "OperationPlan", &preset.plans[0], false);
    assert_json_keys_match_ts(&decls, "SquadPlan", &preset.plans[0].squads[0], false);
    let area = &setup.deployment_areas.0[0];
    assert_json_keys_match_ts(&decls, "DeploymentArea", area, false);
    let operation = Operation::new(setup).unwrap();
    let mut first = operation.begin().unwrap();
    fixture::fight(&mut first);
    let report = operation.regroup(&first).unwrap();
    let report = report.report(&Viewer::AllSeeing);
    assert_json_keys_match_ts(&decls, "RegroupReport", &report, false);
    assert_json_keys_match_ts(&decls, "SquadTally", &report.squads[0], false);
    assert_json_keys_match_ts(&decls, "ManReport", &report.men[0], false);
    let fates = [
        Fate::Killed,
        Fate::Incapacitated,
        Fate::Fled,
        Fate::Surrendered,
        Fate::Broken,
        Fate::Fit,
    ];
    assert_enum_variants_match_ts(&decls, "Fate", &fates);
    let deployment = report.deployment.unwrap();
    assert_json_keys_match_ts(&decls, "Deployment", &deployment, false);
    let reasons = [
        EndReason::Stopped,
        EndReason::Drawn,
        EndReason::Lost,
        EndReason::NotSecured,
        EndReason::NoCommander,
        EndReason::NoSquad,
    ];
    assert_enum_variants_match_ts(&decls, "EndReason", &reasons);
    let verdict = &decls["Verdict"];
    for sample in [
        Verdict::GoesOn { secured: true },
        Verdict::Ends {
            reason: EndReason::Lost,
        },
    ] {
        let json = serde_json::to_value(sample).unwrap();
        for (key, value) in json.as_object().unwrap() {
            assert!(verdict.contains(key), "{key} missing from `{verdict}`");
            if key == "kind" {
                assert!(verdict.contains(&value.to_string()), "{value}: `{verdict}`");
            }
        }
    }
}
