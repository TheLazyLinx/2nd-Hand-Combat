# Sprint G — Health, Balance & Fire Discipline

Status: **Complete and merged to `main` (PR #26, `f002c5e`, 7 December 2026).** BAL-1 stays open for a separate manual balance pass (owner, Checkpoint G2). Branch `feat/sprint-g-health-balance-fire-discipline` from `main` `3530a5b`. The plan was approved by the owner on 6 December 2026 (Checkpoint G0) with three changes: the 3:1 target, the rifle duel bands, and the answers for Phases 39 and 42.
Home in the repository: `docs/sprints/SPRINT_G.md`.
Forward context: [docs/sprints/ROADMAP.md](ROADMAP.md) · Previous sprint: [docs/sprints/SPRINT_F.md](SPRINT_F.md) · Source of findings: [docs/reviews/2026-12-06-code-health-review.md](../reviews/2026-12-06-code-health-review.md).

> **Numbering note:** Phases 34–43 continue from Sprint F Phases 27–33. Refer to them as "Sprint G Phase 34" and so on.

## Goal

Pay down the debt that the Sprint E and F merges left behind, and fix the balance problems they recorded but deferred. The sprint adds no new setting or army. It ships three things:

1. **A healthier codebase:**
   - the bugs and boundary problems from the 6 December review fixed;
   - every production file back under its line cap;
   - `Battle::step_with` broken up;
   - context structs instead of long argument lists;
   - wire constants generated rather than hand-copied.
2. **Working 1914 tactics:**
   - the *La Ferté* flank and its supporting machine gun work;
   - squads can coordinate on another squad's arrival instead of a timer;
   - a 3:1 attack with competent tactics wins 25–33% of the time. Without artillery the defender still has the edge.
3. **Fire that depends on aiming, discipline, and training as well as the rifle ([ADR 0026](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)):**
   - aiming time and fire tempo;
   - ranged-in machine guns;
   - leader-timed volleys with fire discipline;
   - condition-slowed cycling;
   - one scenario schema bump to v8.

## Why this order

1. **The *La Ferté* fix first (Phase 35):** the owner approved it, it is self-contained (one scenario and the formation rule), and it gives later calibration a working scenario.
2. **Quick fixes (Phase 36):** small, user-visible, and with no effect on outcomes. Each comes with the test that was missing.
3. **Structural work before new simulation code (Phases 37–38):** ADR 0026 adds fields and logic to files already over their cap, such as `types/doctrine.rs`, `definitions/mod.rs`, `definitions/ww1.rs`, `battle.rs`, and `ballistics.rs`. Splitting them while `fingerprints.json` must stay **identical** proves the refactor exact. It also lets the new code land in small modules. Generating the wire constants (ARCH-4) before Phase 41 stops new hand-copied limits.
4. **The arrival condition, then ADR 0026 in the simulation (Phases 39–40):** both are proven natively in Rust before any document format changes.
5. **One schema bump (Phase 41):** every new portable field (`fireTempo`, `tempoLatitude`, `rangedIn`, the arrival condition) ships in a single `schemaVersion` 7 → 8 bump, as Sprint F did for v7.
6. **Calibration last (Phase 42):** balance targets are measured once every mechanic is in. Fingerprints are refreshed once more, at Checkpoint G3.

## Out of scope

- New armies, eras, or weapons (BEF, 1915+, LMGs, grenades recalibration).
- Artillery: ADR 0026 §4a only leaves a seam for registered targets.
- Soldier Mode, Campaigns, kilometre terrain, multiplayer.
- The art sprint and audio.
- A separate per-soldier rifle proficiency or `fire_discipline` value (ADR 0026, resolved question 6).

## Decisions this plan assumes

| # | Decision | Agreed direction | Checkpoint |
| --- | --- | --- | --- |
| G1 | Balance target | Defender bias is intended. A 3:1 attack with competent tactics wins **25–33%** of seeds while there is no artillery. Revisit when artillery arrives. | Owner, 6 Dec 2026 (revised from ≥ 50%) |
| G2 | Aiming, tempo, ranged-in guns, volleys | [ADR 0026](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md), **Accepted**. | Owner, 6 Dec 2026 |
| G3 | Rifle duel targets | G98 wins **55–60%** at 100 m and **50–55%** from 200 m. Both rifles keep 4.0 MOA. | ADR 0026 §8 (bands revised by the owner) |
| G4 | Single schema bump | `schemaVersion` 7 → 8 in Phase 41, with in-memory v1–v7 → v8 migration that never mutates stored records. | Approved with ADR 0026 |
| G5 | *La Ferté* fix | French St-Étienne in concealment and cover, out of the MG 08s' starting view, prone crew; lane bent behind the western crest. | Owner, 6 Dec 2026 |
| G6 | Corridor formations | Formation slots respect a narrow route corridor instead of spreading out of it (review BAL-2, option 2). Recorded as an ADR 0018 amendment. | Owner, 6 Dec 2026; fingerprints at G1 |
| G7 | Arrival condition | A plan condition "another squad has reached its position", for fire and manoeuvre without timers. Recorded as an ADR 0024 amendment. | Owner, 6 Dec 2026 |
| G8 | Structural phases change no outcome | Phases 36–38 keep `fingerprints.json` and every `report1914 --seeds 3` figure byte-identical. Any exception stops for approval. | ADR 0007 |
| G9 | File caps | Every file a phase touches ends at or under its cap (about 400 lines; 500 for `mod.rs`), or at least no larger than at the start of the sprint. | AGENTS.md |

---

## Phase 34 — Review, decisions & plan (docs only)

- [x] Code health review: [docs/reviews/2026-12-06-code-health-review.md](../reviews/2026-12-06-code-health-review.md), with 27 rated findings and owner decisions 1–21.
- [x] BAL-2 read-only investigation (root causes recorded in the review).
- [x] [ADR 0026](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md) drafted and **Accepted** by the owner (6 December 2026).
- [x] [ADR 0009](../decisions/0009-ballistic-dispersion-and-traced-shots.md) rewritten retrospectively from the implementation.
- [x] Branch `feat/sprint-g-health-balance-fire-discipline` created; this plan written; [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md) and [ROADMAP.md](ROADMAP.md) updated.
- [x] **Checkpoint G0 — owner review of this phase plan** (approved 6 December 2026):
  - 3:1 target 25–33%;
  - rifle duel bands 55–60% and 50–55%;
  - arrival news travels with the command delay;
  - BAL-4: report "held" separately.

**Baselines (at `3530a5b`, used for every comparison in this sprint):**
- `npm run test:rust`: 362 passed.
- `report1914 --seeds 10` and `mg-study`: the final Sprint F tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md) (Phase 33).
- `rifle-study --seeds 20`: G98 wins 16–18 of 20 in volley and 10–17 of 20 at will.
- `bench:rust:check`: the 12 budgeted rows of Phase 33.

## Phase 35 — *La Ferté*: the flank and the support gun (BAL-2)

Root causes (review BAL-2):
1. The St-Étienne crew is hit from tick 2.
2. The lane crosses the western crest in view and is enfiladed.
3. Skirmish Line spreads the flank squad out of the lane.

MG pivot speed (cause 4) is handled by ADR 0026 §4 in Phase 40.

- [x] **Scenario data** ([la_ferte1914.rs](../../crates/sim-core/src/definitions/la_ferte1914.rs)):
  - Move the St-Étienne into concealment, with cover (a low parapet or wall face in the knoll copse), out of both MG 08s' starting line of sight.
  - Start its crew prone.
  - Bend the sunken lane so it runs behind the western crest before turning east.
  - Done (6 December 2026): the gun sits in the knoll copse behind a 0.6 m parapet, its crew starts prone (new start-in-doctrine-posture rule, ADR 0025), and it holds fire for 40 s. The gun clears the parapet from its own 0.70 m muzzle, not its prone gunner's (ADR 0022 §5 fix). The lane now runs in three legs over the crest's low northern shoulder. It is 3 m deep with 0.55-grade banks, and its two western legs run in a cutting at the valley's level. A 1.8 m lane over the crest top was in view of the upper-terrace MG 08 down the forward slope.
  - Update the scenario description if it changes.
- [x] **Corridor formations:** when a squad follows a route through a narrow corridor (lane, gap, or protected path), its formation slots compress into the corridor width instead of spreading across it, and reopen at the corridor exit. Native tests:
  - a Skirmish Line squad on a 6 m lane stays inside it;
  - on open ground the slots are unchanged.
