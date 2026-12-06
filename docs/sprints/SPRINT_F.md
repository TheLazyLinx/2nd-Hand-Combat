# Sprint F — 1914 Firepower, Flesh & Contingencies

Status: **Phases 27–33 complete (6 December 2026), pending review.** Checkpoints 2, 3, and 5 approved (Checkpoint 5 on 6 December 2026: `MVP.md` and `SCOPE.md` updated for Sprint F). (branch `feat/sprint-f-1914-firepower-flesh-contingencies` from `main` `6c74d55`; last updated 6 December 2026).
Home in the repository: `docs/sprints/SPRINT_F.md`.
Forward context: [docs/sprints/ROADMAP.md](ROADMAP.md) · Previous sprint: [docs/sprints/SPRINT_E.md](SPRINT_E.md).

> **Numbering note:** Phases 27–33 below continue from Sprint E Phases 20–26 ([docs/sprints/SPRINT_E.md](SPRINT_E.md)). Refer to them as "Sprint F Phase 27" and so on.

## Goal

Deepen the August–Autumn 1914 battlefield with three tightly interlocking systems on the exact same browser-independent Rust simulation core:

1. **Two-Layer Wound & Combat Fitness Model ([ADR 0023](../decisions/0023-two-layer-wound-and-combat-fitness-model.md)):** Replace flat `55 / 100 HP` attrition with unified **Condition / Fitness (`0–100`)** plus discrete **Injury States** (`Healthy → LightlyWounded → Incapacitated (WIA) → Killed (KIA)`) and physical `Head / Torso / Limb` hit zones derived from 3D shot height, bleeding & field-dressing stabilization, and non-battle attrition hooks (illness/dysentery, chronic combat stress, sustainment).
2. **Crew-Served Heavy Machine Guns, Real Mounts, Malfunctions & Proficiencies ([ADR 0022](../decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)):** Model the German **MG 08** (*Schlitten 08* sled) and French **St-Étienne Mle 1907** (tripod) as physical emplaced equipment crewed by ordinary cross-trainable soldiers — with real traverse arcs, grazing beaten zones, water vs. air heating, reliability/jams, pack/drag/setup/re-facing delays, enemy capture & turning, and per-soldier weapon proficiency tags.
3. **Officer Mode v2 ([ADR 0024](../decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md)):** Add **officer experience** scaling command capacity, **stacked multi-step order queues**, **Plan B / Plan C conditionals** (usable in Officer Mode and as standing plans in Vanilla Doctrine Mode), and **active disobedience** in the compliance gate.

Together with wider France vs. Germany 1914 scenarios and a targeted bridge-congestion pathfinding pass carried forward from Sprint E, Sprint F completes the core 1914 infantry foundation before expanding to the British BEF, 1915+ escalation, Soldier Mode, or Campaigns.

---

## Why this order

1. **ADRs & Sprint F plan first (Phase 27):** Agree on wound semantics, crew-served mount state machines, order queue/Plan B–C contracts, disobedience rules, and the consolidated schema v7 field set before writing simulation code.
2. **Two-layer wounds before heavy MGs & contingencies (Phase 28):** Heavy MG gunner casualties, walking-wounded penalties, field-dressing stabilization, and `CasualtiesExceedPercent` contingencies all depend on the wound model. Landing wounds first means `crates/sim-bench/fingerprints.json` is reviewed and refreshed **once** (Checkpoint 3), and Phases 29–32 build directly against the final baseline.
3. **Crew-served heavy MGs before Officer Mode v2 (Phase 29):** Officer Mode v2 order queues, `HeavyMgJammedOrLost` triggers, and `BalkedCharge` disobedience under MG fire directly exercise emplaced MGs and their beaten zones.
4. **Officer Mode v2 before the single schema v7 bump (Phase 30 → Phase 31):** Keeps every new portable field (`emplacedWeapons`, unit `proficiencies`, starting `condition`/`illness`, `officerExperience`, group `standingPlan`) validated in Rust first so **one** consolidated `schemaVersion` 6 → 7 bump ships cleanly with in-memory `v1–v6 → v7` migration and Map Maker authoring.
5. **Bridge congestion fix & wider 1914 scenarios (Phase 32), then full verification & docs (Phase 33):** Showcases every Sprint F system on authentic France vs. Germany 1914 battlefields and closes with full `npm run verify`, unloaded `bench:rust:check`, `sim-bench report1914`, and real-browser WASM measurements.

