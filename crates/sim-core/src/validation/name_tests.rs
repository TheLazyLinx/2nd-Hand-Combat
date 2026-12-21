//! The name limits count characters as the browser does: accented names of the longest length are
//! accepted and one more character is refused, for every kind of name.

use super::{tests::scenario, *};

/// The codes reported when every kind of name in the scenario is `name`, and the contingency
/// label is `label`.
fn codes(name: &str, label: &str) -> Vec<IssueCode> {
    let mut s = scenario();
    s.factions[0].name = name.into();
    s.loadouts.push(NamedLoadout {
        name: name.into(),
        entries: vec![],
    });
    s.objective_zones.push(ObjectiveZoneDefinition {
        id: 1,
        name: name.into(),
        shape: ObjectiveZoneShape::Circle {
            center: Point { x: 10.0, y: 10.0 },
            radius: 5.0,
        },
        hold_seconds: 30.0,
        initial_owner: None,
    });
    let hold = OrderStep {
        payload: OrderPayload::Hold { position: None },
        advance_when: StepCompletion::Immediate,
    };
    s.groups.push(GroupDefinition {
        id: 1,
        name: name.into(),
        faction: 1,
        parent: None,
        leader: None,
        doctrine: DoctrineOverrides::default(),
        standing_plan: Some(OrderPlan {
            steps: vec![hold],
            contingencies: vec![ContingencyBranch {
                label: label.into(),
                trigger: ContingencyTrigger::HeavyMgJammedOrLost,
                steps: vec![hold],
            }],
        }),
    });
    validate_scenario(&s, false)
        .issues
        .into_iter()
        .map(|issue| issue.code)
        .collect()
}

const REFUSED: [IssueCode; 5] = [
    IssueCode::InvalidFactionName,
    IssueCode::InvalidLoadoutName,
    IssueCode::InvalidGroupName,
    IssueCode::InvalidObjectiveZone,
    IssueCode::InvalidStandingPlan,
];

#[test]
fn accented_names_are_accepted_at_the_limit_and_refused_one_over_it() {
    let at_limit = codes(&"é".repeat(64), &"é".repeat(48));
    assert!(
        REFUSED.iter().all(|code| !at_limit.contains(code)),
        "{at_limit:?}"
    );
    let over = codes(&"é".repeat(65), &"é".repeat(49));
    assert!(REFUSED.iter().all(|code| over.contains(code)), "{over:?}");
}

/// The browser counts a character outside the basic plane, such as an emoji, as two.
#[test]
fn an_emoji_counts_as_two_characters_as_in_the_browser() {
    assert!(name_valid(&"🎖".repeat(32), NAME_MAX));
    assert!(!name_valid(&"🎖".repeat(33), NAME_MAX));
}

#[test]
fn a_blank_name_is_refused() {
    assert!(!name_valid("", NAME_MAX));
    assert!(!name_valid(" \u{a0} ", NAME_MAX));
}
