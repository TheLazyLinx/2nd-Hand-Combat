# 0001 — Performance targets

- **Status:** Accepted
- **Date:** 2026-11-19
- **Phases:** 0C (measurement), 1 & 2 (hot-path and decision optimization), 6 (many-unit scaling)
- **Related:** [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md), [SCALE.md](../../SCALE.md), [ARCHITECTURE.md](../../ARCHITECTURE.md)

## Context

The Rust simulation runs at a fixed 20 Hz step (50 ms budget) in a dedicated Web Worker. Slow steps do not block the browser main thread, but exceeding 50 ms triggers catch-up capping and visibly slows the battle.

Baseline profiling on `dd945eb` (native release, 8 v 8, Cover doctrine) showed 32 × 20 presets spiking up to 50 ms on Protected routing and 128 × 128 maps with 1,500 obstacles taking over 31 s for a single worst step. Concrete targets are needed to guide optimization work and prevent premature complexity.

## Decision

Adopt the following acceptance targets for all built-in presets at 8 v 8 and for 128 × 128 maps with 1,500 obstacles at 8 v 8:

### Browser acceptance targets (desktop Chromium, mid-range laptop, WASM in Worker)

| Measure | Target | Rationale |
| --- | --- | --- |
| Mean step | ≤ 5 ms | 10% of the 50 ms step budget; headroom for fast-forward and slower machines |
| p99 step | ≤ 20 ms | Decision spikes stay comfortably inside one simulation step |
| Worst step | ≤ 40 ms | Avoids missed ticks and catch-up capping |
| Any step | Never > 250 ms | Hard ceiling above which players notice a stall |
| Map Maker analysis (128 × 128) | ≤ 100 ms | Map editing remains responsive |
| Main-thread rendering | 60 fps | Independent of simulation rate |

### Native release benchmark proxy (`sim-bench`)

Because native release builds are roughly 2× faster than WASM in the browser, use half of the browser step budgets as the local benchmark proxy:

- Mean step: **≤ 2.5 ms**
- p99 step: **≤ 10 ms**
- Worst step: **≤ 20 ms**

Accepted exceptions (`ACCEPTED_LIMITS` in `crates/sim-bench/src/bench/budget.rs`). None may have a step over 50 ms:

| Row | Mean | p99 | Worst | Measured 21 Dec 2026, three runs (*Bois-le-Comte*: 26 Dec, two full and three quick runs) |
| --- | ---: | ---: | ---: | --- |
| `1914-fr48-vs-de32` | ≤ 4 ms | ≤ 10 ms | ≤ 40 ms | 1.6 / 2.8–3.2 / 5.9–6.7 ms |
| `1914-vaux-loose` | ≤ 16 ms | ≤ 40 ms | ≤ 50 ms | 10.9 / 33.6–35.1 / 38–50 ms |
| `1914-bois-le-comte` | ≤ 9 ms | ≤ 25 ms | ≤ 50 ms | 5.0–6.1 / 13.1–19.0 / 15.5–38.7 ms |
| `1914-hamlet-shelling` | ≤ 9 ms | ≤ 30 ms | ≤ 40 ms | 5.6 / 18.9–20.4 / 28–35 ms |

Measured on a quiet development machine. The CI runner takes about half as long. The same machine under load runs up to 40% slower and can miss the `1914-vaux-loose` limits, so re-check a miss on a quiet machine.

