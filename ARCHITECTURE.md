# Architecture

Status: committed direction and current Skirmish implementation, with future choices identified below.

Source: Game Architecture Options planning discussion, 30 October 2026. The final Rust/WebAssembly direction supersedes the earlier proposal to start the simulation in TypeScript and migrate later. Supporting tools below reflect the latest recommended baseline; preferences and unresolved choices are identified separately.

## Committed direction

- The game runs in a browser from a normal link, including a link on a CV.
- Visitors do not install software, run commands, or launch a downloaded executable.
- Use Rust compiled to WebAssembly for gameplay simulation from the beginning.
- Use TypeScript for presentation, browser integration, and player input.
- Keep simulation, decision-making, rendering, and interface responsibilities separate.
- Build a small first playable game while preserving practical extension points.

## Technical baseline

| Responsibility | Baseline |
| --- | --- |
| Simulation | Rust |
| Browser execution | WebAssembly |
| Rust/browser bindings | wasm-bindgen and wasm-pack |
| Browser application | TypeScript |
| 2D rendering | PixiJS, initially WebGL |
| Menus and doctrine editor | Svelte |
| Builds | Vite and Cargo |
| Simulation execution | One dedicated Web Worker, initially single-threaded |
| Local persistence | IndexedDB scenario library and versioned JSON import/export |
| Verification | Native Rust simulation tests and browser integration tests |

Static hosting is the intended deployment model. `.github/workflows/pages.yml` builds `dist/` with the same pinned toolchain, checksum-verified `wasm-pack`, and Rust build cache as `verify.yml` (the shared `.github/actions/rust-setup`), sets the Vite base path via `VITE_BASE_PATH` for the GitHub Pages project site, and deploys on pushes to `main` after `Verify` passes (Cloudflare Pages or another static host remains possible from `dist/`). The initial combat simulation runs on the visitor's device and does not require a simulation server or account system. First-load size and initialization time matter because opening the link is the entry experience.

## Ownership and boundaries

| Module | Responsibility |
| --- | --- |
| Game shell | Splash screen, settings, mode selection, setup, and results |
| Scenario layer | Map, seed, factions, starting units, equipment, doctrines, restrictions, and victory conditions |
| Doctrine and decisions | Interpret observations and configured rules; produce intentions |
| Simulation core | Own authoritative world state; execute movement, navigation, combat, damage, and terrain interactions |
| Browser adapter | Load the Rust engine and exchange commands, snapshots, events, and results |
| Renderer | Display simulation snapshots, terrain, sprites, effects, and camera views |
| Persistence | Store and load versioned scenarios, doctrine definitions, and later progress data |

The renderer does not determine hits, casualties, movement outcomes, or victory. The simulation owns those outcomes.

Keep the Rust simulation core independent of browser APIs, WebAssembly bindings, PixiJS, and Svelte. A separate WASM adapter exposes it to the browser. The same core must be usable in native headless tests and benchmarks.

Keep perception, doctrine evaluation, and intentions separate from the movement and weapon systems that execute intentions. Future manual or external controllers can use that boundary without replacing combat mechanics.

## Data and execution

- Use entity IDs and composable, data-oriented state rather than a deep soldier/vehicle class hierarchy.
- Separate static equipment and doctrine definitions from changing unit state. Inventory and needs belong to units, separate from perception; decisions choose actions and execution applies them.
- Use faction IDs rather than a fixed two-team boolean; the MVP still presents only two teams.
- Use a fixed simulation timestep independent of rendering frequency.
- Use seeded randomness to support repeatable scenarios and doctrine comparisons. Cross-platform determinism still requires verification.
- Keep world coordinates separate from screen pixels.
- Let map generators and future importers produce a common map representation.
- Let every game mode produce a common scenario for the same simulation.
- Exchange bulk commands and compact snapshots across the Rust/JavaScript and Worker boundaries. Avoid per-entity calls each frame.
- Start with ordinary messages and compact buffers. Shared memory and additional simulation threads are later options.

## Current implementation

