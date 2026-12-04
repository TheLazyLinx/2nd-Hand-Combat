# AGENTS.md — `apps/web`

Area guide for Svelte, TypeScript, Worker, and PixiJS frontend work. Follow root [AGENTS.md](../../AGENTS.md) (including human-approval checkpoints) and [ARCHITECTURE.md](../../ARCHITECTURE.md) first.

## Module ownership

| Path | Responsibility |
| --- | --- |
| `src/worker.ts` | Dedicated simulation Web Worker. Loads generated WASM (`src/generated/wasm/sim_wasm`), owns `WasmBattle` (including presentation-only `setViewer` and tick-boundary `issueOrder`), runs the fixed-step catch-up pump (50 ms step, 5-step & 32 ms compute clamp, presentation-only `0.5×`/`1×`/`2×`/`4×` playback speed and Pause-on-first-contact, snapshot-on-publish at ~10 Hz wall clock, behind-target status), switches battles with `>= 32` units to transferable binary `compactSnapshot` frames + incremental `impacts` + `viewerContacts` + `groups` + `objectives` + `officer` + inspected-unit inventory/contact updates, and handles `WorkerCommand` / `WorkerReply`. |
| `src/lib/client.ts` | `BattleClient`: sole owner of `new Worker(...)`, request/response timeouts (`validate`, `analyze`, `issueOrder`), battle ID filtering, viewer switching (`setViewer`), playback speed (`setSpeed`) & Pause-on-contact (`setPauseOnContact`), unit inspection requests, and Worker disposal. |
| `src/lib/compact-snapshot.ts` | Zero-copy `DataView` decoder (`CompactSnapshotView`) for 72-byte/unit transferable binary frames (carrying `impacts`, `viewerContacts`, `groups`, `objectives`, and `officer`; byte 71 = morale state + prone bit) and on-demand inspected-unit `UnitSnapshot` reconstruction (including inspected `contacts`, `morale`, and `weapon`). |
| `src/lib/types.ts` | Re-exports generated simulation wire types from `src/generated/sim-types.ts` and defines browser-only contracts (`PlaybackSpeed`, `ScenarioDocument` v6, `WorkerCommand`, `WorkerReply`). Never hand-copy Rust types here. |
| `src/generated/sim-types.ts` | Auto-generated from `crates/sim-core` via `npm run gen:types`. Never edit by hand. |
| `src/generated/wasm/` | Auto-generated WASM bindings from `npm run build` / `npm run dev`. Never edit by hand. |
| `src/lib/battlefield.ts` | `Battlefield`: thin PixiJS presentation facade composing `MapView`, `BattleLayer`, and `EditorOverlay`. Display only — never resolves gameplay. |
| `src/lib/renderer/map-view.ts` | `MapView`: PixiJS application lifecycle, camera pan/zoom/fit, pointer/hover coordinate mapping, static terrain & contour texture caching, and viewport culling bounds. |
| `src/lib/renderer/unit-textures.ts` | `UnitTextureCache`: procedural unit-role texture synthesizer caching distinct rifleman, squad leader (NCO chevron), and commander/officer (command star & double rim) silhouettes without external art assets. |
| `src/lib/renderer/tactical-layer.ts` | `TacticalLayer`: snapshot-only presentation layer drawing objective zone boundaries, ownership tints, contested rings, live capture progress rings/bars, subtle squad cohesion/leader links, formation facing chevrons, reorganization inertia rings, and synchronized volley flash cues. |
| `src/lib/renderer/battle-layer.ts` | `BattleLayer`: procedural unit-role sprites (`UnitTextureCache`), fog-of-war unit hiding, batched HP/morale/charge/selection overlays, viewport culling, 60 fps interpolation, composed `TacticalLayer`, `OfficerLayer`, and `ContactsLayer`, and short-lived tracers (only when `origin !== null`), melee slash/parry cues, and impact marks/blast rings driven solely by `ImpactEvent`s. |
| `src/lib/renderer/contacts-layer.ts` | `ContactsLayer`: fog-of-war contact marker layer drawing hollow reported markers with error rings and fading last-known ghosts with age labels from `viewerContacts`. |
| `src/lib/renderer/officer-layer.ts` | `OfficerLayer`: presentation-only Officer Mode overlay drawing the active commander halo, attenuated voice/whistle radii, commander move waypoint, active maneuver & beaten-zone markers, and in-transit order arrows with delivery progress from `OfficerSnapshot`. |
| `src/lib/renderer/editor-overlay.ts` | `EditorOverlay`: Map Maker gizmos (patrol path, objective zone shapes/selection, resize preview mask, selection outlines, display-binned steep-edge markers, validation issue rings, brush preview). |
| `src/lib/factions.ts` | Faction display helpers (colour hex conversion, lookup, palette generation), unit definition lookup, and setup-screen inventory preview. |
| `src/lib/doctrine.ts` | Pure presentation helpers for formatting `DoctrineSource` provenance labels, ordering per-faction group trees, filtering acyclic parent options, and providing optimistic effective-doctrine views while Worker analysis is in flight. |
| `src/lib/scenario-library.ts` | IndexedDB scenario library (`2nd-hand-combat` / `scenarios`), 8 MiB JSON import/export, portable envelope validation, and in-memory legacy schema migration (v1–v5 → v6). Leaves gameplay/field validation to Rust. |
| `src/lib/editor.ts` | Pure Map Maker helpers (`EditorSession`, `blankDocument`, terrain `paint`, brush strokes, hit-testing, group/unit/entity mutations, `resizeScenario`, undo/redo snapshots). |
| `src/App.svelte` | Top-level app shell (Svelte 5 runes): home splash, options, screen transitions, and retained Map Maker session state. |
| `src/components/Skirmish.svelte` | Skirmish workspace orchestrator (Worker lifecycle, preset/library loading, deployment, effective doctrine display & per-soldier overrides, live battle state) delegating UI sections to `components/skirmish/`. |
| `src/components/OfficerMode.svelte` | Officer Mode v1 workspace orchestrator (built-in & saved scenario briefing, faction/commander selection, opt-in All-seeing toggle defaulting off, Commander POV fog lock, click-to-move/order dispatch, 2IC handover banner, and live unit inspection) delegating command controls to `components/officer/OfficerCommandPanel.svelte`. |
| `src/components/skirmish/` | Focused Skirmish subcomponents: `SkirmishSetupBar.svelte` (camera, map/built-in scenario picker, Open in Map Maker, live fog-of-war viewer selector, time limit, terrain inspector/legend, coordinate deploy), `SkirmishActionBar.svelte` (phase status & battle controls), `LiveUnitStatus.svelte` (live behavior, ready weapon/magazine/reload/bayonet/blade status, terrain, morale/suppression/exertion/stance readout, known contacts with seen/reported provenance/age/hops/error, and inventory readout). |
| `src/components/MapMaker.svelte` | Scenario authoring orchestrator (session, undo/redo, Worker analysis, library persistence, group & doctrine override editing, canvas gestures) delegating UI sections to `components/maker/`. |
| `src/components/maker/` | Focused Map Maker subcomponents: `MakerToolbar.svelte` (tools, soldier type picker, brush/coordinate inputs, terrain inspector/legend), `MakerGroupsPanel.svelte` (per-faction hierarchical group tree), `MakerSelectionPanel.svelte` (selected soldier/group/faction/obstacle/patrol controls + validation), `MakerSidebar.svelte` (scenario metadata, factions + faction doctrine triggers, groups, map resize, entity lists, library with built-in maps and scenarios), `MakerDialogs.svelte` (rename/delete/unsaved-changes modals). |
| `src/components/doctrine/MissionDoctrineFields.svelte` | Schema v5 doctrine controls (mission, charge distance, bayonet policy, `maxShootersPerTarget`) rendered inside `DoctrineEditor` with provenance badges and `Inherit` resets. |
| `src/components/DoctrineEditor.svelte` | Reusable effective-doctrine & override editor (for soldiers, groups, and factions) displaying per-field provenance badges, `Inherit` override-reset buttons, and bounds sourced from `Catalog.doctrineRules`. |
| `src/components/FactionPanel.svelte` | Per-faction roster (with assigned group subtitle when grouped) and add-soldier trigger. |
| `src/components/InventoryDisplay.svelte` | Starting and live soldier inventory, hands, weight/volume, and sustainment readout. |
| `src/components/Results.svelte` | After-action battle results summary. |
| `src/components/UnitPicker.svelte` | Modal unit-type picker for deployment. |
| `src/main.ts`, `src/style.css`, `src/maker.css` | Application mount point, global/Skirmish styles, and Map Maker styles. |