---

## Out of scope

British BEF (SMLE + Vickers) and Eastern/Balkan 1914 armies (Serbia, Austria-Hungary, Russia), Soldier Mode, Campaign economy/persistence, 1915+ weapons/fortifications (recalibrated grenades, trenches, wire, steel helmets, LMGs), sprite-sheet art sprint, audio assets, physical runner units (later), kilometre-scale terrain ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)), and multi-day time compression ([ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)).

---

## Decisions this plan assumes

| # | Decision | Agreed direction | Checkpoint |
| --- | --- | --- | --- |
| F1 | Two-layer wounds & fitness | Unified Condition (`0–100`) + discrete Injury States (`Healthy`, `LightlyWounded`, `Incapacitated` WIA, `Killed` KIA) + physical `Head`/`Torso`/`Limb` hit zones + bleeding/stabilization + non-battle attrition hooks. Opt-in via `WoundSpec` on `UnitSpec` (active on all production infantry & 1914 units; `None` on `#[cfg(test)]` legacy dummies). | ADR 0023, 3 |
| F2 | Compact snapshot stride preserved | Keep `COMPACT_UNIT_BYTES = 72`: encode `InjuryState` (2 bits), `bleeding` (1 bit), and `crewing_mount` (1 bit) in free bits 4–7 of byte 71, mirroring `condition` in bytes `16..24`. | ADR 0023 |
| F3 | Real physical crew-served mounts | Emplaced weapons (**MG 08** on *Schlitten 08* sled, **St-Étienne Mle 1907** on tripod) are physical world entities manned by ordinary individual soldiers (`Gunner`, `Loader`, `Bearer`) — never multi-HP blobs. Supports pack, drag/carry, setup, mid-combat re-facing, and enemy capture/re-crewing. | ADR 0022 |
| F4 | Per-soldier weapon proficiency & malfunctions | Proficiency is a per-soldier training trait (`WeaponProficiency::HeavyMg`), not a locked class. Untrained soldiers suffer steep handling/ROF/dispersion penalties and **cannot clear jams**. Water-cooled MG 08 stays reliable; air-cooled St-Étienne Mle 1907 heats rapidly and jams much more often. | ADR 0022 |
| F5 | Officer Mode v2 queues, Plan B/C & disobedience | Officer experience scales command span, queue depth, and branch count. Multi-step `OrderStep` queues and perceived-state `Plan B`/`Plan C` triggers work both in live Officer Mode and as pre-battle Vanilla Doctrine standing plans (zero unseen-enemy leaks, deterministic `order_log`). Active disobedience expands `FireCompliance` + `morale::gate`. | ADR 0024 |
| F6 | Single schema v7 bump | Batch all new Sprint F portable fields into **one** `schemaVersion` bump (`6 → 7`) in Phase 31 once Rust types are proven, with automatic in-memory `v1–v6 → v7` migration (never mutating stored IndexedDB records). | 2 |
| F7 | Module hygiene & file caps | New Sprint F systems live in dedicated modules (`wounds/`, `mounts/`, refactored `orders/` submodules `<= 400` lines each, `mod.rs` roots `<= 500` per the 5 December 2026 cap amendment). `battle.rs` (945), `combat.rs` (758), `item_actions.rs` (472), and `orders/mod.rs` (931 → split `< 400`) must not grow net over Sprint F. | — |

---

## Phase 27 — Decision records & Sprint F plan (no simulation code)

- [x] Refine [docs/sprints/SPRINT_F.md](SPRINT_F.md) into Phases 27–33 with dependency order, hygiene caps, and checkpoints.
- [x] Author **[ADR 0022](../decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)**: Crew-Served Heavy Machine Guns, Real Mounts, Malfunctions, and Weapon Proficiencies.
- [x] Author **[ADR 0023](../decisions/0023-two-layer-wound-and-combat-fitness-model.md)**: Two-Layer Wound & Combat Fitness Model.
- [x] Author **[ADR 0024](../decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md)**: Officer Mode v2 — Experience-Scaled Capacity, Order Queues, Plan B/C Conditionals, and Active Disobedience.
- [x] Register ADRs 0022–0024 in [docs/decisions/README.md](../decisions/README.md) as **Proposed** and open Sprint F in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- [x] **STOP for human approval** of ADRs 0022–0024, the Sprint F phase plan, and the consolidated schema v7 field set before starting Phase 28 (approved 4 December 2026; ADR 0023 Q1 buddy stabilization shortened to `1.5 m`, all other open questions approved as recommended).

