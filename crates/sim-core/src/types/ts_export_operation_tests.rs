//! The wire contract of linked battles (#240).

use super::*;
use crate::{operation::fixture, EndReason, Operation, Verdict};

#[test]
fn an_operation_and_its_report_match_the_exported_typescript_contract() {
    let decls = ts_declarations();
    let setup = fixture::setup();
    assert_json_keys_match_ts(&decls, "OperationSetup", &setup, false);
    let operation = Operation::new(setup).unwrap();
    let mut first = operation.begin().unwrap();
    fixture::fight(&mut first);
    let report = operation.regroup(&first).unwrap();
    let report = report.report(&Viewer::AllSeeing);
    assert_json_keys_match_ts(&decls, "RegroupReport", &report, false);
    assert_json_keys_match_ts(&decls, "SquadTally", &report.squads[0], false);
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
