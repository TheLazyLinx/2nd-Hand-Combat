# ADR 0012: World Scale and Terrain Resolution

- **Status:** Proposed
- **Target phase:** Post-Sprint C (forward architecture)
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [TERRAIN.md](../../TERRAIN.md), [INVENTORY.md](../../INVENTORY.md), [MAP_MAKER.md](../../MAP_MAKER.md), [SCALE.md](../../SCALE.md), [ADR 0001](0001-performance-targets.md), [ADR 0008](0008-scaling-spatial-grid-and-storage-layout.md)

## Context

`TERRAIN.md` establishes that **one horizontal world unit equals one real metre**. Today, `ArenaMap` represents the entire battlefield as a dense uniform 1 m grid (`width × height` surface cells and `(width + 1) × (height + 1)` elevation vertices), capped at `128 × 128` cells (`128 m × 128 m`, `16,384` cells).

At that scale, `TerrainCache` (`crates/sim-core/src/terrain.rs`) and `SearchScratch` (`crates/sim-core/src/navigation.rs`) occupy ~180 bytes per cell (~3 MB at `128 × 128`), and every sight or shot ray fits inside `map::Cuts`'s 96-entry stack buffer. Scaling the same dense 1 m grid to a `4 km × 4 km` (`16,000,000` cell) battlefield breaks down on three fronts:

- **Memory:** ~2.9 GB for dense terrain and navigation buffers alone — exceeding browser tab and 32-bit WASM limits.
- **Ray length:** A 2 km sight or artillery-observation ray crosses ~2,000–4,000 1 m cell/triangle cuts, overflowing stack buffers and turning each LOS query ~100× slower.
- **Navigation:** Flat 8-neighbour `SearchScratch` arrays scale as `O(W × H)`, making full-map risk/cost buffers and searches untenable.

At the same time, realistic infantry rifles (200–500 m), machine guns (800–1,200 m), artillery (3–15 km), and air platforms (1–10+ km horizontally, 50–5,000 m vertically) must coexist with metre-scale urban detail: 0.25 m soldier clearances, 0.9 m low walls, street corners, doorways, and partial cover behind buildings.

## Decision (Proposed)

### 1. Foundational unit invariant

**One world unit stays one real metre (`1.0 = 1 m`) everywhere.** Positions, velocities, soldier radii (`0.25 m`), body/obstacle heights, angular dispersion (`MOA`), voice/radio ranges, and blast radii never change physical meaning. **Terrain storage and query resolution** adapt to map scale, not the world unit.

### 2. Representation comparison

Two candidate terrain representations were compared for kilometre-scale maps with metre-scale urban pockets:

| Dimension | Option A: Chunked multi-resolution grids (e.g., `64 m` chunks at `1 m` / `4 m` / `16 m` stride) | Option B: Coarse continuous heightfield (`8–16 m` stride) + vector/parametric building & feature geometry |
| --- | --- | --- |
| **Memory (`4 km × 4 km`, 20% urban)** | High (~350–600 MB if 20% of chunks are 1 m dense grids with neighbour tables). | Low (~0.5–2 MB for `16 m` heightfield + mip pyramid; tens of KB–a few MB for thousands of vector buildings/walls). |
| **Urban fidelity** | Axis-aligned 1 m blocks only; thin walls eat 1 m²; angled streets stair-step; multi-storey interiors awkward. | Oriented boxes/polygons, thin walls (`0.2–0.4 m`), angled streets, openings, and future multi-storey floors without re-tessellating ground. |
| **Ray symmetry & LOD seams** | Mixed-LOD chunk boundaries introduce T-junction elevation mismatches that complicate exact two-way sight symmetry. | Continuous macro heightfield has no LOD cracks; vector primitives use exact analytic ray-box/ray-polygon tests. |
| **Long-ray cost** | Must step through 1 m cells whenever crossing a fine chunk unless separately accelerated by chunk `max_z`. | Hierarchical heightfield mipmap (`min_z`/`max_z`) + chunked obstacle BVH skips open sky and flat ground in `O(log L)` coarse steps. |
| **Air / altitude fit** | Chunk `max_z` helps skip high rays, but fine chunks still fragment vertical queries near the ground. | Clean macro-terrain + per-chunk `max_obstacle_z` bounding boxes separate air/high-angle rays from micro-cover checks. |
| **Navigation fit** | Uniform per-chunk grids simplify local A*, but chunk-seam portals still need hierarchical pathing. | Requires dual-tier navigation (macro graph + local fine grid/navmesh around buildings); higher implementation complexity. |
| **Map Maker complexity** | Familiar brush painting (refining chunks on paint), though steep memory spikes if a user paints fine detail widely. | Hybrid authoring: macro terrain brushes + vector road polylines and snap-to-metre building/wall placement. |
| **Legacy 1 m migration** | Exact match as 1 m chunks. | Exact match when `cellSizeMetres = 1.0` and grid obstacles convert to axis-aligned micro primitives. |