- [x] Amend [ADR 0018](../decisions/0018-1914-squad-formations-volley-inertia-and-presets.md) with the corridor rule (amendment section, cross-linked).
- [x] **Regression test:** in the `sunken_lane_flank` variant, the flank squad reaches its assault line (fails before the fix). Added as `crates/sim-bench/tests/la_ferte_flank.rs` (at least 2 of 3 seeds within 600 s; before the fix the flank never passed x ≈ 113).
- [x] Re-run `report1914 --scenario la-ferte --seeds 10` and the doctrine fingerprints. Record before and after.
  - Doctrine fingerprints: unchanged (`standard_doctrine_outcome_fingerprints_match_baseline` passes).
  - `report1914 --seeds 10`, HEAD (3530a5b) → Phase 35. Vaux-sur-Semois and Château-Bois are unchanged. On Bois-le-Comte, the corridor rule acts on its sunken lane: *as authored* goes 67 → 68 s with casualties 18.3 / 23.6 → 18.0 / 24.1, and *no fire base* 40 → 39 s. Outcomes are the same.
  - *La Ferté Ridge*, outcomes (casualties FR / DE):

    | Variant | Before | After |
    | --- | --- | --- |
    | as authored | DE Objective 1, DE Rout 9; 301 s (37.5 / 4.5) | DE Objective 6, DE Rout 4; 1136 s (36.2 / 6.5) |
    | no MG 08 | FR Elimination 2, FR Rout 8; 117 s (12.1 / 17.5) | FR Elimination 3, FR Rout 7; 107 s (6.4 / 18.1) |
    | no St-Étienne | DE Rout 10; 122 s (35.7 / 5.4) | DE Objective 5, DE Rout 5; 975 s (35.4 / 4.8) |
    | Close Order (Line + Volley) | DE Rout 10; 100 s (37.1 / 2.1) | DE Objective 10; 1800 s (35.0 / 8.5) |
    | sunken-lane flank | DE Objective 10; 1800 s (13.6 / 0.8) | DE Objective 10; 1800 s (10.3 / 6.5) |
    | 3:1 as authored | FR win 3, DE win 7; 299 s (46.9 / 9.4) | DE Objective 9, DE Rout 1; 1631 s (46.9 / 10.6) |
    | 3:1, reinforcements join the flank | DE Objective 10; 1800 s (21.6 / 1.2) | DE Objective 10; 1800 s (17.4 / 6.0) |

  - The flank now reaches its assault line (5 of 5 traced seeds, at 285 s) and fights there, but its assault still fails.
  - **3:1 as authored, 30 seeds:** 7 / 30 → 2 / 30 French wins. Splicing HEAD's map or forces into this build (30 seeds each) attributes the drop to the map, not the St-Étienne. HEAD map with HEAD forces wins 7, with new forces 5. The new map with HEAD forces wins 1, with new forces 2. The old straight lane crossed the crest's west slope with woodland hedgerows at y 28–66, and the northern escouades used it as covered approach. The new lane runs further north. For the owner at G1.
  - Found by `verify:fast`: `catalog()` builds every scenario preset, and doctrine resolution (`groups.rs`) called it once per unit for the default doctrine. The heavier lane cutter made `catalog()` 2 → 14 ms, pushing WASM analysis past the client's 10 s deadline. The default doctrine is now `definitions::default_doctrine()`, and native analysis of each preset dropped to 0.23 s (HEAD 0.40 s).
- [x] **Checkpoint G1 — fingerprint refresh** (owner approval, with before/after reports). Approved by the owner, 6 December 2026: the *La Ferté* behaviour changes are accepted. The drop in 3:1 frontal wins (7 → 2 of 30) is accepted for now and left to the Phase 42 calibration. No fingerprint refresh was needed, because the standard doctrine fingerprints are unchanged.

## Phase 36 — Quick fixes and documentation drift (no outcome change)

- [x] **BUG-1:** Skirmish can start a custom scenario that has Officer Mode defaults. Add a browser test with a scenario authored in Map Maker with Officer Mode defaults. Done: a Skirmish run is a Vanilla run (`skirmishRun` drops `officerMode`), and Reset restores the setup with its defaults. Browser test in `map-maker.spec.ts`.
- [x] **ARCH-3:** move the viewer lock and commander sync into `sim-core`. The lock checks that the Commander viewer is the scenario's actual commander. Add native and browser tests that the lock cannot be bypassed. Done: `viewer_policy.rs` (`initial_viewer`, `resolve_viewer`, `follow_commander`) with native tests, and `officer-viewer-lock.spec.ts` through the real Worker.
- [x] **BUG-2:** the Worker frees the `WasmBattle` when the start viewer is rejected.
- [x] **BUG-3:** `checkStructure` clears stale analysis after a failed check. Done differently: `checkStructure` no longer supersedes setup analysis, so a refused record leaves the setup's analysis in place. No test: the failure needs a setup analysis in flight at the moment of refusal, a race a browser test cannot reliably produce.
- [x] **TOOL-1:** add `rust-toolchain.toml` and make CI use it. The file already existed. CI now installs from it and fails on a compiler mismatch. Not yet run on GitHub.
- [x] **SMELL-7:** remove dead-code allowances or correct their comments. Removed `ITEM_C96_RED9` and `WithholdReason::MoraleRefusal`, and noted the latter in ADR 0019.
- [x] **DOC-1:**
  - rewrite ADR 0010 (groups, acting leaders) from the implementation;
  - fix the stale rows in `apps/web/AGENTS.md` and `crates/sim-core/AGENTS.md`;
  - fix the `IMPROVEMENT_PLAN.md` status line and the `SPRINT_E.md` E13 sizes;
  - archive `Issue and Bug list.md`.
- [x] **DOC-1, root `AGENTS.md` rule 8** (the MVP wording): **owner approval needed** before editing. Approved 6 December 2026: the MVP is complete, and work is now towards production.

## Phase 37 — Structural refactor and performance (Rust; fingerprints identical)

Gate for every item: `fingerprints.json` unchanged, geometry and path oracles bit-identical, and `report1914 --seeds 3` output identical.

- [x] **ARCH-2 with SMELL-1:**
  - break `Battle::step_with` into named stage functions over a `StepContext`;
  - replace the 35 `too_many_arguments` allowances with context structs where the arguments travel together.

  Done (gate held: fingerprints and oracles unchanged, `report1914 --seeds 3` outcomes identical):
  - `step_with` runs `sustain`, `perceive`, `decide`, `move_units`, `resolve_combat`, and `conclude` in [battle/step.rs](../../crates/sim-core/src/battle/step.rs), with the decision stage in [battle/decide.rs](../../crates/sim-core/src/battle/decide.rs). `battle.rs` went from 890 to 487 lines. No separate `StepContext` was needed: a `Terrain` view is two references, so each stage takes its own.
  - Context structs: `CombatStage` (combat), one `FireContext` shared by rifle fire, grenades, melee strikes, and heavy-MG bursts (`aim/round.rs` lands every round the same way), `OrderSubjects` (the units, formations, mounts, and tick an order acts on), `WorldView` (read-only units, grid, terrain, and tick), `ContactReport` (a relayed contact), and `SearchParams` for route cost. `write_units` reads the map and cache through its `Terrain`.
  - 4 allowances were stale (7 arguments or fewer). 5 remain, each with a one-line reason: the positional catalog and order-of-battle builders (`ww1::item`, `scenarios::command`, `la_ferte1914::mg_team`, `sim-bench` `scale1914::force`) and `MoraleSystem::update`, which mutates `units` and so cannot take a read-only `WorldView`.
  - Test call sites changed to the new signatures only; no assertion changed. `unit.rs` is 5 lines longer until its ARCH-1 split below.