- `1914-fr48-vs-de32`: the worst-step limit was accepted on 29 Nov 2026 (ADR 0016 §7). The mean and p99 limits were added on 21 Dec 2026 ([#99](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/99)).
- `1914-vaux-loose` (*Vaux-sur-Semois* under the Loose Skirmish variant): the worst-step limit was accepted on 6 Dec 2026 (Sprint G PERF-1). The mean and p99 limits were added on 21 Dec 2026 (#99). One wide investigation search costs about 30 ms at 1914 scale, so a tick that runs one cannot meet the 20 ms proxy. Investigation searches are capped at one per tick. The quick run plays 900 steps, past the first of these searches ([#100](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/100)).
- `1914-bois-le-comte` (the preset as authored, seed 1): added on 26 Dec 2026. It is the built-in battle with the longest steps and had no row. Its men weigh new firing positions under fire throughout, and one protected route search late in the battle takes about 36 ms.
- `1914-hamlet-shelling` (the mill hamlet as authored, 115 soldiers): ten high-explosive shells change the ground during a battle ([#98](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/98)). Before a shell woke only the soldiers near its ground (ADR 0033), the row measured 6.2 / 42 / 126–131 ms.

### Faster playback (amendment, issue #134, 22 December 2026)

Owner decision: 4× is an upper limit, not a promise. The budgets above are for 1×. At 4× a step has 12.5 ms, and when steps take longer the battle runs slower than 4× and the map shows "Behind 4× target". Outcomes do not depend on the speed reached.

What 4× should achieve in the built-in battles, on a quiet development machine: at least 3× on average over the first 15 s of real time. A 3 s stretch of heavy fighting may drop to about 2×.

| Battle at 4× | Mean over 15 s | Lowest 3 s |
| --- | ---: | ---: |
| *Bois-le-Comte* | 3.6× | 3.3× |
| *Encounter* | 3.5× | 2.8× |
| *La Ferté* | 3.7× | 3.7× |
| *Château-Bois* | 4.0× | 3.9× |
| Mill hamlet | 3.7× | 3.7× |

Measured on 22 December 2026, one run each, headless Chromium, production build. Repeat runs of *Bois-le-Comte* the same day, with the changes for #133 and #137 included, averaged 3.0–3.6×; the 3.0× came straight after a long test run. The review behind #134 measured 2.0–3.9× over 3 s stretches, counting the start of the battle.

`tests/browser/stress-playback-speed.spec.ts` (@stress) reports both figures for each battle. It fails only if a battle averages no better than 1×, because the speed depends on the machine.

### Remembered sight and firing postures (amendment, 26 December 2026)

Three changes cut the work of a step without changing any outcome:

- `SpatialGrid::query_hostile_radius` reads the entries of a whole row of cells at once. At 1914 spotting ranges each man used to visit about 6,000 cells, twice a step, to find some 60 enemies.
- `sight_memo.rs` keeps the answer of a sight check until either man moves, changes his body or sees farther or less far. In *Bois-le-Comte* 73% of the checks repeat one already made.
- `fit_memo.rs` keeps the fire posture fitted to a spot against a target.

Both memories belong to `TerrainCache`, which a shell that changes the ground rebuilds, and both have a fixed size. Debug builds compare every remembered answer with a fresh one, so every test battle checks them.

| Mean step over the first 1,000 steps, seed 1, WASM in Node, lowest of four runs | Before | After |
| --- | ---: | ---: |
| *Bois-le-Comte* | 11.0 ms | 5.9 ms |
| *Vaux-sur-Semois* | 6.2 ms | 2.2 ms |
| Mill hamlet | 5.6 ms | 1.8 ms |
| *La Ferté* | 4.6 ms | 1.2 ms |
| *Château-Bois* | 4.3 ms | 1.3 ms |

Tried without a measurable gain, so not adopted: link-time optimisation with one codegen unit, and WASM SIMD (`simd128`).

### Route searches spread over ticks (amendment, 27 December 2026)

The first tick of `1914-vaux-loose` took about 50 ms ([#213](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/213)). First decisions are staggered (ADR 0016 §7, option F), but not those of men under orders, and there every man is: 123 men each searched for a long way in one tick, 240,000 map cells in all. An order that reaches many men in mid-battle does the same. In *Château-Bois* 16 men plan again on one tick after about 210 s, 142,000 cells.

One tick's movement now starts no further route search once `ROUTE_CELLS_PER_TICK` (50,000) cells have been expanded. The men still without a route carry on as they were and are served first on the next tick (`navigation/route_budget.rs`). The count is of cells, never of time, so a battle still plays the same on every machine.

- The first tick of `1914-vaux-loose` takes about 25 ms.
- No tick of the other four built-in battles reaches 50,000 cells (up to five seeds each, the highest 44,494), so they play exactly as before. *Château-Bois* and the loose Vaux variant differ in detail.

Tried and not adopted: a four-way heap with each cell's data in one record (slower), and dropping cells that cannot beat the straight way (22% fewer cells on `1914-vaux-loose`, whose road keeps most detours plausible).

### Larger unit counts

Targets for 100, 1,000, and 5,000 units ([SCALE.md](../../SCALE.md)) will be established after Phase 6 measurements once unit caps are decoupled from Skirmish mode limits.

## Consequences

- Every performance change to simulation, terrain, navigation, perception, or inventory is evaluated against recorded `sim-bench` baselines and these budgets.
- Heavy scaling machinery (hierarchical pathfinding, flow fields, ECS libraries, shared memory, or extra simulation Workers) remains deferred unless measurements show simpler optimizations cannot hit these targets.

## Open questions

- Which concrete hardware specification serves as the reference "mid-range laptop" for browser acceptance measurements.
- Supported mobile device targets, pending a supported-device matrix decision.
