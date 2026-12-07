//! Unit tests for the group subtree query.

use super::*;

/// 1 ─┬─ 2 ── 3      5 ── 6
///    └─ 4
const TREE: [(u32, Option<u32>); 6] = [
    (1, None),
    (2, Some(1)),
    (3, Some(2)),
    (4, Some(1)),
    (5, None),
    (6, Some(5)),
];

fn ids(set: BTreeSet<u32>) -> Vec<u32> {
    set.into_iter().collect()
}

#[test]
fn subtree_holds_the_root_and_every_descendant_only() {
    assert_eq!(ids(subtree_ids(TREE, 1)), [1, 2, 3, 4]);
    assert_eq!(ids(subtree_ids(TREE, 2)), [2, 3]);
    assert_eq!(ids(subtree_ids(TREE, 5)), [5, 6]);
    assert_eq!(ids(subtree_ids(TREE, 3)), [3]);
}

#[test]
fn unknown_root_yields_only_itself() {
    assert_eq!(ids(subtree_ids(TREE, 99)), [99]);
    assert_eq!(ids(subtree_ids([], 7)), [7]);
}

#[test]
fn malformed_cycles_terminate() {
    // 7 ⇄ 8 never reaches 1; 10 ⇄ 11 contains the root.
    let cyclic = [
        (7, Some(8)),
        (8, Some(7)),
        (9, Some(1)),
        (10, Some(11)),
        (11, Some(10)),
    ];
    assert_eq!(ids(subtree_ids(cyclic, 1)), [1, 9]);
    assert_eq!(ids(subtree_ids(cyclic, 10)), [10, 11]);
}

#[test]
fn scenario_groups_resolve_through_the_same_query() {
    let groups: Vec<GroupDefinition> = TREE
        .iter()
        .map(|&(id, parent)| GroupDefinition {
            id,
            parent,
            ..GroupDefinition::default()
        })
        .collect();
    assert_eq!(ids(group_subtree_ids(&groups, 1)), [1, 2, 3, 4]);
}