- [x] **ARCH-1 file splits.** Splits proposed in the review:
  - `map.rs` → `map/{bounds,rays,spotting,exposure,movement}.rs`;
  - `navigation.rs` → `navigation/{scratch,astar,dijkstra,route}.rs`;
  - `inventory.rs` → item registry and accounting;
  - `validation.rs` → structural, draft/start, and analysis;
  - `unit.rs` → perception memory, combat state, and vitals.

  ADR 0026 lands in some of these files, so these go first:
  - `types/doctrine.rs`;
  - `definitions/{mod,ww1}.rs`;
  - `ballistics.rs`;
  - `item_actions.rs`;
  - `mounts/crew.rs`;
  - `groups.rs`;
  - `types/snapshot.rs`.

  Also split `sim-bench`'s `bench.rs` and `doctrine_suite.rs`.

  Done. Code moved unchanged: each module became a directory whose children import the parent with `use super::*`, and the parent re-exports them, so no call site outside a split module changed. Tests: 374 before and after, with no assertion changed. Gate held: `fingerprints.json` unchanged, geometry and path oracles bit-identical, and `report1914 --seeds 3` outcomes identical to the Phase 37 baseline (timings excluded).

  | File (lines at Sprint G start) | Now |
  | --- | --- |
  | `map.rs` (1,622) | `map/`: `mod.rs` 169 (bounds, clearance, surfaces), `geometry.rs` 214, `rays.rs` 369, `spotting.rs` 292, `exposure.rs` 146, `movement.rs` 206, `tests.rs` 259 |
  | `navigation.rs` (1,543) | `navigation/`: `mod.rs` 286 (scratch buffers), `dijkstra.rs` 196, `astar.rs` 379, `route.rs` 210, `test_search.rs` 107 (test-only), `tests.rs` 400 |
  | `inventory.rs` (1,188) | `inventory/`: `mod.rs` 322, `registry.rs` 275, `usage.rs` 298, `tests.rs` 307 |
  | `validation.rs` (1,315) | `validation/`: `mod.rs` 142, `structural.rs` 132, `scenario.rs` 295, `analysis.rs` 221, `tests.rs` 328, `analysis_tests.rs` 227 |
  | `unit.rs` (723) | `unit/`: `mod.rs` 382 (including `Vitals`), `perception_memory.rs` 261, `combat_state.rs` 113 |
  | `battle.rs` (890) | `battle.rs` 253, `battle/step.rs` 236, `battle/decide.rs` 280, `battle/views.rs` 244 (read-only viewer queries and snapshots) |
  | `decisions/mod.rs` (707) | `mod.rs` 419, `acceptance_tests.rs` 286 |
  | `definitions/mod.rs` (869) | `mod.rs` 214, `units.rs` 307, `weapons.rs` 126, `tuning.rs` 68, `maps.rs` 163 |
  | `definitions/ww1.rs` (557) | `ww1/`: `mod.rs` 234 (IDs, loadouts, unit specs), `items.rs` 199, `arms.rs` 135 |
  | `types/doctrine.rs` (596) | `doctrine.rs` 383, `doctrine_options.rs` 201, `doctrine_tests.rs` 25 |
  | `types/snapshot.rs` (401) | `snapshot.rs` 306, `outcome.rs` 107 (results and impacts) |
  | `ballistics.rs` (602) | `ballistics/`: `mod.rs` 288, `hits.rs` 275, `grenade.rs` 59 |
  | `item_actions.rs` (444) | `item_actions/`: `mod.rs` 247, `proposals.rs` 206 |
  | `groups.rs` (437) | `groups/`: `mod.rs` 112, `inherit.rs` 202, `validate.rs` 136 |
  | `mounts/crew.rs` (431) | `mounts/crew/`: `mod.rs` 301, `candidates.rs` 76, `directive.rs` 73 |
  | `sim-bench` `bench.rs` (704) | `bench/`: `mod.rs` 362, `setup.rs` 245, `table.rs` 66, `tests.rs` 45 |
  | `sim-bench` `doctrine_suite.rs` (617) | `doctrine_suite/`: `mod.rs` 296, `scenarios.rs` 330 |

  - **Names that differ from the review:**
    - `map/bounds.rs` became `geometry.rs`, because bounds and clearance were small enough to stay in `mod.rs`.
    - Navigation's scratch buffers stay in `navigation/mod.rs`.
    - `Vitals` stays in `unit/mod.rs`, since it was too small for its own file.
  - **Visibility:** private items moved into a child became `pub(super)`. Navigation's `costs` field became `pub(super)` for its tests. `mounts::crew::unit_directive` is `pub(in crate::mounts)`.
  - **Generated types:** the wire types that moved (`types/doctrine_options.rs`, `types/outcome.rs`) leave the generated types unchanged (`check:types-sync`).
  - **Still over the cap, outside ARCH-1:** `compact_snapshot.rs` (569), `sharing.rs` (535), `perception.rs` (526), `formations/mod.rs` (535), `melee/mod.rs` (502), `spatial.rs` (481), `oracles.rs` (916, test-only), and `sim-bench` `rifle_study.rs` (418).
    - None grew this sprint.
    - Most of their length is inline tests, which is why the review's count of production lines left them out.
- [x] **ARCH-5:** one item registry with stable IDs, with no positional numbering and no duplicate `cfg(test)` copy.

  Done. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical.
  - [inventory/registry.rs](../../crates/sim-core/src/inventory/registry.rs) composes `ITEMS` once, at compile time, from ordered parts: the core items, the 1914 table, the bayonet, and then test items. Every production item keeps its position, so `ItemId` values are unchanged.
  - Every `ITEM_*` constant is `item_id("…")`, a compile-time lookup by string ID. A misspelled or duplicated string ID fails the build; both were checked by temporarily breaking the table.
  - `ItemId`'s field is private to the registry, so every `ItemId` indexes a real entry.
  - The four test items moved to a test-only `inventory/test_items.rs`, appended as the last part.
  - New tests in `inventory/registry_tests.rs` check that every constant resolves to its own string ID and back, that test items follow every production item, and that unknown IDs are rejected.
- [x] **ARCH-6:** remove the `cfg(test)` behaviour from production paths. Test-only specs move to test fixtures.

  Done. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical.
  - **In-step test hook removed.** `sustain` no longer resyncs the terrain cache or resizes scratch buffers under `cfg(test)`. `TerrainCache` lost `sync_if_mutated` and its three test-only map copies.
    - The one test that changes a running battle's map now calls `Battle::mutate_map_for_test` in `battle_tests.rs`, which rebuilds the cache. That test fails if the rebuild is removed.
    - No test changes the unit count, so the resize branch was dead.
  - **Composed tables.** The weapon, unit, and bayonet tables are each composed once from ordered parts, like `ITEMS`, using the shared [const_table.rs](../../crates/sim-core/src/const_table.rs).
    - Test-only specs moved to the `cfg(test)` fixture [definitions/test_specs.rs](../../crates/sim-core/src/definitions/test_specs.rs) and form each table's last part.
    - `WeaponId`s stay explicit indices: item specs name weapons and weapon specs name items, so deriving both by lookup would be a const cycle. A compile-time check ties every `WEAPON_*` constant to its spec's string ID instead.
    - `max_conspicuity()` gives the same value in both builds, because every test unit has conspicuity 1.0, below the production maximum of 1.3.
  - **Wrappers moved.** Test-only wrappers moved out of production files into `cfg(test)` `test_support` modules:
    - `map` (11 wrappers);
    - `navigation` (`Route::prepare`, `Route::advance`, `weighted`);
    - `decisions` (`decide`, `decide_with`);
    - `combat` (`execute`, `execute_recording`, `test_pads`);
    - `movement` (`execute`);
    - `perception` (`observe_all`, `observe`);
    - the string-ID `Inventory` helpers.

    Call paths are unchanged.
  - **Still behind `cfg(test)` in production files, on purpose:**
    - read-only `*_for_test` accessors;
    - `Battle::set_sharing_enabled` (the sharing on/off identity tests need it);
    - `Unit::new`;
    - the `ITEM_FRAG_GRENADE` constant;
    - `wounds::condition_loss_range`, a test oracle. Sharing it with `resolve_trauma` would mean reworking that function's float arithmetic.

    None of them runs inside a production step.
  - **Test edits:** one call site changed to `mutate_map_for_test`, with no assertion changed. Test files gained explicit imports that used to come from `cfg(test)` imports in production files.
- [x] **ARCH-7:** split `orders/view.rs` by responsibility so that the read-only view really is read-only.

  Done. The mutating per-tick stages `step_group_plans`, `wake_finished_hesitations`, and `update_commander_follow` moved unchanged to [orders/plans.rs](../../crates/sim-core/src/orders/plans.rs) (187 lines). [orders/view.rs](../../crates/sim-core/src/orders/view.rs) (209 lines) now holds only directive resolution and viewer snapshots, with no `&mut` borrow, and its header says so. Gate held: outcomes identical.
- [x] **SMELL-3 to SMELL-5:**
  - one subtree helper, with the group hierarchy logic out of `fog.rs`;
  - one hostility predicate through the diplomacy hook;
  - one stagger and phase scheduler.

  Done. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical, including after the `HashSet` to `BTreeSet` iteration change.
  - **SMELL-3:** `groups::subtree_ids` replaces `fog::group_subtree_ids` and `formations::slots::allowed_group_ids`.
    - One pass builds a child index, then a walk from the root collects the subtree. The cost is linear in the number of groups, where the old versions were quadratic.
    - For every validated (acyclic, depth-bounded) scenario it returns the same IDs as both old versions.
    - It returns a `BTreeSet`. The `orders/queue.rs` loops over a subtree used to run in `HashSet` order, which changes from process to process. Each loop body acts on one group, so order did not matter, but it is now deterministic by construction.
    - Four unit tests in `groups/tests.rs` cover the subtree, an unknown root, and malformed cycles.
  - **SMELL-4:** `types::is_hostile` is the single predicate. `Scenario::is_hostile` was a wrapper with no caller outside the crate, so it was removed.
    - The duplicated `objectives::has_hostile_pair` and `results::hostile_pair` became one `any_hostile_pair`. `ObjectiveSystem::step` lost its now-unused `scenario` parameter.
    - **Deviation from the review**, which preferred the scenario method (or a `Relations` value) as the entry point: most of the roughly 19 call sites (perception, aim, melee, mounts, fog) have no `Scenario` in reach. Threading one through now would be plumbing for diplomacy, which is not requested. The free function is the documented hook, so a relations table changes one function and gains its data there.
  - **SMELL-5:** [schedule.rs](../../crates/sim-core/src/schedule.rs) holds `phase`, `due`, and `first_decision_deferred`.
    - The decision cadence, staggered first decisions, far-sight refresh (`perception::far_sample_due`), and the movement threat-replan gate now all call it, so no copy of `id * 7` remains.
    - The morale routing replan stagger uses a different hash for a different purpose, so it stays.
    - Two unit tests cover the spread and the first-window deferral.
