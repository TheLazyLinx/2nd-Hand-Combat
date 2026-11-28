# ADR 0010: Recursive Groups and Doctrine Inheritance

- **Status:** Accepted (human decision, 28 November 2026 sprint planning)
- **Target phase:** 10, 11
- **Related:** [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md), [SCOPE.md](../../SCOPE.md), [MAP_MAKER.md](../../MAP_MAKER.md), [ADR 0002](0002-base-materials-and-custom-loadouts.md)

## Context

Every soldier is independent: doctrine is set per soldier, there is no leader, and sightings are not shared. Leadership, information sharing, morale effects, and fog of war "as my unit sees it" all need soldiers to belong to units.

The realistic target is a platoon or company per side, depending on the period. The long-term ambition is the largest organic formation of a period (usually a division). Simple skirmishes of loose soldiers must keep working.

[SCOPE.md](../../SCOPE.md) and [MVP.md](../../MVP.md) list command hierarchies outside the MVP. The human approved this direction on 28 November 2026. Wording changes to those documents still pass through checkpoint 5.

## Decision

### Groups are a tree

A scenario gains `groups`. Each group has an `id`, a `name`, a `faction`, an optional `parent` group, an optional designated `leader` (a unit ID), and doctrine overrides. A unit placement gains an optional `group`.

The same structure represents fireteam, section, platoon, company, and higher echelons. There are no echelon-specific types. Echelon labels, if wanted, are display names.

Validation (Rust):
- group IDs are unique;
- a parent exists, has the same faction, and the parent chain is acyclic;
- depth is at most an engine structural limit (`ENGINE_MAX_GROUP_DEPTH`, initially 8);
- a designated leader is a direct member of that group;
- every unit's group exists and has the same faction as the unit.

Empty groups and groups without a leader are allowed in drafts, with warnings.

### Acting leader

If the designated leader is dead or absent, the acting leader is the living direct member with the lowest unit ID. A group with no living direct members has no acting leader. Leader-loss effects on behaviour belong to the morale work in a later sprint. This phase defines only who the acting leader is.

### Doctrine inheritance

Doctrine resolves from the most general level to the most specific, and the most specific value wins:

`game default → faction overrides → each ancestor group, root to leaf → unit overrides`

- Overrides are partial. Top-level doctrine fields are individually overridable. `grenades` and `medical` override as whole sub-structures in this phase.
- Resolution happens once, at `Battle::new` and in `analyze_scenario`, into a flat resolved `Doctrine` per unit. There is no runtime inheritance cost.
- Map Maker shows effective values and where each value came from.
- Ungrouped units resolve `game default → faction → unit`. A plain skirmish keeps working as it does today.

### Scenario schema v4

- Adds `groups`, faction-level doctrine overrides, `UnitPlacement.group`, and changes `UnitPlacement.doctrine` to overrides.
- Migration v3 → v4 converts each unit's full doctrine into overrides with every field set. **Behaviour and outcome fingerprints are unchanged by the migration.** This must be tested.
- v1 and v2 continue to migrate through v3 in memory, without rewriting stored records.
- The bump is checkpoint 2 and needs human approval.

### Information flows along the tree (Phase 11)

Contact sharing uses group membership as its channels:
- between direct members of the same group (including its acting leader);
- between a group's acting leader and its parent group's acting leader, in both directions.

Each exchange requires the pair to be within voice range at the time. Ungrouped soldiers share nothing, so existing scenarios keep identical outcomes. Detailed sharing rules are recorded with Phase 11.

## Consequences

- One shape covers squad-level play now and aggregate formations later (for example, simulating a distant platoon as one entity).
- Doctrine authoring scales: set a platoon's doctrine once and override one marksman.
- Schema v4 touches Rust types, generated TypeScript, scenario library migration, Map Maker, and browser tests.
- Fingerprints are unchanged by Phase 10 alone, which makes it a safe refactor to verify before the behavioural phases that follow.

## Open Questions

- Field-level overrides inside `grenades` and `medical`.
- Attachments: a soldier or group temporarily attached to another group's chain.
- Whether non-leader members can relay reports, such as runners or messengers.
- Echelon presets, such as "rifle section" templates, in Map Maker.
