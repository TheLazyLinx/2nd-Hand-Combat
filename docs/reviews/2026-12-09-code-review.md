# Code Review — 9 December 2026

Baseline reviewed: `origin/main` at `f002c5e` (PR #26, Sprint G merged 7 December 2026).

This review focuses on whether the codebase is becoming bloated and unwieldy, following the Sprint D–G expansion and the cancelled `Verify` deployment gate on `f002c5e`. Findings are derived from static inspection, Git history metrics via `git archive`, and GitHub Actions run metadata for `f002c5e` and PR #26–#27. It records current state alongside the previous closed review ([2026-12-06-code-health-review.md](2026-12-06-code-health-review.md)).

**Status: remediated 11 December 2026** (PRs #29–#37). Verified 10 December 2026 against `ce05f63`: every finding was checked against the code, and where [Verification](#verification-10-december-2026) corrects a finding below, the correction wins. The remediation, as built, is in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md#post-sprint-g-review-remediation-complete--11-december-2026) and replaces [Recommended next steps](#recommended-next-steps-prioritized).

## Verdict

- **Not bloated with sloppy spaghetti or dependency sprawl.** Surface hygiene is strict: two web runtime dependencies (`pixi.js` and `svelte`), enforced Rust/Worker/renderer boundaries, generated TypeScript contracts, a thin WASM adapter, and zero files in `apps/web/src` at or above 400 lines.
- **Becoming unwieldy through raw scope velocity, mechanical file splitting, cross-cutting boilerplate, and dual legacy/modern paths.** The repository nearly quadrupled in 18 days (23,161 → 89,086 lines excluding lockfiles, binary assets, and generated `sim-types.ts`), and Sprint G—framed as a health sprint—still added 9,050 lines while increasing Rust crate file count by 58%.

## Footprint and growth (`f002c5e`)

Line counts below exclude `package-lock.json`, `Cargo.lock`, binary assets, and generated `apps/web/src/generated/sim-types.ts` (830 lines; 89,916 lines total with it):

| Milestone (date) | Total lines | `crates/` | `apps/web/src/` | `tests/` | Markdown |
| --- | ---: | ---: | ---: | ---: | ---: |
| Phase 6 `0c26697` (2026-11-19) | 23,161 | 46 files / 12,954 | 18 files / 5,601 | 2,470 | 1,293 |
| Sprint D `5c24960` (2026-11-30) | 46,047 | 89 files / 29,721 | 33 files / 8,543 | 3,394 | 2,786 |
| Sprint E `6c74d55` (2026-12-04) | 63,696 | 113 files / 41,654 | 39 files / 11,754 | 4,691 | 3,993 |
| Sprint F `3530a5b` (2026-12-06) | 80,036 | 157 files / 54,018 | 74 files / 14,498 | 5,228 | 4,685 |
| Sprint G `f002c5e` (2026-12-07) | **89,086** | **248 files / 60,410** | **89 files / 15,009** | **5,654** | **6,398** |

Distribution at `f002c5e`:

- **`crates/sim-core`:** 31,119 production lines across 151 files (plus 1,379 inline `#[cfg(test)]` lines in 13 of those files) and 24,361 total test/oracle lines (60 module test files = 17,658, [oracles.rs](../../crates/sim-core/src/oracles.rs) = 916, integration tests = 4,408, inline = 1,379). Largest subsystem: `orders/` (4,040 prod + 2,997 test = 7,037 lines across 22 files), ahead of `definitions/` (4,780), `morale/` (4,266), `types/` (3,869), `mounts/` (3,316), and `formations/` (3,216).
- **`crates/sim-bench`:** 22 files / 4,536 lines.
- **`crates/sim-wasm`:** 2 files / 236 lines.
- **`apps/web/src` (non-generated):** `components/` 43 files / 7,529 lines, `lib/` + `worker.ts` + root 25 files / 4,064 lines, `lib/renderer/` 13 files / 2,346 lines, `styles/` 8 files / 1,070 lines. Zero files reach 400 lines.

## Findings

### High

#### 1. Horizontal fragmentation masked growth instead of reducing complexity

PR #26 (`+28,275 / -19,128` across 294 files) combined a line-cap splitting pass with four new mechanics (ADR 0026 aiming/tempo, heavy-MG lay/ranging, corridor formations, and inter-squad step coordination). Every production file dropped near or below cap, yet the crate-internal API surface expanded to **823 `pub(crate)`**, **139 `pub(super)`**, and **1,147 top-level `pub*`** declarations across 151 `sim-core` production files, alongside 62 production functions with 6–9 parameters and several micro-modules ([world.rs](../../crates/sim-core/src/world.rs) 15 lines, [patrol.rs](../../crates/sim-core/src/decisions/patrol.rs) 21, [sustainment.rs](../../crates/sim-core/src/sustainment.rs) 25, [firearms.rs](../../crates/sim-core/src/definitions/firearms.rs) 27, [charge.rs](../../crates/sim-core/src/decisions/charge.rs) 45).

Orchestration coupling remained centralized: `Battle` ([battle.rs](../../crates/sim-core/src/battle.rs#L38)) carries **33 fields**—six stateful subsystems plus roughly half its fields as scratch vectors, observation caches, and round-robin routing/investigation budget cursors—and `CombatStage` ([combat.rs](../../crates/sim-core/src/combat.rs)) passes 17 borrowed fields through one tightly ordered tick (`melee` → `formations` → `item_actions` → `compliance` → `aim` → `mounts` → `wounds`). Shorter files ease scrolling inside one buffer but increase cross-file hopping when tracing subsystem interactions.

#### 2. Two simulation models coexist behind optional gates to freeze legacy outcomes

Major Sprints D–G systems sit behind optional capability gates: `.morale` (94 refs / 30 prod files), `.melee` (52 / 17), `.wounds` (29 / 6), `.aim` (18 / 8), `melee_radius` (10 / 3), `.enabled()` (8 / 5), plus seven optimization toggles on `TacticsSpec` ([units.rs](../../crates/sim-core/src/definitions/units.rs#L91)). Production generic `INFANTRY_SPEC` still sets `aim: None` ([units.rs](../../crates/sim-core/src/definitions/units.rs#L164)) to keep legacy doctrine fingerprints unchanged, so Skirmish's default infantry silently runs a different rifle-firing model from 1914 riflemen. Combined with `const fn` test-entry concatenation ([const_table.rs](../../crates/sim-core/src/const_table.rs)) and ~20 `#[cfg(test)]` hooks in production files, changes must reason about both the legacy small-arena model and the 1914 model simultaneously.

#### 3. Shotgun surgery on `Doctrine` and eight cumulative scenario schema versions

- `Doctrine` ([doctrine.rs](../../crates/sim-core/src/types/doctrine.rs#L24)) holds 23 fields mirrored manually across `DoctrineOverrides`, `DoctrineProvenance`, `Doctrine::apply_overrides` ([doctrine.rs](../../crates/sim-core/src/types/doctrine.rs#L88)), `apply_with_provenance` ([inherit.rs](../../crates/sim-core/src/groups/inherit.rs)), `FIELDS` ([doctrine-overrides.ts](../../apps/web/src/lib/doctrine-overrides.ts)), and TypeScript's optimistic resolver (`defaultProvenance` and `applyOverrides`, [doctrine.ts](../../apps/web/src/lib/doctrine.ts#L41-L70)). Adding a single enum field (`fire_tempo`) touched **18 source/test files**.
- `resolve_group_doctrine` ([inherit.rs](../../crates/sim-core/src/groups/inherit.rs#L127)) and `resolve_unit_doctrine` ([inherit.rs](../../crates/sim-core/src/groups/inherit.rs#L155)) duplicate the same faction-and-ancestor walk, and `MAX_GROUP_WALK = 8` ([doctrine.ts](../../apps/web/src/lib/doctrine.ts#L26)) is hand-copied instead of exported from Rust's `ENGINE_MAX_GROUP_DEPTH`.
- Reaching `schemaVersion: 8` ([types.ts](../../apps/web/src/lib/types.ts#L29)) pre-1.0 carries permanent v1–v7 → v8 migration code in [scenario-document.ts](../../apps/web/src/lib/scenario-document.ts) (242 lines) plus 1,013 lines of browser schema/migration specs (`library-legacy-v1-v3.spec.ts`, `library-legacy-v4-v6.spec.ts`, `schema-v7.spec.ts`, `schema-v8.spec.ts`).

### Medium

#### 4. Serial CI verification exceeded the deploy-gating job timeout (and test accumulation)

- On `f002c5e`, `Verify` run `47825546288` completed setup in ~44 s and was cancelled at `25m16s` with `The job has exceeded the maximum execution time of 25m0s`, causing `Deploy Pages` (`47830115242`) to be skipped. On the same tree (`5ce1f1a`), PR #26's `Verify` run (`47821698480`) passed in `19m22s` (`npm run verify`: `18m24s`), while local Phase 43 verification logged `1,097.7 s` (~18.3 min). Closed PR #27's cold runs likewise took `27.5m` (run `47841316985`, exposing a slow-runner Pause-button race at 31 m soldier spacing in [skirmish-transport.spec.ts](../../tests/browser/skirmish-transport.spec.ts), shared by [skirmish-setup.spec.ts](../../tests/browser/skirmish-setup.spec.ts)) and `25.9m` (run `47849332702`, passed after separating those spawns).
- [verify.mjs](../../scripts/verify.mjs) runs all 14 verification steps serially (including `bench:rust` and all 80 Playwright `test()` definitions, with `workers: 1` in [playwright.config.ts](../../playwright.config.ts#L6)) inside one job in [verify.yml](../../.github/workflows/verify.yml). [stress-large-battles.spec.ts](../../tests/browser/stress-large-battles.spec.ts) also checks wall-clock latency (`worstBatchMs < 250`, `frames.p95 < 100`, `frames.max < 750`) against both 384 × 256 1914 presets inside the Pages-gating workflow (local unloaded Phase 43 runs already reached `frames.p95 = 50.0 ms` and `frames.max = 150.0 ms`).
- Native Rust tests duplicate private `soldier()` (8 copies), `scenario()` (6), and `unit()` (6) builders, and `crates/sim-bench` retains 4,536 lines including one-off balance study harnesses (`rifle_study*`, `mg_study`, `scale1914`, five `report1914*` modules).

*(Immediate deployment unblocking—extending `timeout-minutes` to 40 and removing the 31 m Pause-click race in the two Skirmish browser specs—is addressed alongside this report. Local verification of `--workers=2` for non-`@stress` specs pushed `schema-v7.spec.ts:28` over its 40 s timeout at 44.1 s under parallel WebGL contention, so Playwright remains at `workers: 1`. Adding a Rust build cache, splitting CI into parallel jobs, or moving wall-clock `@stress` checks off the deploy gate remains open.)*

#### 5. Dual live-snapshot transports duplicate surface area, and byte 71 is full

[worker.ts](../../apps/web/src/worker.ts) emits full JSON snapshots below 32 units ([snapshot.rs](../../crates/sim-core/src/snapshot.rs)) and a 72-byte binary buffer plus 6–8 JSON payloads at 32+ units ([compact_snapshot.rs](../../crates/sim-core/src/compact_snapshot.rs#L20), [worker-frame.ts](../../apps/web/src/lib/worker-frame.ts), [compact-snapshot.ts](../../apps/web/src/lib/compact-snapshot.ts)), branching across seven web files (including [live-frame.ts](../../apps/web/src/lib/live-frame.ts)) and browser test polling even though every 1914 battle already exercises the compact path. Inside [compact_layout.rs](../../crates/sim-core/src/compact_layout.rs), all 8 bits of byte 71 are occupied (morale 3 bits, prone 1, injury 2, bleeding 1, crewing mount 1), and kneeling already uses `flags` bit 5, leaving 2 spare flag bits.

#### 6. Specific code and workflow defects

- **Pages workflow missed the Sprint G toolchain-pin fix (`TOOL-1`):** [verify.yml](../../.github/workflows/verify.yml) runs `rustup toolchain install` and asserts `rustc` matches [rust-toolchain.toml](../../rust-toolchain.toml) (`1.99.1`), whereas [pages.yml](../../.github/workflows/pages.yml#L44-L49) was not updated to match.
- **Visible enemies expose internal state under fog of war:** [snapshot.rs](../../crates/sim-core/src/snapshot.rs#L48) and `unit_inventory_if_changed` ([frame.rs](../../crates/sim-core/src/battle/frame.rs#L142)) gate inventory on visibility rather than ownership/faction. Keeping sibling-friendly inventory inspectable is covered by [fog.rs](../../crates/sim-core/tests/fog.rs), but the same check leaks exact inventory for visible *hostiles*; both `snapshot.rs` and [compact_snapshot.rs](../../crates/sim-core/src/compact_snapshot.rs#L73) also emit exact sustainment, mobility factor, shot counts, HP, and internal `behavior` for visible enemies.
- **Lint-allowance creep resumed during Sprint G:** [2026-12-06-code-health-review.md](2026-12-06-code-health-review.md) closes `SMELL-1` citing 5 justified allowances, while `f002c5e` has 9 `#[allow(...)]` attributes in non-test Rust code—4 without inline reasons right on the attribute (`#[allow(clippy::too_many_arguments)]` on 9-argument `plan_shot` at [timing.rs](../../crates/sim-core/src/aim/timing.rs#L321-L322), and three `#[allow(dead_code)]` dimension fields reserved for future terrain collision at [melee.rs](../../crates/sim-core/src/definitions/melee.rs#L37-L55)).

### Low

- **Local copy-paste:** The `form.slot` branch in [decisions/mod.rs](../../crates/sim-core/src/decisions/mod.rs#L309) repeats the move-to-slot behavior block three times and the hold behavior block twice; [client.ts](../../apps/web/src/lib/client.ts#L81-L168) repeats the same 10-second timeout promise wrapper four times (`validate`, `analyze`, `issueOrder`, `checkOrder`).
- **Unreferenced assets / heavy binary in Git:** `assets/sprites/1914/` (sprite sheets, previews, and 632 lines of Python generation scripts) has zero references from `apps/web` or `crates/`. `docs/screenshots/skirmish.gif` occupies 1.8 MB in Git.
- **Minor comment drift:** [scenario-library.ts](../../apps/web/src/lib/scenario-library.ts#L5) still states `v1-v6` (now v1–v7 → v8), `Unit::def` in [unit/mod.rs](../../crates/sim-core/src/unit/mod.rs) mentions prone but omits kneeling, the [melee.rs](../../crates/sim-core/src/definitions/melee.rs) header still says the legacy `rifle` has no `MeleeSpec`, and [crates/sim-bench/src/main.rs](../../crates/sim-bench/src/main.rs) omits `mg-study` from its module header.

## Strengths worth preserving

- **Minimal dependencies:** Only `pixi.js` and `svelte` at web runtime; `serde` / `serde_json` (plus optional `ts-rs`) in `sim-core`; thin WASM glue in [crates/sim-wasm/src/lib.rs](../../crates/sim-wasm/src/lib.rs).
- **Enforced boundaries:** ESLint isolates WASM to `worker.ts`, Worker construction to `client.ts`, and rendering to snapshot-only PixiJS modules; `crates/sim-core/tests/boundaries.rs` keeps `sim-core` browser-independent.
- **Single-source contracts:** `ts-rs` exports plus `COMPACT_LAYOUT`, plan limits, and [viewer_policy.rs](../../crates/sim-core/src/viewer_policy.rs) prevent silent Rust/TS drift.
- **Lean frontend:** 15,009 non-generated lines across 89 files, shared `LiveBattle` Svelte 5 runes controller, and well-scoped PixiJS layers.
- **Core simulation invariants:** Fixed 20 Hz step, no battle RNG inside `decisions/`, single visibility computation per published `ViewerFrame`, and zero-cost bypasses for unused subsystems.

## Recommended next steps (prioritized)

1. **Follow-up CI hardening:** Mirror `verify.yml`'s `rustup toolchain install` check into [pages.yml](../../.github/workflows/pages.yml). If CI times keep growing, split `Verify` into parallel jobs (Rust, web build/lint/check, Playwright) and evaluate moving wall-clock `@stress` and `bench:rust` checks off the blocking Pages gate (noting [ADR 0006](../decisions/0006-automated-verification-and-ci.md) would need an amendment).
2. **Standardize on one live snapshot wire path:** Always publish `compactSnapshot` for live battles and drop the `< 32`-unit full-JSON Worker branch; when next altering the layout, widen the stride instead of overloading more flag bits.
3. **Eliminate `Doctrine` mirroring:** Use a small declarative Rust macro across `apply_overrides`, `apply_with_provenance`, and `DoctrineProvenance::game_default`, delegate `resolve_unit_doctrine` to `resolve_group_doctrine`, and replace the manual optimistic mirror (and `MAX_GROUP_WALK`) in [doctrine.ts](../../apps/web/src/lib/doctrine.ts).
4. **Retire legacy pre-1.0 baggage (requires owner approval per ADR 0007):** Decide whether unreleased schemas v1–v7 (and 1,013 lines of migration specs) still need live support, and consider moving `INFANTRY_SPEC` onto `AimSkill` (fingerprint refresh) so production has one infantry firing pipeline.
5. **Measure complexity by coupling, not line caps alone:** Keep cleanup PRs separate from feature sprints, and avoid splitting files slightly over cap (`formations/mod.rs` 528 lines, `melee/mod.rs` 502) or large Rust test files purely for line-count compliance.

## Verification (10 December 2026)

Checked against `ce05f63` (PR #28 merged; same tree as `71b3f78`). Method: code reading plus one local run of `npm run bench:rust`. Browser suites were not re-run.

### Confirmed findings

| Finding | Result |
| --- | --- |
| 6. `pages.yml` toolchain | Confirmed. Its step is named "Install pinned Rust toolchain" but only prints `rustc --version`; it neither installs the pinned channel nor checks it. |
| 6. Fog of war | Confirmed, and players can see it. [LiveUnitStatus.svelte](../../apps/web/src/components/skirmish/LiveUnitStatus.svelte#L121) shows inventory, sustainment and mobility for any inspected unit, so clicking a visible enemy reveals them. The nutrition and hydration shortage flags in the compact record leak too. No test asserts that hostile data is exposed, so the fix adds tests without editing any. |
| 6. Lint allowances | Confirmed: 9 `#[allow]` in non-test code, 8 in `sim-core` and 1 in `sim-bench`. The three `dead_code` allowances in `melee.rs` have a comment on the line above, just not on the attribute. |
| 3. `Doctrine` mirroring | Confirmed: 23 fields, mirrored by hand in `doctrine.rs`, `inherit.rs`, `doctrine.ts`, and `doctrine-overrides.ts`. `MAX_GROUP_WALK = 8` copies `ENGINE_MAX_GROUP_DEPTH`. |
| 2. `INFANTRY_SPEC` | Confirmed: `aim: None`. (`prone` is set: `INFANTRY_SPEC` overrides `INFANTRY_BASE`'s `None`.) Skirmish places `catalog.units[0]` by default. |
| 5. Dual snapshot paths, byte 71 | Confirmed. |
| 1. `Battle` | Confirmed: 33 fields. |
| Low: copy-paste | Confirmed: the move-to-slot block appears 3 times and the hold block twice in `decisions/mod.rs`; the timeout wrapper appears 4 times in `client.ts`. |
| Low: comment drift | Confirmed, all four. The legacy `rifle` now has a butt-stroke `MeleeSpec` ([weapons.rs](../../crates/sim-core/src/definitions/weapons.rs#L54)). |

### Corrections

- **C1 — The doctrine resolvers are not duplicates.**
  - [`resolve_unit_doctrine`](../../crates/sim-core/src/groups/inherit.rs#L155) applies the *unit's* faction and filters ancestors by it.
  - It also still applies that faction when the unit's group is missing.
  - [`resolve_group_doctrine`](../../crates/sim-core/src/groups/inherit.rs#L127) uses the group's faction and returns the game default when the group is missing.
  - Delegating one to the other would change results for invalid drafts, which Map Maker analyses.
  - Fix: share one private helper that takes the faction and an optional group.
- **C2 — The doctrine mirror must fail to compile when a field is missed.**
  - A macro that only lists field names would silently skip a new field. It must unpack `DoctrineOverrides` completely, with no `..`.
  - On the TS side, [`FIELDS`](../../apps/web/src/lib/doctrine-overrides.ts#L12) promises a stable validation order. Keep the ordered tuple array and add a compile-time check that it covers every key, rather than converting it to an object.
- **C3 — Removing the JSON snapshot path edits many tests.**
  - 11 browser spec files read `type === 'snapshot'`, including `helpers.ts`.
  - [skirmish-transport.spec.ts](../../tests/browser/skirmish-transport.spec.ts#L232) compares the JSON and compact paths, and also guards that target IDs `0x80000002` and `0xffffffff` survive the binary record. Drop only its JSON half and keep the high-ID assertions.
  - Both changes are ADR 0007 checkpoint 4.
- **C4 — Widening the stride to 80 bytes is the wrong fix.**
  - Only the inspector panel reads nutrition, hydration, needs factor, mobility factor, elevation, movement multiplier, protection, and surface; the renderer never does.
  - Moving those 29 bytes to the on-demand inspection reply leaves 43 bytes of data, padded to a 48-byte record with 5 reserved bytes.
  - That frees three flag bits (protection and the two shortages), for 5 spare in all, or 3 once the supply-withheld and HP-withheld flags (bits 6 and 7, remediation PR 1) are counted.
  - `shotsFired` stays in the record: `stress-presets`, `inventory`, `skirmish-live`, and `playback-and-overlays` specs read it without inspecting a unit.
- **C5 — The schema floor deletes less than claimed and touches more.**
  - The 1,013 lines include `schema-v8.spec.ts`, which tests the current schema.
  - `schema-v7.spec.ts` and `schema-v8.spec.ts` also cover heavy-MG authoring, the Officer Mode briefing, and standing plans.
  - Only `library-legacy-v1-v3.spec.ts` and `library-legacy-v4-v6.spec.ts` (554 lines) and the two v6/v7 migration tests can go.
  - Five other files build pre-v8 documents and would need updating: `inventory`, `map-maker`, `skirmish-fog`, `stress-large-battles`, and `library-helpers`.
  - The game is public on GitHub Pages, so players may hold old saves in IndexedDB. Those need a clear "unsupported version" error.
- **C6 — The test builders cannot share one helper.**
  - The 9 `soldier()` copies have different signatures, and some return `Unit` while others return `UnitPlacement`.
  - In-crate tests and integration tests compile separately, and [tests/common/mod.rs](../../crates/sim-core/tests/common/mod.rs) already serves the integration side.
  - Low value; do it only when touching those tests.
- **C7 — Not every study module in `sim-bench` is one-off.** `report1914_variants` is used by [la_ferte_flank.rs](../../crates/sim-bench/tests/la_ferte_flank.rs#L6).
- **C8 — The 1914 art needs no action.** It is registered in [ASSETS.md](../../ASSETS.md) as deferred to an art sprint and not bundled ([ROADMAP.md](../sprints/ROADMAP.md)), and it is 264 KB. Deleting the screenshot GIF would not shrink history.
- **C9 — `bench:rust` is not a check.** See N1.

### New findings

- **N1 — Medium: the benchmark in full verify can never fail.**
  - `npm run verify` runs `bench:rust` (`bench --sweep`) without `--check-budgets`, so its exit code ignores budgets ([main.rs](../../crates/sim-bench/src/main.rs#L54)).
  - A local run on 10 December took 144 s (31 s of it compiling) and printed a `FAIL` row, yet exited 0.
  - In CI that is a few minutes per run that gate nothing.
- **N2 — Medium, unconfirmed: `1914-vaux-loose` over budget once.**
  - The same local run gave worst step 83.09 ms, p99 52.07 ms, and 13 steps over 50 ms, against the 50 ms accepted exception.
  - Phase 43 recorded 46.16 ms worst unloaded.
  - Re-run `npm run bench:rust:check` on a quiet machine before acting on it.
  - Later the same day, inside a full `npm run verify`, the worst step was 48.85 ms (p99 35.83 ms, 0 steps over 50 ms): within the exception, with little margin.
- **N3 — Low: order requests are lost when a battle restarts.**
  - [client.ts](../../apps/web/src/lib/client.ts#L30-L35) drops replies from another battle before matching them to their request, so a reply the Worker sent just before a restart is lost.
  - [worker.ts](../../apps/web/src/worker.ts#L303) also drops commands from old battles without replying.
  - Either way, `issueOrder` and `checkOrder` wait 10 s and fail with a misleading "did not acknowledge" error.
- **N4 — Low: TS doctrine drift is not caught.**
  - `FIELDS` is not checked for completeness, so a new Rust field passes `check:types-sync` without TS validation.
  - No test compares the TS optimistic resolver (`resolve*DoctrineLocal`) with Rust's resolved doctrines.
- **N5 — Low: per-frame work for inspector-only data.**
  - Every compact frame runs a `shot_fraction_t` raycast for each visible own unit with a target ([compact_snapshot.rs](../../crates/sim-core/src/compact_snapshot.rs#L44-L58)).
  - Its result is shown only for the one inspected soldier.
  - C4 removes it.