- [x] **SMELL-6:** name the tuning literals in decision and order code, gathered with `TUNING`. Phase 42 calibrates through these knobs.

  Done, with every value unchanged. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical.
  - `TUNING.search` (`DecisionSearch`, 15 fields) holds the decision search budgets: the engage, fallback, fallback-retry, reposition, and investigate cost multiples, radius margins, `Protected` risk multipliers, and investigate caps.
  - `TUNING.orders` (`OrderTolerances`, 12 fields) holds the order arrival tolerances, the assault-charge target radii, the follow-retarget distance, the unauthorized-fallback step, and the formation slot tolerance.
  - Every replacement keeps the original evaluation order, so results are bit-identical.
  - **Left inline:** fold seeds, identity budgets (`1.0` for `Fastest`), the radius-to-diameter `* 2.0`, and ring-sampling resolution (start radius and minimum points per ring), which sets search resolution rather than balance.
  - **Not moved:** the named `pub(crate) const` values elsewhere in the crate. They are already findable by name, and BAL-1 to BAL-3 can move any it tunes.
- [x] **PERF-2:** compute `ViewerVisibility` once per published frame.

  Done. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical.
  - `Battle::viewer_frame(viewer)` returns a `ViewerFrame` (`battle/frame.rs`) that computes the viewer's visibility once and serves every filtered part: compact units, impacts, contacts, groups, objectives, mounts, officer, inventory, inspection, and the full `Snapshot`. It borrows the battle immutably, so its visibility cannot go stale.
  - The `*_for_viewer` methods on `Battle` stay as one-shot conveniences over a frame, so native tests and the bench are unchanged.
  - `sim-wasm` replaces the seven per-part compact exports and the two inspection exports with `publish_frame` (every part of a compact publish) and `inspect_unit`. A non-All-seeing compact publish now runs the visibility pass once instead of six to eight times, and makes one WASM call instead of nine.
  - `worker.ts` reads and frees the frame in one place. Its `hasMounts` flag is gone: it only skipped a separate mounts call, and Rust already returns an empty list without mounts.
- [x] **PERF-3:** remove the per-tick allocations in the step, combat, and order paths.

  Done. Gate held: `fingerprints.json` unchanged and `report1914 --seeds 3` outcomes identical.
  - The routing grants, per-unit decisions, and contact observations are now `Battle` scratch fields (`routing_granted`, `decision_scratch`, `contact_scratch`).
  - The combat stage's `near_misses`, suppression scratch, `hits`, `buddy_aids`, and `heals` live in a `CombatScratch` that `Battle` owns and lends to `CombatStage`.
  - Each buffer is cleared (and `heals` sized to the unit count) at the start of its stage, so every stage starts from the state a fresh allocation gave it.
  - **Order path:** the per-plan subtree walk is now linear (SMELL-3). It still builds one small `BTreeSet` per active plan per tick, and compliance events still carry `String` payloads. Both are left: they are bounded by the plan count and the event rate, not the unit count.
- [x] **PERF-1:**
  - add a budgeted Loose-doctrine 1914 row to `bench:rust:check` (an accepted-exception row if needed);
  - profile the 400 ms+ *Vaux* spike;
  - cap per-tick search work as `ROUTING_SEARCHES_PER_TICK` does.

  A cap that changes outcomes stops for approval: it falls outside gate G8.

  Done, with outcome changes approved 6 Dec 2026 (outside gate G8).
  - **Cause (profiled):**
    - Every spike is in the decision stage, on wide investigation searches.
    - Squads that never see the enemy get a fresh, position-jittered contact report every few ticks. Each one re-armed an investigation the soldier had already found unreachable.
    - A report also wakes the whole squad at once. Each soldier then ran the same failing bounded Dijkstra, about 20,000 cells with an `exposed_t` ray test on each, about 30 ms.
    - Ten soldiers on one tick made a 330 ms step. Ray tests are 85% of each search's cost.
    - Reports jitter the target position, so caching exposure by position never hits. No fix keeps outcomes identical.
  - **Fix:**
    - **Budget:** `INVESTIGATION_SEARCHES_PER_TICK = 1` wide search (A* or the bounded Dijkstra). A refused soldier waits and carries on meanwhile. Waiting soldiers take turns round-robin from a persistent cursor, and the turn holder decides that tick (`battle/decide.rs`, `InvestigationBudget`).
    - **No re-arm:** a contact found unreachable stays investigated while reports land within `TUNING.search.unreachable_rearm_m` (10 m) of where it was judged. A direct sighting or a farther report re-arms it (`unit/perception_memory.rs`).
  - **Bench row:** `1914-vaux-loose` is the *Vaux* preset under the Loose Skirmish variant, seed 1, first 1,200 steps.

    | | Mean (ms) | p99 (ms) | Worst (ms) | Steps > 50 ms |
    | --- | ---: | ---: | ---: | ---: |
    | Before | 17.67 | 295.6 | 333.5 | 93 |
    | After | 7.85 | 37.1 | 47.2 | 0 |

    - It is an accepted exception: worst ≤ 50 ms and no step over 50 ms (ADR 0001 notes). One wide search is about 30 ms, so a tick that runs one cannot meet the 20 ms proxy.
    - The margin is thin: repeated runs peak at 41–46 ms.
    - Measured alone, each half falls short. The budget alone gives worst 77 ms, mean 10.7 ms. The no-re-arm rule alone gives mean 8.3 ms, worst 352 ms.
  - **Doctrine report, before → after:**
    - `position_cover` and `position_balanced`: every aggregate is identical; only the fingerprint moved.
    - `route_protected`: F0 wins 0 → 10%, draws 70 → 20%, length 51.0 → 37.3 s, shots 0.8 → 2.0, damage taken 97.3 → 124.0, cover 93.7 → 84.6%, advance/engage 58/27 → 77/1%. It stays clearly distinct from `route_fastest` (cover 42.7%).
    - Every other row is unchanged.
    - The no-re-arm rule alone leaves the suite identical, so all three changes come from the budget shifting when soldiers start investigating.
    - `fingerprints.json` updated for these three.
  - **`report1914 --seeds 3`:** 18 of 26 variants shift.
    - Winners change in *Bois-le-Comte* Loose (France 2–1 → 1–2), *Vaux* Loose (France 1, Germany 1, draw 1 → Germany 2, draw 1), *Vaux* French Loose vs Column (Germany 2 → 3), and *Vaux* Synchronized Volley (Germany 1, draws 2 → Germany 2, draw 1).
    - *La Ferté* "no MG 08" gains one Elimination.
    - *Château-Bois*: "as authored" goes from Objective ×3 to 2 Objective + 1 Rout; "no MG 08 in the park" from Rout ×3 to 2 Objective + 1 Rout; "3:1 fire and manoeuvre" from 2 Objective + 1 Rout to Objective ×3.
    - Phase 42 (BAL-1 to BAL-3) recalibrates these scenarios from this new baseline.

## Phase 38 — Contracts and web hygiene (no outcome change)