---

## Phase 28 — Two-layer wound & combat fitness model (ADR 0023; Checkpoint 3)

- [x] Add `crates/sim-core/src/wounds/{mod.rs, zones.rs, fitness.rs, tests.rs}` and opt-in `WoundSpec` on `UnitSpec` (enabled on production `infantry` and all 1914 specs; `None` on `#[cfg(test)]` legacy dummies).
- [x] Extend `ballistics::ShotTrace` with physical strike height (`hit_height_above_ground`), resolving `HitZone::{Head, Torso, Limb}` from body geometry (respecting prone posture and leaving a clean armor/helmet hook for 1915+); map melee and blast hits deterministically through the same wound resolver.
- [x] Replace flat HP damage with Condition (`0–100`), discrete `InjuryState::{Healthy, LightlyWounded, Incapacitated, Killed}`, bleeding decay, field-dressing/medical stabilization (stopping bleeding and stabilizing WIA or restoring walking wounded), and non-battle attrition hooks (starting `condition`, `NonBattleCondition` illness/dysentery, sustainment & chronic stress coupling).
- [x] Update `Unit::{is_present, can_act, is_combat_effective}` so `Incapacitated` (WIA) soldiers drop out of combat without being targeted as active threats or counted as KIA; extend `FactionResult` (`kia`, `wia`, `walking_wounded`) and `Results.svelte`; encode `InjuryState` + `bleeding` in free bits 4–6 of byte 71 in `compact_snapshot.rs` (keeping 72-byte stride unchanged) and wire live wound/condition readouts into `LiveUnitStatus.svelte` and `battle-layer.ts`.
- [x] **Native & browser tests:** hit-zone & prone distribution, walking-wounded speed/aim penalties, bleeding → KIA vs. field-dressing stabilization → WIA, WIA excluded from objective capture/combat effectiveness, non-battle illness/malnutrition condition drain, deterministic seeded replay, and compact-vs-JSON parity.
- [x] **STOP for human approval (Checkpoint 3):** present full before/after `npm run report:doctrine` comparison tables (plus `report1914` impact) and obtain explicit owner approval for refreshed `crates/sim-bench/fingerprints.json` (approved; refreshed in `eac9138`).

---

## Phase 29 — Crew-served heavy machine guns, real mounts, malfunctions & proficiencies (ADR 0022)

- [x] Add game-wide catalog entries (`definitions/ww1.rs`, `inventory.rs`): **MG 08** (`mg-08` on `schlitten-08` sled, 250-round 7.92 mm belts, water-cooled) and **St-Étienne Mle 1907** (`st-etienne-1907` on `tripod-1907`, 24-round 8 mm strips, air-cooled), plus `WeaponProficiency` tags (`HeavyMg`) and `EmplacedWeaponPlacement` / `EmplacedWeaponSnapshot` wire types (`ts-rs` + `npm run gen:types`).
- [x] Implement `crates/sim-core/src/mounts/{mod.rs, spec.rs, crew.rs, fire.rs, validation.rs, tests.rs}`:
  - Physical mount runtime (`Emplaced`, `Packing`, `Packed`, `SettingUp`, `Pivoting`), traverse arc checks, multi-round grazing bursts routed through `aim/` + `ballistics::trace_shot` (honoring known-friendly reticence & beaten-zone suppression).
  - Individual soldier crew assignment (`Gunner`, `Loader`, `Bearer`), automatic casualty replacement, mid-combat re-facing/pivot delay, pack/drag/carry movement speed scaling with crew count, and enemy capture & re-crewing when overrun.
  - Heat accumulation & cooling (water vs. air), malfunction/jam rolls, trained jam-clearing vs. untrained penalties & inability to clear jams.
- [x] Render emplaced weapons, traverse/beaten-zone arcs, mount state (emplaced/pivoting/packed/jammed), and crew links procedurally in `tactical-layer.ts` (zero new art assets); expose `mounts_json` on `WasmBattle` / `CompactSnapshotView` (fog-filtered: unseen enemy mounts hidden until spotted or firing!).
- [x] Add controlled **MG 08 vs. St-Étienne Mle 1907** benchmark (`sim-bench mg-study`) and record results in `IMPROVEMENT_PLAN.md` (Sprint F section, 5 December 2026).
- [x] **Native & browser tests:** MG grazing beaten-zone suppression, gunner casualty replacement by loader, untrained penalty & inability to clear jam, St-Étienne heat/jam rate > MG 08 over sustained fire, pack/drag/setup & mid-combat re-facing, enemy capture & turning on former owners, fog-of-war hiding of unspotted enemy mounts, and zero regression on Phase 28 fingerprints.