- `crates/sim-core` is browser-independent Rust (enforced by `crates/sim-core/tests/boundaries.rs`). It owns scenario validation and analysis, recursive unit groups and hierarchical doctrine resolution (`groups/`), curated doctrine presets (`definitions/presets.rs`), contact sharing along the group tree (`sharing.rs`), presentation-only fog-of-war snapshot filtering (`fog/`), terrain queries (with 8×8 coarse height/obstacle/surface chunk bounds), uniform spatial-grid queries (`spatial.rs`), perception, suppression/morale/exertion/stance and physical combat-noise voice attenuation (`morale/`, ADR 0014 & ADR 0021), fire postures (standing, kneeling, prone) and movement under fire (crouched in view, alternating rushes under fire) (`morale/posture.rs`, `morale/approach.rs`, ADR 0025), close combat, bayonets, officer blades, charges, and shock checks (`melee/`, ADR 0015 & ADR 0017), magazines and timed reloading (`magazine.rs`, ADR 0016 & ADR 0017), 1914 squad formations (with formation slots compressed into narrow route corridors and column files kept by side), volley fire, low initiative, and deployment inertia (`formations/`, ADR 0018), beaten-zone/ground fire targeting and known-friendly reticence (`aim/`, ADR 0019), aiming time (cycle, line-up, aim), doctrine fire tempo, fire spread across targets, ranged-in machine-gun sectors, and leader-timed volleys (`aim/`, `formations/`, ADR 0026), territorial objective zones whose time-limit result says whether the winner held or captured them (`objectives/`, ADR 0020), the two-layer wound and combat fitness model (`wounds/`, ADR 0023: hit zones, condition, injury states, bleeding and stabilization; ADR 0031: the first-hit trauma table and timed field dressing), rifle-pit scrapes dug with entrenching tools where doctrine `entrenchOnHold` allows, a per-cell berm tested only by rounds about to strike the man in it (`earthworks/`, ADR 0031 & ADR 0032), regulation doctrine (a charge that waits for fire superiority, the 1906 German and 1914 French drill presets) and provisional national drill and morale distinctions (ADR 0032), crew-served heavy machine guns on physical mounts with crews, heat, jams, capture, and group movement that carries the gun (`mounts/`, ADR 0022), the Officer Mode command system (`orders/`, ADR 0021 & ADR 0024: command delivery, delayed commander intel, 2IC handover, experience-scaled capacity, stacked order queues, Plan B/C contingencies shared with Vanilla standing plans, steps that wait for another squad to reach a step of its plan (the word arriving after the runner delay), and active disobedience), the viewer lock and commander follow (`viewer_policy.rs`), doctrine decisions, inventory and sustainment, movement, 3D dispersion/ballistics and combat, seeded randomness, compact binary snapshot encoding (`compact_snapshot.rs`, with the byte layout defined once in `compact_layout.rs` and exported to TypeScript), and battle results. `Battle::step_with` runs named stages (`battle/step.rs`, `battle/decide.rs`), and staggered cadences share one scheduler (`schedule.rs`). Decisions and item-action selection produce intentions that movement and combat execute. Delivered orders are proposed before the morale gate; disobedience is evaluated from the soldier's own morale, wounds, cover, and leader proximity and never takes a soldier out of cover. Seeded disobedience rolls stay out of decisions: danger-close fire and fire-discipline breaks draw from the battle RNG during execution, and a `Pinned` soldier's per-order obey/disobey verdict is a pure hash of seed, soldier, and order delivery, settled by the orders stage before decisions read it.
- `crates/sim-wasm` adapts `sim-core` for the browser. Catalog, scenario validation/analysis, battle creation, and inspection replies cross the WASM boundary as bulk JSON; stepping advances the battle in batches, and every battle encodes its per-frame unit state as fixed-stride binary `Uint8Array` buffers (`48` bytes/unit, the only live frame format) transferred zero-copy from the Worker alongside incremental `impacts`, `viewerContacts`, `groups`, `objectives`, `officer`, and version-gated inspected-unit inventory and contact updates. Inspector-only fields (terrain, protection, sustainment, mobility) travel in the inspected unit's `UnitContactsUpdate`, not in every record; `ViewerFrame::snapshot()` keeps the JSON `Snapshot` for native tests. `WasmBattle` holds the presentation-only `Viewer` (`allSeeing`, `faction`, `group`, or Officer Mode `commander`) and filters snapshots, compact buffers, impacts, groups, objectives, and unit inspection through Rust without ever passing viewer state into simulation steps. A compact publish is one `publish_frame` call (and an inspect request one `inspect_unit` call) that builds a single `ViewerFrame`, so fog visibility is computed once per publish; in Officer Mode, `WasmBattle::new` binds `Viewer::Commander` automatically, syncs it across 2IC handover, and enforces `allow_all_seeing_viewer: false` through `sim-core`'s `viewer_policy.rs`, so the lock cannot be bypassed from the adapter.
- `apps/web` contains the Svelte 5 runes shell (`Skirmish`, `MapMaker`, and `OfficerMode` alongside focused `components/skirmish/`, `components/officer/`, `components/doctrine/`, and `components/maker/` subcomponents; screen state lives in rune controllers in `.svelte.ts` files: the shared `LiveBattle` battle lifecycle for Skirmish and Officer Mode, plus the setup, order, Map Maker session, library and gesture controllers), the modular PixiJS WebGL battlefield (`lib/battlefield.ts` composing `lib/renderer/{map-view,battle-layer,unit-textures,tactical-layer,officer-layer,contacts-layer,editor-overlay,interaction-overlay}.ts` with procedural unit-role textures, batched HP/morale overlays, objective capture rings, squad cohesion links & formation/volley cues, Officer Mode voice/order/beaten-zone overlays and stacked-plan route chains, fog-of-war contact/ghost markers, and camera viewport culling), one dedicated Worker, and the typed Worker protocol (`apps/web/src/lib/types.ts`). Wire types are generated from `crates/sim-core` via `ts-rs` into `apps/web/src/generated/sim-types.ts` and checked for parity in CI. ESLint boundary rules (`eslint.config.js`, guarded by `tests/boundaries.test.mjs`) keep WASM inside `worker.ts`, Worker construction inside `BattleClient`, and rendering snapshot-only inside `battlefield.ts` and `lib/renderer/`.
- Simulation steps are fixed at 20 Hz, with decisions running on a lower cadence plus event-driven interrupts. The Worker owns presentation-only tactical playback speed (`0.5×`, `1×`, `2×`, `4×`) and optional Pause-on-first-contact without altering simulation steps, builds snapshots only when publishing (~10 Hz wall clock, pause, stop, or terminal result), clamps both catch-up steps (5-step cap) and wall-clock compute per pump, and emits a behind-target status indicator if wall time is clamped, while rendering interpolates presentation independently on the main thread.
- Verification combines native Rust tests, `cargo-deny` dependency policy checks, generated-contract sync checks, boundary and privacy checks, a native benchmark and multi-seed doctrine suite (`crates/sim-bench`), and Playwright browser tests over the real Worker/WASM path (currently targeting desktop Chromium). GitHub Actions runs `.github/workflows/verify.yml` on pull requests and pushes to `main` as parallel Rust, web, build, and sharded Playwright jobs; `.github/workflows/privacy.yml` on every push and pull request; and `.github/workflows/performance.yml` (step-time budgets and `@stress` specs, not blocking) after merges, weekly, and on demand. `.github/workflows/pages.yml` publishes `dist/` to GitHub Pages after `Verify` passes on `main`. See [docs/decisions/](docs/decisions/README.md) for recorded decisions.

