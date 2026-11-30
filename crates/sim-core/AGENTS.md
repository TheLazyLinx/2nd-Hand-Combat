# AGENTS.md — `crates/sim-core`

Area guide for Rust simulation work. Follow root [AGENTS.md](../../AGENTS.md) (including human-approval checkpoints) and [ARCHITECTURE.md](../../ARCHITECTURE.md) first.

## Module ownership

| Path | Responsibility |
| --- | --- |
| `src/types/` | Public wire data structures (`mod.rs`, `map.rs`, `doctrine.rs`, `inventory.rs`, `scenario.rs`, `snapshot.rs`), typed wire enums (`Behavior` including morale `pinned`/`routing`/`surrendered`/`fled` and melee `charging`/`melee`, `ResultReason` including `rout`, `MoraleStateKind`, `Stance`, `IssueSeverity`, `IssueCode`, `ItemCategory`, `ItemUseKind`, `ImpactSource`, `ImpactKind`, `DoctrineSource`, `ContactSource`, `Viewer`), `DoctrineOverrides`, `DoctrineProvenance`, `GroupDefinition`, `ContactSnapshot`, `ViewerContact`, `UnitContactsUpdate` (with optional inspected `morale` and `weapon`), `MoraleSnapshot`, `WeaponStatusSnapshot`, `ImpactEvent` (optional `origin`), `serde` + `ts-rs` export (`export_typescript_types`), and JSON-vs-TS contract parity tests (`ts_export_tests`). |
| `src/battle.rs` | `Battle` orchestrator: validates scenarios and resolves flat unit doctrines on `Battle::new`, owns unit list, tick counter, seeded RNG, rolling bounded `recent_impacts`, `acting_leader(group_id)`, fixed-step `step()` pipeline (sustainment & stance transitions → perception & group contact sharing → morale stage → decisions behind the morale gate → movement → combat/item actions → results), `stop()`, and viewer-filtered read-only snapshot/compact/impact/contact projections (`snapshot_for_viewer`, `write_compact_units_for_viewer`, `impacts_since_for_viewer`, `viewer_contacts`). |
| `src/magazine.rs` | Magazines and reloading (ADR 0016 §3, ADR 0017 §4): loaded rounds, battle-start fill, spending, reload planning (single rounds, uninterruptible revolver sequence, clips) and application; magazine-less weapons are legacy-identical. |
| `src/melee/` | Close combat and the bayonet (ADR 0015): `MeleeState`, effective melee/bayonet specs (`melee_spec`, `fixed_bayonet`, `unfixed_bayonet`), `query_radius` (`0.0` disables melee in legacy battles), post-movement `update_contacts` (contact, pairing, initiative, disengagement free strikes, charge arrival), `strike_probability` (`A / (A + D / n)`), `strike.rs` (`resolve_strike`), `blade.rs` (officer blades and weapon switching, ADR 0017), and `tests.rs`; reach is derived from real weapon lengths (ADR 0017 §8). |
| `src/morale/` | Suppression, morale, exertion, and stance (ADR 0014): `mod.rs` (`MoraleState`, hysteresis `Band`, live `shooter_modifiers`, `cooldown_multiplier`, `movement_factor`, stance transitions swapping `Unit::def` to the prone posture spec), `system/` (`mod.rs` `MoraleSystem` per-tick stage; `casualty.rs` thresholded friendly-casualty shock (notice radius, optional own-group-only notice, decaying recent losses, light vs surge shock); `inputs.rs` leadership, cohesion, cover, flanking/outnumbering, cornered check; `latch.rs` update and hysteresis latches, including the ID-spread break hesitation; `edge.rs` retreat edges; `shock.rs` charge shock checks (ADR 0015 §9): friendly-casualty shock, leadership, cohesion, cover, flanking/outnumbering from known threats only, exertion, recovery, latches, surrender, flight, retreat edges; disabled and zero-cost when no unit has morale), `events.rs` (near-miss/impact/blast/wound inputs recorded by combat as `pending_*` values), `gate.rs` (`gate` morale veto between doctrine proposals and execution, `routing_decision`, bounded routing via `routing_threats` (nearest threat only) and coarse-risk protected searches, `keeps_routing_route` (6 s replan plus an ID-spread stagger of up to 2 s; staged 30 m retreats), and `interim_routing_decision` (fastest straight-back route while the per-tick protected search budget is spent)), `tests/` (`test-rifleman` suppression, state, no-leak, and viewer-invariance tests; `casualties.rs` thresholded shock with the 1914 spec). |
| `src/unit.rs` | Componentized runtime `Unit` state (`Vitals`, `NavigationState`, `PerceptionMemory` with canonical `threats` tagged `Seen`/`Reported`, observed `faction`, `hops`, `error_radius`, and `primary_id`, `CombatState` with per-slot `WeaponState`, `SustainmentState`, `Inventory`, flat resolved `doctrine`, optional `MoraleState`, current posture `def` vs `standing_def`), presence predicates (`is_present`, `can_act`, `is_combat_effective`; all equal `hp > 0.0` without morale), `effective_engagement_distance()`, and low-HP / equipped-weapon withdrawal queries. |
| `src/groups.rs` | Recursive unit groups and hierarchical doctrine inheritance: structural cycle/depth (`ENGINE_MAX_GROUP_DEPTH = 8`) and element-count (`ENGINE_MAX_GROUPS = 2_048`) checks, recoverable group validation and draft warnings, flat doctrine resolution (`game default → faction → ancestor groups → unit`) with per-field provenance, and `acting_leader()` resolution. |
| `src/sharing.rs` | Staggered voice-range contact sharing along the group tree (ADR 0011): precomputed per-group member indices, peer-to-peer and leader-to-leader channels, per-hop delay and bounded disk jitter over stored `ThreatMemory` (never reading unseen enemies' live positions), and zero-cost bypass for ungrouped scenarios. |
| `src/fog.rs` | Presentation-only fog-of-war projection (ADR 0011, Phase 12): computes visible unit sets for `AllSeeing`, `Faction`, and `Group` (+ descendants) viewers without mutating battle state, deduplicates viewer contacts keeping freshest observations, clears private enemy memories, and omits `origin` on impacts from unseen shooters. |
| `src/map.rs` | Static terrain queries parameterized by unit definitions and speed (zero hardcoded infantry constants in query paths): map bounds and clearance (`inside`, `blocked_t`), surface lookup, NW-to-SE triangulated `ground_height`, unified ray evaluation (`visible_t`, `any_target_ray_clear_t`, `clear_t`, `shot_fraction_t`, `shot_aim_height_t`, `detectable_t`, `exposure_t`), swept-radius clearance (`sweep_clear_t`), speed-independent `segment_terrain_distance`, `travel_time_t`, and single-pass `advance_toward_t`. |
| `src/terrain.rs` | Static per-battle `TerrainCache` (pre-rasterized cell occupancy/obstacle heights, `CellSurface` including `veg_stop_per_metre`, flat-map fast path, and precomputed speed-independent 8-neighbour terrain distances) and `Terrain<'_>` view. |
| `src/navigation.rs` | Deterministic 8-neighbor weighted pathfinding (`SearchScratch` with generation-stamped buffers, unit-speed-scaled single-goal A*, multi-target Dijkstra, and distance-bounded Dijkstra `run_dijkstra_bounded`) and cached per-unit `Route` planning and advancement (`Fastest` and `Protected`). |
| `src/perception.rs` | Per-unit hostile spotting (`observe_all_with_grid`, `refresh_post_movement`) backed by `SpatialGrid` and `is_hostile`, sorted by distance then unit ID, respecting observer/target unit definitions (spotting range, eye height, conspicuity), vegetation, and firing reveal. Distance-tiered (ADR 0016 §7 amendment): pairs within `TUNING.sight_near_radius` are checked every pass; farther pairs are sampled every `sight_far_refresh_ticks` ticks (staggered by observer ID, via `SightMarks`) and otherwise hold the observer's own last result; revealed unseen far hostiles are checked at once. |
| `src/spatial.rs` | Uniform 4 m CSR `SpatialGrid` over present units (`is_present()`) with packed 32-byte `SpatialEntry` records, per-cell 64-bit faction bitmasks, radius queries, and zero-allocation `query_segment` strip traversal for 3D shot traces. |
| `src/dispersion.rs` | Two-term angular dispersion math (ADR 0009): MOA ↔ radians, 50%-circle-diameter convention, quadrature combination, `ShooterModifiers` (moving, stance, fatigue, suppression, and morale slots — active for morale units, `1.0` for legacy), SplitMix64 uniform draws, and Box–Muller normal sampling. |
| `src/ballistics.rs` | 3D traced shot resolution (`trace_shot`, plus optional near-miss collection up to the round's final stopping point when the suppression pad is non-zero) against living bodies of any faction (excluding shooter), obstacles, ground, and continuous below-canopy vegetation stopping, plus dispersed grenade landing (`grenade_landing`) and fragment line-of-sight (`blast_reaches`). |
| `src/compact_snapshot.rs` | Fixed-stride 72-byte little-endian binary snapshot encoder (`write_units`) for high-frequency unit state (byte 71: morale state code + prone bit, `0` without morale) and `binary_search_by_key` target lookups. |
| `src/decisions/` | Modular tactical doctrine evaluation (`mod.rs`, `fallback.rs`, `charge.rs` (ADR 0015), `mission.rs` (`hold` filter, ADR 0014 §9), `engage.rs`, `reposition.rs`, `investigate.rs`, `patrol.rs`): bounded candidate scans (`scored_threats` threat cap, two-tier ring sampling + `run_dijkstra_bounded` in `fallback.rs`, scale-normalized `Concealment` scoring in `reposition.rs`), weapon-range-capped engagement distance, faction `PatrolDirection`, and typed proposals producing `Decision` intentions without mutating world state. |
| `src/item_actions.rs` | Per-tick candidate-proposal action selection (`ActionProposal` + `ActionPriority`) using typed `ItemId` / `ItemCategory` / `WeaponId` lookups: chooses at most one action per soldier per tick (medical → water → ration → grenade → weapon fire scanning visible targets in distance-then-ID order for the first valid aim span via `shot_aim_height_t`) according to doctrine and capacity. |
| `src/inventory.rs` | Game-wide item specifications (`ITEMS`, no starting quantities), typed `ItemId`, `Inventory::from_loadout`, hand/stow capacity accounting (`Inventory`), atomic `use_item_by_id`/`consume_item`, weight/volume load factor, and inventory snapshot generation. |
| `src/consumables.rs` | Consumable constants (blast radius, blast height `0.3 m`, grenade damage/cooldown/throw dispersion, medical heal, need threshold/restore) and `ItemUseProperties` catalog entries. |
| `src/combat.rs` | Post-movement perception refresh, per-slot weapon/action cooldown ticking, `item_actions::select`, item uses, dispersed grenade blasts, 3D traced shots via `dispersion` + `ballistics`, bounded `ImpactEvent` recording, firing reveal, and simultaneous damage and `max_hp`-clamped healing. |
| `src/movement.rs` | Executes movement goals along cached `Route`s using the load/needs-scaled fixed step budget and computes live `movement_multiplier`. |
| `src/sustainment.rs` | Per-tick nutrition/hydration drain, shortage thresholds, and needs mobility factor. |
| `src/validation.rs` | Structural safety gate (`structural_problem`, `ENGINE_MAX_*`, group cycle/depth checks), mode-decoupled `validate_scenario` / `validate_skirmish_scenario` (`ModeRules`), custom loadout, group, and doctrine override validation with typed `IssueCode`/`IssueSeverity`, and `analyze_scenario` (cell readouts, steep edges, located errors/warnings, resolved `unit_doctrines` and `group_doctrines` with provenance). |
| `src/results.rs` | Hostility-based terminal battle evaluation across arbitrary factions (`ResultReason::{Elimination, SimultaneousElimination, Rout, Timeout, Stopped}` with nullable `time_limit`); survivors/casualties/surrendered/fled accounting. |
| `src/definitions/` | `mod.rs`: game-wide unit (`INFANTRY_SPEC` normalized to realistic scale with `STANDARD_MORALE`, prone posture, `STANDARD_TACTICS`, and `ITEM_BAYONET`; `#[cfg(test)]` `TEST_LEGACY_INFANTRY_SPEC` / `TEST_SCOUT_SPEC`), weapon (`RIFLE_SPEC` normalized with 5-round clip magazine, butt stroke, and bayonet; `#[cfg(test)]` `TEST_RIFLE_SPEC`), surface (with `vegetation_stop_per_metre`), and default faction registries, `TUNING`, `128 × 80` map presets, `editor_rules`, `doctrine_rules`, and `catalog()`. `morale.rs`: `STANDARD_MORALE` / `ProneSpec` tuning and `#[cfg(test)]` `test-rifleman`. `melee.rs`: `MeleeSpec` / `Grip`, `STANDARD_BUTT_STROKE`, `STANDARD_BAYONET_SPEC`, `BayonetSpec`, `BladeSpec`, `MELEE` constants. `firearms.rs`: `MagazineSpec` / `Reload`. `ww1.rs`: the August 1914 catalog (reusing shared `STANDARD_MORALE` / `STANDARD_TACTICS`). `scenarios.rs`: built-in scenario presets (`catalog().scenarios`, including *Bois-le-Comte, 22 August 1914*). `TacticsSpec` (per-unit radii; `STANDARD_TACTICS` for production units, `#[cfg(test)]` `LEGACY_TACTICS` for small-arena unit tests). |
| `src/bin/export_types.rs` | Thin binary invoked by `npm run gen:types` to print `sim_core::export_typescript_types()`. |
| `src/oracles.rs` | `#[cfg(test)]` frozen geometry (full `128 × 80` presets) and cropped-window pathfinding reference oracles guarding hot-path optimizations. |
| `tests/boundaries.rs` | Enforces that `sim-core` never depends on browser or WASM crates. |
| `tests/behavior.rs` | End-to-end native simulation, terrain, doctrine, inventory, and reproducibility tests. |
| `tests/ballistics.rs` | End-to-end seeded multi-trial tests for range falloff, partial-cover wall impacts, friendly fire, vegetation stopping, grenade wall shielding/dispersion, and impact-stream determinism. |
| `tests/groups.rs` | End-to-end native tests for group cycle/depth structural rejection, recoverable group/override validation codes, draft warnings, multi-level doctrine inheritance & per-field provenance, inherited battle behaviour, and acting-leader fallback. |
| `tests/sharing.rs` | End-to-end native tests for voice-range contact sharing, per-hop delay and expiry from `observed_tick`, section-to-platoon leader relay (including acting-leader fallback), protected routing from reports, no-unseen-enemy-leak invariant, and seeded determinism. |
| `tests/fog.rs` | End-to-end native tests proving viewer changes leave battle outcomes bit-identical, unseen enemies are omitted from JSON/compact/inspection paths, group viewers cover descendants only and deduplicate contacts, and unseen shooters/melee omit hidden events/origins. |
| `tests/mission.rs` | End-to-end native tests for `Mission::Hold` vs `Patrol`, `chargeDistance` validation, and v5 doctrine inheritance/provenance. |
| `tests/fire_distribution.rs` | End-to-end native tests for `maxShootersPerTarget` validation and voice-range fire spreading across targets. |
| `tests/ww1.rs` | End-to-end native tests for the 1914 catalog dimensions, 384 × 256 map cap, engagement-distance warnings, conspicuity spotting, and staggered first decisions. |

`crates/sim-wasm` is a thin JSON/WASM adapter over `sim-core` (`catalog`, `validate_scenario`, `analyze_scenario`, `Battle`). Never put gameplay rules or validation logic inside `crates/sim-wasm`. `crates/sim-bench` is a native-only workspace crate providing release benchmarks (`bench`), multi-seed doctrine reports (`report`), the 1914 scenario report (`report1914`), and baseline outcome fingerprints (`crates/sim-bench/fingerprints.json`).

## Key invariants

- **Browser independence:** `sim-core` must never reference or transitively depend on `wasm-bindgen`, `web-sys`, `js-sys`, `gloo`, or `wasm-streams` (enforced by `tests/boundaries.rs`).
- **Fixed 20 Hz simulation step:** `STEP = 0.05` s. Never depend on wall-clock timers, system randomness, or frame rate.
- **Seeded RNG and ID-sorted determinism:** `Battle::new` sorts units by `placement.id`. Observations, threat memories, and path ties break deterministically by ID/index. Randomness uses only the explicit battle RNG state seeded from `scenario.seed`. Identical scenario + seed must produce identical snapshots in one environment.
- **Decisions separate from execution:** `decisions/` and `item_actions.rs` compute intentions/actions from immutable state; `movement.rs` and `combat.rs` execute them.
- **No unseen enemy leaks:** Perception, memory, protected routing, tactical decisions, and morale must never read unseen enemy positions. Morale reads only own `Seen`/`Reported` memory, currently seen hostiles, physical round/blast events, and friendly state.
- **Optional morale specs:** All production unit specs (`infantry` and the August 1914 catalog) now carry a `MoraleSpec` and prone posture; test-only specs with `morale: None` (`test-dummy`, `test-scout`) keep `MoraleSystem` disabled with zero cost when no unit in a battle has morale. Outcome fingerprints in `crates/sim-bench/fingerprints.json` must only change with human approval.
- **Pre-fire simultaneous reveal and damage:** In `combat.rs`, all living units observe and select actions against the same pre-fire reveal state. Firing reveal, RNG rolls, and damage apply simultaneously; lethal damage takes priority over same-tick healing (a committed medical kit is still consumed).
- **`ts-rs` contract parity:** Every public wire struct/enum in `src/types/` must carry matching `#[serde(...)]` and `#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ...)]` attributes. Any new wire root must be visited in `export_typescript_types()`, covered in `ts_export_tests`, and regenerated with `npm run gen:types`.
- **Code hygiene:** Target files under ~400 lines where practical, with a brief header comment describing ownership and invariants. Handle expected failure states explicitly instead of panicking.

## Checklists and recipes

### Adding an item or weapon

1. Confirm base materials stay game-wide in Rust ([ADR 0002](../../docs/decisions/0002-base-materials-and-custom-loadouts.md)); check human-approval rules if adding dependencies or changing scope docs.
2. Add the item specification to `ITEMS` in `src/inventory.rs` (ID, name, `ItemCategory`, `mass`, `volume`, `hands`, optional `weapon`).
3. Wire definitions:
   - **Weapon:** Add its `WeaponSpec` and lookup in `src/definitions/`, and include it in `catalog().weapons`.
   - **Consumable / usable item:** Add tuning constants and its `ItemUseProperties` entry in `src/consumables.rs`.
4. Wire behavior:
   - Add eligibility and priority handling in `src/item_actions.rs` (respecting one action per tick and atomic capacity checks via `Inventory::can_use`).
   - Add execution effects in `src/combat.rs` (or the appropriate execution module), keeping reveal and simultaneous damage semantics intact.
5. If wire types in `src/types/inventory.rs` changed, update `ts_export_tests` in `src/types/mod.rs` and run `npm run gen:types`.
6. Add native tests covering capacity/weight/volume accounting, action selection, execution, and determinism; update [INVENTORY.md](../../INVENTORY.md) if rules changed; run `npm run verify:fast`.

### Adding a doctrine option

1. Pause for human approval if changing the meaning of an existing doctrine or updating outcome fingerprints ([ADR 0007](../../docs/decisions/0007-agent-workflow-and-human-checkpoints.md)).
2. Add the field/enum to `src/types/doctrine.rs` with matching `serde` and `ts-rs` attributes (`rename_all = "camelCase"`), `Default` (plus `#[serde(default)]` where backward-compatible), and any numeric `Rule` in `DoctrineRules`.
3. Populate defaults and numeric bounds in `src/definitions/` (`catalog().default_doctrine`, `doctrine_rules()`).
4. Add range and consistency checks in `src/validation.rs`.
5. Consume the option in `src/decisions/` (positioning/movement intentions) and/or `src/item_actions.rs` (per-tick combat/item actions).
6. Update `ts_export_tests` in `src/types/mod.rs` and run `npm run gen:types`. If portable scenarios need a `schemaVersion` bump, get human approval and follow [apps/web/AGENTS.md](../../apps/web/AGENTS.md) for UI and migration wiring.
7. Add controlled same-scenario, same-seed tests proving the option produces an observable, understandable difference in unit behavior ([AGENTS.md](../../AGENTS.md) rule 10), then run `npm run verify:fast`.

### Adding a terrain surface

1. Add the enum variant to `Surface` in `src/types/map.rs` (inherits `camelCase` for both `serde` and `ts-rs`).
2. Add its `SurfaceDefinition` (name, `movement_multiplier`, `spotting_multiplier`, `vegetation_height`, display `color`) in `surface_definition()` and include it in `catalog().surfaces` in `src/definitions/`.
3. Verify `src/map.rs` queries (`movement_multiplier`, `detectable`, `exposure`) work through `surface_definition()` without hardcoded surface lists.
4. Add the new variant to `assert_enum_variants_match_ts` for `Surface` in `src/types/mod.rs`, then run `npm run gen:types`.
5. Check frontend display and Map Maker palette handling (most metadata comes from `catalog.surfaces`).
6. Add Rust tests in `src/map.rs` / `tests/behavior.rs` covering movement speed and spotting/concealment effects; update [TERRAIN.md](../../TERRAIN.md); run `npm run verify:fast`.

### Adding a scenario field

1. Decide whether portable scenario compatibility requires bumping `schemaVersion` — **bumping `schemaVersion` requires human approval** ([ADR 0007](../../docs/decisions/0007-agent-workflow-and-human-checkpoints.md)).
2. Add the field to `Scenario`, `UnitPlacement`, or `ArenaMap` in `src/types/scenario.rs` (or `src/types/map.rs`) with matching `serde` and `ts-rs` attributes.
3. Update `Catalog` defaults and presets in `src/definitions/`, and add validation/analysis checks in `src/validation.rs` (keep safety bounds in `structural_problem`; keep editable draft/start checks in `validate_scenario` and `analyze_scenario`).
4. Wire simulation behavior in `src/battle.rs`, `src/results.rs`, or the owning subsystem.
5. Update `ts_export_tests` in `src/types/mod.rs` and run `npm run gen:types` (verify with `npm run check:types-sync`).
6. Wire UI controls, `blankDocument`, and legacy in-memory migration in `apps/web` (see [apps/web/AGENTS.md](../../apps/web/AGENTS.md)).
7. Add Rust validation/simulation tests and browser round-trip tests; update [MAP_MAKER.md](../../MAP_MAKER.md) if the portable JSON envelope changed; run `npm run verify:fast`.

## Useful commands

```sh
npm run test:rust        # Native Rust unit, behavior, oracle, doctrine suite, boundary, and TS-parity tests
npm run lint:rust        # Clippy (--all-targets --all-features -D warnings)
npm run fmt:check        # rustfmt check
npm run gen:types        # Regenerate apps/web/src/generated/sim-types.ts
npm run check:types-sync # Verify generated TS contract matches sim-core
npm run deny:rust        # Licence, advisory, ban, and source policy check (deny.toml)
npm run bench:rust       # Release benchmark sweep with stage timing breakdown
npm run bench:rust:quick # Quick release benchmark smoke run
npm run report:doctrine  # Headless multi-seed doctrine report (15 scenarios x 10 seeds)
npm run verify:fast      # Fast full-stack verification (run on every change)
npm run verify           # Full pre-merge verification
```
