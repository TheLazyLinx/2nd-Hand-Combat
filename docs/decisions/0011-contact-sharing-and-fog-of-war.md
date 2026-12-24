# ADR 0011: Contact Sharing Along the Group Tree and Fog of War

- **Status:** Accepted
- **Target phase:** 11, 12
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [MVP.md](../../MVP.md), [MAP_MAKER.md](../../MAP_MAKER.md), [ADR 0001](0001-performance-targets.md)

## Context

Prior to Phase 11, every soldier's perception is strictly individual: a soldier acts only on enemies it directly sees or remembers from its own earlier sighting. Recursive groups (Phase 10) establish unit membership and acting leaders, creating the structure needed for realistic local communication and viewer-scoped fog of war without adding radios, global omniscient threat maps, or breaking ungrouped skirmishes.

Two core constraints govern both phases:
- **Never leak unseen enemies:** Reports, memories, routing, decisions, and non-omniscient snapshots must read only what some unit actually observed, at the position and time it was observed — never an unseen enemy's live state.
- **Zero cost and zero behaviour change for ungrouped battles:** Existing ungrouped scenarios and baseline outcome fingerprints must remain bit-identical.

## Decision

### 1. Contact sharing channels (Phase 11)

Information flows strictly along the scenario's group tree:
- **Intra-group peers:** Between living direct members of the same group (including its acting leader).
- **Leader-to-leader relay:** Between a group's acting leader and its parent group's acting leader, in both directions (bottom-up and top-down).
- **Voice-range gate:** A pair exchanges reports only while their world-space distance at send time is within `min(sender.voice_range, receiver.voice_range)`. `UnitSpec.voice_range` defaults to a provisional `25.0` m (world-space metres, independent of cell size).
- **Ungrouped isolation:** Soldiers without a group never send or receive reports. When a scenario has no groups, the sharing system performs no work and consumes no RNG.

### 2. Shared contact records, delay, error, and memory precedence

- Each `UnitSpec` defines `report_delay_seconds` (provisional `2.0` s, converted to ticks via `STEP`). `TUNING` defines per-hop position error `contact_report_error_per_hop` (provisional `1.5` m) and a bounded hop limit (`max_contact_hops = 8`).
- A report queued from `sender` to `receiver` copies the sender's stored `ThreatMemory` (`enemy_id`, stored `position`, observed `UnitSpec`, original `observed_tick`, `hops`, `error_radius`) — it never reads the enemy's live position.
- Each hop increments `hops` by `1`, adds `contact_report_error_per_hop` to `error_radius`, schedules delivery at `tick + delay_ticks`, and perturbs the sender's stored position by a seeded uniform disk offset within `contact_report_error_per_hop` (clamped onto traversable ground inside the map without increasing distance from the stored point). By the triangle inequality, after `k` hops the reported position stays within `k * contact_report_error_per_hop` of the original observed position.
- Receivers store delivered reports in `PerceptionMemory` tagged `ContactSource::Reported`.
- **Precedence:** A unit's own `ContactSource::Seen` sighting always supersedes any report with the same or older `observed_tick`. Among reports for the same enemy, newer `observed_tick` wins, breaking ties by lower `hops`.
- **Expiry:** Both seen and reported memories expire on the existing `memory_expiry_ticks` window (`10` s = `200` ticks) measured from `observed_tick`, not arrival time. Reports that would already be expired on delivery are skipped.
- **Tactical effect:** Reported contacts enter the unit's threat memory, driving investigation, approach, withdrawal, and protected routing identically to remembered threats. Reported contacts never enter `post_observations` or `target` and can never be fired at directly.

### 3. Cadence, determinism, and bounded work

- Matured pending reports deliver deterministically each tick before decisions (in sorted `(receiver_idx, enemy_id, observed_tick, hops)` order), waking the receiver (`needs_decision = true`) when a report updates its primary threat while not directly seeing an enemy.
- Report generation runs on a staggered lower cadence (`TUNING.sharing_interval_ticks = 10` ticks, staggered by `(tick + group_id) % interval == 0`), iterating precomputed per-group member index lists sorted by unit ID rather than scanning all units.
- Redundant transmissions (same or older `observed_tick` with equal or higher hops than what the receiver already holds or has queued) are suppressed, keeping pending queues bounded and preventing duplicate RNG draws.
- All jitter draws use the battle's seeded RNG in deterministic group-ID and unit-ID order.

### 4. Snapshot inspection and fog-of-war contract (Phases 11 & 12)

