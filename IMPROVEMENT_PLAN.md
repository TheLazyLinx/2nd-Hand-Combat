# Improvement Plan

Status: no phase open (updated 11 December 2026). Phases 0–12, Sprint D Phases 13–19, the 1 December review remediation, Sprint E Phases 20–26, Sprint F Phases 27–33, Sprint G Phases 34–43 (health, balance & fire discipline, driven by the [6 December 2026 code health review](docs/reviews/2026-12-06-code-health-review.md)), and the [Post-Sprint-G Review Remediation](#post-sprint-g-review-remediation-complete--11-december-2026) of the [9 December 2026 code review](docs/reviews/2026-12-09-code-review.md) (PRs #29–#37, closed 11 December 2026) are complete and merged. 1914 sprite-sheet rendering remains deferred to a separate art sprint. Forward planning lives in [docs/sprints/ROADMAP.md](docs/sprints/ROADMAP.md) and [docs/sprints/SPRINT_G.md](docs/sprints/SPRINT_G.md); earlier plans are in [SPRINT_E.md](docs/sprints/SPRINT_E.md) and [SPRINT_F.md](docs/sprints/SPRINT_F.md). Approved decisions are recorded in [docs/decisions/](docs/decisions/README.md) and summarized in [Decisions](#decisions) at the end.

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

- [x] Remediated all 14 validated findings (`H1`–`H4`, `M1`–`M7`, `L1`–`L3`) from `CODE_ARCHITECTURE_REVIEW_2026-12-01.md` and open items #1 & #4 in `Issue and Bug list.md` (archived as [docs/reviews/2026-12-01-issue-and-bug-list.md](docs/reviews/2026-12-01-issue-and-bug-list.md)) (with owner approval on 1 December 2026 for the updated `fingerprints.json` baselines, sibling-group inventory visibility, and melee over low 0.9 m walls).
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
- **Sprint F — *1914 Firepower, Flesh & Contingencies* ([docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md), Phases 27–33, complete and merged — 6 December 2026):**
  - [x] Phase 27: refined [docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md) into Phases 27–33; [ADR 0022](docs/decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md), [ADR 0023](docs/decisions/0023-two-layer-wound-and-combat-fitness-model.md), and [ADR 0024](docs/decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md) **Accepted** by the owner on 4 December 2026 together with the phase plan and schema v7 field set.
  - [x] Phase 28: two-layer wound & combat fitness model (`wounds/`); Checkpoint 3 approved and `fingerprints.json` refreshed.
  - [x] Phase 29: crew-served MG 08 and St-Étienne Mle 1907 on physical mounts (`mounts/`), `WeaponProficiency::HeavyMg`, fog-filtered mounts, procedural rendering, and the `mg-study` benchmark (results below).
  - [x] Phase 30: Officer Mode v2 simulation core, native tests, the disobedience/contingency event log, the step-queue builder and Plan B/C editor (`OfficerPlanBuilder.svelte`, `lib/order-plan.ts`), on-map route chains and the real-browser E2E done; amended 5 December 2026 (owner decisions) so group movement orders carry the squad's MG (ADR 0022 §7) and disobedience is logical and cover/stress-aware, with one seeded obey/disobey roll per order for `Pinned` soldiers (ADR 0024 §4). `report1914 --seeds 2` outcomes and `fingerprints.json` unchanged by the amendments.
  - [x] Phase 31: Checkpoint 2 approved 5 December 2026; single `schemaVersion` 6 → 7 bump with in-memory v1–v6 → v7 migration (v6 changes only its version), Map Maker authoring of heavy MGs (`emplaced` tool), soldier MG training/condition/illness/officer experience, and group standing plans with numbered route stops, plus a per-battle commander experience choice in the Officer Mode briefing. Tests: Rust `types/schema_tests.rs`; browser `tests/browser/schema-v7.spec.ts`.
  - [x] Phase 32 (5–6 December 2026): the two new built-in scenarios, the extended `report1914`, and the bridge congestion fix are done (`10.3 ms` on seed 1, owner-accepted; `9.18 ms` over seeds 1–3), and emplaced MGs now answer whoever fires on their crew first (owner request). A third fire discipline, `holdFire`, keeps squads and guns silent until fired upon or an enemy closes within 25 m (owner request; within the unreleased schema v7). Fire postures and kneeling, movement under fire (`fireWhileRushing`), the Gewehr 98 single-cartridge top-up and 2.7 s bolt, and the sustained volley cadence followed (owner requests, ADR 0025, ADR 0016 and ADR 0018 amendments; tables below). The 3:1 tests are recorded; *Château-Bois* still favours the defender, and further balance passes are deferred by the owner. Also split the oversized Svelte screens into rune controllers (`components/live-battle.svelte.ts`, `skirmish/skirmish-setup.svelte.ts`, `officer/officer-orders.svelte.ts`, `maker/maker-{session,library}.svelte.ts`, `maker/maker-{gestures,edits}.ts`) with no behaviour change beyond the fixes listed in the handoff.
  - [x] Phase 33 (6 December 2026): full verification, unloaded benchmarks, `report1914` (10 seeds, all four scenarios), `mg-study`, real Chromium WASM `@stress` checks, the order-route fix below, F7 file caps, and the documentation sweep. Checkpoint 5 approved 6 December 2026; `MVP.md` and `SCOPE.md` now describe Sprint F.
- **Sprint G — *Health, Balance & Fire Discipline* ([docs/sprints/SPRINT_G.md](docs/sprints/SPRINT_G.md), Phases 34–43; complete and merged (`f002c5e`), 7 December 2026; BAL-1 left for a manual balance pass):** remediation of the [6 December 2026 code health review](docs/reviews/2026-12-06-code-health-review.md), the *La Ferté* flank fix, the squad-arrival plan condition, [ADR 0026](docs/decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md) (Accepted), one schema v8 bump, and calibration to the owner targets (3:1 wins 25–33%; rifle duel 55–60% at 100 m, 50–55% beyond). Plan approved 6 December 2026 (Checkpoint G0). Checklists live in the sprint file.

**Phase 32 bridge congestion (*Vaux-sur-Semois*, Loose Skirmish control, seed 1, `report1914 --variant "Loose Skirmish" --seeds 1 --threads 1`, release, unloaded, 5 December 2026):**

| | Step mean | Worst | Perception | Decisions | Movement | Item actions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 30.06 ms | 660.61 ms | 3.31 | 12.79 | 0.53 | 13.40 |
| After ray-batch exit | 12.57 ms | 451.80 ms | 3.23 | 8.06 | 0.53 | 0.73 |
| After `exposed_t` | 10.39 ms | 338.31 ms | 3.15 | 6.00 | 0.52 | 0.71 |

The spike was not A*: a shooter whose targets showed only above a crest re-walked about 690 full-length body rays per step, and investigation searches tested `exposure_t` on about 3,800 cells per step. `eval_rays_chunked_t` now stops once the eye ray or every body ray is blocked when the caller only needs both open (`RayExit::FirstOrRestBlocked`, used by `shot_aim_height_t` and `exposure_t`, which then skip the spotting-cost walk), and `aim::select_direct_target` no longer runs `detectable_t` before `shot_aim_height_t`, which applies the same check. Both are exact: `fingerprints.json`, the geometry oracles, and every `report1914 --seeds 3` outcome, casualty and morale-time figure for *Bois-le-Comte* and *Vaux-sur-Semois* are unchanged. The investigation, engagement, and reposition decisions then asked `exposure_t(..) > 0.0`, which walks four rays; they now call `map::exposed_t`, which walks two. Blockers are height fields, so a ray to a higher end point is clear wherever a lower one is: some body ray is open exactly when the highest one is, and the two-ray test is exact. A new oracle checks `exposed_t` against `exposure_t > 0` for 600 unit pairs on each 1914 map, and the *Bois-le-Comte* / *Vaux-sur-Semois* `report1914 --seeds 3` output is again identical. Over seeds 1–3 the mean is `9.18 ms` (worst `339.77 ms`); seed 1 stays about `0.3 ms` over target, which the owner accepted since no exact fix remains and no other phase got slower.

**Phase 32 new scenarios (`report1914 --seeds 3`, release, 5 December 2026, with the heavy-MG self-defence priority; casualties are means; 3:1 rows copy French escouades and their standing plans until France fields three soldiers per defender):**

| Scenario / variant | Forces FR v DE | Outcomes | Mean len (s) | FR / DE casualties | Heavy MG rounds | Contingencies |
| --- | --- | --- | ---: | ---: | --- | --- |
| La Ferté: as authored | 44 v 19 | FR Rout 3 | 84 | 17.0 / 17.0 | MG 08 505, St-Étienne 5 | — |
| La Ferté: no MG 08 | 44 v 19 | FR Elimination 2, FR Rout 1 | 68 | 5.3 / 18.7 | St-Étienne 13 | — |
| La Ferté: no St-Étienne | 44 v 19 | FR Rout 2, DE Objective 1 | 657 | 21.7 / 14.7 | MG 08 485 | — |
| La Ferté: French Close Order (Line + Volley) | 44 v 19 | FR Elimination 1, DE Objective 1, DE Rout 1 | 695 | 29.7 / 11.3 | MG 08 557, St-Étienne 5 | — |
| La Ferté: 1re escouade flanks through the sunken lane | 44 v 19 | DE Objective 3 | 1800 | 13.0 / 1.7 | MG 08 224, St-Étienne 5 | — |
| La Ferté: French 3:1 (as authored) | 64 v 19 | FR Elimination 2, FR Rout 1 | 71 | 14.0 / 18.7 | MG 08 254, St-Étienne 5 | — |
| La Ferté: French 3:1, all reinforcements on the lane flank | 64 v 19 | DE Objective 3 | 1800 | 19.3 / 2.3 (14.7 French fled) | MG 08 380, St-Étienne 5 | — |
| Château-Bois: as authored | 31 v 22 | DE Rout 2, DE Objective 1 | 724 | 23.0 / 7.0 | MG 08 320 | Plan C 2.0 |
| Château-Bois: Plan A only | 31 v 22 | DE Rout 3 | 183 | 24.0 / 5.7 | MG 08 306 | — |
| Château-Bois: no standing plans | 31 v 22 | DE Objective 3 | 1800 | 7.0 / 2.3 | MG 08 98 | — |
| Château-Bois: no MG 08 | 31 v 22 | DE Objective 2, DE Rout 1 | 1264 | 25.0 / 7.0 | — | Plan C 2.0 |
| Château-Bois: French 3:1 | 71 v 22 | DE Rout 2, DE Objective 1 | 734 | 43.0 / 8.7 (6.7 French fled) | MG 08 655 | Plan C 5.0 |

Self-defence priority, before → after: *Château-Bois* is unchanged in every figure. On *La Ferté* the authored battle stays a French win (79 → 84 s; MG 08 rounds 387 → 505) and the Close Order assault turns from a German hold (DE Objective 2, DE Rout 1; 1243 s; 33.3 French casualties) into a split (FR Elimination 1, DE Objective 1, DE Rout 1; 695 s; 29.7). Other contrasts: on *La Ferté* the two MG 08 decide the Close Order assault while the Skirmish Line wins; at 3:1 the frontal assault wins faster, but sending the reinforcements down the sunken lane still fails, with half the flanking force fleeing. On *Château-Bois*, Plan C keeps the section in being (724 s vs. a 183 s rout with Plan A alone), and without standing plans the French never press the attack.

The St-Étienne fires one 5-round burst in every variant. Its standing beaten zone opens on the first tick, before the French infantry have left the wood, which reveals it; both MG 08 burst on it on the next tick from about 200 m and pin its crew within a second. A siting sweep (crest copse, north and south crest ends, north flank, each with beaten zones on the rifle Zug or an MG 08; and a masked reverse-slope start moving up after 45–60 s) never got beyond that one burst: every forward site lies in at least one MG 08 arc, and the battle is decided around 100 s, before a gun moved up later can fire. The authored siting is kept, since its opening burst is what the French win depends on (without the St-Étienne the result splits). A `holdFire` plan (hold 30–75 s, then fire at will on the beaten zone) changes nothing: the crew in red trousers (conspicuity 1.25, so spotted out to about 375 m of open-ground equivalent) is seen through the 6 m copse at about 150 m, German riflemen fire on it by tick 3, and that releases the hold. Hiding it would take about 70 m of woodland, which would also stop its own fire.

*Château-Bois* fails the 3:1 test. A seed-1 timeline shows why. The support escouades advance to the open crest of the central fold, in the MG 08's arc about 110 m from the gun, and break within seconds. The assault escouades reach the hedgerows one wave at a time; each loses about half before Plan C pulls it back. The broken squads then rout the faction, while the Germans in the château, farm, and park wood lose about 9 men. Plan-only tweaks did not fix it (3 seeds each): a fire base on the fold north of the MG's arc (3:1: FR Rout 1, DE Objective 1, DE Rout 1), a 45 s hold at the hedgerow (same split), or both (DE Objective 3). The French lose about four men per German in every variant, so further tuning needs a decision on garrison size, cover, MG siting, or morale (see Phase 32 in [docs/sprints/SPRINT_F.md](docs/sprints/SPRINT_F.md)).

*Château-Bois* fire-and-manoeuvre test (owner request; `report1914 --scenario chateau-bois --seeds 10`; plans in `crates/sim-bench/src/report1914_fire_manoeuvre.rs`). The support escouade is the base of fire and the two others assault, all in Skirmish Line firing at will. The assault escouades bound over the fold to an assault line about 50 m from the walls while the base fires on the MG 08 for 60 s. They then suppress their objectives for 60 s while the base bounds up to the same line, and charge while it fires on the gun again. Plans have no "when the other squad arrives" completion, so the swap is timed.

| Variant (10 seeds) | Forces | Outcomes | Mean s | Casualties FR / DE | Charged |
| --- | --- | --- | --- | --- | --- |
| As authored | 31 v 22 | DE Objective 6, DE Rout 4 | 1154 | 22.5 / 7.7 | 0 |
| Fire and manoeuvre | 31 v 22 | DE Objective 3, DE Rout 7 | 661 | 20.4 / 6.5 | 0 |
| French 3:1 | 71 v 22 | DE Objective 6, DE Rout 4 | 1161 | 43.2 / 9.6 | 0 |
| French 3:1, fire and manoeuvre | 71 v 22 | DE Objective 6, DE Rout 4 | 1187 | 43.7 / 9.6 | 0 |

It makes no difference, because the swap never happens. The seed-1 timeline: all three escouades reach the hedgerows unseen in the fold's dead ground (0–130 s). The base of fire tops the crest about 110 m from the estate at 140 s, still standing, loses 5 of 10 within 10 s and routs having fired no shot. The assault escouades crest at 160–170 s, fire 6 shots each, lose 3–4 men and rout; the faction routs at 175 s. No French soldier reached a charge in any variant. Soldiers go prone only when pinned (`morale/system/latch.rs`), so a squad ordered to a firing position stands on the skyline, and the stationary defenders behind walls fire first. Neither more men nor fire and manoeuvre changes that; a deliberate prone or kneeling firing position (a simulation change) or a covered fire position on the map (a scenario change) would.

**Fire postures (owner request; [ADR 0025](docs/decisions/0025-fire-postures-and-kneeling.md), accepted; outcome fingerprints refreshed for all 13 standard scenarios with approval).** A soldier who is stopped to fight takes the lowest posture that still sees his primary known threat. That is prone, then kneeling (new; muzzle 1.0 m, so it clears a 0.9 m wall), then standing. He stands to move or within 25 m. Repositioning scores cells in that posture, and doctrine `firePosture` can force one. `report1914 --seeds 3`, before → after:

| Scenario / variant | Before | After |
| --- | --- | --- |
| Bois-le-Comte, as authored | DE Rout 3; FR 25.7 / DE 13.3 | FR Rout 1, DE Rout 2; 24.7 / 15.7 |
| Vaux-sur-Semois, as authored | FR Rout 1, draw 2; 5.3 / 6.7 | draw 3; 7.0 / 6.0 |
| La Ferté, as authored | FR Rout 3, 84 s; 17.0 / 17.0 | DE Rout 3, 240 s; 36.0 / 3.0 |
| La Ferté, Close Order | FR Elim 1, DE Obj 1, DE Rout 1; 29.7 / 11.3 | DE Obj 2, DE Rout 1; 35.3 / 3.7 |
| La Ferté, French 3:1 | FR Elim 2, FR Rout 1, 71 s; 14.0 / 18.7 | DE Obj 2, DE Rout 1; 41.3 / 6.7 |
| Château-Bois, as authored | DE Obj 1, DE Rout 2; 23.0 / 7.0 | DE Obj 1, DE Rout 2; 22.0 / 5.0 |
| Château-Bois, French 3:1 | DE Obj 1, DE Rout 2; 43.0 / 8.7 | DE Obj 2, DE Rout 1; 40.0 / 9.0 |
| Château-Bois, fire and manoeuvre | DE Obj 2, DE Rout 1; 19.0 / 8.3 | DE Obj 2, DE Rout 1; 21.7 / 6.0 |

Casualties are France / Germany means. Defenders gain most. On *La Ferté* the Germans kneel or lie on the ridge, so a Frenchman 180–230 m down the slope often has to stand to see them, and the advancing French columns are cut up in the open before they stop. On *Château-Bois* the seed-1 timeline is unchanged: the base of fire is hit while still walking up the last metres to the crest, before it stops and can take a posture. Attackers would need to approach a firing position crouched or crawling, or by short rushes, once in the enemy's view. That is a separate movement change.

**Movement under fire (owner request; [ADR 0025 §6](docs/decisions/0025-fire-postures-and-kneeling.md); approved, fingerprints refreshed).** In the enemy's view a moving soldier goes crouched, and under fire he advances by alternating rushes. He crawls the last metres into a seen firing position. `report1914 --seeds 3`, after posture → with movement under fire. **A**: the man down between rushes fires only under `fireWhileMoving: on`, which every 1914 scenario turns off. **B**: he fires from the halt regardless. The owner chose B as a doctrine field, `fireWhileRushing` (on by default), so `fireWhileMoving` keeps its meaning.

| Variant | Before (posture only) | A (doctrine unchanged) | B (fire while down) |
| --- | --- | --- | --- |
| Bois-le-Comte, as authored | FR 1, DE 2; 24.7 / 15.7 | FR 2, DE 1; 21.0 / 21.7 | FR 1, DE 2; 27.0 / 19.0 |
| Bois-le-Comte, Loose Skirmish | DE 3; 25.7 / 12.7 | FR 2, DE 1; 20.7 / 20.0 | FR 3; 21.3 / 27.3 |
| Vaux-sur-Semois, as authored | draw 3 (timeout); 7.0 / 6.0 | FR 3, 261 s; 10.3 / 21.3 | FR 3, 135 s; 10.7 / 20.3 |
| La Ferté, as authored | DE 3; 36.0 / 3.0 | DE 3; 36.7 / 3.3 | DE 3; 34.0 / 3.0 |
| La Ferté, French 3:1 | DE 3; 41.3 / 6.7 | DE 3; 47.7 / 7.7 | FR 1, DE 2; 39.0 / 9.0 |
| Château-Bois, as authored | DE 3; 22.0 / 5.0 | DE 3 (Objective); 21.3 / 9.0 | DE 3 (Objective); 21.7 / 8.0 |
| Château-Bois, French 3:1 | DE 3; 40.0 / 9.0 | DE 3; 41.3 / 11.3 | DE 3; 42.3 / 9.0 |
| Château-Bois, fire and manoeuvre | DE 3; 21.7 / 6.0 | DE 3; 20.7 / 7.0 | DE 3; 20.7 / 9.0 |
| Château-Bois, 3:1 fire and manoeuvre | DE 3; 43.7 / 10.3 | DE 3; 41.3 / 9.0 | FR 1, DE 2; 38.3 / 10.0 |

Wins by side across 3 seeds; casualties are France / Germany means. Attackers now inflict more losses nearly everywhere, and fewer French flee. Encounters close later but resolve instead of timing out. Only B gives the attackers wins against the prepared positions (*La Ferté* and *Château-Bois* at 3:1). On *Château-Bois* the support escouade now crouches over the crest instead of walking. The native benchmark is unchanged: `1914-fr48-vs-de32` mean step went from 4.06 to 3.62 ms.

Final build (B as doctrine `fireWhileRushing`, plus the Gewehr 98 single-cartridge top-up, ADR 0016 amendment), `report1914 --seeds 3`: Bois-le-Comte as authored FR 1, DE 2 (23.3 / 18.7); Vaux as authored FR 2, DE 1 (11.7 / 15.0); La Ferté as authored DE 3 (36.0 / 6.3); La Ferté 3:1 FR 1, DE 2 (43.0 / 8.7); Château-Bois as authored DE 3 (22.0 / 7.3); Château-Bois 3:1 fire and manoeuvre FR 1, DE 2 (39.0 / 10.7). Outcome fingerprints refreshed for 13 of the 15 standard doctrine scenarios with approval. The `fire_on_move` pair now sets `fireWhileRushing: off` so it still isolates `fireWhileMoving`.

**Vaux-sur-Semois balance (owner asked for a very slight German edge from the better rifle; not yet met).** 60 seeds, wins France / Germany / draws:

| Configuration | Result |
| --- | --- |
| As authored | 34 / 21 / 5 |
| Soldier specs swapped between sides (exact 180° swap) | 27 / 29 / 4 |
| Both sides feldgrau, France Lebel, Germany Gewehr 98 | 33 / 21 / 6 |
| Same, everyone firing at will (no volley squads) | 26 / 26 / 8 |
| Same, rifles swapped, at will | 25 / 33 / 2 |

With 60 seeds a win difference has noise of about ±8, so only large gaps mean much. France wins as authored. The gap closes when nobody fires volleys, which matches the rifle study: Gewehr 98 squads in synchronized volley reload their clips together, while the Lebel's 8-round tube keeps firing. In open-field duels (`rifle-study`, 20 seeds) the Gewehr 98 still wins 12–17 of 20 at every range. The uniform barely matters here. Mirroring the map north–south (`toll-house` and garden-wall flanks swapped) swung the result from 33 / 21 to 15 / 39, so the outcome is very sensitive to which flank each column's buildings are on. The Gewehr 98 top-up fix moved the as-authored result only from 33 / 23 to 34 / 21.

**Volley cadence and a faster Mauser bolt (owner request, 6 December 2026; ADR 0018 §4 and ADR 0016 amendments).** Volleys now keep the squad's sustained cycle: bolt cycle plus reload time per round, so Lebel 5.5 s and Gewehr 98 3.6 s. A deep magazine no longer buys a fast run of opening volleys, and men reload between volleys. The Gewehr 98 bolt cycle is 2.7 s (was 3.0 s). Standard doctrine fingerprints are unchanged, because those scenarios have no volley squads or Gewehr 98s. `rifle-study --seeds 20 --volley`: the Lebel now wins 2–4 of 20 at each range and cover (before: 5–9). At will it is mixed (3–10 of 20), and the faster bolt mostly shows at 100 m.

Vaux as authored, 60 seeds: 32 / 23 / 5 with the volley cadence alone, and 33 / 20 / 7 with the 2.7 s bolt as well. Neither rate of fire nor volley timing decides this scenario. Germany still takes more casualties (14.4 vs 11.4). In the 1914 report (3 seeds), slower Lebel volleys weaken the French fire bases. The French 3:1 wins on *La Ferté* and *Château-Bois* (fire and manoeuvre) are gone, and *Bois-le-Comte* as authored is FR 2, DE 1.

**Sprint F `sim-bench mg-study` (20 seeds per profile, release, 16 threads, 5 December 2026):**

| Profile | MG Win% | Mean len (s) | Rounds | Eff RPM | Peak Heat | Overheat (s) | Jammed (s) | Atk Cas | Atk Pinned-s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MG 08 (2-man trained, sustained) | 100.0% | 12.9 | 111.9 | 521.9 | 9.5 | 0.0 | 0.2 | 2.1 | 41 |
| St-Étienne 1907 (2-man trained, sustained) | 75.0% | 27.9 | 73.9 | 159.0 | 98.4 | 14.1 | 2.3 | 1.8 | 72 |
| MG 08 (1-man trained vs 16 attackers) | 95.0% | 6.0 | 48.6 | 488.4 | 5.2 | 0.0 | 0.0 | 6.0 | 28 |
| St-Étienne 1907 (1-man trained vs 16 attackers) | 95.0% | 11.7 | 44.5 | 228.9 | 71.8 | 0.9 | 0.6 | 6.2 | 50 |
| MG 08 (2-man trained vs 16 attackers) | 100.0% | 5.5 | 46.8 | 513.3 | 5.2 | 0.0 | 0.2 | 6.3 | 24 |
| MG 08 (2-man UNTRAINED vs 16 attackers) | 85.0% | 25.7 | 66.3 | 155.0 | 2.5 | 0.0 | 5.8 | 5.5 | 81 |

Contrasts: under sustained fire the water-cooled MG 08 never overheats (peak heat `9.5`) and keeps `~520` effective RPM, while the air-cooled St-Étienne overheats for `14.1 s`, jams more than `10×` longer, and wins `75%` instead of `100%`. An untrained MG 08 crew cannot clear jams quickly (`5.8 s` jammed vs `0.2 s`), drops to `155` effective RPM, and takes `~4.7×` as long to stop the same assault.

After the Phase 32 self-defence priority (same command, 5 December 2026) the two sustained-fire profiles are unchanged. In the four assault profiles the guns answer the riflemen firing on them first: they win more often, and the fights last longer with more rounds fired.

| Profile (vs 16 attackers) | MG Win% | Mean len (s) | Rounds | Eff RPM | Overheat (s) | Jammed (s) | Atk Cas |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MG 08 (1-man trained) | 95.0 → 100.0% | 6.0 → 8.6 | 48.6 → 75.6 | 488.4 → 526.7 | 0.0 → 0.0 | 0.0 → 0.0 | 6.0 → 6.5 |
| St-Étienne 1907 (1-man trained) | 95.0 → 100.0% | 11.7 → 22.2 | 44.5 → 65.0 | 228.9 → 175.9 | 0.9 → 4.2 | 0.6 → 3.0 | 6.2 → 6.3 |
| MG 08 (2-man trained) | 100.0 → 100.0% | 5.5 → 9.8 | 46.8 → 84.9 | 513.3 → 518.1 | 0.0 → 0.0 | 0.2 → 0.2 | 6.3 → 6.5 |
| MG 08 (2-man UNTRAINED) | 85.0 → 95.0% | 25.7 → 30.0 | 66.3 → 120.9 | 155.0 → 242.0 | 0.0 → 0.0 | 5.8 → 0.0 | 5.5 → 6.5 |


### Sprint F Phase 33 — Full verification, benchmarks & documentation (6 December 2026)

- `npm run verify` (full) passed in `1038.7 s`: format and clippy, 361 Rust tests, `cargo deny`, the benchmark sweep, types sync, web lint, boundaries, privacy, build, type check, and **75/75** Playwright tests including every `@stress` check.
- **Unloaded native `npm run bench:rust:check`:** all 12 budgeted scenarios **PASS**; `1914-fr48-vs-de32` **`3.478 ms`** mean / `4.86 ms` p99 / `5.47 ms` worst, `0` steps over 50 ms (accepted exception `<= 40 ms`; Sprint E `3.508 / 7.42 / 8.29 ms`); 384×256 Map Maker analysis `58.1 ms` mean / `67.4 ms` worst (`<= 100 ms` gate).
- **Real desktop Chromium WASM:** *Bois-le-Comte* (seed 22, 82 units, compact snapshots): `268` ticks (`13.4 s` sim, **`20.0` ticks/s**), step mean **`9.08 ms`**, p95 `17.00 ms`, p99 `20.95 ms`, worst batch `54.20 ms` (`< 250 ms` ADR 0001 ceiling), `0` behind-real-time events, frame p95 `50.0 ms`, max `100.0 ms` (Sprint E: `9.61 / 16.90 / 19.15 / 26.80 ms`). 16-unit `128 × 80` presets, worker step mean / worst batch: `training` `0.68 / 10.60 ms`, `ridge` `1.02 / 6.60 ms`, `woodland` `1.03 / 2.80 ms`; protected routes `0.87 / 17.10`, `1.18 / 10.60`, `0.92 / 9.80 ms`.
- **F7 file caps (Sprint F start → end):** `battle.rs` `945 → 890`; `combat.rs` `758 → 295` (its unchanged tests moved to `combat_tests.rs`); `item_actions.rs` `472 → 444` (the melee-contact and charge proposals moved unchanged to `melee/actions.rs`); `orders/mod.rs` `931 → 428`.
- **Vaux bridge congestion recheck** (`report1914 --scenario encounter --variant "Loose Skirmish" --seeds 3 --threads 1`, unloaded): mean **`8.97 ms`** (was `9.18 ms`), worst `403.03 ms`.

**Order route preference fix.** Unloaded *Château-Bois* runs showed decision spikes of `230–530 ms` every 0.5 s while standing-plan squads advanced. A `MoveAdvance`, `CommanderMove`, or `FallBackRally` order whose route preference differed from the soldier's doctrine ran a full A* search in the decision, and movement then replanned the same tick with the doctrine preference, so the search was wasted and the order's `Protected` route was never walked. The decision now hands the preference to movement (`Decision::route_preference` → `nav.route_preference`), which plans and replans it under its usual rules (only when known threats have moved, staggered by unit ID). Test: `orders/route_tests.rs` (an officer ordered by a Protected route walks exactly the doctrine-Protected path, behind a wall; fails without the fix). `fingerprints.json` unchanged; only scenarios whose plans set a route change. Unloaded, release, `--threads 1`:

| *Château-Bois* variant | Step mean | Worst | Decisions | Wall time per battle |
| --- | ---: | ---: | ---: | ---: |
| Plan A only (seeds 1–3), before | 11.79 ms | 634.57 ms | 9.42 | ~52 s |
| Plan A only (seeds 1–3), after | 2.57 ms | 100.37 ms | 0.33 | ~11 s |
| as authored (seed 1), before | 1.43 ms | 547.19 ms | 0.69 | 52 s |
| as authored (seed 1), after | 0.70 ms | 98.92 ms | 0.04 | 26 s |

**Final `report1914 --seeds 10`** (release, 16 threads, so step timings are measured under load and read high; with the order-route fix; casualties are means). *Bois-le-Comte*, *Vaux-sur-Semois*, and every *La Ferté* variant except the 3:1 flank are identical with and without the fix; On *Château-Bois*, Germany still wins every seed of every variant except one French win at 3:1 fire and manoeuvre; some German wins shift between Objective and Rout (up to four seeds, "no MG 08 in the park"), and casualties move by under 2 per side.

**Bois-le-Comte**

| Variant | Outcomes (10 seeds) | Mean length | Casualties FR / DE | Step mean / worst (ms, loaded) |
| --- | --- | ---: | --- | --- |
| as authored (1914 Fire Base Volley + Skirmish Line assault) | FR Rout: 8, DE Rout: 2 | 67 s | 18.3 / 23.6 | 6.94 / 91.28 |
| Loose Skirmish control (no 1914 formations or volley) | FR Rout: 4, DE Rout: 6 | 53 s | 22.7 / 17.9 | 9.79 / 142.53 |
| French Close Order assault (Line + formation over cover) | FR Rout: 8, DE Rout: 2 | 74 s | 22.9 / 24.9 | 6.38 / 80.74 |
| no fire spreading (both sides) | FR Rout: 3, DE Rout: 7 | 75 s | 23.9 / 19.9 | 6.33 / 92.66 |
| no fire base (all French advance firing) | FR Rout: 1, DE Rout: 9 | 40 s | 18.1 / 14.3 | 7.49 / 63.78 |

**Vaux-sur-Semois**

| Variant | Outcomes (10 seeds) | Mean length | Casualties FR / DE | Step mean / worst (ms, loaded) |
| --- | --- | ---: | --- | --- |
| as authored (Column -> SkirmishLine, Low initiative) | FR Rout: 7, DE Rout: 2, draw Timeout: 1 | 474 s | 11.6 / 17.9 | 6.92 / 210.71 |
| Loose Skirmish control (High initiative, no inertia) | FR Rout: 6, DE Rout: 3, draw Timeout: 1 | 944 s | 7.9 / 11.5 | 12.21 / 894.28 |
| French Loose vs German 1914 Column/Volley | FR Rout: 1, DE Rout: 9 | 133 s | 20.5 / 10.9 | 9.99 / 1343.84 |
| both sides Synchronized Volley | FR Rout: 3, DE Rout: 5, draw Timeout: 2 | 635 s | 14.8 / 13.4 | 6.75 / 278.10 |

**La Ferté Ridge**

| Variant | Outcomes (10 seeds) | Mean length | Casualties FR / DE | Step mean / worst (ms, loaded) |
| --- | --- | ---: | --- | --- |
| as authored (two MG 08 vs Skirmish Line + St-Étienne support) | DE Objective: 1, DE Rout: 9 | 301 s | 37.5 / 4.5 | 3.68 / 54.31 |
| no MG 08 (German riflemen and crews only) | FR Elimination: 2, FR Rout: 8 | 117 s | 12.1 / 17.5 | 5.00 / 69.05 |
| no St-Étienne support | DE Rout: 10 | 122 s | 35.7 / 5.4 | 3.82 / 97.12 |
| French Close Order assault (Line + Volley) | DE Rout: 10 | 100 s | 37.1 / 2.1 | 3.87 / 75.05 |
| 1re escouade flanks through the sunken lane; the others hold the crest | DE Objective: 10 | 1800 s | 13.6 / 0.8 | 1.57 / 83.54 |
| French 3:1 (rifle escouades copied; as authored) | FR Elimination: 1, FR Rout: 2, DE Objective: 1, DE Rout: 6 | 299 s | 46.9 / 9.4 | 4.81 / 109.85 |
| French 3:1, all reinforcements join the sunken-lane flank | DE Objective: 10 | 1800 s | 21.6 / 1.2 | 1.46 / 85.10 |

**Château-Bois Counterattack**

| Variant | Outcomes (10 seeds) | Mean length | Casualties FR / DE | Step mean / worst (ms, loaded) |
| --- | --- | ---: | --- | --- |
| as authored (standing plans with Plan B / Plan C) | DE Objective: 9, DE Rout: 1 | 1641 s | 21.8 / 7.0 | 1.22 / 225.39 |
| Plan A only (no contingencies) | DE Rout: 10 | 214 s | 25.2 / 5.7 | 4.04 / 219.37 |
| no standing plans (doctrine only) | DE Rout: 10 | 209 s | 19.5 / 4.9 | 3.57 / 55.59 |
| no MG 08 in the park | DE Objective: 6, DE Rout: 4 | 1160 s | 22.2 / 7.5 | 2.10 / 223.79 |
| French 3:1 (escouades copied with their standing plans) | DE Objective: 10 | 1800 s | 42.5 / 10.2 | 1.73 / 307.60 |
| fire and manoeuvre (base of fire and assault escouades swap on a timed bound) | DE Objective: 9, DE Rout: 1 | 1640 s | 21.1 / 6.3 | 1.19 / 116.84 |
| French 3:1, fire and manoeuvre (copies keep their escouade's role) | FR Rout: 1, DE Objective: 8, DE Rout: 1 | 1490 s | 42.4 / 9.1 | 2.48 / 164.70 |

3:1 attacks (owner request): on *La Ferté*, France wins 3 of 10 at 3:1 as authored (none at parity); the 3:1 sunken-lane flank still fails. On *Château-Bois*, Germany holds at 3:1 in all 10 seeds and the 3:1 fire-and-manoeuvre plan wins 1 of 10. The owner deferred further balance passes (6 December 2026).

**Final `sim-bench mg-study`** (20 seeds per profile, release, 16 threads):

| Profile | MG Win% | Mean len (s) | Rounds | Eff RPM | Peak Heat | Overheat (s) | Jammed (s) | Atk Cas | Atk Pinned-s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MG 08 (2-man trained, sustained) | 100.0% | 13.8 | 120.6 | 522.8 | 10.1 | 0.0 | 0.2 | 2.3 | 44 |
| St-Étienne 1907 (2-man trained, sustained) | 60.0% | 33.1 | 78.0 | 141.6 | 97.5 | 15.2 | 5.7 | 1.8 | 84 |
| MG 08 (1-man trained vs 16 attackers) | 95.0% | 7.5 | 65.1 | 523.6 | 6.4 | 0.0 | 0.0 | 6.2 | 23 |
| St-Étienne 1907 (1-man trained vs 16 attackers) | 85.0% | 16.7 | 56.0 | 201.0 | 86.4 | 2.7 | 1.2 | 6.3 | 56 |
| MG 08 (2-man trained vs 16 attackers) | 100.0% | 7.2 | 62.1 | 518.8 | 6.2 | 0.0 | 0.2 | 6.5 | 22 |
| MG 08 (2-man UNTRAINED vs 16 attackers) | 95.0% | 26.3 | 79.2 | 180.4 | 2.5 | 0.0 | 1.8 | 6.5 | 79 |

The contrasts hold after fire postures, movement under fire, and the volley cadence: the water-cooled MG 08 never overheats and keeps about 520 effective RPM, while the air-cooled St-Étienne overheats for `15.2 s` under sustained fire and wins `60%` instead of `100%`; an untrained MG 08 crew fires at about a third of the trained rate.

### Sprint G Phase 42 — Calibration and balance (7 December 2026; Checkpoint G2 approved)

**Checkpoint G2 (owner, 7 December 2026):**
- The outcome changes below are approved; `fingerprints.json` is unchanged.
- BAL-1 stays open for a separate manual balance pass.
- The *Vaux* German edge and the 275 m wall at-will rifle cell are accepted for now.

**Final provisional values** (ADR 0026, Sprint G Phase 42 checklist):

| Value | Setting | Where |
| --- | --- | --- |
| Heavy MG ranging error (σ) | 10% of range along the line of fire, halved for each burst whose strike the gunner sees | `mounts/lay.rs` `RANGING_ERROR_FRACTION` |
| `ranging_time_s` | 120 s idle on a facing to range it in (up to 4 facings, 10 m deep) | `RANGING_TIME_SECONDS`, `MAX_RANGED_FACINGS`, `RANGED_IN_DEPTH_M` |
| Heavy MG lay | 0.5 s on a new target in the arc, 1.0 s after a pivot, ×2 untrained, × stress | `MG_LAY_NEW_SECONDS`, `MG_LAY_FULL_SECONDS`, `MG_UNTRAINED_LAY_MULT` |
| Volley break-step probability | `min(1, (1 − drill) · (1 + suppression / 100))` per unready man per order (1914 line infantry drill 0.85) | `formations/volley.rs` `break_step_probability` |
| Volley cadence | `2.7 s` drill cadence `+ aim + 1.0 s` margin, whatever the rifles (owner decision); commands 2.0 s new target, 0.8 s repeat, × (1 + 0.5 · suppression / 100) × din | `VOLLEY_DRILL_CYCLE_SECONDS`, `VOLLEY_MARGIN_SECONDS`, `VOLLEY_*_COMMAND_SECONDS` |
| Line infantry aim (`LINE_INFANTRY_AIM`) | line-up 1.0 s new + 1.0 s per 100 m beyond 100 m (at least half the new time), 0.2 s follow-up; snap 60 MOA, floor 10 MOA, τ 1.5 s | `definitions/units.rs` |
| Rifles | Lebel: cycle 3.5 s, `line_up_factor` 0.85, sight floor 10 MOA. Gewehr 98: 2.7 s, 1.0, 10 MOA. M1892 revolver: 0.7, 30 MOA | `definitions/ww1/arms.rs` |
| Fire tempo | rapid 0.3 s aim; aimed until the spread is half the target's angular height, at most 4 s; deliberate 3 τ; latitude between 50 m and 300 m | `aim/timing.rs` |
| Cycling under strain | fatigue up to ×1.3; suppression × `(1 − drill)` × 1.0 | `FATIGUE_CYCLE_MAX`, `SUPPRESSION_CYCLE_FACTOR` |

**Engine fixes found by the calibration (both owner-approved, 7 December 2026):**

- **Fire spreading under aiming time** ([ADR 0026 amendment](docs/decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)). `maxShootersPerTarget` counted only friends who had fired at a target, but a man commits to his target seconds before he fires, so every man lined up on the nearest enemy. Friends lining up or aiming now count, and men who chose on the same tick give way by ID. Test: `aim/spread_tests.rs` (fails without the fix: 4 and 0 instead of 2 and 2).
- **Column file order** ([ADR 0018 amendment](docs/decisions/0018-1914-squad-formations-volley-inertia-and-presets.md)). A column took its files from member order, so the *Vaux-sur-Semois* road columns, laid the same way for both sides, made every French follower swap files as the march began and no German. Mirroring the map swapped which side did it. `slots::order_followers` now gives each man the file on his side. Tests: `formations/column_order_tests.rs`.

Both leave `fingerprints.json` unchanged: the standard doctrine scenarios use neither aim-skilled soldiers nor columns.

**Rifle duel** (`rifle-study --seeds 400`, G98 win %, bands 55–60% at 100 m and 50–55% beyond):

| Profile | 100 m open | 200 m open | 275 m open | 200 m wall | 275 m wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| At will | 57.0 | 53.0 | 48.8 | 54.0 | **60.8** |
| Volley | 54.0 | 51.5 | 57.5 | 56.3 | 54.3 |

Before Sprint G (6 December, 20 seeds) the G98 won 80–90% in volley and 50–85% at will. Every cell is within 2.5 points of its band (standard error about 2.5) except 275 m behind the wall at will, 5.75 points high.

**Balance targets (30 seeds each):**

| Check | Result | Target |
| --- | --- | --- |
| *Bois-le-Comte* "no fire base" | France 28 → 0 | swing at least Phase 33's 8 → 1 (met) |
| *Bois-le-Comte* "no fire spreading" | France 28 → 28; 128 → 190 s; French casualties 19.1 → 23.4 | swing at least Phase 33's 8 → 3; owner accepted the cost-based swing |
| *Vaux-sur-Semois* as authored / mirrored (before the column fix) | France 16 / 10, Germany 13 / 19 | mirroring no longer swings the result |
| *Vaux-sur-Semois* as authored / mirrored (after) | France 9 / 9, Germany 16 / 19, draws 5 / 2 | then a very slight German edge (not met: Germany 53–63%) |
| *La Ferté* 3:1 as authored (frontal) | France 16 of 30 (53%) | 25–33% (too strong) |
| *La Ferté* 3:1 sunken-lane flank, St-Étienne covering | France 0 of 30 | 25–33% (too weak) |
| *Château-Bois* 3:1 fire and manoeuvre on arrival | France 5 of 30 (17%) | 25–33% (too weak) |

*Vaux*: equalising the lieutenants' engagement distances (France 25 m, Germany 50 m) changed nothing, seed for seed. **BAL-1 diagnosis:** both manoeuvres are carried out. On *La Ferté* the flank escouades now wait for each other on the assault line and charge together (`report1914_flank.rs`). The St-Étienne, silent until the flank is halfway down the lane, knocks out the northern MG 08's crew before the charge in every traced seed. The charge still breaks 34–48 m short under the southern MG 08's crossing beaten zone and the rifle Gruppe behind the wall. Covering fire from the crest escouades was tried first: from the wood the trees stop their rounds, and on the forward crest the MG 08s cut them down before they fire.

**`report1914 --seeds 10`** (release, 16 threads; Phase 33 table above for before):


**Bois-le-Comte, 22 August 1914**

| Variant | Outcomes | Mean length | Casualties FR / DE |
| --- | --- | ---: | --- |
| as authored (1914 Fire Base Volley + Skirmish Line assault) | FR Rout: 10 | 131 s | 17.9 / 28.8 |
| Loose Skirmish control (no 1914 formations or volley) | FR Rout: 10 | 101 s | 21.9 / 28.6 |
| French Close Order assault (Line + formation over cover) | FR Rout: 9, DE Rout: 1 | 133 s | 22.4 / 28.7 |
| no fire spreading (both sides) | FR Rout: 9, DE Rout: 1 | 198 s | 23.8 / 29.6 |
| no fire base (all French advance firing) | DE Rout: 10 | 92 s | 28.3 / 7.2 |

**Vaux-sur-Semois, 22 August 1914 (Encounter)**

| Variant | Outcomes | Mean length | Casualties FR / DE |
| --- | --- | ---: | --- |
| as authored (Column -> SkirmishLine, Low initiative) | FR Rout: 2, DE Rout: 6, draw Timeout: 2 | 725 s | 16.0 / 10.3 |
| Loose Skirmish control (High initiative, no inertia) | FR Rout: 8, DE Rout: 1, draw Timeout: 1 | 932 s | 12.0 / 16.0 |
| French Loose vs German 1914 Column/Volley | DE Captured: 1, DE Rout: 9 | 148 s | 21.1 / 5.4 |
| both sides Synchronized Volley | FR Rout: 4, DE Rout: 4, draw Timeout: 2 | 781 s | 16.9 / 16.0 |
| map mirrored north-south (flank balance check, BAL-3) | FR Rout: 6, DE Captured: 1, DE Rout: 2, draw Timeout: 1 | 632 s | 13.2 / 14.8 |

**La Ferté Ridge, September 1914**

| Variant | Outcomes | Mean length | Casualties FR / DE |
| --- | --- | ---: | --- |
| as authored (two MG 08 vs Skirmish Line + St-Étienne support) | DE Held: 5, DE Rout: 5 | 968 s | 34.5 / 7.3 |
| no MG 08 (German riflemen and crews only) | FR Elimination: 2, FR Rout: 8 | 121 s | 4.1 / 17.9 |
| no St-Étienne support | FR Elimination: 1, FR Rout: 1, DE Held: 3, DE Rout: 5 | 631 s | 30.8 / 5.5 |
| French Close Order assault (Line + Volley) | DE Held: 7, DE Rout: 3 | 1301 s | 34.8 / 7.4 |
| 1re escouade flanks through the sunken lane; the others hold the crest | DE Held: 10 | 1800 s | 9.5 / 6.3 |
| French 3:1 (rifle escouades copied; as authored) | FR Elimination: 2, FR Rout: 3, DE Held: 3, DE Rout: 2 | 637 s | 34.0 / 13.2 |
| French 3:1, all reinforcements join the sunken-lane flank; the St-Étienne covers the charge | DE Held: 10 | 1800 s | 23.7 / 7.8 |

**Château-Bois Counterattack, September 1914**

| Variant | Outcomes | Mean length | Casualties FR / DE |
| --- | --- | ---: | --- |
| as authored (standing plans with Plan B / Plan C) | DE Held: 9, DE Rout: 1 | 1643 s | 21.6 / 4.4 |
| Plan A only (no contingencies) | DE Rout: 10 | 244 s | 25.5 / 3.0 |
| no standing plans (doctrine only) | DE Rout: 10 | 242 s | 23.8 / 3.6 |
| no MG 08 in the park | DE Held: 9, DE Rout: 1 | 1642 s | 20.6 / 5.6 |
| French 3:1 (escouades copied with their standing plans) | DE Held: 10 | 1800 s | 45.7 / 7.8 |
| fire and manoeuvre (base of fire and assault escouades swap on a timed bound) | DE Held: 9, DE Rout: 1 | 1642 s | 22.2 / 4.7 |
| French 3:1, fire and manoeuvre (copies keep their escouade's role) | FR Rout: 3, DE Held: 7 | 1361 s | 41.8 / 8.1 |
| fire and manoeuvre on arrival (each bound waits for word the other element is in place) | DE Held: 10 | 1800 s | 21.4 / 3.9 |
| French 3:1, fire and manoeuvre on arrival (copies keep their escouade's role) | DE Held: 10 | 1800 s | 47.3 / 7.3 |

The *La Ferté* 3:1 flank row is the new covered, joint-charge plan; *Vaux* gains the mirrored row. Every "Objective" result from the time limit on objectives a side owned from the start now reads "Held" (BAL-4).

**`mg-study`** (20 seeds per profile): the MG 08 keeps about 500 effective RPM sustained and never overheats; the St-Étienne overheats for 12.5 s and wins 60%. Against 16 attackers, a trained MG 08 now fires about 270–285 effective RPM (Phase 33: about 520), a change that arrived with the Phase 40 lay times (ADR 0026 §4: a lay on each new target); an untrained crew fires 137 RPM.

| Profile | MG Win% | Mean len (s) | Rounds | Eff RPM | Peak Heat | Overheat (s) | Jammed (s) | Atk Cas | Atk Pinned-s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MG 08 (2-man trained, sustained) | 100.0% | 13.1 | 109.5 | 501.9 | 9.3 | 0.0 | 0.2 | 2.4 | 40 |
| St-Étienne 1907 (2-man trained, sustained) | 60.0% | 29.0 | 72.4 | 149.6 | 96.7 | 12.5 | 4.4 | 1.7 | 75 |
| MG 08 (1-man trained vs 16 attackers) | 100.0% | 9.0 | 42.6 | 285.3 | 2.7 | 0.0 | 0.0 | 6.2 | 24 |
| St-Étienne 1907 (1-man trained vs 16 attackers) | 95.0% | 16.0 | 43.8 | 164.6 | 65.4 | 0.0 | 0.6 | 6.3 | 38 |
| MG 08 (2-man trained vs 16 attackers) | 100.0% | 9.8 | 44.1 | 269.7 | 2.7 | 0.0 | 0.4 | 6.1 | 26 |
| MG 08 (2-man UNTRAINED vs 16 attackers) | 95.0% | 33.9 | 77.1 | 136.5 | 2.5 | 0.0 | 5.0 | 6.6 | 84 |

### Sprint G Phase 43 — Full verification, benchmarks & documentation (7 December 2026)

- `npm run verify` (full) passed in `1097.7 s`: format and clippy, 447 Rust tests, `cargo deny`, the benchmark sweep, types sync, web lint, boundaries, privacy, build, type check, and **81/81** Playwright tests including every `@stress` check. `serde_json` was patched 1.0.154 → 1.0.157 in `Cargo.lock` for RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (no new crate).
- **Unloaded native `npm run bench:rust:check`:** all budgeted scenarios **PASS**; `1914-fr48-vs-de32` **`2.946 ms`** mean / `6.47 ms` p99 / `12.91 ms` worst (accepted exception `<= 40 ms`); `1914-vaux-loose` **`8.444 ms`** / `40.50 ms` / `46.16 ms` (accepted exception `<= 50 ms`, PERF-1); 384×256 Map Maker analysis `8.1 ms` mean / `8.8 ms` worst.
- **Real desktop Chromium WASM** (run alone): *Bois-le-Comte* `19.9` ticks/s, step mean **`11.55 ms`**, p95 `20.50 ms`, p99 `25.45 ms`, worst batch `32.90 ms`, `0` behind events (Sprint F `9.08 / 20.95 / 54.20 ms`); *La Ferté* `20.0` ticks/s, step mean **`4.61 ms`**, p95 `9.60 ms`, p99 `13.15 ms`, worst batch `34.40 ms`, `0` behind. Inside the `verify` run: `9.86` and `2.92 ms` means.
- **Final tables:** the Phase 42 `report1914 --seeds 10`, `rifle-study --seeds 400`, and `mg-study` tables above are final. Check: `report1914 --seeds 10` rerun after this phase's code moves matches the G2 run line for line in every outcome, casualty, morale, melee, MG, and contingency figure; only step timings differ.
- **File caps:** every ARCH-1 file is under its cap. Five files that grew during Sprint G were split by pure moves. The files still over the cap, with reasons, are listed in [SPRINT_G.md](docs/sprints/SPRINT_G.md) Phase 43.
- **Review closed:** all 27 findings in the [code health review](docs/reviews/2026-12-06-code-health-review.md#resolution-sprint-g-closed-7-december-2026) are fixed or deferred with a reason; BAL-1 stays open for a manual balance pass (owner, G2).
- **Checkpoint G3 (owner, 7 December 2026):** `MVP.md` and `SCOPE.md` describe Sprint G.

---

## Post-Sprint-G Review Remediation (complete — 11 December 2026)

**Closed 11 December 2026.** Merged as #29 (PR 1), #30 (PR 2), #31 (PR 3), #32 and #33 (PR 4a and 4b), #34 (PR 5), and #35–#37 (the three follow-ups). Every item below is as built; what remains open after close-out is listed under [After close-out](#after-close-out).

Source: the [9 December 2026 code review](docs/reviews/2026-12-09-code-review.md) and its [verification](docs/reviews/2026-12-09-code-review.md#verification-10-december-2026). IDs **C1–C9** and **N1–N5** refer to that section.

The work is five PRs, each kept separate from feature work. PRs 1 and 2 need no approval. PRs 3–5 each wait on an owner decision listed under [Open decisions](#open-decisions-remediation).

### PR 1 — Quick defects and tidy-up (no simulation change; fingerprints unchanged)

Merged as #29 (10 December 2026). Where the build differs from the plan, the note says so.

- [x] **Toolchain parity:** `pages.yml` now runs `verify.yml`'s `rustup toolchain install` and `rustc` version check.
- [x] **Fog redaction** (`fog/mod.rs`, `snapshot.rs`, `compact_snapshot.rs`, `battle/frame.rs`; [ADR 0011](docs/decisions/0011-contact-sharing-and-fog-of-war.md) §4 amended):
  - For units hostile to a non-omniscient viewer, inventory, sustainment, and mobility factor are withheld. `UnitSnapshot` fields are `None`; the compact record zeroes them, clears both shortage flags, and sets the new `COMPACT_FLAG_SUPPLY_WITHHELD` (flags bit 6); the inventory query returns `None`.
  - Sibling-group units of the viewer's faction keep theirs, and the all-seeing viewer still gets everything.
  - *Changed from the plan:* shot count stays visible. It shows nothing tracers don't, and hiding it would touch 65 Rust test reads.
  - Behavior stays, because the renderer needs dead, fled, and charging.
- [x] **Exact enemy health option** (decision 1, resolved by the owner: an Options toggle, on by default; off shows nothing):
  - Rust withholds the value, not the UI. `ViewerFrame::with_exact_enemy_hp(false)` makes a visible enemy's `UnitSnapshot.hp` `None` and sets `COMPACT_FLAG_HP_WITHHELD` (flags bit 7) with HP written as zero. Own-faction units keep their HP, and All-seeing ignores the option.
  - `WasmBattle::set_exact_enemy_hp` is set once from the Worker's `start` command, since the Options screen can't be opened during a battle.
  - The renderer draws no health bar and the roster shows no HP number when HP is withheld.
  - All 8 flag bits are now used. PR 3 frees three (protection and the two shortages), so it ends with 3 spare.
  - `fog.rs` passed 400 lines, so it is now `fog/mod.rs`, with viewer contact deduplication moved unchanged into `fog/contacts.rs`.
- [x] **Fog UI:**
  - *Changed from the plan:* the "withheld" signal is on the unit record (the `None` fields, or the compact flag), not on the inspection reply. The hostility rule stays in Rust, and the inventory version protocol is unchanged.
  - `inventoryPending` is false for a withheld unit, and `LiveUnitStatus.svelte` shows "Enemy kit and supplies are hidden by fog of war" in place of the inventory panel.
  - `sim-types.ts` regenerated.
- [x] **Order requests across restarts (N3):**
  - `client.ts` has a private `request<T>()` helper in place of the four timeout wrappers. Request replies settle by `requestId`, before the battle filter.
  - `start()` and `reset()` reject pending `issueOrder` / `checkOrder` at once with `BattleRestartedError`, which `LiveBattle.issueOrder` ignores. `validate` and `analyze` are unaffected.
- [x] **Lint:**
  - `plan_shot` takes the call site's existing `AimContext` (6 arguments, no allowance) rather than a new struct.
  - The workspace enables `clippy::allow_attributes_without_reason`, and all 9 allowances state their reason. The ones whose lint fires are now `#[expect(…)]`.
- [x] **Copy-paste:** `decisions/mod.rs` has `hold_position` and `move_to_slot` helpers. The hold block was repeated three times, not twice.
- [x] **Comments:** fixed the four stale ones (`scenario-library.ts`, `unit/mod.rs`, `definitions/melee.rs`, `sim-bench/src/main.rs`).
- [x] **Tests:**
  - Rust: `crates/sim-core/tests/fog_supply.rs` (7 tests: JSON snapshot, compact record, inventory query, all-seeing, and three for the HP option: off, on by default, and ignored by all-seeing).
  - Browser: a new `skirmish-transport.spec.ts` test turns the option off and checks that a spotted German shows no HP under French fog, a French soldier still does, and All-seeing restores it.
  - Browser: the compact fog test in `skirmish-transport.spec.ts` now asserts that an inspected enemy shows the withheld note and never the loading text, and that All-seeing restores the panel.
  - Browser: `tests/browser/battle-client.spec.ts` (3 tests, run in Node against a stand-in Worker) checks that an order pending across a reset or a new start rejects at once and that validation is unaffected.

### PR 2 — Single-source `Doctrine` (fingerprints unchanged)

Merged as #30 (10 December 2026).

- [x] **Rust macro:**
  - `with_doctrine_fields!` in `types/doctrine.rs` holds the one field list. It generates `Doctrine::apply_overrides`, `groups::inherit::apply_with_provenance`, and `DoctrineProvenance::game_default`, and also `DoctrineOverrides::from_doctrine` and `is_empty`, which repeated the list as well.
  - Each generated function destructures or builds its struct without `..`. Removing one field from the list gives 6 compile errors (checked) (C2).
- [x] **Resolvers:** `resolve_group_doctrine` and `resolve_unit_doctrine` share the private `resolve_inherited(s, faction_id, group_id)`. A group still takes its own faction and an unknown group still gets the game default; a unit still takes its own faction and an unknown group still contributes nothing (C1).
- [x] **Depth constant:** `gen:types` emits `GROUP_LIMITS.maxDepth` from `ENGINE_MAX_GROUP_DEPTH`, and `doctrine.ts` uses it in place of `MAX_GROUP_WALK`.
- [x] **`FIELDS` table:**
  - Now the exported `DOCTRINE_FIELDS` in `doctrine-overrides.ts`, with the same rows in the same order.
  - It is passed through an identity function whose parameter type demands `{ missingRows: … }` when a `DoctrineOverrides` key has no row, so the type error names the missing key (checked).
  - `doctrine.ts` builds `defaultProvenance` and applies overrides by looping over it, cloning only the object-shaped fields (C2, N4).
- [x] **Parity test:**
  - `tests/browser/doctrine-parity.spec.ts` runs in Node against the generated WASM. `analyze_scenario_json` is the call the Worker makes for `analyze`.
  - The fixture is Bois-le-Comte with a third group level and an override at each level (faction, three nested groups, one soldier). The test compares every unit's and group's local resolution with Rust's, effective doctrine and provenance alike.
  - Checked by mutation: skipping soldier overrides in the local resolver fails it (N4).

### PR 3 — One live snapshot format (decision 2 approved 10 December 2026; ADR 0007 checkpoint 4)

Builds on PR 1's `COMPACT_FLAG_SUPPLY_WITHHELD`. Keep the flag when the supply fields move into the inspection reply, so the UI still knows an enemy's supply is withheld rather than pending.

- [x] **Worker:** every battle streams `compactSnapshot`. The `< 32`-unit JSON branch, the `compact` start option, the `'snapshot'` reply, and the dual-format forks in `live-frame.ts`, `live-battle.svelte.ts`, `renderer/unit-state.ts`, and `tests/browser/helpers.ts` are gone. An `inspect` request is always answered at once.
- [x] **Rust:** `ViewerFrame::snapshot()` stays for native tests. `compact_binary_encoding_matches_full_snapshot_and_tracks_inventory_changes` already checked the record against the JSON `Snapshot` per unit; it now also checks that the inspection's terrain, sustainment, mobility, contacts, morale, weapon, and vitals equal the JSON unit's, and that the reserved bytes are zero.
- [x] **Compact record (C4, N5):**
  - The record is 48 bytes: `x`, `y`, `hp`, `id`, `faction`, `shotsFired`, `targetId`, then the behavior, flags, and morale bytes, then 5 reserved zero bytes. The tiling and alignment check in `compact_layout.rs` still holds.
  - `UnitContactsUpdate` gains `terrain`, `sustainment`, and `mobilityFactor`; `snapshot.rs` builds it and the JSON unit from the same `terrain_status` and `supply_status` helpers.
  - Protection, and its raycast, is computed only when the inspected soldier is the viewer's own.
  - **Deviation from the plan:** the `revealed` flag and the surface code also moved into the inspection (the inspector was their only reader), so the surface code table is gone. Flags are renumbered to bits 0-3 (`hasTarget`, `kneeling`, `supplyWithheld`, `hpWithheld`), leaving 4 spare bits, not 3.
  - The inspector panel waits for the first inspection reply for a soldier rather than showing placeholder terrain.
  - `COMPACT_LAYOUT` regenerated.
- [x] **Browser tests (flagged edits):**
  - The specs that read `type === 'snapshot'` now decode compact frames with `window.decodeFrame`, installed by `observeWorkers` from the generated `COMPACT_LAYOUT`. `latestSnapshot` became `latestFrame`, and `inspectedState` returns a frame with the inspected soldier's inventory and inspection.
  - `skirmish-transport.spec.ts`: dropped only the `runOne(false)` JSON half; the high-ID `compactTargets` assertions stay (C3).
  - `skirmish-live.spec.ts`: the impact-events test reads impacts from compact frames at both 2 and 32 units.
  - Byte-length assertions use `COMPACT_LAYOUT.unitBytes`. `officer-mode.spec.ts` no longer hard-codes 72-byte offsets.
  - `inventory.spec.ts`: an unselected soldier's inventory is no longer in any frame, so both tests rely on their soldier staying selected from setup into the battle (below). The grenade test also asserts that the frame it reads is before tick 13, the first enemy attack, so a late inspection fails loudly instead of reading a later attack.
- [x] **Selection kept on Start (owner, 11 December 2026):** a soldier selected in Skirmish setup stays selected when the battle starts, so the inspector follows him into the battle (`SkirmishSetup.start` no longer clears it). Reset still clears it. New browser test: "a soldier selected in setup stays selected and inspected when the battle starts".
- [x] **Docs:** layout note in `compact_layout.rs`, the `sim-wasm` paragraph in `ARCHITECTURE.md`, both area guides, `README.md`, and an amendment to ADR 0008 decision 2.

### PR 4 — Retire legacy pre-1.0 code (decision 3 approved 10 December 2026; ADR 0007 checkpoints 3 and 4)

- [x] **4a — One infantry firing model:**
  - `INFANTRY_SPEC` takes `LINE_INFANTRY_AIM`, the 1914 line infantry's skill (ADR 0026 amendment, 11 December 2026). The generic rifle keeps `line_up_factor` 1.0 and no sight floor of its own.
  - **Gates audit: nothing removed.** No production spec uses `aim: None`, `morale: None`, `wounds: None`, or `LEGACY_TACTICS` any more; all four now serve only the test-only small-arena specs (`test-dummy`, `test-scout`, `test-rifleman`). Removing them would mean rebasing those specs' tests, so it is deferred.
  - **Tests (owner decisions, 11 December 2026):**
    - 22 in-crate mechanical tests (`aim/tests.rs`, `battle_tests.rs`, `combat_tests.rs`, `formations/tests.rs`, `formations/volley_tests.rs`) expected a shot on the first combat step. Their shared builders now place `test-instant-infantry`, the generic infantry without the skill (new in `test_specs.rs`, with its own prone and kneeling postures). Assertions unchanged.
    - 6 integration tests that count shots or hits in a fixed number of ticks moved, unchanged apart from the soldier, to `src/instant_fire_tests/` (`ballistics_trials.rs`: range falloff and partial cover; `behavior.rs`: two fallback-fire tests and target choice behind cover; `fire_distribution.rs`: shooter-limit spreading), since integration tests can only place production soldiers.
    - 2 ballistics integration tests (friendly fire on the line of fire, vegetation stops) stay on production `infantry`; their step window grew from 25 to 100 ticks to cover the line-up. Assertions unchanged.
    - `inventory.spec.ts` grenade test: the thrower lines up before his opening attack, so it is no longer resolved by tick 8. The test now reads his shots and inventory at the first frame that shows that attack (a rifle shot or a grenade thrown), replacing the fixed tick-8 read and its tick-13 guard. Expected values unchanged.
    - Doctrine suite: `medical_*` lines stand 58 m apart instead of 48 m (at 48 m aimed fire killed both medics before treatment in 3 of 10 seeds); `route_*` F0 engages at 20 m instead of 12 m (at 12 m neither side fired). Test thresholds unchanged.
  - **Doctrine report, before (`main` `8849c7c`) → after**, F0 win% / draw% / shots / damage taken / cover%, and fingerprints:

    | Scenario | Before | After | Fingerprint |
    | --- | --- | --- | --- |
    | engagement_short | 40 / 20 / 5.0 / 44.3 / 0 | 40 / 40 / 2.8 / 25.5 / 0 | `6ef1b1d56fb2e5b3` → `2b4aaabd121a97c4` |
    | engagement_long | 100 / 0 / 5.3 / 0.0 / 0 | 100 / 0 / 2.7 / 0.0 / 0 | `8df40380292b5b1d` → `0540caa9e585a8a3` |
    | position_cover | 10 / 0 / 6.2 / 155.4 / 94.1 | 30 / 10 / 5.1 / 149.2 / 97.2 | `4fecd94fd529d62e` → `09fc708ce1f38f26` |
    | position_balanced | 10 / 0 / 6.2 / 155.4 / 94.1 | 30 / 10 / 5.1 / 149.2 / 97.2 | `4fecd94fd529d62e` → `09fc708ce1f38f26` |
    | position_concealment | 0 / 90 / 8.5 / 84.8 / 0 (veg 82.4) | 0 / 100 / 6.2 / 87.9 / 0 (veg 84.7) | `8612000e706d800c` → `8e7becb4f2236fbe` |
    | route_protected | 10 / 20 / 2.0 / 124.0 / 84.6 | 0 / 100 / 0.0 / 31.4 / 100 | `16257e70cda188f4` → `ffc3b34c18e7a719` |
    | route_fastest | 0 / 0 / 1.1 / 148.9 / 42.7 | 0 / 0 / 1.1 / 153.6 / 17.8 | `9dbf438650622255` → `097a434cbbe6d750` |
    | grenades_any_safe | 60 / 0 / 0.0 / 90.5 / 0 (2.0 grenades) | 100 / 0 / 0.0 / 30.0 / 0 (2.8 grenades) | `88b80a494ec543b1` → `e53cbc62428138bc` |
    | grenades_never | 0 / 0 / 1.7 / 144.0 / 0 | 0 / 0 / 2.4 / 147.9 / 0 | `172ab4a19fd50035` → `6392a7a6d5225789` |
    | medical_low_health | 80 / 0 / 3.5 / 109.2 / 100 (1.8 med) | 70 / 0 / 3.6 / 104.5 / 100 (1.3 med) | `7a208043dcb57fa9` → `f8d05147ae84d055` |
    | medical_never | 70 / 0 / 3.5 / 105.9 / 100 | 50 / 0 / 3.6 / 104.8 / 100 | `2348b15110304f3a` → `81a50888e3f0efdd` |
    | fallback_high | 20 / 10 / 1.8 / 132.8 / 0.1 (FB 59%) | 20 / 10 / 2.7 / 127.3 / 0.1 (FB 50%) | `e72b0a0b5cb0a4b3` → `371a44991b4a3b4c` |
    | fallback_none | 90 / 0 / 4.0 / 96.0 / 0 | 20 / 0 / 4.6 / 134.5 / 0 | `026cb6df6dbb8cec` → `5da3709bb8ec72ae` |
    | fire_on_move_on | 10 / 0 / 3.5 / 148.3 / 0 | 0 / 0 / 2.3 / 149.4 / 0 | `9cf6d721e5f9899d` → `6ab0a27b87877913` |
    | fire_on_move_off | 0 / 0 / 0.0 / 143.0 / 0 | 0 / 0 / 0.0 / 149.8 / 0 | `32f8e13cce5285f3` → `7d85a649f2846848` |

  - Every doctrine pair still differs in the measure its test checks. `position_cover` and `position_balanced` were already identical before. `route_protected` is the weakest: the enemy now fires on F0 behind the parapet (31 damage), but F0 never fires back within 60 s. At 30 m engagement it was a full stalemate again, and at 40 m the two routes became identical.
- [x] **4b — Schema floor:**
  - The floor is v8, the current schema. Before beta, older saves need not open (owner, 10 December 2026). No `schemaVersion` bump.
  - `scenario-document.ts` drops all migration below v8 (`MigrationDefaults` and the catalog-defaults parameter go with it, as does `defaultLegacyFaction` in `factions.ts`). Any other version raises `UnsupportedScenarioVersionError`, whose message names the format and says whether an older or a newer version of the game made it. Behaviour for v8 documents is unchanged.
  - **Stored older saves:** one unsupported record must not break the whole library, so `listScenarios` returns `{ saved, unsupported }`. Map Maker lists unsupported records after the saved ones, with the reason and only a Delete action; Skirmish and Officer Mode leave them out of their pickers. Records are never rewritten.
  - **Tests (owner decision 3, 10 December 2026):**
    - Deleted `library-legacy-v1-v3.spec.ts` and `library-legacy-v4-v6.spec.ts`, the v6 migration test in `schema-v7.spec.ts`, and the v7 migration test in `schema-v8.spec.ts`. Their other tests stay.
    - `library-helpers.ts`: `fixture()` is now a v8 document; the `upgraded`, `upgradedV2` and `upgradedV3` helpers are gone, and `defaultDoctrine(page)` reads the catalog's doctrine for whole nested settings. `library-authoring`, `library-doctrine` and `library-persistence` compare against the fixture itself instead of its upgraded copy.
    - `library-doctrine.spec.ts`, rejected imports: dropped the v3 "unit doctrine without `medical`" case, since in v8 doctrine is a partial override and a missing field is valid. The v1 partial-grenades case is now a v8 one. Expected errors unchanged.
    - `inventory`, `map-maker`, `skirmish-fog` and `stress-large-battles` build v8 documents (catalog faction definitions instead of numeric IDs).
    - New: `library-persistence.spec.ts` imports a v7 file and expects the "older version of the game" error with the draft intact (beside the existing v9 case, which now also checks "newer"). `schema-v8.spec.ts` stores a v7 record and checks that Map Maker lists it as unsupported without hiding the v8 save, that Skirmish offers only the v8 save, that the record is not rewritten, and that Delete removes it.

### PR 5 — CI speed (decisions 4 and 5 approved 10 December 2026; ADR 0006 amendment)

- [x] **Re-check N2** with `npm run bench:rust:check` on a quiet machine. Record the result here.
  - 11 December 2026, alone on the development machine (nothing else running): the check passed. `1914-vaux-loose`: mean 7.58 ms, p99 35.15 ms, worst 42.75 ms, 0 steps over 50 ms, within its 50 ms exception. `1914-fr48-vs-de32`: worst 5.82 ms. Every other scenario is within the ADR 0001 budgets. N2 is not confirmed: the 83 ms run was machine load. The margin on `1914-vaux-loose` is still about 7 ms, and the Performance workflow now watches it.
  - 10 December 2026, inside the PR 1 `npm run verify`: `1914-vaux-loose` mean 7.83 ms, p99 35.83 ms, worst 48.85 ms, 0 steps over 50 ms, so within its 50 ms exception. That suggests the earlier 83 ms run was machine load, but the margin is small.
- [x] **Benchmark gate (N1):** `bench:rust` is no longer a `npm run verify` step (the sweep only reports). `bench:rust:check` runs in the new `performance.yml`, after each merge to `main`, weekly (Monday 04:17 UTC), and on demand. It is its own workflow, so it gates neither pull requests nor Pages.
- [x] **Parallel jobs:** `verify.yml` runs `rust` (fmt, clippy, tests, deny, types sync), `web` (Prettier, ESLint, boundaries, privacy; no Rust), `build` (WASM + Vite build, `check`), and `browser` in parallel. Pages still waits for the whole Verify workflow.
- [x] **Playwright shards:** `browser` is a 3-shard matrix (`--shard=n/3`, `fail-fast: false`), one worker per runner. Each shard builds its own copy rather than waiting for `build`. The 73 non-stress tests split 26 / 23 / 24.
- [x] **Build cache:** `Swatinem/rust-cache` v2.9.3, pinned to `d1527c8f67ef9af357290475d4af4b0fab8f12e0`, inside a shared local action, `.github/actions/rust-setup`, which also installs the pinned toolchain and the checksum-verified `wasm-pack` / `cargo-deny`. Cache keys: `native-dev` (Rust job), `wasm-release` (build, shards, stress, Pages), `native-release` (bench). Saved only from `main`.
- [x] **Stress checks:** the 6 `@stress` specs run in `performance.yml`, not in Verify, so they no longer gate the Pages deploy. Local `npm run verify` still runs them.
- [x] **ADR 0006 amended** (11 December 2026), with ARCHITECTURE, README and both area guides.
- **Not verified locally:** GitHub Actions can only be exercised on GitHub. The workflow files parse as YAML and the shard split was listed with `playwright test --list`; the first pull request run is the real check, and the first run on `main` fills the caches.

### Follow-ups (approved 10 December 2026, decision 6)

- [x] Group `Battle`'s scratch buffers, routing cursors, and search budgets into one `BattleScratch` struct.
  - `battle/scratch.rs`: `BattleScratch` holds the pathfinding scratch, the threat, ally, compliance, decision and contact buffers, the combat stage's buffers, a new `RoutingBudget` (grants, planned, awaiting, cursor, search count), and the existing `InvestigationBudget`. `Battle` goes from 33 to 20 fields.
  - `moved`, the pre- and post-movement observations, and `SightMarks` stay on `Battle`: a later tick reads them, so they are state, not scratch.
  - Pure move: no logic or ordering changed. Outcome fingerprints unchanged (`standard_doctrine_outcome_fingerprints_match_baseline` passes against the existing `fingerprints.json`); no test edits.
- [x] Prune finished study harnesses in `crates/sim-bench`, keeping `report1914_variants` (C7).
  - Kept: `scale1914` (the fixtures `bench:rust:check` gates on) and all five `report1914*` modules (reached through `report1914_variants`, which `tests/la_ferte_flank.rs` uses).
  - Deleted (owner decision, 11 December 2026): `rifle_study.rs`, `rifle_study_scenario.rs`, and `mg_study.rs` (811 lines), with the `rifle-study` and `mg-study` subcommands and their 2 tests (`rifle_study_profiles_validate_and_alternate_sides_deterministically`, `mg_study_profiles_all_validate_and_run_deterministically`). They were still the calibration tools behind ADR 0026 §8 and the Checkpoint G2 tables, so ADR 0026 now says where to restore them from (`89fbff4`). No other code used them.
- [x] Merge duplicated Rust test builders: one `#[cfg(test)]` helper in the crate, plus the existing `tests/common`, since integration tests can't see `cfg(test)` items (C6).
  - In the crate, `src/test_builders.rs`: `soldier`, `hold_soldier` and `scenario`. Used by `aim/hold_fire_tests.rs`, `morale/tests/mod.rs`, `orders/tests.rs` and `orders/v2_tests.rs` (whose identical `soldier` copies are gone), `viewer_policy.rs`, and `instant_fire_tests/behavior.rs`.
  - For integration tests, `tests/common/builders.rs`: `pt`, `dist`, `soldier`, `unit`, `passive_unit`, `passive_overrides`, `group`, `scenario`. Used by `fog.rs`, `sharing.rs`, `groups.rs` (whose identical `unit`, `group` and `passive_overrides` copies are gone), `mission.rs`, `ww1.rs`, and `behavior.rs`.
  - The two duel `scenario(a, b)` builders state their doctrine once instead of twice.
  - Inline literals too (owner request, 11 December 2026): every full ten-field `Scenario { … }` literal in test code, 71 of them across 32 files, is now `Scenario { <only what differs>, ..scenario(map, units) }`. A script rewrote them, dropping a field only when it textually matched the builder's default; unused `default_factions` imports were then removed with `cargo fix`, which changed only import lines. The built-in 1914 scenario presets are production data and keep their full literals.
  - Builders fill only shared defaults; each test states its differences with struct-update syntax, so no test's setup changed. Test edits: setup code only, in 39 test files; no assertion changed, no test added or removed (same counts per binary). Fingerprints unchanged.

### Out of scope on purpose

- **Line-cap splits:** don't split `formations/mod.rs` (528 lines), `melee/mod.rs` (502), or the large Rust test files just to meet the cap. Judge refactors by coupling across modules and by `pub(crate)` surface.
- **1914 art and screenshot GIF:** leave them in place (C8).
- **Compact record width:** don't widen it ahead of need (C4).

### Open decisions (remediation)

1. ~~Should visible enemies keep showing exact HP, a coarse band, or nothing (PR 1)?~~ Resolved 10 December 2026: an "Exact enemy health" option, on by default; off shows nothing.
2. ~~Approve the PR 3 test edits?~~ Approved 10 December 2026: port the 11 browser specs, and drop the JSON halves of the transport and impact-events tests.
3. ~~Approve PR 4a's fingerprint refresh, and PR 4b's schema floor and test deletions?~~ Approved 10 December 2026: 4a's refresh, a v8 floor (older saves need not open before beta), and the listed test deletions.
4. ~~Amend ADR 0006 for the benchmark and stress gates, and add a build cache?~~ Approved 10 December 2026: amend ADR 0006 to take `bench:rust` off the blocking gate and `@stress` off the Pages deploy gate, and add a pinned Rust build-cache action.
5. ~~Split `verify.yml` into parallel jobs and shard Playwright?~~ Approved 10 December 2026.
6. ~~Do the follow-ups?~~ Approved 10 December 2026: `BattleScratch`, pruning finished study harnesses, and merging duplicated test builders.

### After close-out

Open items noted during the remediation. None is scheduled; they belong to the next round of planning.

- **Intermittent browser test (note only, owner decision 11 December 2026).** `officer-mode.spec.ts:93` ("Officer Mode exposes All-seeing viewer toggle only when explicitly opted in before start") failed once in a full `npm run verify` on 11 December 2026. After the viewer went back to `commander`, the poll for fewer than 82 units timed out after 5 s still reading 82. It then passed three times alone and once with its whole spec, and that run changed only Rust test code, so it is not a simulation change. If it fails again, look first at whether the poll reads a compact snapshot sent before the viewer change. Fix the cause; do not loosen the assertion or add a sleep.
- **`route_protected` is the weakest doctrine pair** (PR 4a): F0 behind the parapet never fires back within 60 s. It still differs from `route_fastest` in the measure its test checks.
- **Test-only legacy gates** (PR 4a audit): `aim: None`, `morale: None`, `wounds: None`, and `LEGACY_TACTICS` now serve only the test-only specs. Removing them means rebasing those specs' tests.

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