---

## Phase 30 — Officer Mode v2: Experience, Order Queues, Plan B/C Conditionals & Disobedience (ADR 0024)

- [x] Refactor `crates/sim-core/src/orders/mod.rs` (was 931 lines) into focused submodules (`mod.rs`, `queue.rs`, `contingency.rs`, `compliance.rs`, `pinned.rs`, `dispatch.rs`, `view.rs`, `transport.rs`, `hierarchy.rs`, `intel.rs`, `directive.rs`, `experience.rs`, `validation.rs`; `mod.rs` is within the 500-line `mod.rs` cap).
- [x] Implement `OfficerExperience` (`Green`, `Regular`, `Veteran`, `Master`) scaling direct command span (overload latency beyond span), max stacked order steps, and max Plan B/C branches.
- [x] Implement stacked `OrderStep` queues (`OnArrival`, `OnFormationReady`, `AfterSeconds`, `OnObjectiveCaptured`, `Immediate`) and perceived-state `ContingencyBranch` triggers (`PinnedForSeconds`, `CasualtiesExceedPercent`, `ObjectiveCaptured`, `OfficerContactLostSeconds`, `AmmoBelowPercent`, `HeavyMgJammedOrLost`) usable both in live Officer Mode and as pre-battle group standing plans in Vanilla Doctrine Mode (zero unseen-enemy leaks, deterministic `order_log`). Group movement orders carry the squad's heavy MG with them (ADR 0022 §7 amendment, `mounts/group_move.rs`); `HeavyMgJammedOrLost` counts a gun as lost only after it has been crewed.
- [x] Expand `aim/safety.rs` (`FireCompliance`) + `morale/gate.rs` + `orders/compliance.rs` with active **disobedience**: danger-close fire refusal, suicidal charge balking (especially into heavy MG fire or without leader voice aura), unauthorized fallback under severe stress/wounds, and fire-discipline breaks — surfacing explicit `ComplianceEvent` notices in `OfficerSnapshot`. Amended 5 December 2026 (ADR 0024 §4): disobedience is logical — never out of cover; danger-close fire is withheld unless a stressed soldier fails a seeded roll (`FiredDespiteFriendlies`); a `Pinned` soldier settles one seeded obey/disobey roll per order (refuse in cover, crawl to cover in the open), weighted by stress, leaving cover and leader in voice range.
- [x] Add Officer Mode v2 UI (`OfficerCommandPanel.svelte` step queue builder, Plan B/C branch selector, disobedience/contingency event log, on-map multi-step route chains in `officer-layer.ts`). *Done 5 December 2026: the queue builder and Plan B/C editor live in `components/officer/OfficerPlanBuilder.svelte` (map clicks record steps while a slot is recording; capacity follows commander experience) with pure helpers in `lib/order-plan.ts`; `officer-layer.ts` draws remaining-step route chains for active plans plus a preview of the draft; a `Hold at Point` tool button was added to the command panel.*
- [x] **Native & browser tests:** experience capacity & overload delay, 3-step queue progression (`Column → SkirmishLine → Assault`), Plan B trigger from perceived state only (no-leak test), standing Plan B firing in Vanilla Doctrine Skirmish, all active disobedience cases deterministic by seed, `(scenario, seed, order_log)` bit-identical replay, and real-browser Officer Mode v2 E2E test. *Native tests in `orders/v2_tests.rs`; browser E2E `Officer Mode v2 builds a two-step plan with a Plan B and draws its route chain` in `tests/browser/officer-mode.spec.ts` (real Worker: exact plan sent, plan active with 2 steps, route chain drawn).*

---

## Phase 31 — Consolidated Schema v7 Bump & Map Maker Authoring (Checkpoint 2)

