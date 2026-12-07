# AGENTS.md — `apps/web`

Area guide for Svelte, TypeScript, Worker, and PixiJS frontend work. Follow root [AGENTS.md](../../AGENTS.md) (including human-approval checkpoints) and [ARCHITECTURE.md](../../ARCHITECTURE.md) first.

## Module ownership

| Path | Responsibility |
| --- | --- |
| `src/worker.ts` | Dedicated simulation Web Worker. Loads generated WASM (`src/generated/wasm/sim_wasm`), owns `WasmBattle` (including presentation-only `setViewer` and tick-boundary `issueOrder`), runs the fixed-step catch-up pump (pacing in `lib/worker-pacing.ts`: 50 ms step, 5-step & 32 ms compute clamp, presentation-only `0.5×`/`1×`/`2×`/`4×` playback speed and Pause-on-first-contact, snapshot-on-publish at ~10 Hz wall clock, behind-target status), switches battles with `>= 32` units to transferable binary `compactSnapshot` frames (each read from one `publish_frame` call, so Rust computes fog visibility once per publish, and parsed by `lib/worker-frame.ts`) + incremental `impacts` + `viewerContacts` + `groups` + `objectives` + `officer` + inspected-unit inventory/contact updates, and handles `WorkerCommand` / `WorkerReply`. |
| `src/lib/worker-pacing.ts` | Worker wall-clock pacing (presentation only): `accrue` (steps owed, capped at 5), `shouldPublish` (every tick below 1×, every two ticks at 1× or while watching for contact, else ~10 Hz), `LagTracker` (behind-real-time indicator), and `StepTimingTracker`. |
| `src/lib/worker-frame.ts` | Parses and frees one Rust compact publish (`readFrame`, `readInspection`) through structural `FrameParts` / `InspectionParts` shapes, so it never imports the WASM bindings. |
| `src/lib/client.ts` | `BattleClient`: sole owner of `new Worker(...)`, request/response timeouts (`validate`, `analyze`, `issueOrder`, and the `checkOrder` dry run), battle ID filtering, viewer switching (`setViewer`), playback speed (`setSpeed`) & Pause-on-contact (`setPauseOnContact`), unit inspection requests, and Worker disposal. |
| `src/lib/compact-snapshot.ts` | Zero-copy `DataView` decoder (`CompactSnapshotView`) for 72-byte/unit transferable binary frames (carrying `impacts`, `viewerContacts`, `groups`, `objectives`, and `officer`); offsets, flag bits, and code tables come from the generated `COMPACT_LAYOUT`, never local copies, and on-demand inspected-unit `UnitSnapshot` reconstruction (including inspected `contacts`, `morale`, and `weapon`). |
| `src/lib/types.ts` | Re-exports generated simulation wire types from `src/generated/sim-types.ts` and defines browser-only contracts (`PlaybackSpeed`, `ScenarioDocument` v8, `WorkerCommand`, `WorkerReply`). Never hand-copy Rust types here. |
| `src/generated/sim-types.ts` | Auto-generated from `crates/sim-core` via `npm run gen:types`. Never edit by hand. |
| `src/generated/wasm/` | Auto-generated WASM bindings from `npm run build` / `npm run dev`. Never edit by hand. |
| `src/lib/battlefield.ts` | `Battlefield`: thin PixiJS presentation facade composing `MapView`, `BattleLayer`, and `EditorOverlay`. Display only — never resolves gameplay. |
| `src/lib/renderer/map-view.ts` | `MapView`: PixiJS application lifecycle, camera pan/zoom/fit, pointer/hover coordinate mapping, static terrain & contour texture caching, and viewport culling bounds. |
| `src/lib/renderer/terrain-painter.ts` | `paintTerrain`: the static terrain texture (surface colours and marks, elevation shading over the simulation's NW-SE triangles, contours and grid with the terrain overlay, obstacles). |
| `src/lib/renderer/unit-textures.ts` | `UnitTextureCache`: procedural unit-role texture synthesizer caching distinct rifleman, squad leader (NCO chevron), and commander/officer (command star & double rim) silhouettes without external art assets. |
| `src/lib/renderer/tactical-layer.ts` | `TacticalLayer`: snapshot-only presentation layer drawing objective zone boundaries, ownership tints, contested rings, live capture progress rings/bars, subtle squad cohesion/leader links, formation facing chevrons, reorganization inertia rings, and synchronized volley flash cues. |
| `src/lib/renderer/mount-painter.ts` | `drawMounts`: heavy MG traverse wedge, crew tethers, sled/tripod/packed body, and live status ring, from snapshots or (before a battle) the scenario's placements. |
| `src/lib/renderer/battle-layer.ts` | `BattleLayer`: procedural unit-role sprites (`UnitTextureCache`), fog-of-war unit hiding, viewport culling and 60 fps interpolation; composes `TacticalLayer`, `OfficerLayer`, `ContactsLayer` and `ImpactEffectsLayer`. Per-soldier view state and status overlays live in `unit-view.ts`. |
| `src/lib/renderer/unit-view.ts` | `UnitView` render state plus pure helpers for sprite/label visibility (fog, viewport, label policy) and batched selection, status (WIA, surrender, broken, pinned, charging, shaken, lightly wounded) and condition-bar overlays. |
| `src/lib/renderer/unit-state.ts` | Pure per-soldier render state from either frame kind (`readUnitState`: position, HP, death, wounds, bleeding, surrender, posture, morale, behavior) and the commander/leader role sets (`unitRoleSets`). |
| `src/lib/renderer/effects-layer.ts` | `ImpactEffectsLayer`: short-lived tracers (only when `origin !== null`), melee slash/parry cues, impact marks and blast rings driven solely by `ImpactEvent`s; exposes `data-rendered-impacts` / `data-active-tracers`. |
| `src/lib/renderer/contacts-layer.ts` | `ContactsLayer`: fog-of-war contact marker layer drawing hollow reported markers with error rings and fading last-known ghosts with age labels from `viewerContacts`. |
| `src/lib/renderer/officer-layer.ts` | `OfficerLayer`: presentation-only Officer Mode overlay drawing the active commander halo, attenuated voice/whistle radii, commander move waypoint, active maneuver & beaten-zone markers, in-transit order arrows with delivery progress, and route chains (via `route-chains.ts`) for active stacked plans (`remainingSteps`) plus the draft-plan preview passed in through `Battlefield.setPlanPreview`; exposes `data-route-chains` / `data-plan-preview-points` / `data-route-step-labels` for tests. |
| `src/lib/renderer/route-chains.ts` | `RouteChainPainter`: dashed route lines through a plan's movement stops with step dots, a ring on the final stop, and pooled step-number labels (`1`, `2`; `B1` for Plan B) kept at constant screen size. |
| `src/lib/renderer/editor-overlay.ts` | `EditorOverlay`: Map Maker gizmos (patrol path, objective zone shapes/selection, resize preview mask, selection outlines, display-binned steep-edge markers, validation issue rings, brush preview). |
| `src/lib/factions.ts` | Faction display helpers (colour hex conversion, lookup, palette generation), unit definition lookup, and setup-screen inventory preview. |
| `src/lib/order-plan.ts` | Pure Officer Mode v2 plan-draft helpers (ADR 0024 §2–§3): `ArmedOrderTool` → squad payload, default step completions, immutable step/branch edits, the squads a plan can wait on (`waitableGroups`, ADR 0024 §2a), experience capacity (`planCaps`, capped by the generated `ORDER_PLAN_LIMITS`), `planOrder` (an empty draft carries a hold payload so Rust can check it), payload labels and route points. No plan validation: Rust owns it, Officer Mode shows the Worker's `checkOrder` refusal (`OfficerOrders.checkPlan`), and Map Maker shows the analysis issues. |
| `src/lib/officer-setup.ts` | Pure Officer Mode briefing helpers: default commander and squad choice per faction, the scenario `officerMode` block, the per-battle commander experience override, and the map-click hint for the armed tool. |
| `src/lib/skirmish-setup.ts` | Pure Skirmish setup helpers: the empty setup scenario for a map, soldier placement with the next free ID, per-soldier patches and doctrine override edits (set/reset/preset), removal, the time-limit field parser, and the battle-clock format. |
| `src/lib/live-frame.ts` | Live-frame helpers shared by Skirmish and Officer Mode: `CompactSnapshotView` from a Worker `compactSnapshot` reply, inspected-soldier live state and inventory-pending flag, and nearest-visible-soldier picking. |
| `src/lib/officer-events.ts` | Pure presentation helper turning `OfficerSnapshot.recentCompliance` / `recentContingencies` (already Commander-POV delayed by Rust) into newest-first readable event-log lines; never re-derives disobedience. |
| `src/lib/doctrine.ts` | Pure presentation helpers for formatting `DoctrineSource` provenance labels, ordering per-faction group trees, filtering acyclic parent options, and providing optimistic effective-doctrine views while Worker analysis is in flight. |
| `src/lib/scenario-library.ts` | IndexedDB scenario library (`2nd-hand-combat` / `scenarios`) and JSON export; every record read or written passes through `parseScenarioDocument`. Stored records are never rewritten by migration. |
| `src/lib/scenario-document.ts` | Portable scenario JSON parsing (`parseScenarioDocument`, 8 MiB `MAX_DOCUMENT_BYTES`): envelope and field-shape checks and in-memory legacy schema migration (v1–v7 → v8; v7 heavy MGs get `rangedIn` from their starting state). Leaves gameplay/field validation (values, enums, ranges) to Rust. |
| `src/lib/doctrine-overrides.ts` | Table-driven type check of partial `DoctrineOverrides` in scenario JSON (one row per field, fixed order, stable messages). Add a row when adding a doctrine field; Rust validates values. |
| `src/lib/editor.ts` | Pure Map Maker core (`EditorSession`, `blankDocument`/`presetDocument`, terrain `paint`, brush strokes, `resizeScenario`, `stepHistory` undo/redo). |
| `src/lib/editor-entities.ts` | Pure Map Maker placements and deletions: soldiers, obstacles, objective zones, heavy MGs (`placeEmplaced`), groups and unit group assignment, and faction removal with dependent cleanup. |
| `src/lib/editor-selection.ts` | Pure Map Maker hit-testing and selection edits: `pickSelection` (soldiers before mounts), drag, per-axis move, and obstacle resize. |
| `src/lib/editor-doctrine.ts` | Pure Map Maker doctrine and command-structure edits: unit/group/faction doctrine overrides and presets, group/faction names, group parent/leader links, objective patches, and the Officer Mode block. |
| `src/App.svelte` | Top-level app shell (Svelte 5 runes): home splash, options, screen transitions, and retained Map Maker session state. |
| `src/components/live-battle.svelte.ts` | `LiveBattle` rune controller shared by Skirmish and Officer Mode: Battlefield and Worker lifecycle, Worker replies, revision-guarded setup analysis, validated start, reset, pause/resume, playback speed, pause-on-contact, viewer switching, soldier inspection and order dispatch. Session (`generation`) and analysis revision tokens drop stale replies. |
| `src/components/Skirmish.svelte` | Skirmish workspace layout and wiring: a `LiveBattle` (paused while the tab is hidden) plus the `skirmish/skirmish-setup.svelte.ts` controller, delegating UI sections to `components/skirmish/`. |
| `src/components/OfficerMode.svelte` | Officer Mode workspace: briefing choices and Commander POV fog lock, a `LiveBattle` (Worker errors mid-battle shown as order errors) and the `officer/officer-orders.svelte.ts` controller, 2IC handover banner and live unit inspection, delegating UI to `components/officer/`. |
| `src/components/officer/` | Officer Mode subcomponents: `OfficerBriefing.svelte` (scenario/faction/commander and its experience/All-seeing opt-in), `OfficerMapFrame.svelte` (battlefield host, POV label, clock, legend, hint, camera and viewer controls), `OfficerCommandPanel.svelte` (squad & voice orders) composing `OfficerHqCard.svelte` (commander status and self-orders) and `OfficerOrderStatus.svelte` (in-transit and active orders), `OfficerPlanBuilder.svelte` (stacked steps and Plan B/C) with `OfficerPlanSteps.svelte` and `PlanConditionField.svelte`, `OfficerEventLog.svelte`, and the `officer-orders.svelte.ts` rune controller (armed tool, target, move route, beaten-zone radius, follow, plan draft and recording, map-click dispatch). Shared card styles live in `src/styles/officer.css`. |
| `src/components/skirmish/` | Focused Skirmish subcomponents: `SkirmishSetupBar.svelte` (camera, map/built-in scenario picker, Open in Map Maker, live fog-of-war viewer selector, time limit, terrain inspector/legend, coordinate deploy), `SkirmishActionBar.svelte` (phase status & battle controls), `SkirmishMapFrame.svelte` (battle clock, battlefield host, legend and hint), `SkirmishUnitEditor.svelte` (selected soldier's doctrine overrides and starting inventory), the `skirmish-setup.svelte.ts` rune controller (setup scenario and source, selection, placement, per-soldier edits, time limit, viewer, start/reset), `LiveUnitStatus.svelte` (live behavior, ready weapon/magazine/reload/bayonet/blade status, terrain, morale/suppression/exertion/stance readout, known contacts with seen/reported provenance/age/hops/error, and inventory readout). |
| `src/components/MapMaker.svelte` | Scenario authoring layout and wiring: tool settings, the Battlefield and screen lifecycle around the `components/maker/` controllers, delegating edits to `lib/editor-*.ts` and UI sections to `components/maker/`. |
| `src/components/maker/` | Map Maker controllers: `maker-session.svelte.ts` (`MakerSession`: session, undo/redo, revision-guarded Worker analysis, selection), `maker-library.svelte.ts` (`MakerLibrary`: IndexedDB save/rename/delete/duplicate, import/export, unsaved-changes guard), `maker-gestures.ts` (canvas gestures, brush strokes, standing-plan step recording) and `maker-edits.ts` (sidebar/selection edit actions). Focused subcomponents: `MakerHeader.svelte` (menu, saved state, undo/redo, save, export, test battle), `MakerGroupPanel.svelte` (selected group: name, parent, leader, doctrine, standing plan), `MakerToolbar.svelte` (tools, soldier type picker, brush/coordinate inputs, terrain inspector/legend), `MakerGroupsPanel.svelte` (per-faction hierarchical group tree), `MakerSelectionPanel.svelte` (selected soldier/faction/obstacle/patrol controls + validation), `MakerSidebar.svelte` (scenario metadata, factions + faction doctrine triggers, groups, map resize, entity lists, library with built-in maps and scenarios), `MakerDialogs.svelte` (rename/delete/unsaved-changes modals), `MakerObjectivePanel.svelte` (selected objective), `MakerEmplacedPanel.svelte` (selected heavy MG: weapon, facing, state, ammo, faction, crew squad), `MakerSoldierCondition.svelte` (MG training, starting condition, illness, officer experience), `MakerStandingPlan.svelte` (group standing plan via `OfficerPlanBuilder` at engine capacity). |
| `src/components/doctrine/MissionDoctrineFields.svelte` | Mission doctrine controls, added in schema v5 (mission, charge distance, bayonet policy, `maxShootersPerTarget`), rendered inside `DoctrineEditor` with provenance badges and `Inherit` resets. |
| `src/components/doctrine/SupplyDoctrineFields.svelte` | Grenade and medical doctrine controls (policies and thresholds) rendered inside `DoctrineEditor`, with provenance badges and `Inherit` resets; bounds from `catalog.doctrineRules`. |
| `src/components/DoctrineEditor.svelte` | Reusable effective-doctrine & override editor (for soldiers, groups, and factions) displaying per-field provenance badges, `Inherit` override-reset buttons, and bounds sourced from `Catalog.doctrineRules`. |
| `src/components/FactionPanel.svelte` | Per-faction roster (with assigned group subtitle when grouped) and add-soldier trigger. |
| `src/components/InventoryDisplay.svelte` | Starting and live soldier inventory, hands, weight/volume, and sustainment readout. |
| `src/components/Results.svelte` | After-action battle results summary. |
| `src/components/UnitPicker.svelte` | Modal unit-type picker for deployment. |
| `src/main.ts`, `src/style.css`, `src/styles/`, `src/maker.css` | Application mount point; `style.css` imports the global and screen styles in `styles/` in cascade order (base, home, battle layout, panels, dialogs, responsive overrides, setup tools, Officer Mode); Map Maker styles. |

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
  - `@stress` (`npm run test:e2e` / `npm run test:browser` / `npm run verify`): long-running 16-soldier preset and 128 × 128 performance/rendering specs, and real-WASM step timing on the *Bois-le-Comte* and *La Ferté* 1914 presets. Tag heavy multi-minute performance checks with `@stress` so `verify:fast` stays fast.
  - **Layout:** one spec per feature, each under ~400 lines (`skirmish-setup`, `skirmish-terrain`, `skirmish-live`, `skirmish-transport`, `skirmish-fog`, `library-persistence`, `library-authoring`, `library-doctrine`, `library-legacy-v1-v3`, `library-legacy-v4-v6`, `stress-presets`, `stress-large-battles`, and the Map Maker, Officer Mode, inventory, playback, schema v7 and schema v8 specs). Shared steps live in `helpers.ts` (Worker observation, Skirmish placement, `expectNoFramesWhilePaused`) and `library-helpers.ts` (legacy fixtures, import and export, `applyAt`, `openFromLibrary`, and raw IndexedDB `storeRecord` / `storedSchemaVersion`).
  - **No fixed sleeps:** wait on a condition (`expect.poll`, `toPass`, a Worker message). To prove a paused battle stays frozen, use `expectNoFramesWhilePaused`, which counts the page's own animation frames. The only `waitForTimeout` calls left are the `@stress` specs' once-a-second throughput samples, which measure wall time on purpose.

## Recipe: wiring a new scenario or doctrine field into the UI and `scenario-library.ts`

1. **Land the Rust contract first** (see [crates/sim-core/AGENTS.md](../../crates/sim-core/AGENTS.md)): add the field in `crates/sim-core/src/types/`, defaults/bounds in `definitions/`, and validation in `validation.rs`.
2. **Regenerate TypeScript types:** Run `npm run gen:types` and confirm `src/generated/sim-types.ts` includes the new field (re-exported by `src/lib/types.ts`). Never hand-edit `generated/sim-types.ts`.
3. **Update parsing and migration (`src/lib/scenario-document.ts`):**
   - If the field requires bumping `schemaVersion`, confirm human approval first ([ADR 0007](../../docs/decisions/0007-agent-workflow-and-human-checkpoints.md)), then update `ScenarioDocument['schemaVersion']` in `src/lib/types.ts` and `parseScenarioDocument` in `src/lib/scenario-document.ts`.
   - Normalize older schema versions **in memory** using `Catalog` defaults without rewriting stored IndexedDB records automatically.
   - Keep TypeScript checks limited to the portable envelope and version migration; let Rust (`validate` / `analyze`) check field values, enums, and gameplay ranges.
4. **Update default scenario builders:**
   - Update `blankDocument` (and any preset copy helpers) in `src/lib/editor.ts`.
   - Update initial Skirmish setup construction (`emptySkirmishScenario` / `withPlacedUnit` in `src/lib/skirmish-setup.ts`) so new setups populate the field from `Catalog` defaults.
5. **Wire UI controls and readouts:**
   - **Doctrine fields:** Add controls in `src/components/DoctrineEditor.svelte`, sourcing min/max/step from `catalog.doctrineRules` rather than duplicating Rust constants, and propagate updates via `onChange(...)`.
   - **Scenario fields:** Add setup/property inputs in the Skirmish components (state in `skirmish/skirmish-setup.svelte.ts`) and/or the Map Maker components. In Map Maker, edit through `MakerSession.edit`/`editScenario`, which push an undoable snapshot and trigger revision-guarded analysis.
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