Maps consist of row-major surface cells, vertex elevations triangulated along each cell's northwest-to-southeast diagonal, and rectangular solid obstacles with heights relative to ground. Three handcrafted 128 × 80 m map presets and four 384 × 256 m 1914 scenario presets (`catalog().scenarios`: *Bois-le-Comte, 22 August 1914*, *Vaux-sur-Semois, 22 August 1914 (Encounter)*, *La Ferté Ridge, September 1914*, and *Château-Bois Counterattack, September 1914*) ship in the catalog. Shared Rust terrain queries own physical sight, directional shot exposure, vegetation spotting, swept-radius traversal, and segment travel time; the renderer only presents terrain and live status. See [TERRAIN.md](TERRAIN.md) for rules and tuning.

Navigation plans deterministic weighted routes from terrain travel times and each unit's observed and remembered threats, without reading unseen enemy positions. Movement spends the fixed-step time budget scaled uniformly by load and needs without changing route topology. Combat resolves post-movement visibility, per-tick item/weapon actions, and simultaneous fire and damage against a shared pre-fire reveal state.

Soldier inventory uses bounded weight and stowed volume, starting equipment from the Rust catalog, and at most one action per soldier per tick. Catalog initialization and snapshots carry inventory state in bulk. Scenario schema version 9 consolidates optional recursive `groups`, faction/group/unit partial `doctrine` overrides (including Sprint D `mission`, `chargeDistance`, `bayonet`, `maxShootersPerTarget` and Sprint E `formation`, `formationSpacing`, `formationOverCover`, `fireDiscipline`, `initiative`, `deploymentInertia`, `fireAtSuspected`, and Sprint F `firePosture`, `fireWhileRushing`, and the `holdFire` fire discipline, and Sprint G `fireTempo` and `tempoLatitude`, and H5 `chargeTrigger` and `entrenchOnHold`, ADR 0032), unit `group` links, custom loadouts, territorial `objectiveZones`, optional `officerMode` setup defaults, and Sprint F's optional `emplacedWeapons` (with Sprint G `rangedIn`), unit `proficiencies`/`startingCondition`/`nonBattleCondition`/`officerExperience`, and group `standingPlan`; before beta, documents from older versions are listed as unsupported rather than converted (see [MAP_MAKER.md](MAP_MAKER.md)), without an IndexedDB schema change, and Rust resolves each soldier's effective doctrine once at `Battle::new` and in `analyze_scenario` with per-field provenance. See [INVENTORY.md](INVENTORY.md) and [MAP_MAKER.md](MAP_MAKER.md).

