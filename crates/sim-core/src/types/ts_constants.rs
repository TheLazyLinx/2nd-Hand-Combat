//! Wire constants emitted to TypeScript by `gen:types`: the compact unit record
//! layout, the Officer Mode plan limits, the group depth limit, and the objective capture floor. The browser imports these instead of copying them,
//! and `check:types-sync` fails when they drift from the Rust values.
//!
//! Rendered as plain TypeScript object literals (`gen:types` runs Prettier over the output), so
//! no JSON dependency is needed outside tests. Enum names are the `Debug` name with a lowercase
//! first letter, which is the `rename_all = "camelCase"` wire name; `wire_names_match_serde`
//! checks that against serde.

use crate::compact_layout::*;
use crate::groups::ENGINE_MAX_GROUP_DEPTH;
use crate::objectives::MIN_CONSOLIDATION_SECONDS;
use crate::orders::{
    COMMANDER_REPORT_RETENTION_SECONDS, CONTINGENCY_LABEL_MAX, ENGINE_MAX_CONTINGENCIES,
    ENGINE_MAX_CONTINGENCY_STEPS, ENGINE_MAX_PLAN_STEPS,
};
use std::fmt::Debug;

/// The camelCase wire name of a unit enum variant.
fn wire_name<T: Debug>(value: &T) -> String {
    let debug = format!("{value:?}");
    let mut chars = debug.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => debug,
    }
}

fn string_list<T: Debug>(values: &[T]) -> String {
    let items: Vec<String> = values
        .iter()
        .map(|v| format!("'{}'", wire_name(v)))
        .collect();
    format!("[{}]", items.join(", "))
}

fn object(entries: &[(&str, String)]) -> String {
    let fields: Vec<String> = entries.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    format!("{{ {} }}", fields.join(", "))
}

fn compact_layout() -> String {
    let offsets: Vec<(&str, String)> = COMPACT_FIELDS
        .iter()
        .map(|&(name, offset, _)| (name, offset.to_string()))
        .collect();
    let mut morale_states = String::from("[null, ");
    morale_states.push_str(&string_list(&MORALE_STATE_CODES)[1..]);
    object(&[
        ("unitBytes", COMPACT_UNIT_BYTES.to_string()),
        ("offset", object(&offsets)),
        (
            "flag",
            object(&[
                ("hasTarget", COMPACT_FLAG_HAS_TARGET.to_string()),
                ("kneeling", COMPACT_FLAG_KNEELING.to_string()),
                ("supplyWithheld", COMPACT_FLAG_SUPPLY_WITHHELD.to_string()),
                ("hpWithheld", COMPACT_FLAG_HP_WITHHELD.to_string()),
                ("crouched", COMPACT_FLAG_CROUCHED.to_string()),
                ("ducked", COMPACT_FLAG_DUCKED.to_string()),
                ("stateWithheld", COMPACT_FLAG_STATE_WITHHELD.to_string()),
            ]),
        ),
        (
            "morale",
            object(&[
                ("stateMask", COMPACT_MORALE_STATE_MASK.to_string()),
                ("prone", COMPACT_MORALE_PRONE.to_string()),
                ("injuryShift", COMPACT_INJURY_SHIFT.to_string()),
                ("injuryMask", COMPACT_INJURY_MASK.to_string()),
                ("bleeding", COMPACT_WOUND_BLEEDING.to_string()),
                ("crewingMount", COMPACT_CREWING_MOUNT.to_string()),
            ]),
        ),
        ("behaviors", string_list(&BEHAVIOR_CODES)),
        ("moraleStates", morale_states),
        ("injuryStates", string_list(&INJURY_CODES)),
    ])
}

fn order_plan_limits() -> String {
    object(&[
        ("maxSteps", ENGINE_MAX_PLAN_STEPS.to_string()),
        ("maxContingencies", ENGINE_MAX_CONTINGENCIES.to_string()),
        (
            "maxContingencySteps",
            ENGINE_MAX_CONTINGENCY_STEPS.to_string(),
        ),
        ("maxLabelLength", CONTINGENCY_LABEL_MAX.to_string()),
    ])
}

fn constant(name: &str, doc: &str, body: &str) -> String {
    format!("/** {doc} */\nexport const {name} = {body} as const;\n")
}

/// The generated constants, appended after the generated types.
pub(crate) fn typescript_constants() -> String {
    [
        constant(
            "COMPACT_LAYOUT",
            "Compact unit record layout (`crates/sim-core/src/compact_layout.rs`).",
            &compact_layout(),
        ),
        constant(
            "ORDER_PLAN_LIMITS",
            "Officer Mode plan limits enforced by `validate_order_plan` (`orders/experience.rs`).",
            &order_plan_limits(),
        ),
        constant(
            "COMMANDER_REPORTS",
            "Officer Mode contact reports (`orders/contact_reports.rs`): the commander keeps one for `keptSeconds` after it reaches him.",
            &object(&[(
                "keptSeconds",
                COMMANDER_REPORT_RETENTION_SECONDS.to_string(),
            )]),
        ),
        constant(
            "GROUP_LIMITS",
            "Group hierarchy limits (`groups/mod.rs`): doctrine resolution walks at most `maxDepth` ancestors.",
            &object(&[("maxDepth", ENGINE_MAX_GROUP_DEPTH.to_string())]),
        ),
        constant(
            "OBJECTIVE_RULES",
            "Objective capture rules (`objectives/mod.rs`): a zone takes at least `minHoldSeconds` to capture, whatever shorter `holdSeconds` it authors (ADR 0031 §4).",
            &object(&[(
                "minHoldSeconds",
                MIN_CONSOLIDATION_SECONDS.to_string(),
            )]),
        ),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    fn serde_names<T: Serialize + Debug>(values: &[T]) {
        for value in values {
            let json = serde_json::to_value(value).expect("wire enum serializes");
            assert_eq!(json.as_str(), Some(wire_name(value).as_str()), "{value:?}");
        }
    }

    #[test]
    fn wire_names_match_serde() {
        serde_names(&BEHAVIOR_CODES);
        serde_names(&MORALE_STATE_CODES);
        serde_names(&INJURY_CODES);
    }

    #[test]
    fn morale_states_start_with_null_for_no_morale() {
        let out = compact_layout();
        assert!(
            out.contains(
                "moraleStates: [null, 'steady', 'shaken', 'pinned', 'broken', 'surrendered', 'wary']"
            ),
            "{out}"
        );
    }
}