- [x] **STOP for human approval (Checkpoint 2)** before bumping `schemaVersion` from **6 → 7**. *Approved 5 December 2026.*
- [x] Make all Sprint F portable fields first-class in schema v7 (`emplacedWeapons`, per-unit `proficiencies`, starting `condition` / `illness`, `officerExperience`, group `standingPlan` queues & Plan B/C branches) with `serde`, `ts-rs`, `npm run gen:types`, and automatic in-memory `v1–v6 → v7` migration in `scenario-library.ts` (preserving existing v1–v6 behavior without mutating IndexedDB). *Portable names: unit `startingCondition` and `nonBattleCondition`; v6 → v7 changes only the version because every v7 field is optional.*
- [x] Wire Map Maker authoring: `emplaced` tool & canvas gizmos (mount type, facing arc, initial state, ammo, assigned group), unit proficiency & starting condition/experience editors, and group standing Plan B/C editor. *`components/maker/MakerEmplacedPanel.svelte`, `MakerSoldierCondition.svelte` and `MakerStandingPlan.svelte` (reuses `OfficerPlanBuilder` at engine capacity, with numbered route stops on the map); placement and deletion in `lib/editor-entities.ts`; the Officer Mode briefing also offers a per-battle commander experience override (ADR 0024 §1).*
- [x] **Tests:** Rust v6 → v7 deserialization, IndexedDB/JSON `v1–v6 → v7` migration without rewrite, and Map Maker v7 round-trip authoring test. *Rust: `types/schema_tests.rs`; browser: `tests/browser/schema-v7.spec.ts` (authoring → export → library → real WASM battle; v6 record and file upgrade unchanged; briefing experience); existing v1–v5 migration expectations now read version 7.*

---

## Phase 32 — Bridge Congestion Optimization & Wider 1914 Scenarios

- [x] Profile and eliminate the Sprint E *Vaux-sur-Semois* Loose-mode bridge-parapet A* congestion spike (`32.23 ms` mean → target `< 10 ms` mean natively) while preserving bit-identical `fingerprints.json` and geometry/path oracles. **Done (5 December 2026):** per-phase profiling (`report1914 --variant`, phase means) showed the cost was not A* but ray tests: fire target selection (13.4 ms) and investigation searches (12.8 ms). Three exact changes — an early ray-batch exit once every body ray is blocked (`map.rs`, `RayExit::FirstOrRestBlocked`), dropping a duplicated detectability check in `aim::select_direct_target`, and a two-ray `map::exposed_t` (exactly `exposure_t > 0`, by height-field monotonicity) for the yes/no exposure tests in investigation, engagement, and reposition decisions — cut the unloaded mean from `30.06` to `10.3 ms` on seed 1 and `9.18 ms` over seeds 1–3, with every `report1914` outcome, the geometry oracles (plus a new `exposed_t` oracle over all four 1914 maps), and `fingerprints.json` unchanged. The owner accepted the remaining `~0.3 ms` over target on seed 1 (5 December 2026: small overages are allowed when no exact fix remains and nothing else degrades).
- [x] Author two new built-in France vs. Germany 1914 showcase scenarios (384 × 256 m, playable in both Vanilla Doctrine Mode and Officer Mode v2):
  1. ***La Ferté Ridge, September 1914*** (`la-ferte-1914`): German MG 08 interlocking beaten zones on a terraced ridge vs. a French assault supported by a St-Étienne Mle 1907 section — testing heavy MG grazing lanes, jam friction, flanking capture/turning of emplaced guns, and wound stabilization.
  2. ***Château-Bois Counterattack, September 1914*** (`chateau-bois-1914`): multi-step advance/deploy queues and pre-authored Plan B/C contingencies contesting twin estate objectives under fog of war and emplaced MG fire.