Initialization delivers static maps, surface definitions, item/weapon definitions, and editor limits in one catalog payload. Bulk Rust scenario analysis supplies cell readouts, located issues, and start readiness; structurally safe drafts may hold editable layout errors, while malformed structures are rejected before terrain queries. Revision tokens guard asynchronous editor analysis replies. Snapshots carry live unit state and terrain status without repeating static map geometry, and the PixiJS renderer caches static terrain presentation separately from snapshots.

Map Maker edits portable scenario documents independently from live simulation state. TypeScript owns authoring, undo/redo history, IndexedDB storage, and JSON import/export; Rust owns map and scenario validity. Skirmish runs detached scenario copies, screen transitions dispose the active Worker and renderer, and returning from an editor test restores the retained editor session. See [MAP_MAKER.md](MAP_MAKER.md).

## Open choices and deferred work

- Whether future division-scale dense combat (> 1,000 close-contact units) warrants hierarchical pathfinding, visibility caching, or formation aggregation; Phase 6 profiling confirmed componentized `Vec<Unit>` plus packed 32-byte `SpatialEntry` grids are sufficient without a third-party ECS crate (see [ADR 0008](docs/decisions/0008-scaling-spatial-grid-and-storage-layout.md)).
- Final doctrine evaluation algorithm, rule conflicts, inheritance, and editor detail.
- Future timestep, multi-day time compression, real-world sustainment rates, snapshot representation, and persistence schema beyond the current slice (proposed direction in [ADR 0013](docs/decisions/0013-time-compression-for-multi-day-sequences.md)).
- Kilometre-scale world/terrain representation, air altitude, and recalibration of Phase 9 provisional ranges/dispersion beyond the current small grids (proposed direction in [ADR 0012](docs/decisions/0012-world-scale-and-terrain-resolution.md)).
- Replay determinism, recording format, and seeking.
- Alternative static hosts (GitHub Pages is active via `.github/workflows/pages.yml`), dependency versions, and supported browser/device matrix.

Do not implement campaign services, map importers, multiplayer, LLM integration, terrain deformation, or large-scale simulation machinery merely to preserve the possibility of adding them.

Related: [scope](SCOPE.md), [scale](SCALE.md), [MVP](MVP.md), [dream goals](DREAM_GOALS.md), [improvement plan](IMPROVEMENT_PLAN.md), [ADRs](docs/decisions/README.md).