## Enforced ESLint boundaries

Module boundaries are enforced by [eslint.config.js](../../eslint.config.js) (`npm run lint:web`) and covered by regression tests in [tests/boundaries.test.mjs](../../tests/boundaries.test.mjs) (`npm run test:boundaries`):

- **WASM isolation:** Only `apps/web/src/worker.ts` may import `generated/wasm/sim_wasm*`.
- **Worker isolation:** No module outside `worker.ts` may import `worker.ts` directly; UI code talks to the Worker only through `BattleClient`.
- **Single Worker factory:** Only `apps/web/src/lib/client.ts` (`BattleClient`) may invoke `new Worker(...)`.
- **Worker purity:** `apps/web/src/worker.ts` cannot import `pixi.js`, `svelte`, `components/*`, `lib/battlefield*`, `lib/renderer/*`, or `lib/client*`.
- **Renderer purity:** `apps/web/src/lib/battlefield.ts` and `apps/web/src/lib/renderer/*.ts` are snapshot-only presentation; they cannot import `svelte`, `lib/client`, `components/*`, `worker.ts`, or generated WASM.
- **No duplicated simulation rules:** Rendering never resolves hits, movement, sight, or victory, and TypeScript never duplicates Rust gameplay validation.

## Formatting, linting, typechecking, and Svelte 5 rules