- [x] **ARCH-4:** generate the compact snapshot layout and the plan limits from Rust (`gen:types` or a generated constants module) and delete the TypeScript copies. `check:types-sync` covers them.
  - **Done.** `crates/sim-core/src/compact_layout.rs` is now the only layout definition: named offsets (a compile-time check proves they tile the 72 bytes in order, naturally aligned), flag and byte-71 bits (a test proves byte 71's fields do not overlap and fill the byte), and the enum code tables (a test checks them against the encoders). `types/ts_constants.rs` appends `COMPACT_LAYOUT` and `ORDER_PLAN_LIMITS` to `generated/sim-types.ts`; it renders TypeScript directly, so sim-core gains no dependency, and a test checks its enum names against serde.
  - The TypeScript copies are gone from `lib/compact-snapshot.ts` (every offset, flag, and table), `worker.ts` (record size and the has-target flag), and `lib/order-plan.ts` (the four plan limits, now aliases of `ORDER_PLAN_LIMITS`). Typing the generated tables as `readonly Behavior[]` and so on also proves every generated name is a wire value.
  - The sim-bench readers (`report1914.rs`, `rifle_study.rs`, `mg_study.rs`) use the named offsets and `MORALE_STATE_CODES` instead of literals.
  - **No outcome change:** `report1914 --seeds 3` is identical to the post-PERF-1 baseline (timing lines aside), and fingerprints are unchanged.
- [x] **SMELL-2:** TypeScript stops duplicating Rust validation; it shows the Worker or WASM validation result instead.
  - **Done.** `planIssues` is deleted. `Battle::check_order` runs `queue_order`'s exact validation without queuing; `WasmBattle::check_order_json` and a Worker `checkOrder` → `orderChecked` round-trip expose it, and `OfficerOrders.checkPlan` re-checks the draft whenever it, the squad, or the live commander's capacity changes. Send stays disabled while a check is in flight or Rust refuses. Map Maker's standing-plan builder no longer repeats the rules; Rust's `invalidStandingPlan` issues already appear in its validation list.
  - Rust's plan refusals now use the player-facing wording the TypeScript copy had ("Add at least one step.", "<label> needs 1–2 steps.", and so on), so the browser test's expectations are unchanged. The copy had also drifted: it measured label length in UTF-16 units where Rust counts bytes, so an accented French label could pass the panel and be refused on send.
  - `scenario-library.ts` checks only that a faction's name, colour, and patrol direction are text, a number, and a name; Rust rejects the values (new test `validation_rejects_faction_names_and_colours_out_of_range`).
  - New Rust tests: `orders/check_tests.rs` (a check refuses what queuing refuses, with the same message, and never queues). No outcome change (messages and a read-only check only).
- [x] **ARCH-1 (web):** bring the files Phase 41 will touch under the cap first:
  - `DoctrineEditor.svelte`;
  - `scenario-library.ts`;
  - `worker.ts`.

  Then the rest:
  - `tactical-layer.ts`;
  - `map-view.ts`;
  - `battle-layer.ts`;
  - `style.css`, split by screen.
  - **Done.** Every web source file is now under the cap:

    | File | Before | After | Moved to |
    | --- | --- | --- | --- |
    | `worker.ts` | 472 | 382 | `lib/worker-pacing.ts` (pacing, lag indicator, step timing), `lib/worker-frame.ts` (frame parsing via structural types, so the WASM import stays in `worker.ts`), `compactHasAnyTarget` into `lib/compact-snapshot.ts`; the Worker also gained its module header |
    | `DoctrineEditor.svelte` | 463 | 305 | `doctrine/SupplyDoctrineFields.svelte` (grenades and medical), alongside the existing mission and squad field components |
    | `scenario-library.ts` | 438 | 225 | `lib/scenario-document.ts` (portable parsing and migration); the library keeps IndexedDB and export |
    | `tactical-layer.ts` | 465 | 348 | `renderer/mount-painter.ts` |
    | `map-view.ts` | 421 | 308 | `renderer/terrain-painter.ts` |
    | `battle-layer.ts` | 409 | 326 | `renderer/unit-state.ts` (one per-soldier state for both frame kinds, and the role sets) |
    | `style.css` | 1047 | 11 | eight files in `styles/` (base, home, battle layout, panels, dialogs, responsive, setup tools, Officer Mode), imported in the original order; the built CSS is byte-identical |

  - Pure moves: no test IDs, markup, draw order, or messages changed.
- [x] **TEST-1:**
  - split `skirmish.spec.ts` and `scenario-library.spec.ts` by feature;
  - replace the five `waitForTimeout` calls with condition waits.
  - **Done.** `skirmish.spec.ts` (1,966 lines) is now `skirmish-setup`, `skirmish-terrain`, `skirmish-live`, `skirmish-transport`, `skirmish-fog`, `stress-presets` and `stress-large-battles`; `scenario-library.spec.ts` (1,329 lines) is now `library-persistence`, `library-authoring`, `library-doctrine`, `library-legacy-v1-v3` and `library-legacy-v4-v6`, with its shared steps in `library-helpers.ts`. Every browser spec is under 400 lines. The test bodies moved verbatim: `playwright test --list` shows the same 55 titles before and after.
  - The three 350 ms waits proved a paused battle stays frozen. Proving that nothing happens needs a window, so they now use `expectNoFramesWhilePaused` (`helpers.ts`). It waits for 20 of the page's animation frames, which stretches on a slow runner, and asserts the Worker sent no frame in between: a stronger check than one comparison after a sleep. The two 1,000 ms waits are once-a-second throughput samples inside `@stress` tests. They measure wall time on purpose, so they stay, now labelled as such.
  - **Test edits (flagged):** the three frozen-interval assertions changed as above. No test was deleted and no tolerance loosened.

## Phase 39 — "Another squad has reached its position" (simulation)

- [x] Amend [ADR 0024](../decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md): a step completion or contingency trigger that fires when a named friendly group completes a named step of its plan. It never reads enemy state the owner could not know. **Owner decision:** word of the arrival travels through the existing commander-intel delay (ADR 0021 and ADR 0024). It is not known at once, so the waiting squad acts only once the report reaches it. Native test: the waiting squad does not move before the arrival plus the delay.
- [x] Rust types and validation (rejects self-reference, unknown groups or steps, and cycles), plus `order_log` events.
- [x] Native tests:
  - a fire-and-manoeuvre plan bounds only after the other squad arrives;
  - a destroyed squad's condition never fires, and Plan B takes over;
  - same seed gives identical outcomes.
- [x] Add a *Château-Bois* "fire and manoeuvre on arrival" `report1914` variant.

**Record (6 December 2026):**

- **Types:** `StepCompletion::OnGroupStepCompleted { groupId, stepIndex }` and `ContingencyTrigger::GroupStepCompleted { groupId, stepIndex }` (0-based step; ADR 0024 §2a). `gen:types` regenerated; `order-plan.ts` builds the new kinds but does not offer them yet (authoring is Phase 41, with the v8 bump).
- **Runtime (`orders/coordination.rs`, `queue.rs`):** each completed main-plan step (the final step included, without advancing) is recorded once with its acting leader's position. Word reaches a waiting squad's acting leader directly (owner: not through the commander) at the completion tick plus `transport::report_delay_ticks` (voice `report_delay_seconds`, else a runner). **Owner decision:** the runner passes the word on, so a squad that starts waiting later (a live order, a Plan B/C) still hears; at once if that time has passed. Each report is a `StepReport` on `Battle::recent_step_reports()` (native only for now). Branch steps complete nothing others can wait on.
- **Validation (`orders/coordination_checks.rs`):** self-reference, unknown or hostile groups, missing steps (standing plans against standing plans; live orders against the plan the group will be following, `OrderSystem::plan_steps_of`), and waiting loops are refused with player-facing messages. Crossed waits that can both complete are accepted.
- **Tests:** `orders/coordination_tests.rs` (the waiting squad does not move before the arrival plus the runner delay; fire and manoeuvre bounds later when the other squad arrives later; a destroyed squad's condition never fires and Plan B takes over; a Plan B trigger fires when word arrives; a squad ordered to wait after the arrival still hears of it; same seed, identical outcomes) and `orders/coordination_validation_tests.rs` (7 validation cases, standing and live).
- **`report1914`:** two new *Château-Bois* rows, "fire and manoeuvre on arrival" and its 3:1 version (`report1914_fire_manoeuvre::apply_on_arrival`). Every existing row is identical to the Phase 38 baseline (`--seeds 3`). First results (3 seeds, for information; calibration is Phase 42): on arrival, Germany wins 3 of 3 by objective (French casualties 22.0, German 7.3; no charge reached); the 3:1 version also 3 of 3 (French 40.3, German 10.0). The timed version as before: Germany 3 of 3.

## Phase 40 — ADR 0026 in the simulation

Tests are as listed in ADR 0026 (Tests). Each section lands with its tests. Fingerprints are not refreshed until Phase 42.

- [x] **§1–2:**
  - three-phase shot interval and per-soldier `AimState`;
  - time-dependent shooter term;
  - `WeaponSpec` `line_up_factor` and `sight_floor_moa`;
  - `UnitSpec` `aim` and `drill`;
  - 1914 catalog values.
- [x] **§3:** `fireTempo` and `tempoLatitude` in doctrine resolution and presets (§3 table).
- [x] **§4 and §4a:**
  - MG lay times inside and outside the arc;
  - ranged-in sectors, ranging error, and `ranging_time_s`;
  - fixed-size storage of ranged-in facings per mount.
- [x] **§5:**
  - wounds, fatigue, and suppression slow cycling, with suppression scaled by `drill`;
  - remove `pinned_cooldown_multiplier`.
- [x] **§6:**
  - leader-timed volleys (`cycle + aim + 1.0 s`);
  - per-man fire discipline at the command;
  - remove the ready fraction, the hold, and the sustained-cycle gate.
- [x] **ADR 0009 note:** the shooter term is now time-dependent (cross-link only).
- [x] Re-run `rifle-study`, `report1914 --seeds 3`, and `mg-study` for information. Calibration is Phase 42.

**Record (7 December 2026):**

- **Owner decisions (scope and tests):**
  - Only the 1914 catalog soldiers (French and German) get an aiming skill (`UnitSpec.aim`) and `drill`. Generic `infantry` and the test specs keep the legacy fire model (`marksmanship_moa`, `morale::cooldown_multiplier` with `pinned_cooldown_multiplier`), so the standard doctrine fingerprints are identical.
  - Tests of removed mechanisms are replaced by the ADR's own tests, and tests whose expectations the ADR changes are retimed, with no tolerance loosened beyond what the rule requires. Every edited test is listed below.
- **§1–2 (`aim/timing.rs`):**
  - per-soldier `AimState` keyed by target (a unit or a beaten-zone cell). A sticky aim target is kept while it stays a valid candidate.
  - Line-up `(1.2 + 0.6·(d − 100)/100).max(0.6)` s on a new target, 0.4 s on a follow-up. It is scaled by the weapon's `line_up_factor`, by target difficulty `(1 + 0.5(1 − exposed))(1 + 0.25(spot − 1))` (exposure from `map::shot_aim_t`), and by stress (wounds × suppression slot).
  - Shooter term `floor + (snap − floor)·exp(−t/τ)` with `floor = max(skill floor, sight_floor_moa)`.
  - `LINE_INFANTRY_AIM` 1.2 / 0.6 / 0.4 s, snap 60, floor 10 MOA, τ 1.0 s. Lebel `line_up_factor` 0.85 and sight floor 14 MOA; Gewehr 98 1.0 and 10; M1892 (and C96) 0.7 and 30. `drill` 0.85 for both 1914 armies.
- **§3:** aim times are rapid 0.3 s; aimed = until the spread reaches half the target's angular height, at most 4 s; deliberate 3τ. `tempoLatitude` lets a man fire rapid at a charging or very close target. Beaten zones always use rapid aim.
- **§4 and §4a (`mounts/lay.rs`):**
  - lay 0.5 s on a new target inside the arc (×2 untrained) and a full 1.0 s lay after a pivot, both × stress;
  - up to 4 ranged-in facings in a fixed ring, from `rangedIn` placements (wire field `EmplacedWeaponPlacement.rangedIn`, absent = ranged in when emplaced) or after 120 s idle on a facing, cleared when the gun moves;
  - ranging error σ = 10% of range along the line of fire, halved for each burst whose strike the gunner sees, and ranged in below 10 m.
- **§5:** `timing::cycle_multiplier` = wounds × fatigue `(1 + 0.3·max(0, exertion − 50)/50)` × suppression `(1 + supp/100·(1 − drill))` scales cycling and reloads. Units with an aiming skill no longer use `pinned_cooldown_multiplier`; legacy units still do.
- **§6 (`formations/volley.rs`, `volley_target.rs`):**
  - Orders come `cycle + aim + 1.0 s` apart. `cycle` is the slowest catalog cycle in voice range.
  - Commands take 2.0 s for a new target and 0.8 s to repeat, × `(1 + 0.5·supp/100)` × the voice attenuation from the din.
  - `FirePermission::FireOnCommand` is new.
  - A man who is not ready holds for the next order, or breaks step with probability `(1 − drill)(1 + supp/100)`.
  - The ready fraction, the hold and the sustained-cycle gate were removed for every squad. Legacy squads also follow the leader's timing, with zero aim. The doctrine suite uses no volleys.
- **ADR 0009:** §1 and the consequences now link the time-dependent shooter term.
- **Tests:**
  - New: `aim/timing_tests.rs` (6), `aim/timing_battle_tests.rs` (10), `mounts/lay_tests.rs` (6).
  - `formations/volley_tests.rs` was replaced (6 tests of the leader-timed rule). Removed: the sustained-cycle, Lebel-cadence and G98-faster volley tests (the mechanisms are gone).
  - Edited:
    - `formations/tests.rs`: 2 retimed, and one lone enemy disarmed so that he cannot hit a teammate before the first order;
    - `mounts/targeting_tests.rs`: the rifleman starts aimed on the gunner;
    - `morale/tests/noise.rs`: zone riflemen start aimed, and the aura test's enemies fire rapid with strict latitude;
    - `definitions/ww1_tests.rs`: sustained-fire thresholds 14/12 → 12/11, derived from the new cycle;
    - `types/ts_export_tests.rs`: new keys and enums;
    - mechanical `Doctrine` literal fields in `battle_tests.rs`, `tests/ballistics.rs` and `tests/behavior.rs`.
  - The standard doctrine fingerprints are identical.
- **Information runs (3 seeds, before → after; calibration is Phase 42):**
  - `rifle-study` at will: effective rate was 15–20 rounds a minute in the open and is now 5–7. Pinned seconds fall sharply (for example 87/70 → 13/14 at 275 m). G98 wins 12 of 15 battles (Phase 39: 13 of 15).
  - In volley: 5–9 rounds a minute; G98 wins 14 of 15 (Phase 39: 13 of 15).
  - `mg-study`: the MG still wins every attacker profile. Bursts start later (lay), so short fights fire fewer rounds (MG 08 2-man 48 → 38 rounds, 5.5 → 8.5 s).
  - `report1914`: most battles last longer (*Bois-le-Comte* as authored 66 → 182 s, now Germany 3 of 3).
    - *La Ferté* as authored: Germany 3 of 3 as before.
    - *La Ferté* 3:1 as authored: France wins 1 of 3 (was 0).
    - *Château-Bois* 3:1 fire and manoeuvre on arrival: France wins 1 of 3 (was 0).
    - *Vaux-sur-Semois* as authored: Germany 3 of 3 (was 1 of 3).
- **Known limitation for Phase 42:** shots are straight rays, so a heavy MG's range error along the line of fire hardly changes where rounds strike standing men. It matters only where the ground or cover intercepts the ray. Ranging therefore affects lay and hits on the ground (beaten zones) far more than direct fire.


## Phase 41 — Schema v8 and authoring

- [x] `schemaVersion` 7 → 8 (approved with ADR 0026). The in-memory migration fills these defaults:
  - `fireTempo` `aimed`;
  - `tempoLatitude` `limited`;
  - `rangedIn` true for `Emplaced` placements.
- [x] The Rust schema tests (`types/schema_tests.rs`) and `gen:types` regenerated (`check:types-sync`).
- [x] **`DoctrineEditor`:** two controls, with bounds from the catalog. **`doctrine-overrides.ts`:** two rows.
- [x] **Map Maker:**
  - a "Ranged in" checkbox on emplaced weapons;
  - the arrival condition in the plan builder (`OfficerPlanBuilder.svelte`, `lib/order-plan.ts`).
- [x] **Browser tests:**
  - a v7 document migrates to v8;
  - the new fields round-trip through JSON and IndexedDB and reach the Worker.
- [x] Set `rangedIn` on the built-in 1914 scenarios. On *La Ferté*, the guns are ranged on their own sectors only.

**Record (7 December 2026):**

- **Schema (`scenario-document.ts`, `types.ts`, `editor.ts`):** `schemaVersion` 8 (approved with ADR 0026). v1–v7 documents upgrade in memory; stored records are not rewritten.
  - Doctrine overrides stay partial: a v7 document's soldiers inherit `aimed` and `limited` from the catalog and presets. Writing the defaults into each override would mask a preset's own value, such as Close Order's `strict`.
  - Each pre-v8 heavy MG gets an explicit `rangedIn` (true when `emplaced`, false when `packed`; ADR 0026 §4a). A non-boolean `rangedIn` is refused.
- **Rust:** `types/schema_tests.rs` gains 3 tests: a v7 document loads with v8 defaults; the v8 fields inherit faction → group → soldier and round-trip unchanged; unknown tempo or latitude values are refused. The built-in guns (*La Ferté*'s two MG 08 and St-Étienne, *Château-Bois*'s MG 08) are `rangedIn` on their own sector (the arc around the placed facing) only. That equals the earlier default for emplaced guns, so outcomes are unchanged.
- **Doctrine editor:** "Fire tempo" and "Tempo latitude" selects in the squad section (`SquadDoctrineFields.svelte`) with provenance and Inherit; two `doctrine-overrides.ts` rows. Both are enums, so the options come from the generated types, as for fire posture.
- **Map Maker:** "Ranged in on its sector" on the heavy MG panel. A new gun is packed and not ranged in. Choosing a starting state sets the flag (on for emplaced), and the author can change it afterwards.
- **Plan builder (Map Maker and Officer Mode):** "After another squad's step" (step completion) and "Another squad's step done" (contingency). The condition offers a squad picker (the other squads of the same side, `order-plan.ts` `waitableGroups`) and the step number (1-based on screen, 0-based in JSON). Rust's analysis refuses missing steps, unknown squads and loops.
- **Browser tests:**
  - New `schema-v8.spec.ts` (3 tests): the v8 fields go through export, the IndexedDB library and the Worker start command; a v7 record and a v7 file upgrade with `rangedIn` from each gun's state, doctrine left to inherit, and the stored record untouched; a standing plan waits for another squad's step, and Rust refuses a step that does not exist.
  - Edited: the current-version expectations 7 → 8 in `library-doctrine`, `library-helpers`, `library-legacy-v1-v3`, `library-legacy-v4-v6` and `map-maker`. In `schema-v7.spec.ts`, the exported version is now 8 and the emplaced gun now carries `rangedIn: true`. Its IndexedDB, coordinate and library helpers moved to `library-helpers.ts` unchanged.
- **Docs:** `MAP_MAKER.md`, `INVENTORY.md`, `ARCHITECTURE.md`, `README.md` and `apps/web/AGENTS.md`.


## Phase 42 — Calibration and balance

- [x] **Rifle duel (ADR 0026 §8):** `rifle-study`, 100 seeds per range. G98 wins **55–60%** at 100 m and **50–55%** at 200 m and beyond, at will and in volley. Tune through the named knobs (line-up, aim floor, tau), not the volley interval.
- [x] **Doctrine still dominates:** the *Bois-le-Comte* swings for "no fire base" and "no fire spreading" stay at least as large as in the Phase 33 table.
- [x] **BAL-3 *Vaux-sur-Semois*:**
  - balance the two flanks (toll-house and garden wall) so mirroring the map no longer swings the result;
  - then confirm the very slight German edge the owner asked for.
- [ ] **Deferred (owner, Checkpoint G2): left open for a separate manual balance pass.** **BAL-1, 3:1 wins 25–33%:** *La Ferté* (sunken-lane flank and 3:1 as authored) and *Château-Bois* (fire and manoeuvre on arrival). Measure over **30 seeds** each: at 10 seeds the standard error is about ±14 points, too wide to tell 25% from 33%. The tactics must actually be carried out (the flank reaches its assault line, the bound waits for arrival) so that a win reflects tactics, not luck.
- [x] **BAL-4 "held" (owner decision):** at the time limit, a side that wins on objectives it owned from the start, and never lost, is reported as **held**. One that took them from the enemy is reported as **captured**.
  - **Unchanged:** the rule that decides the winner.
  - **Changes:** the result reason (a `results.rs` reason and wire type, the results screen, and `report1914` columns). Fingerprints that record the reason change at G2.
- [x] Record the final provisional values in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md):
  - ranging σ;
  - `ranging_time_s`;
  - the break-probability formula;
  - the aim values.
- [x] **Checkpoint G2 — fingerprint refresh** (owner approval, with before/after `report1914 --seeds 10`, `rifle-study`, and `mg-study`). Approved by the owner, 7 December 2026:
  - **Outcome changes:** approved. No fingerprint refresh was needed: `fingerprints.json` is unchanged.
  - **BAL-1:** stays open, for a separate manual balance pass, because so many mechanics changed for other reasons this sprint.
  - **Vaux German edge (53–63%):** accepted.
  - **Rifle duel 275 m wall at will (60.8%):** accepted for now.

**Record (7 December 2026; tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md#sprint-g-phase-42--calibration-and-balance-7-december-2026-checkpoint-g2-approved)):**

- **Rifle duel:** in band through the named knobs plus one owner decision. The leader paces volleys at a common 2.7 s drill cadence + aim + 1.0 s, whatever the rifles ([ADR 0026 amendment](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)). Final values:
  - `LINE_INFANTRY_AIM`: line-up 1.0 s + 1.0 s per 100 m, follow-up 0.2 s, snap 60, floor 10, τ 1.5;
  - Lebel line-up factor 0.85, sight floor 10 (was 14).
  - At 400 seeds the G98 wins 57.0 / 53.0 / 48.8 / 54.0 / 60.8% at will and 54.0 / 51.5 / 57.5 / 56.3 / 54.3% in volley (100, 200, 275 m open; 200, 275 m wall). Every cell is within 2.5 points of its band except 275 m wall at will (5.75 high).
- **Doctrine still dominates:**
  - "No fire base" swings harder than in Phase 33: France 28 → 0 of 30.
  - "No fire spreading" exposed a bug. Spreading counted only friends who had fired, so under aiming time every man lined up on the nearest enemy. It now counts friends lining up or aiming, and same-tick choices give way by ID ([ADR 0026 amendment](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md); `aim/spread_tests.rs`).
  - With the fix, spreading changes the cost (128 → 190 s, French casualties 19.1 → 23.4), not the winner (28 → 28 of 30). **The owner accepted this cost-based swing.**
- **BAL-3:**
  - The mirror swing was not the toll-house or the garden wall: rearranging them left it in place. It came from column file order.
  - A column took its files from member order, so the road columns made every French follower swap files as the march began, and no German. Mirroring swapped which side did it.
  - **Owner decision: fix it in the engine.** `slots::order_followers` gives each man the file on his side ([ADR 0018 amendment](../decisions/0018-1914-squad-formations-volley-inertia-and-presets.md); `formations/column_order_tests.rs`).
  - 30 seeds, as authored / mirrored: France 16 / 10 → 9 / 9; Germany 13 / 19 → 16 / 19.
  - The German edge (53–63%) is more than "very slight". Equalising the lieutenants' engagement distances changed nothing, seed for seed. **Accepted by the owner at G2.**
- **BAL-1 (30 seeds): not met.** Owner lever: covering fire (tactics, scenario data only).
  - *La Ferté* 3:1 frontal: 53%, too strong; left as authored.
  - *La Ferté* 3:1 flank: 0%. Its escouades now wait for each other on the assault line and charge together, and the St-Étienne, silent until the flank is halfway down the lane, knocks out the northern MG 08 crew before the charge (`sim-bench/src/report1914_flank.rs`). The charge still breaks 34–48 m short under the southern gun's crossing fire and the Gruppe behind the wall. Crest covering fire failed: trees stop it from the wood, and the MG 08s kill the escouades on the forward crest.
  - *Château-Bois* on arrival: 17%. Its plan already has a base of fire.
  - All three tactics are carried out. **Left open at G2 for a separate manual balance pass (owner).**
- **BAL-4:** `ResultReason::ObjectiveHeld` ("Objectives held to the time limit") for a time-limit winner whose zones were all its own from the start and never changed hands. Everything else stays `Objective` ("captured"). The winner rule is unchanged ([ADR 0020 amendment](../decisions/0020-objective-zones-and-territorial-victory.md); `objectives/result_tests.rs`). `report1914` prints "Objective held" / "Objective captured".
- **`sim-bench`:**
  - new *Vaux* variant "map mirrored north-south (flank balance check, BAL-3)";
  - the *La Ferté* flank plans moved to `report1914_flank.rs`, which keeps `report1914_variants.rs` under its cap;
  - the 3:1 flank row is renamed "…; the St-Étienne covers the charge".
- **Tests edited:**
  - `objectives/tests.rs`: case A expects `ObjectiveHeld`.
  - `formations/volley_tests.rs`: the slowest-rifle interval test is replaced by a drill-cadence test (owner's cadence decision), the first test is renamed, and `drill_ticks` uses the cadence.
  - `aim/hold_fire_tests.rs`: the French rifleman fires rapid, so he shoots before he is hit.
  - `aim/timing_tests.rs`: three tests rewritten from the skill fields; the snap/floor/τ checks use the M1892.
  - `types/ts_export_tests.rs`: the new variant.
  - **New:** `objectives/result_tests.rs`, `aim/spread_tests.rs`, `formations/column_order_tests.rs`.
- **Fingerprints:** `fingerprints.json` unchanged (the standard doctrine scenarios use neither aim-skilled soldiers nor columns). G2 approves the `report1914` outcome changes.

## Phase 43 — Full verification, benchmarks & documentation

- [x] `npm run verify` (full), unloaded `bench:rust:check` including the new Loose 1914 row, and real-browser WASM measurements on *Bois-le-Comte* and *La Ferté*.
  - **`npm run verify` (full) passed** in 1,097.7 s: format, clippy, 447 Rust tests, `cargo deny`, the benchmark sweep, types sync, web lint, boundaries, privacy, build, type check, and **81/81** Playwright tests including every `@stress` check.
  - **Dependency patch (flagged):** the first full run failed at `deny:rust` on two new RustSec advisories against `serde_json` 1.0.154 (RUSTSEC-2026-0649, RUSTSEC-2026-0650). `cargo update -p serde_json` moved `Cargo.lock` to 1.0.157: a patch release of an existing dependency, with no new crate and no `Cargo.toml` change. Fingerprints are unchanged.
  - **Unloaded `bench:rust:check`:** all budgeted rows **PASS**.

    | Row | Mean (ms) | p99 (ms) | Worst (ms) | Budget |
    | --- | ---: | ---: | ---: | --- |
    | `1914-fr48-vs-de32` | 2.946 | 6.47 | 12.91 | accepted exception, worst ≤ 40 ms (Sprint F 3.478 / 4.86 / 5.47) |
    | `1914-vaux-loose` (PERF-1) | 8.444 | 40.50 | 46.16 | accepted exception, worst ≤ 50 ms |
    | 384 × 256 Map Maker analysis | 8.1 | — | 8.8 | — |

  - **Real desktop Chromium WASM** (`stress-large-battles.spec.ts`, now run on both presets; first about 13 s of simulated time, compact snapshots):

    | Preset | Run | Ticks/s | Step mean | p95 | p99 | Worst batch | Behind | Frame p95 / max |
    | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
    | *Bois-le-Comte* | alone | 19.9 | 11.55 ms | 20.50 ms | 25.45 ms | 32.90 ms | 0 | 50.0 / 150.0 ms |
    | *Bois-le-Comte* | in `verify` | 20.0 | 9.86 ms | 16.50 ms | 24.00 ms | 41.90 ms | 0 | 33.4 / 100.0 ms |
    | *La Ferté* | alone | 20.0 | 4.61 ms | 9.60 ms | 13.15 ms | 34.40 ms | 0 | 50.0 / 100.0 ms |
    | *La Ferté* | in `verify` | 20.0 | 2.92 ms | 7.65 ms | 12.90 ms | 33.70 ms | 0 | 33.4 / 133.3 ms |

    Sprint F's *Bois-le-Comte*: step mean 9.08 ms, p99 20.95 ms, worst batch 54.20 ms. The step mean is up to 9.9–11.6 ms (not profiled) and the worst batch is down; every run keeps real time with no behind events, well under the ADR 0001 250 ms ceiling.
  - **Test edit (flagged):** `stress-large-battles.spec.ts` runs its *Bois-le-Comte* WASM test for *La Ferté* too (a loop over both presets, with the messages and attachment names templated). The *Bois-le-Comte* title and every threshold are unchanged.
- [x] Final `report1914 --seeds 10`, `mg-study`, and `rifle-study` tables in `IMPROVEMENT_PLAN.md`. The Phase 42 tables are final: since Checkpoint G2 only docs, tests, and pure code moves changed. Check: `report1914 --seeds 10` rerun after this phase's code moves matches the G2 run line for line in every outcome, casualty, morale, melee, MG, and contingency figure; only step timings differ.
- [x] **File caps:** a before/after table for every file from ARCH-1. Any file still over its cap needs a recorded reason.
  - **Every ARCH-1 file** (lines at Sprint G start → largest file now; caps 400, and 500 for `mod.rs`):

    | File | Sprint G start | Largest now |
    | --- | ---: | --- |
    | `map.rs` | 1,622 | `map/rays.rs` 369 |
    | `navigation.rs` | 1,543 | `navigation/astar.rs` 351 (`tests.rs` 401) |
    | `inventory.rs` | 1,188 | `inventory/mod.rs` 329 |
    | `validation.rs` | 1,315 | `validation/scenario.rs` 295 (`tests.rs` 357) |
    | `unit.rs` | 723 | `unit/mod.rs` 382 |
    | `battle.rs` | 890 | `battle/decide.rs` 325 (`battle.rs` 276) |
    | `decisions/mod.rs` | 707 | `decisions/mod.rs` 419 (`mod.rs` cap 500) |
    | `definitions/mod.rs` | 869 | `definitions/mod.rs` 223 |
    | `definitions/ww1.rs` | 557 | `ww1/mod.rs` 246 |
    | `types/doctrine.rs` | 596 | `doctrine.rs` 304 |
    | `types/snapshot.rs` | 401 | `snapshot.rs` 306 |
    | `ballistics.rs` | 602 | `ballistics/mod.rs` 288 |
    | `item_actions.rs` | 444 | `item_actions/mod.rs` 252 |
    | `groups.rs` | 437 | `groups/inherit.rs` 210 |
    | `mounts/crew.rs` | 431 | `crew/mod.rs` 301 |
    | `sim-bench` `bench.rs` | 704 | `bench/mod.rs` 410 (`mod.rs` cap 500) |
    | `sim-bench` `doctrine_suite.rs` | 617 | `doctrine_suite/scenarios.rs` 330 |

  - **Grown during Sprint G, split in this phase** (pure moves; `fingerprints.json`, generated types, and every test unchanged):

    | File | Before | After | Moved to |
    | --- | ---: | ---: | --- |
    | `types/doctrine.rs` | 408 | 304 | `types/doctrine_provenance.rs` 114 (`DoctrineSource`, `DoctrineProvenance`, resolved doctrines) |
    | `mounts/mod.rs` | 503 | 392 | `mounts/snapshot.rs` 120 (fog-filtered mount snapshots) |
    | `definitions/la_ferte1914.rs` | 402 | 337 | `definitions/mg_teams1914.rs` 73 (the MG crew squad and emplaced-gun builders *Château-Bois* also uses) |
    | `sim-bench` `report1914.rs` | 422 | 195 | `report1914_format.rs` 243 (the seed runner and tables; `format_report` is re-exported) |
    | `sim-bench` `rifle_study.rs` | 428 | 276 | `rifle_study_scenario.rs` 166 (the duel scenario builder) |

  - **Still over the cap, with reasons:**
    - **Inline tests make up the excess:** `sharing.rs` 535 (333 production lines), `perception.rs` 499 (269), `spatial.rs` 481 (337), `compact_snapshot.rs` 478 (130; its tests keep literal offsets on purpose to pin the wire format). Their production code is under the cap.
    - **`formations/mod.rs` 528** (535 at Sprint G start; Phase 42 moved the follower ordering to `slots.rs`) and **`melee/mod.rs` 502** (unchanged): just over the 500 `mod.rs` cap, all production code. A further cut would split by size, not responsibility (ARCH-7). Left for the next sprint that changes either system.
    - **Test-only files**, which the review's production count left out: `oracles.rs` 916 (reference oracles) and 20 test files over 400 lines, the largest `orders/v2_tests.rs` 1,187, `formations/tests.rs` 1,129, `types/ts_export_tests.rs` 1,080, and `orders/tests.rs` 1,031. Splitting them is test churn with no behaviour gain; they are candidates for a later test-hygiene pass.
- [x] **Docs:**
  - `ARCHITECTURE.md`;
  - `INVENTORY.md` (weapon aim fields);
  - `MAP_MAKER.md` (`rangedIn`, arrival condition);
  - both area `AGENTS.md` guides.
  - **Done.**
    - `ARCHITECTURE.md`: ADR 0026 aiming, fire tempo, fire spreading, ranged-in sectors and leader-timed volleys; corridor formations and column files; held vs captured; the arrival condition; `viewer_policy.rs`, `compact_layout.rs`, the step stages, and `schedule.rs`.
    - `INVENTORY.md`: a new "Aiming time" section with every weapon and soldier aim field, its 1914 value, and its wire name.
    - `MAP_MAKER.md`: `rangedIn` and the arrival condition were documented in Phase 41; checked, no change needed.
    - `crates/sim-core/AGENTS.md`: the new modules (`doctrine_provenance.rs`, `mounts/snapshot.rs`, `mg_teams1914.rs`) and every `sim-bench` report and study module. `apps/web/AGENTS.md`: the `@stress` WASM runs on both presets.
- [x] Close every review finding in the review document with its phase, or mark it deferred with a reason. Done: the review's new [Resolution](../reviews/2026-12-06-code-health-review.md#resolution-sprint-g-closed-7-december-2026) table closes all 27 findings. BAL-1 is the one deferral (owner, Checkpoint G2: a separate manual balance pass). BAL-3 is closed with the German edge accepted.
- [x] **Checkpoint G3 — scope documents:** if `MVP.md` or `SCOPE.md` needs to describe Sprint G, get owner approval. Approved by the owner, 7 December 2026: `MVP.md` gains a Sprint G bullet, its heading covers Sprints D–G, and its status line points to the roadmap instead of `SPRINT_E.md`; `SCOPE.md` gains one sentence on fire tempo and the arrival condition.

---

## Review findings → phases

| Finding | Phase | Finding | Phase |
| --- | --- | --- | --- |
| BUG-1 | 36 | SMELL-1 | 37 |
| BUG-2 | 36 | SMELL-2 | 38 |
| BUG-3 | 36 | SMELL-3, 4, 5 | 37 |
| BAL-1 | 39, 42 | SMELL-6 | 37 |
| BAL-2 | 35 (MG pivot: 40) | SMELL-7 | 36 |
| BAL-3 | 40, 42 | PERF-1 | 37 |
| BAL-4 | 42 ("held") | PERF-2, PERF-3 | 37 |
| ARCH-1 | 37 (Rust), 38 (web) | TOOL-1 | 36 |
| ARCH-2 | 37 | TEST-1 | 36 (coverage), 38 (split, waits) |
| ARCH-3 | 36 | DOC-1 | 36 |
| ARCH-4 | 38 | ARCH-5, 6, 7 | 37 |

## Checkpoints

| # | When | What needs approval |
| --- | --- | --- |
| G0 | Phase 34 | This phase plan (approved 6 December 2026) |
| G1 | End of Phase 35 | Fingerprint refresh for the *La Ferté* fix and corridor formations |
| — | Phase 36 | Root `AGENTS.md` rule 8 wording |
| — | Phase 37 | Any performance cap that changes outcomes |
| G2 | End of Phase 42 | Fingerprint refresh for ADR 0026, the arrival condition, the "held" result reason, and calibration (approved 7 December 2026; BAL-1 left open) |
| G3 | Phase 43 | Scope documents, if any change (approved 7 December 2026) |

The schema v8 bump and ADR 0026's doctrine-meaning change were approved on 6 December 2026. No new dependencies or assets are planned. Adding either would need approval.
