# ADR 0010: Recursive Groups, Doctrine Inheritance, and Acting Leaders

- **Status:** Accepted (Phase 10). **Recorded retrospectively on 2026-12-06:** the original record was cited in code (`groups.rs`, `battle.rs`) and in `crates/sim-core/AGENTS.md` but never committed (review DOC-1). This file describes the model as implemented in [groups.rs](../../crates/sim-core/src/groups.rs) and [types/scenario.rs](../../crates/sim-core/src/types/scenario.rs) at commit `3530a5b`. It adds no new decisions.
- **Target phase:** 10 (implemented; scenario schema v4)
- **Related:**
  - [ADR 0011](0011-contact-sharing-and-fog-of-war.md): contact sharing along the group tree, and group viewers.
  - [ADR 0014](0014-suppression-morale-fatigue-and-stance.md): leadership aura from the acting leader.
  - [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md): formations anchored on the acting leader.
  - [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md) and [ADR 0024](0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md): commanders, 2IC handover, and standing plans on groups.

## Context

Soldiers fight in sections, squads, and platoons. Doctrine is usually set for a whole formation and only sometimes for one man, and a squad needs a leader whom others follow, who relays contacts, and whose loss matters. Flat per-unit doctrine forced authors to repeat every setting on every soldier and gave the simulation no notion of command.

## Decision

### Groups

A scenario carries `groups: GroupDefinition[]`:

| Field | Meaning |
| --- | --- |
| `id` | Unique group ID. |
| `name` | 1–64 characters. |
| `faction` | The owning faction. A group, its parent, its members, and its leader share one faction. |
| `parent` | Optional parent group, so groups nest into a tree (section → platoon → company). |
| `leader` | Optional designated leader. It must be a direct member of the group. |
| `doctrine` | `DoctrineOverrides` applied to everything below the group. |
| `standingPlan` | Optional order plan (added later by ADR 0024). |

A unit joins at most one group through `UnitPlacement.group`. A unit belongs directly only to its own group; parent groups contain it through the tree.

### Structural limits (safety gate)

These are checked before any terrain work, so a malformed tree can never stall analysis or battle setup:
- at most `ENGINE_MAX_GROUPS = 2 048` groups;
- unique group IDs;
- no parent cycles;
- nesting at most `ENGINE_MAX_GROUP_DEPTH = 8` levels;
- finite numeric doctrine overrides on factions, groups, and units.

A failure here makes the scenario structurally invalid.

### Recoverable validation and warnings

**Draft errors**, which block a start but keep the scenario editable:
- duplicate group ID;
- invalid group name;
- unknown group faction;
- unknown parent;
- parent in another faction;
- designated leader not a direct member of the group or not of its faction;
- unit in an unknown group;
- unit in another faction's group.

**Warnings only:** an empty group (no soldiers, no subgroups), and a group without a designated leader.

### Doctrine inheritance with provenance

Effective doctrine resolves field by field in this order. The last value set wins:

1. game default (`definitions::default_doctrine()`);
2. faction overrides;
3. ancestor groups, root to leaf, ignoring any ancestor of another faction;
4. unit overrides.

Each field records its `DoctrineSource` (`gameDefault`, `faction`, `group`, or `unit`) as provenance, so editors can show where a value comes from.

Resolution runs once, in `Battle::new` and in `analyze_scenario`. The simulation reads flat `Doctrine` values and never walks the tree in its loops.

### Acting leader

`acting_leader(group)` is:
- the designated leader if he can act and is still a direct member;
- otherwise the living direct member with the lowest unit ID;
- otherwise `None`.

Surrendered and fled soldiers count as absent (ADR 0014). The rule is deterministic, needs no RNG, and makes succession automatic when a leader falls.

It is the one leader query used by:
- morale (leadership);
- formations (the slot anchor);
- contact sharing (relays between leaders);
- Officer Mode (hierarchy, intel, and 2IC handover).

## Consequences

- Doctrine can be authored once per formation and overridden where needed, and the provenance readout explains every effective value.
- Command structure (leaders, relays, succession) is available to later systems without new data, which ADRs 0011, 0014, 0018, 0021, and 0024 build on.
- The tree must stay small and acyclic. The structural gate enforces that before any expensive work.
- A leader who is not a direct member of his group is a draft error, not silently accepted, so the acting-leader rule never has to guess.
