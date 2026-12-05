# Improvement Plan

Status: in progress (updated 4 December 2026). Phases 0–12, Sprint D Phases 13–19, the 1 December review remediation (including ADR 0012 §4 coarse height bounds), and Sprint E Phases 20–24 (Officer Mode v1 + consolidated schema v6 bump, Checkpoint 2 approved 4 December 2026) are complete; Phases 25–26 are next; 1914 sprite-sheet rendering remains deferred to a separate art sprint. Forward planning lives in [docs/sprints/ROADMAP.md](docs/sprints/ROADMAP.md), [docs/sprints/SPRINT_E.md](docs/sprints/SPRINT_E.md), and [docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md). Approved decisions are recorded in [docs/decisions/](docs/decisions/README.md) and summarized in [Decisions](#decisions) at the end.

This file is the single tracker for this work. Agents check off items in the same change that completes them.

## Goals

1. **Agent-safe maintainability.** This repository is primarily built and maintained by agents with human oversight. Rules that matter must be enforced by tools and CI, behavioural shifts must be surfaced automatically, and decisions must live in the repository rather than chat history.
2. **Performance that scales.** Large maps, dense obstacles, and later many units must not stall the simulation. The ambition in [SCALE.md](SCALE.md) is major; the architecture should support it now while measurements govern each optimisation.
3. **Future-proof data model.** Any number of factions; many unit types; game-wide base items/weapons with custom per-scenario and per-unit loadouts.
4. **Doctrine architecture and requested gameplay.** A composable decision structure rather than growing `if` chains; fire on the move as a doctrine choice; a user-editable time limit with a no-limit option.
5. **Clean, readable code across both Rust and TypeScript/Svelte.** Generated cross-language types, enforced formatting/linting, full Svelte 5 runes migration, smaller files, and typed enums.

Guardrail ([AGENTS.md](AGENTS.md) rule 9): future-proofing means **data shapes, boundaries, and verification**, not unrequested features. Do not add an alliance UI, loadout editor UI, ECS library, worker threads, or shared memory until a later task asks for them or measurements require them.

## Baseline (`0acc5c8` + `sim-bench`, native release, 8 v 8, Cover doctrine)

Recorded from `npm run bench:rust` (`crates/sim-bench`, 40 s wall-time cap per scenario, 3,600-step limit):

| Scenario | Steps | Mean (ms) | p99 (ms) | Worst (ms) | >50 ms | Result |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `training-fastest` | 746 | 0.543 | 11.99 | 31.16 | 0 | elimination |
| `training-protected` | 477 | 4.203 | 42.36 | 59.40 | 1 | elimination |
| `ridge-fastest` | 3600 | 0.252 | 4.76 | 28.86 | 0 | timeout |
| `ridge-protected` | 941 | 1.532 | 21.21 | 32.82 | 0 | elimination |
| `woodland-fastest` | 701 | 0.585 | 8.42 | 20.59 | 0 | elimination |
| `woodland-protected` | 3600 | 0.269 | 6.31 | 29.12 | 0 | timeout |
| `128x128-open-fastest` | 3600 | 0.318 | 2.91 | 381.68 | 1 | timeout |
| `128x128-open-protected` | 1405 | 0.831 | 12.68 | 372.92 | 1 | elimination |
| `128x128-obs1500-fastest` | 631 | 66.881 | 1.41 | 31,556.46 | 5 | unfinished (40 s cap) |
| `128x128-obs1500-protected` | 631 | 68.070 | 1.30 | 32,315.66 | 5 | unfinished (40 s cap) |

Mean per-stage breakdown (ms/step; `SnapJSON` is per 10 Hz published snapshot):

| Scenario | Sust | Percept | Decide | Move | PostPerc | ItemAct | Combat | SnapJSON |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `training-fastest` | 0.0001 | 0.0423 | 0.3047 | 0.1497 | 0.0423 | 0.0030 | 0.0008 | 0.0652 |
| `training-protected` | 0.0001 | 0.0684 | 2.8372 | 1.2232 | 0.0682 | 0.0047 | 0.0010 | 0.0727 |
| `ridge-protected` | 0.0001 | 0.0850 | 0.7619 | 0.5937 | 0.0834 | 0.0065 | 0.0009 | 0.0862 |
| `128x128-open-protected` | 0.0001 | 0.0151 | 0.0816 | 0.7142 | 0.0145 | 0.0047 | 0.0006 | 0.0613 |
| `128x128-obs1500-fastest` | 0.0001 | 0.0019 | 0.0011 | 66.8704 | 0.0014 | 0.0051 | 0.0005 | 0.0471 |
| `128x128-obs1500-protected` | 0.0001 | 0.0019 | 0.0015 | 68.0592 | 0.0013 | 0.0053 | 0.0005 | 0.0472 |

Browser baseline (pre-inventory `156c103`, Playwright desktop Chromium): 31 tests passed in ~5.6 min (~6.2 min including build); one preset stress test takes 2.2 min on its own.

The simulation step budget is 50 ms (20 Hz), and WASM is typically slower than native. Root causes confirmed by stage timings:

- Every sight, shot, and traversal query loops over **all** obstacles ([map.rs](crates/sim-core/src/map.rs) `blocked`, `visible`, `exposure`, `sweep_clear`).
- `breaks()` allocates a `Vec` on every query.
- Each route search recomputes static cell-to-cell travel times ([navigation.rs](crates/sim-core/src/navigation.rs)).
- `decide()` scans the full grid 2–4 times per decision; the investigation branch runs a sight check for every reachable cell ([decisions/](crates/sim-core/src/decisions/mod.rs)).
- All units decide on the same tick (`tick % 10 == 1`), stacking decision cost into one spike.
- **Double O(n²) perception every tick:** [battle.rs](crates/sim-core/src/battle.rs) runs `observe_all` before movement and [combat.rs](crates/sim-core/src/combat.rs) runs `observe_all` again after movement, with no spatial index.
- **Per-tick inventory overhead:** `Inventory::totals()` runs linear string lookups and an O(m²) duplicate-ID scan on every `load_factor()`, `can_use()`, and `snapshot()` call (twice per snapshot); `held_weapon()` allocates a `WeaponDefinition` every tick; `UnitSnapshot` serializes full inventory entries and use counters as JSON at 10 Hz.

---

## Phase 0 — Agent foundations, verification, and measurement

Establish automated guardrails, generated contracts, behavioural visibility, and benchmarks before changing hot code or schemas.

### 0A — Tooling, boundaries, and CI

- [x] Pin the Rust toolchain ([rust-toolchain.toml](rust-toolchain.toml)) and set `rust-version` in [Cargo.toml](Cargo.toml).
- [x] Add Prettier, ESLint, and `prettier-plugin-svelte` for `apps/web`, `scripts`, and `tests`. Format the existing frontend cleanly (resolving 500–1,681-character lines in `MapMaker.svelte`, `Skirmish.svelte`, `types.ts`, `style.css`, etc.).
- [x] Enforce architectural boundaries automatically:
  - ESLint import/syntax rules ([eslint.config.js](eslint.config.js)) with regression tests ([tests/boundaries.test.mjs](tests/boundaries.test.mjs)): renderer and Svelte components cannot import Worker internals or generated WASM; presentation cannot bypass `BattleClient`; Worker cannot import PixiJS/Svelte/UI.
  - Rust lockfile/manifest/source test ([crates/sim-core/tests/boundaries.rs](crates/sim-core/tests/boundaries.rs)): `sim-core` must never depend on `wasm-bindgen`, `web-sys`, `js-sys`, `gloo`, or `wasm-streams`.
- [x] Add `cargo-deny` ([deny.toml](deny.toml)) to verify dependency licences, advisories, bans, and sources ([AGENTS.md](AGENTS.md) rule 16).
- [x] Add tiered verification scripts in [package.json](package.json) and [scripts/verify.mjs](scripts/verify.mjs):
  - `npm run verify:fast` (~90 s, run on every change): `fmt:check`, `lint:rust`, `test:rust`, `fmt:web:check`, `lint:web`, `test:boundaries`, `check:privacy`, `test:privacy`, `build`, `check`, and `@smoke` Playwright tests (7 real-browser tests across Skirmish, doctrine, inventory, Map Maker, and persistence). `npm run test:e2e:fast` runs all non-`@stress` Playwright tests.
  - `npm run verify` (run before merging and in CI): everything in `verify:fast`, plus `deny:rust` and the full Playwright suite (including `@stress` tests). Phase 0C will add `bench:rust` once `crates/sim-bench` exists.
- [x] Add [.github/workflows/verify.yml](.github/workflows/verify.yml) on GitHub Actions to run `npm run verify` with SHA-pinned actions and SHA-256-verified tool binaries. Existing [.github/workflows/privacy.yml](.github/workflows/privacy.yml) left intact.

### 0B — Generated Rust ↔ TypeScript contract

- [x] Generate TypeScript types from `sim-core` using `ts-rs` (`default-features = false`, optional `ts-export` feature, zero WASM/runtime impact) into [apps/web/src/generated/sim-types.ts](apps/web/src/generated/sim-types.ts), replacing hand-copied wire types in [types.ts](apps/web/src/lib/types.ts) (keeping only `ScenarioDocument`, `WorkerCommand`, and `WorkerReply`). Moved WASM build output to `apps/web/src/generated/wasm/`. Added `npm run gen:types`, `npm run check:types-sync` (wired into `verify:fast` and `verify`), and a Rust `serde_json` vs TS key/variant parity test.
- [x] Split `crates/sim-core/src/types.rs` into focused submodules (`crates/sim-core/src/types/{mod, map, doctrine, inventory, scenario, snapshot}.rs`) so parallel agents do not collide on one shared file.
- [x] Reduced duplicated structural validation in [scenario-library.ts](apps/web/src/lib/scenario-library.ts): kept portable JSON envelope checks and v1 → v2 doctrine migration in TypeScript, delegating scenario field/enum/numeric validation to Rust.

### 0C — Benchmarks, reference oracles, and behavioural visibility

- [x] Added native benchmark binary [crates/sim-bench](crates/sim-bench/Cargo.toml) (no new external dependencies), `npm run bench:rust`, and `npm run bench:rust:quick` (wired into `npm run verify`). Reports mean, p99, and worst step, plus zero-overhead per-stage timing across sustainment, perception, decisions, movement, post-movement perception, item actions, combat, and 10 Hz snapshot JSON serialization (`Battle::step_profiled()`).
- [x] Benchmark scenarios cover all three presets (Fastest and Protected), 128 × 128 open, and 128 × 128 with 1,500 obstacles; entity sweeps at 100, 1,000, and 5,000 units ([SCALE.md](SCALE.md)) are noted and ready to enable once Phase 3 lifts the unit cap.
- [x] Preserved current `blocked`, `visible`, `exposure`, `travel_time`, and `navigation::Search` implementations as **test-only reference oracles** in [crates/sim-core/src/oracles.rs](crates/sim-core/src/oracles.rs), verified across all presets and randomized generated maps.
- [x] Added the **standard doctrine scenario suite** (13 scenarios across engagement distance, position preference, route preference, grenades, medical care, and fallback) and headless multi-seed report tool (`npm run report:doctrine`, [crates/sim-bench/src/doctrine_suite.rs](crates/sim-bench/src/doctrine_suite.rs)) summarising win rates, behaviour time shares, shots, damage taken, cover/vegetation shares, item uses, and battle duration. (`fire_while_moving` on/off will be added in Phase 4.)
- [x] Added **statistical cross-seed tests** (`crates/sim-bench/tests/doctrine_suite.rs`, ≥ 80% across 10 seeds) and **outcome fingerprints** ([crates/sim-bench/fingerprints.json](crates/sim-bench/fingerprints.json)) checked in `npm run test:rust`.
- [x] Recorded the `sim-bench` baseline in this file.

#### Performance targets

The simulation runs in a dedicated Worker, so a slow step does not freeze the page, but exceeding 50 ms causes catch-up capping and visible slowdown.

**Browser** (desktop Chromium, mid-range laptop, WASM in Worker — acceptance targets):

| Measure | Target | Reason |
| --- | --- | --- |
| Mean step | ≤ 5 ms | 10% of 50 ms budget; room for fast-forward and slower machines |
| p99 step | ≤ 20 ms | Decision spikes remain well inside one step |
| Worst step | ≤ 40 ms | No missed ticks or catch-up |
| Any step | never > 250 ms | Beyond this, players notice a freeze |
| Map Maker analysis (128 × 128) | ≤ 100 ms | Editing feels immediate |
| Rendering | 60 fps on main thread | Independent of simulation rate |

**Native release** (benchmark proxy, roughly 2× faster than WASM): mean ≤ 2.5 ms, p99 ≤ 10 ms, worst ≤ 20 ms.

These targets apply to every preset at 8 v 8 and to 128 × 128 with 1,500 obstacles at 8 v 8. Targets for 100 / 1,000 / 5,000 units will be set after Phase 6 measurements. Mobile targets wait for a supported-device decision.

### 0D — Agent documentation, decision records, and checkpoints

- [x] Created [docs/decisions/](docs/decisions/README.md) with numbered ADRs (`0001`–`0007`) recording all approved decisions (performance targets, game-wide base materials + custom loadouts, `fire_while_moving` default off, 10-minute default / no limit / End battle, full Svelte 5 runes, CI/tooling, human-approval checkpoints).
- [x] Updated [AGENTS.md](AGENTS.md) with the 6 human-approval checkpoints, asset provenance rule, code hygiene (~400-line target + header comments), verification workflow, and expanded handoff requirements (test-edit flags and before/after doctrine report summaries).
- [x] Added focused area guides ([crates/sim-core/AGENTS.md](crates/sim-core/AGENTS.md), [apps/web/AGENTS.md](apps/web/AGENTS.md)) with module ownership, invariants, and step-by-step checklists/recipes for common tasks.
- [x] Trimmed fragile algorithm-level implementation detail from [ARCHITECTURE.md](ARCHITECTURE.md) so docs stay accurate across refactors.

---

## Phase 1 — Terrain, navigation, and hot-path performance

Behaviour preserved; Phase 0 reference oracles (including A* and single-pass `advance_toward`) and all 13 baseline outcome fingerprints verified unchanged.

- [x] **Static terrain cache built once per battle** (and per analysis) in [terrain.rs](crates/sim-core/src/terrain.rs): pre-rasterized per-cell obstacle occupancy and height grid, contiguous `CellSurface` properties, flat-map fast path, and `Terrain<'_>` view.
- [x] Replaced full-obstacle loops in [map.rs](crates/sim-core/src/map.rs) with exact grid traversal along break points (`eval_rays_t`) and `x`/`y`-strip swept-radius checks (`sweep_clear_t`), preserving `>=` obstacle blocking, `>` ground blocking, and two-way corner grazing.
- [x] **Precomputed the 8-neighbour travel-time table** once per battle inside `TerrainCache::new`; `SearchScratch` reads precomputed edge times and direction offsets directly.
- [x] Made `breaks()` allocation-free for normal ray lengths via stack-backed `Cuts` (`[f64; 96]` inline buffer with heap fallback). Reused pathfinding buffers across the entire battle via generation-stamped `SearchScratch` (`O(1)` reset between searches).
- [x] Single-goal searches (`Route::prepare_with`) use A* with an admissible, consistent heuristic (`distance / MAX_SPEED`); multi-target and full-grid searches remain Dijkstra with early exit.
- [x] Single-pass `advance_toward_t` (one `sweep_clear_t`, one `breaks()`, one multiplier loop while preserving whole-segment validity).
- [x] Unified `visible_t`, `shot_fraction_t`, `detectable_t`, and `exposure_t` behind one shared `eval_rays_t` kernel, and replaced duplicate `detectable` + `shot_fraction` pairs in [decisions/](crates/sim-core/src/decisions/mod.rs) with `exposure_t`.
- [x] **Eliminated per-tick inventory and perception waste:**
  - Cached `weight_grams`, `stowed_volume_ml`, and `load_factor` inside [inventory.rs](crates/sim-core/src/inventory.rs) (updated only on mutation); made `consume()` validate and update in place without cloning `Inventory`.
  - Added incremental post-movement perception (`perception::refresh_post_movement`) reusing pre-movement observations for stationary unit pairs and reusing observation buffers inside `Battle`.
  - Replaced per-tick heap-allocated `WeaponDefinition` with static `&'static WeaponSpec` in [definitions/](crates/sim-core/src/definitions/mod.rs), [item_actions.rs](crates/sim-core/src/item_actions.rs), and [combat.rs](crates/sim-core/src/combat.rs).

#### Phase 1 benchmark results (`npm run bench:rust`, native release, 8 v 8, Cover doctrine)

| Scenario | Mean (before → after) | p99 (before → after) | Worst (before → after) | >50 ms |
| --- | ---: | ---: | ---: | ---: |
| `training-fastest` | 0.543 → 0.140 ms | 11.99 → 0.97 ms | 31.16 → 1.44 ms | 0 → 0 |
| `training-protected` | 4.203 → 1.214 ms | 42.36 → 9.44 ms | 59.40 → 10.85 ms | 1 → 0 |
| `ridge-fastest` | 0.252 → 0.264 ms | 4.76 → 2.48 ms | 28.86 → 3.42 ms | 0 → 0 |
| `ridge-protected` | 1.532 → 0.888 ms | 21.21 → 9.50 ms | 32.82 → 18.68 ms | 0 → 0 |
| `woodland-fastest` | 0.585 → 0.180 ms | 8.42 → 1.86 ms | 20.59 → 2.32 ms | 0 → 0 |
| `woodland-protected` | 0.269 → 0.473 ms | 6.31 → 6.24 ms | 29.12 → 17.53 ms | 0 → 0 |
| `128x128-open-fastest` | 0.318 → 0.036 ms | 2.91 → 0.33 ms | 381.68 → 8.59 ms | 1 → 0 |
| `128x128-open-protected` | 0.831 → 0.022 ms | 12.68 → 0.33 ms | 372.92 → 8.03 ms | 1 → 0 |
| `128x128-obs1500-fastest` | 66.881 → 0.262 ms | — → 5.91 ms | 31,556.46 → 13.58 ms | 5 → 0 |
| `128x128-obs1500-protected` | 68.070 → 0.572 ms | — → 17.13 ms | 32,315.66 → 42.58 ms | 5 → 0 |

All six presets, `128×128` open, and `128×128-obs1500-fastest` meet every native release proxy target (mean ≤ 2.5 ms, p99 ≤ 10 ms, worst ≤ 20 ms). On `128x128-obs1500-protected`, 90% of step time is now in `Decide` (full-grid scans and simultaneous decision ticks), which Phase 2 addresses directly. Full `npm run bench:rust` now finishes in ~4 s and is wired into `npm run verify`.

Deferred until measured: hierarchical pathfinding, flow fields, map chunking.

---

## Phase 2 — Decision and doctrine architecture

Restructured decisions and item actions into modular candidate-proposal pipelines with centralized tuning, bounded scans/searches, and deterministic staggering.

- [x] **Candidate-action doctrine structure:** refactored `decisions` and [item_actions.rs](crates/sim-core/src/item_actions.rs) into typed proposals (`Decision` / `ActionProposal` + `ActionPriority`) filtered and scored by doctrine while staying cleanly separated from execution.
- [x] Split `decisions.rs` into per-behaviour modules: [decisions/mod.rs](crates/sim-core/src/decisions/mod.rs), [fallback.rs](crates/sim-core/src/decisions/fallback.rs), [engage.rs](crates/sim-core/src/decisions/engage.rs), [reposition.rs](crates/sim-core/src/decisions/reposition.rs), [investigate.rs](crates/sim-core/src/decisions/investigate.rs), and [patrol.rs](crates/sim-core/src/decisions/patrol.rs). Replaced positional tuples with named candidate structs (`FallbackCandidate`, `ApproachCandidate`, `PositionCandidate`) and explicit `is_better_than` comparators.
- [x] Introduced **`TUNING: Tuning`** in [definitions/](crates/sim-core/src/definitions/mod.rs) centralizing decision cadence (`10`), memory expiry (`200` ticks), tolerances (`0.01`, `0.2`, `0.3`, `0.25`, `0.4`), threat-moved distance (`2.0`), reposition/fallback/investigation radii (`3.0`, `5.0`, `24.0`), investigation cost cap (`40.0`), sustainment rates/penalties, and consumable constants.
- [x] **Bounded candidate scans and searches:** added `grid_window` for local cell scans in fallback, engage, and reposition; added `SearchScratch::run_dijkstra_until_best_target` (optimal early cutoff for blocked approach) and `SearchScratch::run_dijkstra_first_matching` (bounded cost/radius investigation with distance filters before sight rays).
- [x] **Staggered decisions** deterministically by unit ID (`(tick + id) % 10 == 0`) in [battle.rs](crates/sim-core/src/battle.rs) while preserving tick-1 initialization and immediate `needs_decision` interrupts. Updated [crates/sim-bench/fingerprints.json](crates/sim-bench/fingerprints.json) with human approval after verifying all 6 statistical cross-seed doctrine tests pass.
- [x] Fixed `Investigating` units standing still when both the remembered position and observation spots are unreachable (`Decision::mark_investigated` marks memory investigated and falls back to patrol, covered by unit tests).
- [x] **Reduced test timing fragility:** migrated fixed-step-count tests in [behavior.rs](crates/sim-core/tests/behavior.rs) to `run_until` behavioural assertions while keeping tick-by-tick reproducibility tests intact.

#### Phase 2 benchmark results (`npm run bench:rust`, native release, 8 v 8, Cover doctrine)

Every scenario now beats all [ADR 0001](docs/decisions/0001-performance-targets.md) native release proxy targets (`mean ≤ 2.5 ms`, `p99 ≤ 10 ms`, `worst ≤ 20 ms`, `0` steps `> 50 ms`):

| Scenario | Mean (Base → Ph1 → Ph2) | p99 (Base → Ph1 → Ph2) | Worst (Base → Ph1 → Ph2) |
| --- | ---: | ---: | ---: |
| `training-fastest` | 0.543 → 0.140 → 0.165 ms | 11.99 → 0.97 → 0.63 ms | 31.16 → 1.44 → 0.79 ms |
| `training-protected` | 4.203 → 1.214 → 0.407 ms | 42.36 → 9.44 → 2.72 ms | 59.40 → 10.85 → 5.60 ms |
| `ridge-fastest` | 0.252 → 0.264 → 0.089 ms | 4.76 → 2.48 → 1.00 ms | 28.86 → 3.42 → 2.40 ms |
| `ridge-protected` | 1.532 → 0.888 → 0.478 ms | 21.21 → 9.50 → 5.65 ms | 32.82 → 18.68 → 10.13 ms |
| `woodland-fastest` | 0.585 → 0.180 → 0.182 ms | 8.42 → 1.86 → 1.05 ms | 20.59 → 2.32 → 2.60 ms |
| `woodland-protected` | 0.269 → 0.473 → 0.410 ms | 6.31 → 6.24 → 4.45 ms | 29.12 → 17.53 → 8.71 ms |
| `128x128-open-fastest` | 0.318 → 0.036 → 0.035 ms | 2.91 → 0.33 → 0.23 ms | 381.68 → 8.59 → 9.25 ms |
| `128x128-open-protected` | 0.831 → 0.022 → 0.021 ms | 12.68 → 0.33 → 0.27 ms | 372.92 → 8.03 → 8.26 ms |
| `128x128-obs1500-fastest` | 66.881 → 0.262 → 0.084 ms | — → 5.91 → 0.69 ms | 31,556.46 → 13.58 → 7.33 ms |
| `128x128-obs1500-protected` | 68.070 → 0.572 → 0.381 ms | — → 17.13 → 1.47 ms | 32,315.66 → 42.58 → 7.36 ms |

---

## Phase 3 — Data model: factions, units, equipment, and custom loadouts

### Unit state layout

- [x] Group the 23 fields of `Unit` in [unit.rs](crates/sim-core/src/unit.rs) into cohesive components (`Vitals`, `NavigationState`, `PerceptionMemory`, `CombatState`, `SustainmentState`, `Inventory`) so future fields (morale, armour, vehicles) do not create a monolith and packed/ECS storage remains practical later.

### Factions (any number)

- [x] Replace `Scenario.factions: Vec<u32>` with faction definitions: `{ id, name, color, patrol_direction }`. UI reads names and colours from scenario data rather than hardcoded `['North', 'South']` or `factions[0]` checks.
- [x] Add a single hostility query `is_hostile(a, b)` (initially `a != b`; hook for a future relations table, no alliance UI). Use it across perception, combat, grenade friendly-fire checks (`item_actions.rs`), and victory evaluation.
- [x] Victory ends the battle when no two surviving factions are hostile to each other. Results list every faction.
- [x] Validation requires at least two distinct factions instead of exactly two.
- [x] Remove the faction-index patrol direction heuristic in `decide()`; read patrol direction from faction data.
- [x] Skirmish may still default to two factions, but no code assumes two. Map Maker can add or remove factions.

### Game-wide base materials and custom loadouts

- [x] **Base materials are game-wide.** Unit types, weapons, and items/consumables live in the shared game catalog (`UnitDefinition`, `WeaponDefinition`, `ItemDefinition`, typed `ItemUseProperties`). Scenarios cannot invent base materials.
- [x] Separate item definitions from starting quantities: remove `initial` from `ItemSpec` in [inventory.rs](crates/sim-core/src/inventory.rs) and express starting gear as a `Loadout` on each `UnitDefinition`.
- [x] Move remaining hardcoded constants into definitions: `MAX_HP` (removing hardcoded `100.0` in `item_actions.rs` and `combat.rs`), `SPEED`, eye height, spotting range (`14.0`), target sample heights, weapon stats, and consumable stats. Reserve a mechanical `moving_fire_multiplier` field on weapon/unit definitions (unused in the test phase).
- [x] **Custom loadouts in scenarios.** A scenario may define named loadouts (e.g., `"Marksman"`) composed of catalog item IDs and quantities. A `UnitPlacement` keeps `definition_id` and may select a named scenario loadout or specify an inline loadout; omitting both uses the unit type's `default_loadout`.
- [x] Validation verifies that custom loadouts reference known catalog items, fit within the unit type's weight/volume capacity, and satisfy basic slot/compatibility rules.
- [x] Remove hardcoded `"rifle"` / `"rifle-ammo"` / `"frag-grenade"` / `"medical-supply"` / `"ration"` / `"water"` string lookups from simulation loops: resolve IDs to compact indices or typed item tags at `Battle::new`. Fix `Unit::withdrawing()` (`unit.rs`) and `InventoryDisplay.svelte` to inspect the unit's equipped weapon's ammo rather than `"rifle-ammo"`.
- [x] Track per-slot weapon state (`WeaponState { cooldown, ... }`) so multiple weapons fit without restructuring.
- [x] Separate **engine structural limits** (memory/safety bounds) from **mode rules** (Skirmish's 8-per-faction cap) so benchmarks and larger modes can exceed 8 per faction.
- [x] Remove redundant catalog singletons (`Catalog.map`, `Catalog.unit`, `Catalog.weapon`) once the frontend reads the registries.

### Scenario format v3

- [x] Bump scenario `schemaVersion` from **2** (current `feature/inventory` format) to **3** (faction definitions, custom scenario loadouts, nullable `timeLimit`, `fireWhileMoving`).
- [x] Migrate both v1 and v2 documents in memory on load/import in [scenario-library.ts](apps/web/src/lib/scenario-library.ts) without mutating stored records automatically; add browser tests for v1 and v2 documents in IndexedDB and JSON.

---

## Phase 4 — Doctrine and gameplay features

### Fire on the move (doctrinal for test phase)

- [x] Add `Doctrine.fire_while_moving: bool`, **default off**. Schema v1 and v2 documents migrate to off.
- [x] Replace the hardcoded `Behavior` match in [item_actions.rs](crates/sim-core/src/item_actions.rs) with doctrine-driven eligibility: stationary behaviours may fire; moving behaviours (`Advancing`, `FallingBack`, `Investigating`) may fire only when `fire_while_moving` is enabled.
- [x] Align grenade throwing with movement/firing rules (currently grenades in `item_actions.rs` ignore `Behavior` entirely) and document the rule in [INVENTORY.md](INVENTORY.md).
- [x] Note behaviour change: falling-back units currently fire by default. With `fire_while_moving` defaulting to off, they stop firing while moving; update [MVP.md](MVP.md) and `fallback_can_fire_at_a_visible_enemy` to enable the doctrine explicitly.
- [x] No mechanical accuracy penalty during the test phase (reserved field from Phase 3 stays `1.0`).
- [x] Add a Doctrine Editor toggle and a doctrine-comparison behaviour test (same scenario and seed, on vs off produces observable shot-count differences while moving/repositioning).

### Time limit

- [x] Change default time limit from 180 s to **600 s** (10 minutes).
- [x] Make `time_limit` optional (`Option<f64>` / `number | null`): `None`/`null` means **no limit**; numeric limits remain within 1–3600 s.
- [x] Add a time-limit control to Skirmish setup (Map Maker already has numeric editing): minutes input plus a "No time limit" toggle. Handle unlimited battles cleanly in the battle clock and results view.
- [x] Add an **End battle** action for live/paused battles that concludes immediately with a draw result (`reason: stopped`) showing survivors and casualties so unlimited battles do not require a silent reset.

---

## Phase 5 — Code health and typed contracts

- [x] Replace stringly-typed fields with enums (preserving clean wire values via serde): `ResultReason`, `IssueSeverity`, `IssueCode`, `ItemCategory`, `ItemUseKind`. Remove the error-message string match in [validation.rs](crates/sim-core/src/validation.rs) (`issue.message == "Patrol points must be on open ground."`).
- [x] Move inventory doctrine range checks in [validation.rs](crates/sim-core/src/validation.rs) out of `structural_problem` into regular validation/analysis issues so drafts with out-of-range grenade/medical settings remain editable in Map Maker instead of being rejected as structurally unsafe.
- [x] Replace `.expect(...)` overflow/invariant panics in `Inventory::can_use` and `Inventory::totals` with explicit error/boolean handling ([AGENTS.md](AGENTS.md) rule 12).
- [x] Serialize `Behavior` as stable camelCase IDs (`fallingBack`) and map display labels in TypeScript.
- [x] Consolidate unit memory (`memory`, `threat_memories`, derived `known_threats`) into one source of truth.
- [x] Move weapon cooldown ticking out of `movement::execute` into combat/item execution.
- [x] Decide whether `Catalog.terrain_cells` is still needed now that `analyze_scenario` supplies cell info; remove if unused.

---

## Phase 6 — Scaling to many units

Begin only after Phases 1–2 and after measuring 100 / 1,000 / 5,000 units with `sim-bench`.

- [x] Uniform spatial grid for units, updated each tick; perception and grenade blast queries inspect only cells within range.
- [x] Compact snapshot transport: binary typed arrays (transferable) for high-frequency unit state (position, HP, behaviour, target) once unit counts grow; send detailed inventory/sustainment data only on change or for the inspected unit rather than serializing every soldier's full inventory JSON at 10 Hz.
- [x] Worker: build snapshots only when publishing (currently built and JSON-parsed on every pump), and emit a "simulation behind real time" indicator to the UI instead of silently slowing at the 5-step catch-up cap.
- [x] Renderer: sprite batching and viewport culling when unit counts require it.
- [x] Re-evaluate storage layout (packed component arrays vs ECS) against profiling data ([ARCHITECTURE.md](ARCHITECTURE.md) leaves this open — recorded in [ADR 0008](docs/decisions/0008-scaling-spatial-grid-and-storage-layout.md)).

---

## Phase 7 — Frontend structure and Svelte 5 migration

- [x] Migrate **every** component fully to Svelte 5 runes (`$state`, `$derived`, `$effect`, `$props`), removing all `export let` and `$:` syntax (`App`, `Skirmish`, `MapMaker`, `DoctrineEditor`, `FactionPanel`, `InventoryDisplay`, `Results`, `UnitPicker`, plus new subcomponents).
- [x] Split [Skirmish.svelte](apps/web/src/components/Skirmish.svelte) and [MapMaker.svelte](apps/web/src/components/MapMaker.svelte) into focused subcomponents (`components/skirmish/*` and `components/maker/*` for setup controls, terrain inspector, action bar, live unit status, map tools, selection/validation, scenario properties/library, and dialogs).
- [x] Split [battlefield.ts](apps/web/src/lib/battlefield.ts) into a shared map view (`lib/renderer/map-view.ts`), a battle layer (`lib/renderer/battle-layer.ts`), and an editor overlay (`lib/renderer/editor-overlay.ts`).
- [x] Update [InventoryDisplay.svelte](apps/web/src/components/InventoryDisplay.svelte) to iterate actual unit inventory entries and equipped weapon ammo rather than `catalog.defaultLoadout` and hardcoded `'rifle-ammo'`.
- [x] Drive faction panels, map colours, and results from scenario faction definitions (Phase 3).

---

## Sprint D — Morale, melee, and August 1914

The full plan and checklists are in [docs/sprints/SPRINT_D.md](docs/sprints/SPRINT_D.md). Sprint D phases are numbered 13–17, which overlaps the earlier Phase 13 (GitHub Pages deployment, commit `69611d8`); call them "Sprint D Phase N".

### Sprint D Phase 13 — Decision records (no simulation code)

- [x] [ADR 0014](docs/decisions/0014-suppression-morale-fatigue-and-stance.md) (suppression, morale, fatigue, stance), [ADR 0015](docs/decisions/0015-melee-and-the-bayonet-charge.md) (melee and the bayonet charge), and [ADR 0016](docs/decisions/0016-the-1914-setting-and-realistic-calibration.md) (1914 setting and calibration) recorded and **Accepted**.
- [x] Human approval of ADRs 0014–0016 before Sprint D Phase 14 starts (approved 29 November 2026).

Summary: documentation only, so no benchmark table. The ADRs keep legacy behaviour frozen in four ways: `UnitSpec.morale: None`, no magazine model on the legacy `rifle`, `conspicuity 1.0`, and a `TacticsSpec` holding exactly today's `TUNING` values. They also keep the 72-byte compact stride: morale state and stance go in the reserved byte 71. The single schema v5 bump (`mission`, `chargeDistance`, `bayonet`) and the `MVP.md` / `README.md` map-cap edits stay behind human checkpoints.

### Sprint D Phase 14 — Suppression, morale, fatigue, and stance

- [x] `MoraleSpec` / `ProneSpec` (`definitions/morale.rs`), opt-in per unit spec; legacy `infantry` has `morale: None`.
- [x] `morale/` module: per-tick stage, events from combat (near misses up to the round's stopping point, nearby impacts with line of sight, blasts, wounds), friendly-casualty shock, leadership, cohesion, cover, flanking/outnumbering from known threats, exertion, hysteresis latches, surrender, flight, prone posture, decision gate, and routing.
- [x] Live `ShooterModifiers` slots (suppression, morale, fatigue, stance) and the Pinned cooldown multiplier, exactly `1.0` without morale.
- [x] `Behavior::{Pinned, Routing, Surrendered, Fled}`, `MoraleStateKind`, `Stance`, `MoraleSnapshot`, `ResultReason::Rout`, `FactionResult.{surrendered, fled}`; compact stride unchanged (byte 71 = morale state + prone bit).
- [x] Schema v5 (approved 29 November 2026): `mission`, `chargeDistance` (0–200 m, default 0), and `bayonet` doctrine fields with provenance, validation, Map Maker/Skirmish controls, and in-memory v1–v4 → v5 migration. `mission: Hold` keeps soldiers within the reposition radius of their placement (`decisions/mission.rs`); `chargeDistance`/`bayonet` behaviour lands in Phase 15.

Summary: 12 new native tests in `crates/sim-core/src/morale/tests/`. Leadership test, 10 seeds: the first break comes later with the leader in voice range in 10/10 seeds (12–19 s, or no break within 120 s in 2 seeds) than with the leader out of range (6–10 s). All 15 × 10 legacy fingerprints and the reference oracles are unchanged.

Benchmark (`npm run bench:rust:quick`, native release, legacy scenarios; baseline = `main` `41e2890` measured in the same session):

| Scenario | Mean before → after (ms) | p99 before → after (ms) | Worst before → after (ms) |
| --- | ---: | ---: | ---: |
| training-fastest | 0.153 → 0.160 | 0.64 → 0.66 | 0.69 → 0.70 |
| training-protected | 0.641 → 0.698 | 2.74 → 3.20 | 3.37 → 3.67 |
| ridge-fastest | 0.395 → 0.448 | 1.65 → 1.83 | 2.32 → 2.49 |
| ridge-protected | 1.117 → 1.106 | 8.99 → 8.13 | 12.38 → 11.49 |
| woodland-fastest | 0.321 → 0.310 | 1.38 → 1.35 | 2.07 → 2.03 |
| woodland-protected | 0.541 → 0.513 | 2.54 → 2.56 | 7.14 → 6.51 |
| 128x128-open-fastest | 0.228 → 0.232 | 8.91 → 8.69 | 8.91 → 8.69 |
| 128x128-open-protected | 0.120 → 0.109 | 8.49 → 7.68 | 8.49 → 7.68 |

The differences go both ways (−10% to +13%), consistent with quick-run noise; no step exceeds 50 ms. Morale-scale performance is measured with the 1914 fixture in Phase 16.

### Sprint D Phase 15 — Melee and the bayonet charge

- [x] `MeleeSpec` / `BayonetSpec` / `MELEE` constants (`definitions/melee.rs`); `WeaponSpec.melee` and `compatible_bayonets` (legacy `rifle`: none); `UnitSpec.charge_speed_multiplier` and `melee_skill`; `ItemCategory::Bayonet`.
- [x] `melee/`: contact and pairing, initiative, `A / (A + D / n)` contest, disengagement free strikes, point-blank fire through `trace_shot`, strikes in the simultaneous damage pass, `ImpactSource::Melee` / `ImpactKind::Parried`.
- [x] Bayonet fixing as a timed action; `bayonet: fixed` fixes before battle.
- [x] Charge (`decisions/charge.rs`): Steady trigger from known threats, Fastest route, charge speed once the bayonet is fixed, winded at exertion 95, ends on contact, target loss, Pinned, or Broken; `Behavior::{Charging, Melee}`.
- [x] Shock checks (`morale/system/shock.rs`): defender test against seen chargers, attacker go-to-ground test on friendly casualties; a Broken soldier in contact surrenders.

Summary: 8 new native tests in `crates/sim-core/src/melee/tests.rs`. Measured margins: the lone defender lost in 10/10 seeds; fire into a melee hit the friend 6 times in 55 shots; Steady led defenders broke less often than Shaken leaderless ones in 10/10 seeds (0–1 vs 4–6 of 6 broke), and a no-charge control broke none, so the difference comes from the shock check. All 15 × 10 legacy fingerprints and the oracles are unchanged; melee and shock work is skipped entirely in legacy battles (`query_radius == 0`, no seen chargers).

### Sprint D Phase 16 — August 1914 materials and realistic scale (complete)

- [x] `TacticsSpec` per unit (legacy values identical: fingerprints and oracles unchanged).
- [x] Physical dimensions on items, bayonets, and blades; melee reach derived from real lengths and body geometry (ADR 0017 §8).
- [x] Magazines and reloading (`magazine.rs`): Lebel 8-round tube by single rounds, Gewehr 98 5-round clip, Modèle 1892 cylinder (open once, load all six), C96 / Red 9 10-round charger.
- [x] Conspicuity on unit specs, applied to spotting budgets.
- [x] Officer blades and weapon switching (`melee/blade.rs`, ADR 0017); `bayonet` doctrine as "cold steel".
- [x] 1914 catalog (`definitions/ww1.rs`): French and German infantry and officers, rifles, pistols, ammunition, long Seitengewehr 98 and épée bayonets, sabre M1882, Degen 1889, field dressing.
- [x] Map cap split into `maxWidth` 384 / `maxHeight` 256 (code, `MAP_MAKER.md`, and, with approval, `MVP.md` / `README.md`).
- [x] Thresholded casualty shock (ADR 0014 amendment): notice radius, decaying recent losses, light shock up to a tenth of local strength and surge shock past it.
- [x] Approved optimizations A–C (ADR 0016 §7 amendment): distance-tiered sight, 1,024-entry `Cuts` buffer, quiet decision cadence and a capped 1914 investigation budget.
- [x] Approved optimizations E–G (ADR 0016 §7 amendment): bounded routing searches (2 s replan, nearest 4 threats), staggered first decisions for 1914 units, merged break points (bit-identical).
- [x] Staggered breaking (ADR 0014 amendment, 1914: up to 1 s by unit ID) and option I (one protected routing search per tick; waiting soldiers run straight back on a fastest route).
- [x] Option M (1914 fastest routes ignore threat-list changes) and a 20-tick staggered-start window.
- [x] Option L: routing searches sample risk at cell centres only and weigh the nearest threat only.
- [x] Performance gate (raised to a 40 ms native worst step by the project owner): worst step **41.5–43.6 ms** across benchmark runs after L (36 ms in per-tick traces), **accepted by the project owner** on 29 November 2026. A routing search is still about 19 ms, almost all one long exposure check per cell; revisit with long-ray cost (coarse height bounds, ADR 0012 §4) after Phase 17.

Benchmark (`npm run bench:rust:quick`, native release):

| Scenario | Steps | Mean (ms) | p99 (ms) | Worst (ms) | >50 ms | Percept | Decide | Move | PostPerc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 384x256-open-fastest (8 v 8 legacy) | 80 | 1.34 | 81.89 | 81.89 | 1 | 0.011 | 0.001 | 1.310 | 0.011 |
| 384x256-open-protected (8 v 8 legacy) | 80 | 1.01 | 78.28 | 78.28 | 1 | 0.012 | 0.001 | 0.982 | 0.011 |
| 1914-fr48-vs-de32 (first measurement) | 64 | 116.42 | 862.76 | 862.76 | 64 | 44.81 | 20.68 | 5.67 | 45.17 |
| 1914-fr48-vs-de32 (after calibration and A–C) | 126 | 36.13 | 334.14 | 358.64 | 13 | 9.60 | 18.10 | 7.64 | 0.71 |
| 1914-fr48-vs-de32 (after E–G) | 183 | 19.99 | 271.54 | 317.14 | 6 | 7.91 | 9.36 | 1.95 | 0.69 |
| 1914-fr48-vs-de32 (after I and staggered breaking) | 153 | 18.77 | 44.63 | 45.53 | 0 | 8.14 | 7.46 | 2.36 | 0.74 |
| 1914-fr48-vs-de32 (after M and a 20-tick F window) | 146 | 18.39 | 41.83 | 50.53 | 1 | 8.91 | 5.94 | 2.72 | 0.74 |
| 1914-fr48-vs-de32 (after L) | 146 | 16.73 | 40.35 | 41.49 | 0 | 7.84 | 5.56 | 2.56 | 0.70 |

Map Maker analysis of the 384 × 256 fixture: mean 40.7–48.2 ms, worst 42.0–55.1 ms across runs (gate 100 ms: **passes**). The first run ended in a `rout` after 3.2 s, when one volley broke 45 of 48 French soldiers at once. With thresholded casualty shock, the line now holds through the first losses. A local break follows when about a quarter of a neighbourhood falls within 4 s, and the rout comes after 6.3 s. After M and the wider F window, start ticks cost about 20 ms. A second run measured a 42.0 ms worst step (noise is about ±5 ms). Every remaining peak is a routing tick: one protected search, 22–37 ms, plus sight.

### Sprint D Phase 17 — *Bois-le-Comte, 22 August 1914*

- [x] Engagement distance widened to 2–400 m (per-soldier slider capped by weapon range; legacy stays 2–12 m).
- [x] Built-in scenario preset (`definitions/scenarios.rs`, `catalog().scenarios`) with Rust tests; the map faces east (384 × 256).
- [x] Skirmish "Built-in scenarios" entry and "Open in Map Maker" (unsaved copy), with a browser smoke test. The Skirmish cap was raised from 8 to 100 per faction (approved 29 November 2026) so the preset can start.
- [x] `maxShootersPerTarget` doctrine (schema v5, default 0 = no limit) with native tests.
- [x] 1914 performance options P–U and the pinned-investigation skip; 1914 morale tuning M1–M3.
- [x] Performance recorded (final setup, one battle at a time, `report1914 --seeds 3 --threads 1`, 29 November 2026): native step means of 37–48 ms per variant, worst steps 204–264 ms, all in decisions. That is about real time natively, above the 40 ms worst-step gate set for the Phase 16 fixture. The browser (WASM) will run slower than real time; not yet measured.
- [x] 10-seed report and doctrine contrasts (`sim-bench report1914 [--seeds N] [--threads N]`, parallel by default). Final setup (29 November 2026): the French split into a fire base (1re and 2e escouades, `Hold`, 400 m) and an assault (3e and 4e escouades and the lieutenant, no fire on the move, charge 70 m), and morale tuning M4 (cover steadies, ADR 0014). 10 seeds per variant, all ending by `Rout`, no panics:

  | Variant | France wins / Germany wins | Mean length | Casualties FR / DE | Fled FR / DE | Charges / melee |
  | --- | --- | ---: | --- | --- | --- |
  | As authored (charge 70 m) | 2 / 8 | 60 s | 23.3 / 9.7 | 11.0 / 1.1 | 0 / 0 |
  | French charge 80 m | 2 / 8 | 60 s | 23.3 / 9.7 | 11.0 / 1.1 | 0 / 0 |
  | French charge 30 m | 2 / 8 | 60 s | 23.3 / 9.7 | 11.0 / 1.1 | 0 / 0 |
  | No fire spreading (both sides) | 4 / 6 | 49 s | 19.5 / 8.9 | 8.2 / 1.3 | 0 / 0 |
  | No fire base (all French advance firing) | 0 / 10 | 45 s | 20.0 / 8.0 | 2.4 / 1.5 | 0 / 0 |

  - **Contrasts:** a fire base doubles the French chance from 0 to 2 in 10 and lengthens the fight. Fire spreading (`maxShootersPerTarget` 3) makes the German defence more lethal, cutting French wins from 4 to 2.
  - **Charge distance has no effect on this map:** the assault breaks or wins by fire 150–200 m out, before any charge. The project owner accepted this as the expected 1914 result for an attack over open ground against smokeless-powder rifles.
  - **History:** with everyone advancing and firing and the old cover multiplier, battles lasted 35 s and France won 4 of 10. The fire-base split alone gave 70 s and 5 of 10.
  - **Deferred:** a French `Protected` route variant. Each soldier's first protected search toward the patrol point costs about 10–20 s, so it is left out of the report until long-ray cost is addressed.

### Sprint D Phase 18 — Live combat & morale presentation (procedural UI; complete)

Sprite-sheet rendering (`assets/sprites/1914/`) is skipped for Sprint D and deferred to a dedicated art sprint (owner decision, 30 November 2026).

- [x] Added viewer-gated `WeaponStatusSnapshot` (`readyItemId`, `bladeDrawn`, `magazineLoaded`, `magazineCapacity`, `reloading`, `fixedBayonet`, `switching`) on `UnitSnapshot` and `UnitContactsUpdate`, keeping the 72-byte compact snapshot stride unchanged.
- [x] Fixed magazine `uses` accounting (`fill_at_start` and reloads no longer inflate `uses`; actual shots fired do) and fixed `"Out of ammunition"` in `InventoryDisplay.svelte` to include loaded magazine rounds.
- [x] Wired live behavior, ready weapon, magazine, reload, bayonet, and blade readouts into `LiveUnitStatus.svelte` and procedural battlefield cues (prone posture, melee/parry marks, morale/charge/surrender rings) into `battle-layer.ts`.
- [x] Fixed *Bois-le-Comte* street-overlap and officer engagement-distance warning nits and updated `MVP.md` as completed/superseded.

### Sprint D Phase 19 — Normalize Sprint D systems across the whole game (complete)

- [x] Upgraded baseline `infantry` (`1.4 m/s`, `300 m` spotting, `30 m` voice, `20 MOA`, `STANDARD_MORALE`, prone posture, `STANDARD_TACTICS`, `charge_speed_multiplier: 2.2`) and `rifle` (`400 m` range, `800 m` max range, `55` damage, `4 MOA`, `3.0 s` cycle, 5-round clip `4.5 s`, butt stroke + standard `bayonet` item), scaled all three built-in maps and Map Maker defaults to `128 × 80`, and updated default doctrine (`engagementDistance: 100 m`, `fallbackHp: 50`). Retained `#[cfg(test)]` `test-dummy` / `test-rifle` / `LEGACY_TACTICS` strictly for small-arena unit tests.
- [x] Fixed three normalization issues surfaced by realistic-scale base combat: scale-normalized `PositionPreference::Concealment` scoring (`decisions/reposition.rs`), bounded fallback candidate scanning with nearest-4 `scored_threats` + two-tier ring sampling + `run_dijkstra_bounded` (`decisions/fallback.rs`, `navigation.rs`), and coprime phase interleaving (`id.wrapping_mul(7)`) for decision/sight staggering (`battle.rs`, `perception.rs`) to eliminate consecutive-ID faction opening-volley bias.
- [x] Regenerated `crates/sim-bench/fingerprints.json` with full before/after 15-scenario × 10-seed `report:doctrine` comparison (preserving all `>= 80%` cross-seed doctrine assertions; **owner sign-off recorded 1 December 2026** for Phase 19's `fingerprints.json` and `behavior.rs` / `oracles.rs` / `doctrine_suite.rs` adjustments, checkpoint 3).
- [x] Native release benchmark sweep (`npm run bench:rust`, 30 November 2026) and real-browser 16-unit `@stress` measurements (`128 × 80` presets ran at `19.3–20.0` ticks/s, frame p95 `50.0 ms`, max `66.7 ms`; Map Maker analysis of the `384 × 256` 1914 fixture: mean `51.7 ms`, worst `56.7 ms`, `< 100 ms` gate):

  | Scenario | Steps | Mean (ms) | p99 (ms) | Worst (ms) | >50ms | Result |
  | --- | ---: | ---: | ---: | ---: | ---: | --- |
  | `training-fastest` | 448 | 0.815 | 6.25 | 8.39 | 0 | rout |
  | `training-protected` | 343 | 6.971 | 68.24 | 222.37 | 9 | rout |
  | `ridge-fastest` | 3600 | 0.644 | 1.28 | 1.95 | 0 | timeout |
  | `ridge-protected` | 3600 | 0.625 | 1.43 | 2.73 | 0 | timeout |
  | `woodland-fastest` | 3583 | 1.344 | 7.10 | 14.92 | 0 | rout |
  | `woodland-protected` | 3583 | 2.386 | 24.48 | 72.43 | 5 | rout |
  | `128x128-open-fastest` | 709 | 0.421 | 5.96 | 9.40 | 0 | rout |
  | `128x128-open-protected` | 317 | 2.287 | 27.49 | 32.57 | 0 | rout |
  | `384x256-open-fastest` | 600 | 0.664 | 8.31 | 12.04 | 0 | unfinished |
  | `384x256-open-protected` | 600 | 0.410 | 8.22 | 10.03 | 0 | unfinished |
  | `1914-fr48-vs-de32` | 277 | 12.147 | 53.87 | 60.50 | 4 | rout |
  | `128x128-obs1500-fastest` | 1140 | 2.839 | 44.37 | 55.86 | 3 | rout |
  | `128x128-obs1500-protected` | 1739 | 9.137 | 113.21 | 297.60 | 137 | rout |

- **Deferred:** 1914 sprite-sheet art remains deferred to a dedicated art sprint. (Long-ray coarse height bounds from ADR 0012 §4 landed in the 1 December 2026 review-remediation pass below.)

### Post-Sprint-D Review Remediation (1 December 2026; complete)

- [x] Remediated all 14 validated findings (`H1`–`H4`, `M1`–`M7`, `L1`–`L3`) from `CODE_ARCHITECTURE_REVIEW_2026-12-01.md` and open items #1 & #4 in `Issue and Bug list.md` (with owner approval on 1 December 2026 for the updated `fingerprints.json` baselines, sibling-group inventory visibility, and melee over low 0.9 m walls).
- [x] Implemented ADR 0012 §4 8×8 coarse height/obstacle/uniform-surface chunk bounds (`terrain.rs`, `map.rs`), row-clipped obstacle ray checks, lazy `BestMatching` approach search (`decisions/engage.rs`), exact straight-line `Fastest` shortcut + tight admissible A* speed bound (`navigation.rs`), top-protection-tier `BestTarget` early exit in `decisions/fallback.rs`, closed-list `2.5×` weighted coarse Protected A* + staggered mid-route threat replans (`navigation.rs`, `movement.rs`), flat adjacency bitmask in `validation.rs`, explicit `PASS`/`FAIL`/`ACCEPTED EXCEPTION` budget reporting (`sim-bench bench --check-budgets` / `npm run bench:rust:check`), and real Worker step-latency measurement in Playwright `@stress` tests.
- [x] Compact snapshot layout note: byte 70 bit 4 (`COMPACT_FLAG_HAS_TARGET = 1 << 4`) now gates unsigned `u32` `target_id` at bytes `36..40` (72-byte stride unchanged).
- [x] Native release benchmark sweep (`npm run bench:rust:check`, 1 December 2026, before = Phase 19 `5c24960` → after):

  | Scenario | Mean before → after (ms) | p99 before → after (ms) | Worst before → after (ms) | >50 ms | Budget |
  | --- | ---: | ---: | ---: | ---: | --- |
  | `training-fastest` | 0.815 → 0.228 | 6.25 → 1.20 | 8.39 → 2.37 | 0 | PASS |
  | `training-protected` | 6.971 → 0.443 | 68.24 → 4.39 | 222.37 → 12.81 | 0 | PASS |
  | `ridge-fastest` | 0.644 → 0.433 | 1.28 → 0.93 | 1.95 → 2.20 | 0 | PASS |
  | `ridge-protected` | 0.625 → 0.404 | 1.43 → 0.78 | 2.73 → 1.33 | 0 | PASS |
  | `woodland-fastest` | 1.344 → 0.293 | 7.10 → 2.48 | 14.92 → 7.07 | 0 | PASS |
  | `woodland-protected` | 2.386 → 0.384 | 24.48 → 3.40 | 72.43 → 19.47 | 0 | PASS |
  | `128x128-open-fastest` | 0.421 → 0.148 | 5.96 → 1.02 | 9.40 → 1.26 | 0 | PASS |
  | `128x128-open-protected` | 2.287 → 0.202 | 27.49 → 0.84 | 32.57 → 0.94 | 0 | PASS |
  | `384x256-open-fastest` | 0.664 → 0.839 | 8.31 → 1.46 | 12.04 → 2.01 | 0 | PASS |
  | `384x256-open-protected` | 0.410 → 0.608 | 8.22 → 3.25 | 10.03 → 4.01 | 0 | PASS |
  | `1914-fr48-vs-de32` | 12.147 → 3.544 | 53.87 → 4.75 | 60.50 → 5.38 | 0 | ACCEPTED EXCEPTION (<= 40 ms worst gate) |
  | `128x128-obs1500-fastest` | 2.839 → 0.218 | 44.37 → 1.22 | 55.86 → 2.04 | 0 | PASS |
  | `128x128-obs1500-protected` | 9.137 → 0.337 | 113.21 → 3.11 | 297.60 → 12.58 | 0 | PASS |

  Map Maker analysis (`384 × 256` 1914 fixture): mean `59.0 ms` (`<= 100 ms` gate: **PASS**). Doctrine report: 12/15 scenarios bit-identical to `5c24960`; `position_cover` / `position_balanced` (`ffd1e70e2109107e → e32f1eb42e309816`, Cover `92.4% → 92.4%`, Dmg `191.0 → 182.0`) and `position_concealment` (`15dee5b8171ebdc3 → a653a2f3597f19b8`, Draw `90.0% → 90.0%`, Veg `86.8% → 86.7%`) updated with approval.

---

## Sprint E — 1914 Command & Cohesion (Complete — 4 December 2026)

The full plan and checklists live in [docs/sprints/SPRINT_E.md](docs/sprints/SPRINT_E.md) and [docs/sprints/ROADMAP.md](docs/sprints/ROADMAP.md).

### Sprint E Phase 20 — Decision records & opening baselines (Complete — 3 December 2026)

- [x] Authored [ADR 0018](docs/decisions/0018-1914-squad-formations-volley-inertia-and-presets.md), [ADR 0019](docs/decisions/0019-ground-beaten-zone-fire-and-friendly-reticence.md), [ADR 0020](docs/decisions/0020-objective-zones-and-territorial-victory.md), and [ADR 0021](docs/decisions/0021-officer-mode-v1-and-voice-attenuation.md), registered as **Accepted** in [docs/decisions/README.md](docs/decisions/README.md).
- [x] Re-ran native `sim-bench report1914` (`--seeds 10` parallel + `--seeds 3 --threads 1` unloaded) and added a real desktop Chromium WASM `@stress` benchmark for *Bois-le-Comte, 22 August 1914* in `tests/browser/skirmish.spec.ts`.
- [x] Added the controlled **Lebel Mle 1886 vs. Gewehr 98** platoon study (`sim-bench rifle-study`, `crates/sim-bench/src/rifle_study.rs`) and recorded the pre-volley 100-seed results across 5 range/cover profiles below.
- [x] **Approved (3 December 2026):** ADRs 0018–0021 and the consolidated schema v6 field set (bumped once at end of Phase 24).

#### Post-Dec 1 *Bois-le-Comte, 22 August 1914* baseline (`sim-bench report1914`, 3 December 2026)

10 seeds per variant (all 50 runs end by `Rout`, zero panics), plus unloaded single-threaded native step latency (`--seeds 3 --threads 1`):

| Variant | France / Germany wins | Mean length | Casualties FR / DE | Fled FR / DE | Charges / melee | Unloaded native step mean / worst (ms) |
| --- | --- | ---: | --- | --- | --- | --- |
| As authored (charge 70 m, fastest) | 7 / 3 | 58 s | 18.6 / 13.1 | 10.5 / 0.9 | 0 / 0 | 7.3 / 36.9 |
| French charge 80 m | 7 / 3 | 58 s | 18.6 / 13.1 | 10.5 / 0.9 | 0 / 0 | 8.3 / 54.1 |
| French charge 30 m | 7 / 3 | 58 s | 18.6 / 13.1 | 10.5 / 0.9 | 0 / 0 | 8.4 / 54.9 |
| No fire spreading (both sides) | 3 / 7 | 43 s | 21.5 / 6.7 | 6.3 / 0.2 | 0 / 0 | 9.0 / 68.6 |
| No fire base (all French advance firing) | 2 / 8 | 33 s | 17.2 / 9.3 | 0.1 / 0.0 | 0 / 0 | 11.8 / 42.0 |

Unloaded native step time improved ~4–5× from the 29 November Phase 17 measurement (37–48 ms mean / 204–264 ms worst → **7.3–11.8 ms mean / 36.9–68.6 ms worst**). Both doctrine contrasts remain sharp (fire base: 7/10 vs 2/10 French wins; fire spreading: 7/10 vs 3/10 French wins).

**Real desktop Chromium WASM (*Bois-le-Comte*, seed 22, 82 units, compact snapshots, 12 s real-time window):** `272` ticks (`13.6 s` sim time, **`19.9` ticks/s** — full 20 Hz real time), step mean **`17.51 ms`**, p95 **`32.80 ms`**, p99 **`38.40 ms`**, worst batch **`64.00 ms`** (`< 250 ms` ADR 0001 hard ceiling), **`0`** behind-real-time events, main-thread frame p95 **`50.0 ms`**, max **`150.0 ms`**.

#### Controlled Platoon Rifle Study (Pre-Volley): Lebel Mle 1886 vs. Gewehr 98 (`sim-bench rifle-study --seeds 100`)

24 v 24 stationary (`Hold`, 3 squads of 8) using identical `de-infantry-1914` specs (identical conspicuity `1.0`, morale, marksmanship, and doctrine) with only rifle/ammo/bayonet loadouts swapped, alternating west/east placement and faction IDs on odd/even seeds (500 battles total):

| Profile | Lebel / G98 / Draw | Mean length (s) | Shots Lebel / G98 | RPM / eff Lebel / G98 | Casualties Lebel / G98 | Pinned-s Lebel / G98 | Reasons |
| --- | --- | ---: | --- | --- | --- | --- | --- |
| `100 m open` | 17 / 83 / 0 | 6.1 | 37.6 / 49.1 | 20.56 / 22.91 | 9.4 / 4.2 | 18 / 17 | Rout:100 |
| `200 m open` | 27 / 73 / 0 | 17.0 | 79.1 / 99.5 | 15.52 / 17.51 | 8.2 / 4.9 | 87 / 69 | Rout:100 |
| `275 m open` | 40 / 60 / 0 | 26.0 | 122.0 / 137.4 | 14.93 / 15.76 | 6.6 / 5.4 | 126 / 99 | Rout:100 |
| `200 m low-wall cover` | 34 / 66 / 0 | 25.7 | 116.1 / 139.3 | 15.24 / 16.42 | 8.6 / 5.6 | 71 / 54 | Rout:100 |
| `275 m low-wall cover` | 43 / 57 / 0 | 44.5 | 201.5 / 223.3 | 14.21 / 15.47 | 7.3 / 6.4 | 112 / 90 | Rout:100 |

Observations: Gewehr 98 wins across every range (`57%–83%`) with consistently higher effective RPM and fewer casualties/pinned soldier-seconds. At short range (`100 m`, `6.1 s`), its faster `3.0 s` bolt cycle vs. the Lebel's `3.5 s` dominates before any reload occurs (`83%`). At `26–44 s` (`200–275 m`), the Lebel's 8-round tube narrows the margin (`40%–43%`) while Gewehr 98 soldiers pause for their first 5-round clip reload, though Gewehr 98 still leads in sustained fire rate (`15.47` vs `14.21` RPM at `275 m low-wall cover`) once the Lebel empties its tube into single-cartridge reloading.

### Sprint E Phase 21 & Phase 22 — Baseline, beaten-zone fire, and 1914 squad formations (Complete — 3 December 2026)

- [x] **Phase 21a (Checkpoints 3 & 4 approved 3 December 2026):** Replaced generic `infantry` / `rifle` with the Lebel-style baseline (8-round per-round tube, 3.5 s cycle, bayonet, no default grenades; grenades preserved via custom scenario loadouts), refreshed `crates/sim-bench/fingerprints.json`, and fixed survivorship bias in `protected_route_reduces_exposed_advancing_ticks_across_seeds`.
- [x] **Phase 21b (ADR 0019):** Added `crates/sim-core/src/aim/{mod.rs, safety.rs, tests.rs}` for beaten-zone fire (`AimTarget::BeatenZone`), zero-leak `fire_at_suspected`, strong known-friendly zone/corridor/overhead reticence with fog-of-war blue-on-blue, and the `FireCompliance` seam; Phase 21a fingerprints remained bit-identical.
- [x] **Phase 22 (ADR 0018):** Added `crates/sim-core/src/formations/{mod.rs, slots.rs, volley.rs, tests.rs}` (`Loose`, single-rank `Line` resolving Open Question 2, `SkirmishLine`, `Column` with `1.10×` road bonus), leader pacing & follower catch-up, `formation_over_cover`, synchronized `Volley` fire (for direct and beaten-zone fire), `Initiative::Low` stalls & 4 s leader succession hesitation, deployment/wheeling inertia (`reorg_until_tick`), `GroupSnapshot` viewer-filtered cues, and 5 curated `Catalog.doctrine_presets` wired into Skirmish (`SquadDoctrineFields.svelte`).

#### Controlled Platoon Rifle Study (Post-Volley): Lebel Mle 1886 vs. Gewehr 98 (`sim-bench rifle-study --seeds 100 --volley`)

Identical 24 v 24 setup (500 battles in `54.1 s` on 16 threads) with `FireDiscipline::Volley` enabled on both platoons:

| Profile | Lebel / G98 / Draw (`AtWill` → `Volley`) | Mean length (s) | Shots Lebel / G98 | RPM / eff Lebel / G98 | Casualties Lebel / G98 | Pinned-s Lebel / G98 | Reasons |
| --- | --- | ---: | --- | --- | --- | --- | --- |
| `100 m open` | 17/83 → **9 / 91 / 0** | 8.2 | 34.5 / 51.8 | 14.56 / 18.41 | 11.2 / 4.6 | 13 / 10 | Rout:100 |
| `200 m open` | 27/73 → **26 / 74 / 0** | 18.1 | 72.8 / 95.5 | 13.02 / 14.93 | 8.4 / 4.6 | 74 / 54 | Rout:100 |
| `275 m open` | 40/60 → **54 / 46 / 0** | 29.9 | 131.3 / 134.0 | 13.12 / 13.32 | 6.3 / 6.6 | 108 / 89 | Rout:100 |
| `200 m low-wall cover` | 34/66 → **34 / 66 / 0** | 28.7 | 110.7 / 133.5 | 13.18 / 14.11 | 8.7 / 6.0 | 56 / 40 | Rout:100 |
| `275 m low-wall cover` | 43/57 → **39 / 61 / 0** | 52.7 | 205.2 / 222.9 | 12.36 / 13.15 | 7.7 / 6.9 | 96 / 83 | Rout:100 |

Observations: Synchronized `Volley` fire lowers sustained RPM across every range (`20.56 → 14.56` Lebel / `22.91 → 18.41` G98 at `100 m`) and extends engagements. At `100 m open` (`8.2 s`), Gewehr 98's dominance rises (`83% → 91%`) because its `3.0 s` bolt cycle releases Volley #2 `0.5 s` before the Lebel's `3.5 s` cycle. At `275 m open` (`29.9 s`), however, synchronized volleys cause Gewehr 98 squads to hit their 5-round clip reload together while the Lebel's 8-round tube keeps firing rounds 6–8, flipping the matchup from `40/60` to **`54/46`** for the Lebel. In longer `275 m low-wall cover` fights (`52.7 s`), once the Lebel tube runs dry into `2.0 s`/round reloading, Gewehr 98's stripper clip reclaims the lead (`61/39`).

- [x] **Phase 23 (ADR 0020 & ADR 0021 Part A — Checkpoint 3 approved 4 December 2026):** Added territorial objective zones (`crates/sim-core/src/objectives/{mod.rs, validation.rs, tests.rs}`, `ResultReason::Objective`, fog-filtered `ObjectiveZoneSnapshot` on JSON & compact snapshots, `Results.svelte`) and physical combat noise / voice attenuation (`crates/sim-core/src/morale/noise.rs`, `effective_voice_range` shrinking up to 65% under gunfire across `sharing.rs`, `morale/system/inputs.rs`, `formations/{mod,volley}.rs`, and `aim/{mod,safety}.rs`). All 15 ungrouped `doctrine_suite` reference fingerprints remain bit-identical (`0` drift); on grouped *Bois-le-Comte, 22 August 1914* (`report1914 --seeds 10`), `as authored` shifts from France `7` / Germany `3` (58 s, FR Shaken 243 s) to France `4` / Germany `6` (61 s, FR Shaken 374 s) as gunfire narrows voice aura along the wider 12-man French escouades. Extracted `battle_tests.rs` from `battle.rs` (now 878 lines vs. 1,364 start; E13). Native `bench:rust:check`: all 13 scenarios + 384×256 analysis (`42.3 ms` mean / `68.4 ms` worst) PASS (`1914-fr48-vs-de32`: `3.334 ms` mean / `5.22 ms` worst).
- [x] **Phase 24 (ADR 0021 Part B & schema v6 — Checkpoint 2 approved 4 December 2026):** Added `crates/sim-core/src/orders/{mod.rs, transport.rs, hierarchy.rs, intel.rs, directive.rs, tests.rs}` and `types/orders.rs` (zero-delay commander movement & squad follow, swappable voice/whistle/messenger delivery delay respecting gunfire noise, order injection before `morale::gate`, tick-stamped deterministic `order_log`, delayed Commander POV squad contact & objective reports in `fog.rs` and `objectives/mod.rs`, automatic 2IC handover with 4 s disruption lag), WASM/Worker tick-boundary `issueOrder` + Commander POV lock (`sim-wasm`, `worker.ts`, `client.ts`), `OfficerLayer` map overlay, and `03 Officer Mode` UI (`OfficerMode.svelte`, `OfficerCommandPanel.svelte`, `officer-mode.spec.ts`). Executed the single consolidated `schemaVersion` 5 → 6 bump (`types.ts`, `editor.ts`, `scenario-library.ts` in-memory `v1–v5 → v6` migration without rewriting stored IndexedDB records, `MAP_MAKER.md`), wired Map Maker authoring for doctrine presets, objective zones (`objective` tool & canvas gizmos), and Officer Mode defaults, and verified Rust + IndexedDB/Map Maker round-trips. Vanilla Skirmish has zero cost (`officer_mode: None`), all 15 `fingerprints.json` entries stay bit-identical, and unloaded `bench:rust:check` passes all 13 scenarios + 384×256 analysis (`45.3 ms` mean / `60.8 ms` worst; `1914-fr48-vs-de32`: `3.290 ms` mean / `7.13 ms` worst).
- [x] **Phase 25 (Playback speed & on-map visual storytelling — 4 December 2026):** Added presentation-only tactical playback multipliers (`0.5×`, `1×`, `2×`, `4×`) with wall-clock pump compute clamping (`32 ms`), honest `behindRealTime` reporting, and optional presentation-only **Pause on first contact** in `apps/web/src/worker.ts`, `lib/client.ts`, `SkirmishActionBar.svelte`, `Skirmish.svelte`, and `OfficerMode.svelte` (never touching `Battle::step()`). Added `WasmBattle::groups_json` and `groups` on `CompactSnapshotView`; added procedural unit-role silhouettes (`apps/web/src/lib/renderer/unit-textures.ts`: rifleman, squad leader NCO chevron, commander star & double rim — zero new art assets), `apps/web/src/lib/renderer/tactical-layer.ts` (objective zone boundaries/tints/contested rings/live capture progress rings & bars, subtle squad cohesion links, formation facing chevrons, reorganization rings, synchronized volley cues), and 60 fps `OfficerLayer` tracking + maneuver/order arrow upgrades. Real-browser Playwright suite (`tests/browser/playback-and-overlays.spec.ts`, 3/3 pass) confirms bit-identical outcomes across `0.5×`, `1×`, and `4×`, clean auto-pause & resume on first contact (`@smoke`), and live canvas storytelling overlays with zero boundary violations.
- [x] **Phase 26 (Flagship 1914 scenarios, benchmarks & docs — Complete 4 December 2026; Checkpoint 5 `MVP.md` approved & applied):**
  - Upgraded *Bois-le-Comte, 22 August 1914* (`crates/sim-core/src/definitions/scenarios.rs`) with the `Bois-le-Comte Village Wall` territorial objective zone (`initial_owner: Some(1)`, `hold_seconds: 25`) and authentic August 1914 squad formations/volley fire (`1re`/`2e` French fire base & German Zug in `Line` + `Volley`; `3e`/`4e` French assault in `SkirmishLine`, `Initiative::Low`, `deployment_inertia: 1.0`).
  - Authored *Vaux-sur-Semois, 22 August 1914 (Encounter)* (`crates/sim-core/src/definitions/encounter1914.rs`, `id: "encounter-1914"`, `384 × 256` m, 31 French vs. 31 German): twin `+2.2 m` hill crests screen both road columns in fog of war at tick 0 before they crest into the valley, pay `Column → SkirmishLine` deployment inertia, and contest the neutral `Vaux Bridge & Crossroads` objective (`hold_seconds: 30`). Playable in both Vanilla Doctrine Skirmish and Officer Mode v1.
  - Module hygiene (E13): `battle.rs` **945** lines (down from 1,364), `combat.rs` **758** (down from 806), `item_actions.rs` **472** (down from 507); all new modules concise with header comments and zero boundary violations.

#### Sprint E Final 1914 Scenario Reports (`sim-bench report1914 --seeds 10` + unloaded `--seeds 2 --threads 1`, 4 December 2026)

**Upgraded *Bois-le-Comte, 22 August 1914* (49 FR vs. 33 DE, village-wall objective):**

| Variant | France / Germany wins | Mean length | Casualties FR / DE | DE Pinned-s | Unloaded native step mean / worst (ms) |
| --- | --- | ---: | --- | ---: | --- |
| As authored (`1914 Fire Base Volley + Skirmish Line assault`) | 8 / 2 (Rout) | 80 s | 14.0 / 19.9 | 427 s | 4.88 / 30.59 |
| Loose Skirmish control (no 1914 formations or volley) | 4 / 6 (Rout) | 62 s | 20.4 / 9.5 | 67 s | 6.39 / 33.56 |
| French Close Order assault (`Line` + formation over cover) | 5 / 5 (Rout) | 93 s | 21.0 / 18.1 | 408 s | 3.51 / 28.29 |
| No fire spreading (both sides) | 10 / 0 (Rout) | 73 s | 11.6 / 20.0 | 405 s | 4.55 / 33.15 |
| No fire base (all French advance firing) | 8 / 2 (Rout) | 44 s | 10.0 / 18.3 | 229 s | 4.71 / 26.43 |

**New *Vaux-sur-Semois, 22 August 1914 (Encounter)* (31 FR vs. 31 DE, neutral crossroads bridge objective):**

| Variant | Outcomes (10 seeds) | Mean length | Casualties FR / DE | Chargers FR / DE (melee strikes) | Unloaded native step mean / worst (ms) |
| --- | --- | ---: | --- | --- | --- |
| As authored (`Column → SkirmishLine`, Low initiative) | FR Rout: 7, DE Rout: 3 | 347 s | 17.5 / 19.3 | 0.0 / 0.0 (0.0) | 8.66 / 92.43 |
| Loose Skirmish control (High initiative, no inertia) | FR Objective: 4, FR Rout: 1, DE Rout: 3, Timeout: 2 | 500 s | 4.3 / 5.0 | 18.4 / 3.8 (7.1) | 32.23 / 632.18 |
| French Loose vs. German 1914 Column/Volley | DE Rout: 7, Timeout: 3 | 650 s | 11.0 / 4.2 | 14.6 / 0.5 (0.0) | 15.05 / 497.45 |
| Both sides Synchronized Volley | FR Rout: 5, DE Rout: 4, Timeout: 1 | 754 s | 18.6 / 19.1 | 0.0 / 0.0 (0.0) | 10.12 / 101.78 |

Contrasts: On *Bois-le-Comte*, enabling 1914 Volley fire base + Skirmish Line flips the engagement from `4/6` (Loose) to `8/2` France and increases German pinned time `6.4×` (`67 → 427 s`), while forcing Close Order (`Line` + formation over cover) in the open costs France 7 extra casualties (`14.0 → 21.0`) and drops French wins to `5/5`. On *Vaux-sur-Semois*, Loose High-initiative troops rush the bridge to win `4` of `10` seeds by territorial `Objective` (with bayonet charges & melee), whereas pitting Loose French chargers against German 1914 Volley fire pins the French (`477` Pinned-s) for a `7–0` German victory (`3` timeouts). (Note: the Loose Skirmish bridge bottleneck spikes individual A* searches around the narrow parapets — noted as a Sprint F pathfinding profiling target; `as authored` stays at `8.66 ms` mean natively.)

**Sprint E Final Unloaded Native Benchmark (`npm run bench:rust:check`, 4 December 2026):** All 13 scenarios and 384×256 Map Maker analysis (`54.4 ms` mean / `99.0 ms` worst, `<= 100 ms` gate) **PASS** (`training-fastest`: `0.217 / 1.54 ms`, `training-protected`: `0.370 / 4.32 ms`, `woodland-protected`: `0.314 / 17.24 ms`, `1914-fr48-vs-de32`: **`3.508 ms` mean / `7.42 ms` p99 / `8.29 ms` worst**, `0` steps > 50 ms, `ACCEPTED EXCEPTION <= 40 ms`). All 15 `crates/sim-bench/fingerprints.json` entries remain bit-identical to the approved Phase 21a baseline.

**Sprint E Final Real Desktop Chromium WASM (`npm run verify`, 69/69 Playwright tests pass, 4 December 2026):**
- Upgraded *Bois-le-Comte, 22 August 1914* (seed 22, 82 units, compact snapshots, 1914 formations/volley, objective zone, storytelling overlays): `272` ticks (`13.6 s` sim, **`19.9` ticks/s**), step mean **`9.61 ms`**, p95 **`16.90 ms`**, p99 **`19.15 ms`**, worst batch **`26.80 ms`** (`< 250 ms` ADR 0001 ceiling; down from `17.51 / 38.40 / 64.00 ms` in Phase 20), **`0`** behind-real-time events, frame p95 **`50.0 ms`**, max **`100.0 ms`**.
- 16-unit `128 × 80` presets (`@stress`): `training` `0.90 / 8.10 ms`, `ridge` `1.18 / 12.90 ms`, `woodland` `1.03 / 5.50 ms` (`protected`: `1.14 / 11.50 ms`, `1.50 / 10.70 ms`, `2.02 / 23.00 ms`).

---

## Upcoming Sprints (Active — 4 December 2026)

Full multi-sprint direction lives in [docs/sprints/ROADMAP.md](docs/sprints/ROADMAP.md) (three modes on one deterministic engine — Vanilla Doctrine, Officer Mode, and later Soldier Mode — progressing chronologically from August 1914 toward modern warfare).

- **Sprint E — *1914 Command & Cohesion* ([docs/sprints/SPRINT_E.md](docs/sprints/SPRINT_E.md), Phases 20–26, complete — 4 December 2026):** All seven phases implemented, verified, and merged (`6c74d55`).
- **Sprint F — *1914 Firepower, Flesh & Contingencies* ([docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md), Phases 27–33, in progress — Phase 27 ready for approval):**
  - [x] Refined [docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md) into Phases 27–33 and authored Proposed [ADR 0022](docs/decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md), [ADR 0023](docs/decisions/0023-two-layer-wound-and-combat-fitness-model.md), and [ADR 0024](docs/decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md) (registered in [docs/decisions/README.md](docs/decisions/README.md)).
  - [ ] Pending owner approval of ADRs 0022–0024, Phases 27–33, and the consolidated schema v7 field set before Phase 28 begins.

---

## Phase order and dependencies

```mermaid
flowchart LR
  P0A["0A Tooling & CI"] --> P0B["0B Generated types"]
  P0A --> P0C["0C Benchmarks & oracles"]
  P0A --> P0D["0D Agent docs & ADRs"]
  P0C --> P1["1 Terrain, nav & hot paths"]
  P0C --> P2["2 Decision & doctrine arch"]
  P1 --> P2
  P0B --> P3["3 Factions, units & loadouts"]
  P2 --> P3
  P3 --> P4["4 Fire on move & time limit"]
  P3 --> P5["5 Code health"]
  P3 --> P6["6 Many units"]
  P0A --> P7["7 Frontend & Svelte 5"]
  P3 --> P7
```

Notes for parallel work:
- Phase 0B (`types.rs` split + TS type generation), 0C (`sim-bench` + oracles), and 0D (ADRs + `AGENTS.md`) can proceed in parallel once 0A is in place.
- Formatting and Svelte 5 migration of untouched components (Phase 7) can start right after 0A; faction/loadout UI wiring waits for Phase 3.
- A numeric-only Skirmish time-limit input can ship early if wanted, while nullable `time_limit` ships with schema v3 in Phase 3/4.

## Verification for every phase

- Run `npm run verify:fast` on every change; run `npm run verify` before merging.
- Compare `npm run bench:rust` against the recorded baseline whenever touching simulation, navigation, inventory, or perception code.
- Run the headless doctrine report tool and check outcome fingerprints; any change to a fingerprint must be explained and approved.
- Keep [ARCHITECTURE.md](ARCHITECTURE.md), [MVP.md](MVP.md), [TERRAIN.md](TERRAIN.md), and [INVENTORY.md](INVENTORY.md) aligned with behavioural or contract changes, without copying implementation internals into them.

## Decisions

| # | Decision | Outcome | Phase |
| --- | --- | --- | --- |
| 1 | Performance targets | Browser mean ≤ 5 ms, p99 ≤ 20 ms, worst ≤ 40 ms, never > 250 ms; native proxy half of that | 0C |
| 2 | Custom definitions in scenarios | Base materials game-wide; scenarios define custom loadouts from them | 3 |
| 3 | `fire_while_moving` default | Off | 4 |
| 4 | Time limit | Default 10 minutes (600 s); "No time limit" option; End battle action (`stopped` draw) | 4 |
| 5 | Svelte style | Full migration to Svelte 5 runes | 7 |
| 6 | CI | Add GitHub Actions `verify.yml` alongside existing `privacy.yml` | 0A |
| 7 | New dev dependencies | Approved: `ts-rs` or `specta`, Prettier + ESLint + `prettier-plugin-svelte`, `cargo-deny` | 0A, 0B |
| 8 | Human approval checkpoints | Approved: new deps, schema version bump, doctrine meaning / fingerprint change, loosened/deleted tests, scope docs, new assets | 0D |
| 9 | Storage layout (`Vec<Unit>` vs ECS) | Keep componentized `Vec<Unit>` + packed 32-byte `SpatialEntry` CSR grid; no ECS crate ([ADR 0008](docs/decisions/0008-scaling-spatial-grid-and-storage-layout.md)) | 6 |

Still open: which machine serves as the reference "mid-range laptop" for browser measurements, and mobile targets.