**Proposed choice: Option B — Coarse chunked heightfield + vector/parametric building and cover geometry**, with configurable heightfield cell stride (`cellSizeMetres`, keeping `1.0` valid for legacy/small maps):

1. **Macro terrain layer:** A continuous triangulated heightfield at scenario-defined post spacing (e.g., `1 m` for compact skirmishes, `8 m` or `16 m` for kilometre battlefields), storing surface landcover (`Open`, `Mud`, `Brush`, `Woodland`) at the same coarse grid or as chunked tiles, plus optional vector road polylines with widths.
2. **Micro cover and urban layer:** Analytic/vector primitives (axis-aligned or oriented walls, low cover, building footprints with base elevation and roof height; extensible later to openings, interiors, and storeys) stored in a static per-chunk spatial index / 2D BVH built once inside `TerrainCache::new`.
3. **Hierarchical height bounds:** A power-of-two `min_z` / `max_z` mip pyramid over the macro heightfield (including per-cell vegetation height and per-chunk maximum obstacle top height) built once at battle creation.

### 3. Altitude for air units

- Promote unit position semantics from `(x, y)` + ground-relative offsets to 3D world coordinates `(x, y, z)` (with ground units storing `z = ground_height(x, y)` and air units tracking altitude AGL/MSL on `NavigationState`).
- Sight, spotting, and 3D traced-shot rays already operate in 3D `(x, y, z)`; extending them to air targets requires no separate ray system:
  - Any chunk or mip tile whose `max_z` (terrain + obstacles + canopy) lies strictly below `min(ray_z_enter, ray_z_exit)` is skipped in `O(1)` without descending to micro geometry or ground cells.
  - Air-to-ground and ground-to-air rays descend only in chunks where the ray dips below `max_z` (typically near the ground endpoint or ridge crests).
  - Target body intersections generalize from ground-anchored cylinders to 3D oriented bounding volumes/cylinders per `UnitSpec`.
- Air navigation uses a lightweight 3D waypoint/corridor controller outside the ground navigation graph (subject to terrain-clearance floor `ground_height + min_agl`).

### 4. Ray cost versus ray length

- Replace flat per-cell `Cuts` collection for long rays with **hierarchical DDA / quadtree mip-pyramid traversal**:
  - Traverse coarse mip levels first; descend only when `ray_z` over a tile overlaps `[tile_min_z, tile_max_z]`, or when a tile contains vegetation intersecting the ray's altitude band.
  - Intersect micro building/cover primitives only inside chunks whose 3D AABB the ray enters, sorting candidate hits by parametric `t` so first hit wins deterministically.
  - Replace full-AABB unit sweeps during traced shots (`combat.rs`) with a **2D/3D DDA walk over occupied `SpatialGrid` cells** along the shot ray, checking soldier cylinders only in cells the ray actually crosses.
- Keep the existing `1 m` fast path (or verify equivalence via the Phase 0 reference oracles in `oracles.rs`) so two-way sightline symmetry (`visible(a, b) == visible(b, a)` for equal heights) and deterministic tie-breaking are preserved.

### 5. Navigation and unit spatial indexing