- **Phase 11 (inspected contacts):** Snapshots expose a unit's known contacts (`ContactSnapshot`: `enemy_id`, `position`, `source`, `observed_tick`, `age_seconds`, `hops`, `error_radius`) on `UnitSnapshot.contacts` for JSON snapshots and via an on-demand `unit_contacts` query for compact binary snapshots so the 72-byte/unit binary layout stays unchanged.
- **Phase 12 (fog-of-war viewer — planned):** A presentation-only `Viewer` (`AllSeeing`, `Faction(id)`, or `Group(id)` covering that group and its descendants) filters snapshots in Rust without mutating simulation state:
  - In non-omniscient views, snapshots omit live unit entries for enemies no viewer unit currently sees, ensuring the browser never holds state the viewer cannot know.
  - Rust computes the viewer's deduplicated contact list (union of viewer units' current sightings and `Seen`/`Reported` memories, keeping the freshest observation per enemy ID) for rendering hollow reported markers with error rings and fading last-known ghosts.
  - Impact events whose shooter no viewer unit currently sees omit the shot origin.
  - *Amended 10 December 2026:* a visible enemy's inventory, sustainment, and mobility factor are withheld. They are `None` in `UnitSnapshot`, zeroed under `COMPACT_FLAG_SUPPLY_WITHHELD` in the compact record, and absent from the inventory query. Units of the viewer's own faction, sibling groups included, keep them, and `AllSeeing` shows everything. Position, HP, behavior, and shot count stay visible.
  - *Amended 10 December 2026:* the player's "Exact enemy health" option (on by default) can withhold a visible enemy's HP too. With it off, `UnitSnapshot.hp` is `None` and the compact record writes HP as zero under `COMPACT_FLAG_HP_WITHHELD`; the UI then draws no health bar and shows no HP number for that enemy. The same units keep their HP as keep their supply, and `AllSeeing` ignores the option. It is presentation only: `ViewerFrame::with_exact_enemy_hp` changes no battle state, so outcomes are unchanged.

## Consequences

- Grouped squads and multi-echelon formations react realistically to nearby sightings across walls or beyond individual spotting range, with realistic latency and positional uncertainty along the chain of command.
- Existing ungrouped scenarios and all 15 baseline doctrine fingerprints remain bit-for-bit identical.
- Separating `ContactSource::Seen` and `ContactSource::Reported` inside `PerceptionMemory` provides the exact data model needed for Phase 12 fog-of-war filtering with no rework of perception or combat.

### Company-scale benchmark baseline (Phase 11)

Measured native release baseline via `npm run bench:rust` (`company-120v120-grouped`: 120 v 120 infantry in a three-level Company HQ → 3 Platoon HQs → 9 Sections tree per side on `128 × 128` open terrain, 120 steps in active contact):

| Scenario | Steps | Mean (ms) | p99 (ms) | Worst (ms) | >50ms | Percept | Decide | Move | PostPerc | Combat | SnapJSON | SnapBin |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `company-120v120-grouped` | 120 | 16.482 | 30.45 | 35.21 | 0 | 6.0921 | 5.7022 | 0.8309 | 3.7457 | 0.0417 | 5.0852 | 0.1765 |

All [ADR 0001](0001-performance-targets.md) 8 v 8 native targets remain met (worst mean `0.936 ms`, worst p99 `7.82 ms`, worst step `12.19 ms`, `0` steps > 50 ms).

## Open Questions

- Radios, runners, or visual hand signals as distinct equipment-backed communication channels with different ranges, delays, and error bounds (future sprint).
- Voice attenuation across terrain obstacles or combat noise (suppression/morale sprint).
- Whether company-scale and larger formations warrant hierarchical group-level contact aggregation when dense battles exceed 500–1,000 combatants.

## Amendment: what an audit of sight and fog put right (24 December 2026)

- **First word is never crowded out.** Each receiver's queue of reports in flight was capped at 64. With many enemies in view, repeats about those with low IDs filled it, and a man could stand beside a comrade for more than ten seconds without hearing of an enemy the comrade saw. A full queue now still takes the first word of an enemy; only newer news of one already on its way waits. In *Encounter* (two seeds, first 400 s), enemies a comrade in earshot knew went unmentioned for more than 4 s for 11,684 man-seconds before and none after.
- **A body in plain sight is no contact.** An enemy the viewer sees lying dead, or taken prisoner, no longer also has a last-known marker, whoever still remembers him. In the four 1914 battles, 11 to 37% of a faction's last-known markers were of this kind.
- **A hit on an unseen man looks like a miss.** A shot that strikes an enemy the viewer does not see is shown as one into the ground, without the friendly-fire colour. Before, blind fire into a wood told the player when it had struck somebody. The Commander view still leaves out hits on his own soldiers out of his sight (ADR 0021 §8).

**Tests.** `sharing_tests.rs`, `fog/contacts_tests.rs` and `fog/impacts.rs`, one each; all fail without the change.