- [x] Extend `sim-bench report1914` to cover the Sprint F scenarios with meaningful doctrine/MG/contingency contrasts (`--scenario la-ferte|chateau-bois`; heavy-MG rounds, guns changing hands, and Plan B / Plan C activations per variant; variants in `crates/sim-bench/src/report1914_variants.rs`).
- [x] Heavy-MG self-defence target priority (owner request, 5 December 2026; `mounts/targeting.rs`): an emplaced gun engages an observed enemy that fired on its crew within `fire_target_memory_seconds` before nearer targets, and an in-arc one overrides an ordered beaten zone. Native tests in `mounts/targeting_tests.rs`; `fingerprints.json` unchanged (the doctrine suite fields no heavy MGs).
- [x] `FireDiscipline::HoldFire` (owner request, 5 December 2026; ADR 0018 amendment, `aim/hold_fire.rs`): squads and heavy MGs stay silent until an observed enemy fires on them (or the gun's crew) or closes within 25 m, so a standing plan can hold fire, wait, and then open (`SetFireDiscipline` steps). Added within the unreleased schema v7 (no version bump); available in doctrine fields, Officer Mode orders, and the plan builder. It does not rescue the *La Ferté* St-Étienne: its red-trousered crew (conspicuity 1.25) is spotted on the knoll at about 150 m and fired on by tick 3, which releases the hold, so the authored opening burst is kept.
- [x] 3:1 attack tests (owner request): `report1914` variants copy French escouades, with their standing plans, until the attacker fields three soldiers per defender. Final 10-seed results (6 December 2026, after fire postures, movement under fire, and the volley cadence): *La Ferté* 3:1 wins 3 of 10 (parity: none); the 3:1 sunken-lane flank still fails. *Château-Bois* 3:1 fails in all 10 seeds, and the 3:1 fire-and-manoeuvre plan wins 1 of 10. The owner deferred further balance passes; tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- [x] Fire postures (owner request, [ADR 0025](../decisions/0025-fire-postures-and-kneeling.md)): stopped soldiers take the lowest posture that still sees the threat (prone, the new kneeling, or standing). Repositioning scores cells in that posture, and doctrine `firePosture` can force one. Fingerprints refreshed with approval; defenders now win *La Ferté* (accepted), *Château-Bois* is unchanged. Before/after in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- [x] Movement under fire (owner request, [ADR 0025 §6](../decisions/0025-fire-postures-and-kneeling.md)): soldiers advance crouched in the enemy's view, by alternating rushes under fire, and crawl the last metres into a seen firing position. Doctrine `fireWhileRushing` (default on) lets the men down between rushes shoot. Fingerprints refreshed with approval. Before/after in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).

---

## Phase 33 — Full Verification, Benchmarks & Documentation

- [x] Run full `npm run verify`, unloaded `npm run bench:rust:check`, `sim-bench report1914` (all built-in 1914 scenarios), `sim-bench mg-study`, and real desktop Chromium WASM `@stress` checks; record all tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md). *Done 6 December 2026: all pass; the run also found and fixed order route preferences being planned in decisions and discarded by movement (half-second decision spikes on* Château-Bois*).*
- [x] Update [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [MAP_MAKER.md](../../MAP_MAKER.md), [TERRAIN.md](../../TERRAIN.md), [crates/sim-core/AGENTS.md](../../crates/sim-core/AGENTS.md), [apps/web/AGENTS.md](../../apps/web/AGENTS.md), [README.md](../../README.md), and [ROADMAP.md](ROADMAP.md).
- [x] **STOP for human approval (Checkpoint 5)** before any edits to [MVP.md](../../MVP.md) or [SCOPE.md](../../SCOPE.md).

---

## Human checkpoints in Sprint F

| When | What | Checkpoint |
| --- | --- | --- |
| End of Phase 27 | Approve Proposed ADRs 0022–0024, Sprint F Phases 27–33, and proposed schema v7 field set | 2, 3 |
| End of Phase 28 | Approve Two-Layer Wound behavior change: before/after `report:doctrine` tables and updated `crates/sim-bench/fingerprints.json` | 3 |
| Start of Phase 31 | Execute single consolidated `schemaVersion` 6 → 7 bump (with `v1–v6` in-memory migration) | 2 |
| Phase 33 | Approve any edits to `MVP.md` / `SCOPE.md` reflecting Sprint F | 5 |
| Any phase | Any new Rust/npm dependency, unexpected fingerprint drift, loosened tolerance, deleted test, or new art/audio asset | 1, 3, 4, 6 |

---

## Definition of done

- Phases 27–33 are checked off here, with per-phase summaries, `mg-study` & `report1914` tables, and unloaded native + Chromium WASM benchmarks recorded in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- Emplaced MG 08 and St-Étienne Mle 1907 teams, two-layer wounds/fitness/stabilization, and Officer Mode v2 queues/Plan B–C/disobedience all produce clear, observable tactical contrasts with zero unseen-enemy leaks.
- `npm run verify` and unloaded `npm run bench:rust:check` pass; `battle.rs`, `combat.rs`, `item_actions.rs`, and `orders/mod.rs` satisfy F7 hygiene caps with zero boundary violations.
- Handoff follows [AGENTS.md](../../AGENTS.md), flagging any test edits and before/after doctrine reports.