- **Two-tier hierarchical navigation:**
  - *Macro layer:* Precomputed chunk/portal graph (HPA*) or coarse heightfield graph (`16–64 m` nodes) supporting fast kilometre-scale routing and operational protected routing against known threats.
  - *Micro layer:* Bounded local fine routing (e.g., local 1 m grid or obstacle-aware navmesh within the active chunk + adjacent portal, or within local tactical radii `reposition_radius`, `fallback_radius`, `investigate_max_radius`).
  - `SearchScratch` buffers size to `O(macro_nodes + local_window_cells)` rather than `O(full_1m_map)`, keeping memory constant across map sizes.
- **Unit spatial index (`spatial.rs`):** Current uniform `4 m` CSR `SpatialGrid` allocates `O((W/4) × (H/4))` empty cells (`~1M` cells at `4 km × 4 km`). Replace with either a **chunked/hashed sparse active-cell grid** (allocating buckets only for occupied regions) or a **two-level grid** (coarse `64 m` operational cells + fine `4 m` cells inside active contact chunks).

### 6. Map size limits

Separate three explicit limits instead of a single `128 × 128` grid cap:

1. **Engine structural limits:** Hard bounds on total heightfield vertices (e.g., `≤ 513 × 513` ≈ `263k` vertices), total micro primitives (e.g., `≤ 25,000` buildings/walls), and world extent (e.g., `≤ 16 km × 16 km`) so malformed JSON cannot exhaust browser memory.
2. **Map Maker authoring limits:** Practical interactive ceilings (initially up to `4 km × 4 km` at `16 m` heightfield stride or `2 km × 2 km` at `8 m` stride, keeping scenario analysis `≤ 100 ms` per [ADR 0001](0001-performance-targets.md)).
3. **Mode / preset limits:** Skirmish presets stay compact and immediate; larger operational modes opt into larger extents only as browser benchmarks validate frame and step budgets.

### 7. Map Maker impact

- Add a map-creation choice of **world size and heightfield stride** (e.g., Compact `1 m` skirmish vs. Tactical `8 m` / Operational `16 m` battlefield).
- **Macro tools** (elevation raise/lower/smooth, surface paint, polyline roads) operate on the heightfield and road graph.
- **Micro tools** (walls, low cover, building footprints, urban block prefabs) place world-space primitives snapped to `0.5 m` or `1 m` independently of heightfield cell spacing.
- **Renderer (`apps/web/src/lib/renderer/map-view.ts`):** Chunk static terrain baking and contour generation with viewport culling and zoom-dependent LOD (hide minor cover outlines when zoomed out to kilometres; render crisp walls and contours when zoomed into a street).
- **Analysis (`analyze_scenario`):** Support incremental dirty-chunk revalidation during editing so `4 km × 4 km` edits meet the `≤ 100 ms` interactive analysis target.

### 8. Migration of existing presets and Phase 9 provisional calibration

- **Scenario format migration (future schema v5, Checkpoint 2):**
  - Add `cellSizeMetres` (defaulting to `1.0` when upgrading v1–v4 documents in memory) and optional `buildings` / `roads` vector layers alongside legacy grid `obstacles`.
  - Existing v1–v4 maps and the three built-in `32 × 20` presets (`Training Ground`, `Ridge and Hollow`, `Woodland Crossing`) load at `cellSizeMetres = 1.0` with zero breaking changes and remain usable as compact close-quarters sandboxes and fast regression fixtures.
  - Pair them with new realistic-range presets (e.g., `400 m × 250 m` platoon encounter, `1,500 m × 1,000 m` company battle) once realistic weapons/optics calibration lands.
- **Replacing the Phase 9 provisional dispersion and range calibration (Checkpoint 3):**
  - The following provisional values in `crates/sim-core/src/definitions.rs` and `INVENTORY.md` exist solely because current maps (`≤ 128 m`) and rifle ranges (`≤ 12 m`) are compressed:

| Parameter | Phase 9–11 provisional value | Realistic-scale target direction |
| --- | ---: | --- |
| `INFANTRY_SPEC.spotting_range` | `14.0 m` | `~150–400 m` unobstructed (modified by posture, movement, optics, and vegetation) |
| `RIFLE_SPEC.range` / `max_range` | `12.0 m` / `40.0 m` | `~300–500 m` effective / `~1,000–2,000 m` trace (plus ballistic drop & time of flight) |
| `RIFLE_SPEC.dispersion_moa` | `60 MOA` | `~2–6 MOA` mechanical spread (weapon/period dependent) |
| `INFANTRY_SPEC.marksmanship_moa` | `360 MOA` | `~10–30 MOA` baseline combat shooter dispersion (scaled by stance, fatigue, suppression, morale) |
| `TUNING.grenade_throw_dispersion_moa` & throw range | `360 MOA`, `2–6 m` | `~25–35 m` max throw, physically scaled throw scatter |
| `Brush` / `Woodland` `vegetation_stop_per_metre` | `0.04 / m` / `0.10 / m` | Recalibrated for tens-to-hundreds of metres of foliage depth |
| Tactical radii (`reposition`, `fallback`, `investigate`, `voice_range`) | `3 m`, `5 m`, `24 m`, `25 m` | Scaled to realistic cover bounds, engagement distances, and shouting/whistle/radio bands |

  - Recalibrating these values is a **Checkpoint 3** change requiring human approval, before/after doctrine reports, and an updated realistic-range standard doctrine suite (while retaining or versioning legacy close-quarters regression coverage explicitly).

## Consequences

- Keeps `1.0 world unit = 1 m` immutable across the entire codebase, avoiding coordinate-scaling bugs between infantry, vehicles, artillery, and aircraft.
- Supports multi-kilometre battlefields and dense urban micro-cover inside browser memory and frame budgets without maintaining two incompatible simulation engines.
- Introduces meaningful engineering investment in hierarchical ray marching, dual-tier navigation, sparse spatial indexing, and hybrid Map Maker UX — none of which should be built before this ADR is accepted and profiled against concrete scenarios.

## Open Questions

1. **Default macro heightfield stride:** Is `8 m` (sharper ditches/berms, 4× memory of `16 m`) or `16 m` (lighter for `4–8 km` maps) the better default for operational maps, or should scenarios choose from `{1, 4, 8, 16}` m?
2. **Urban building interiors & multi-storey combat:** Should micro primitives start as solid footprints + roof heights (matching current cover rules) and defer interiors/windows/floors to a later ADR, or reserve storey/opening fields from day one?
3. **Ballistic drop and time of flight:** At what range threshold (`> 300 m`? indirect fire only?) do traced shots transition from instantaneous straight rays to time-stepped parabolic/dragged trajectories?
4. **Terrain modification / destruction:** If craters and breached walls are added later ([DREAM_GOALS.md](../../DREAM_GOALS.md)), how are dirty chunks invalidated in the mip pyramid and HPA* portal graph without stalling a 50 ms step?
5. **Legacy preset fate:** Once realistic ranges ship, should `Training Ground`, `Ridge and Hollow`, and `Woodland Crossing` stay as close-quarters urban/CQB presets or be replaced/rescaled?

## Amendment: trees stop one round in fifty per metre (23 December 2026, approved by the owner)

**Context.** The table above listed `vegetation_stop_per_metre` for recalibration when rifles went from 12 m to hundreds of metres. That was never done. At 10% per metre a wood stops two rounds in three within 10 m, so defenders at the edge of a wood shot into their own trees: at *Château-Bois* 96% of the MG 08's rounds (4,119 of 4,275) and 59% of the aimed rifle rounds struck wood about 6 m from the muzzle.

**Decision.** Woodland stops 2% of rounds per metre, brush 1% (before: 10% and 4%). The figure is geometry, not a source: a round meets a trunk at a rate of stems per square metre times stem diameter, and a wood with 25 to 30 m² of trunks per hectare gives 1 to 2.5% per metre. Spotting through vegetation is unchanged.

**Tests.** `tests/ballistics.rs`, `vegetation_stops_some_rounds_and_lowers_hit_rate`: the target now stands 20 m into the wood instead of 10, with the same threshold.

**Consequences.** At *Château-Bois* about half of the MG 08's rounds still strike trees (until 24 December 2026, when the gun moved from 34 m inside the park wood to its western edge, #180). The doctrine fingerprint `position_concealment` changes; the owner approved the refresh (ADR 0007, checkpoint 3).