- **Prettier:** Run `npm run fmt:web` after editing web/script/test files (`npm run fmt:web:check` in verification). Uses `prettier-plugin-svelte`, `printWidth: 100`, single quotes, trailing commas.
- **ESLint:** `npm run lint:web` runs with `--max-warnings=0`. Fix root causes instead of disabling rules.
- **Type checks:** `npm run check` runs `svelte-check` on `apps/web` and `tsc -p apps/web/tsconfig.worker.json`. Note: `npm run check` requires generated WASM bindings produced by `npm run build` or `npm run dev`.
- **Contract sync:** `npm run check:types-sync` fails if `src/generated/sim-types.ts` differs from `crates/sim-core`. Run `npm run gen:types` after any Rust wire-type edit.
- **Svelte 5 runes ([ADR 0005](../../docs/decisions/0005-svelte-5-runes-migration.md)):** Every component in `apps/web/src` uses Svelte 5 runes (`$props`, `$state`, `$state.raw`, `$derived`, `$effect`), with zero `export let` or `$:` syntax. Use `$state.raw` for plain domain objects passed to `structuredClone` or `postMessage` (avoiding Svelte proxy clone errors). Keep files focused (under ~400 lines where practical) with a short header comment stating ownership.
- **Browser tests (`tests/browser/*.spec.ts`, Playwright desktop Chromium, real Worker/WASM path):**
  - `@smoke` (`npm run test:browser:smoke`, part of `npm run verify:fast`): fast end-to-end checks across Skirmish, doctrine, inventory, Map Maker, and persistence.
  - Non-`@stress` (`npm run test:e2e:fast` / `npm run test:browser:fast`): full functional browser suite excluding long performance stress runs.
  - `@stress` (`npm run test:e2e` / `npm run test:browser` / `npm run verify`): long-running 16-soldier preset and 128 × 128 performance/rendering specs. Tag heavy multi-minute performance checks with `@stress` so `verify:fast` stays fast.

## Recipe: wiring a new scenario or doctrine field into the UI and `scenario-library.ts`

1. **Land the Rust contract first** (see [crates/sim-core/AGENTS.md](../../crates/sim-core/AGENTS.md)): add the field in `crates/sim-core/src/types/`, defaults/bounds in `definitions/`, and validation in `validation.rs`.
2. **Regenerate TypeScript types:** Run `npm run gen:types` and confirm `src/generated/sim-types.ts` includes the new field (re-exported by `src/lib/types.ts`). Never hand-edit `generated/sim-types.ts`.
3. **Update persistence and migration (`src/lib/scenario-library.ts`):**
   - If the field requires bumping `schemaVersion`, confirm human approval first ([ADR 0007](../../docs/decisions/0007-agent-workflow-and-human-checkpoints.md)), then update `ScenarioDocument['schemaVersion']` in `src/lib/types.ts` and `parseScenarioDocument` in `src/lib/scenario-library.ts`.
   - Normalize older schema versions **in memory** using `Catalog` defaults without rewriting stored IndexedDB records automatically.
   - Keep TypeScript checks limited to the portable envelope and version migration; let Rust (`validate` / `analyze`) check field values, enums, and gameplay ranges.
4. **Update default scenario builders:**
   - Update `blankDocument` (and any preset copy helpers) in `src/lib/editor.ts`.
   - Update initial Skirmish setup construction in `src/components/Skirmish.svelte` so new setups populate the field from `Catalog` defaults.
5. **Wire UI controls and readouts:**
   - **Doctrine fields:** Add controls in `src/components/DoctrineEditor.svelte`, sourcing min/max/step from `catalog.doctrineRules` rather than duplicating Rust constants, and propagate updates via `onChange(...)`.
   - **Scenario fields:** Add setup/property inputs in `src/components/Skirmish.svelte` and/or `src/components/MapMaker.svelte`. In Map Maker, push an undoable snapshot and trigger revision-guarded `client.analyze(...)`.
   - **Live readouts / rendering:** Display snapshot values in `Skirmish.svelte`, `InventoryDisplay.svelte`, `Results.svelte`, or pass them to `Battlefield` without computing simulation rules on the main thread.
6. **Add real-browser tests:** Add Playwright tests in `tests/browser/` verifying UI editing, IndexedDB/JSON round-trip (including legacy schema migration when relevant), and observable Worker/WASM behavior.
7. **Format and verify:** Run `npm run fmt:web`, then `npm run verify:fast` (and `npm run verify` before merging).

## Useful commands

```sh
npm run dev              # Build dev WASM and start Vite dev server
npm run build            # Build release WASM and production bundle in dist/
npm run fmt:web          # Format web, scripts, and tests with Prettier
npm run fmt:web:check    # Check formatting
npm run lint:web         # ESLint with boundary rules (--max-warnings=0)
npm run test:boundaries  # Regression tests for ESLint boundary rules
npm run check            # svelte-check + Worker TypeScript check (needs built WASM)
npm run check:types-sync # Verify generated TS types match crates/sim-core
npm run test:e2e:fast    # Build + non-@stress Playwright browser tests
npm run verify:fast      # Fast full-stack verification (run on every change)
npm run verify           # Full pre-merge verification (including @stress tests)
```
