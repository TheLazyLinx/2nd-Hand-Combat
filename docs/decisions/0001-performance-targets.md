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

| Row | Mean | p99 | Worst | Measured 21 Dec 2026, three runs |
| --- | ---: | ---: | ---: | --- |
| `1914-fr48-vs-de32` | ≤ 4 ms | ≤ 10 ms | ≤ 40 ms | 1.6 / 2.8–3.2 / 5.9–6.7 ms |
| `1914-vaux-loose` | ≤ 16 ms | ≤ 40 ms | ≤ 50 ms | 10.9 / 33.6–35.1 / 38–50 ms |
| `1914-hamlet-shelling` | ≤ 9 ms | ≤ 30 ms | ≤ 40 ms | 5.6 / 18.9–20.4 / 28–35 ms |

Measured on a quiet development machine. The CI runner takes about half as long. The same machine under load runs up to 40% slower and can miss the `1914-vaux-loose` limits, so re-check a miss on a quiet machine.

- `1914-fr48-vs-de32`: the worst-step limit was accepted on 29 Nov 2026 (ADR 0016 §7). The mean and p99 limits were added on 21 Dec 2026 ([#99](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/99)).
- `1914-vaux-loose` (*Vaux-sur-Semois* under the Loose Skirmish variant): the worst-step limit was accepted on 6 Dec 2026 (Sprint G PERF-1). The mean and p99 limits were added on 21 Dec 2026 (#99). One wide investigation search costs about 30 ms at 1914 scale, so a tick that runs one cannot meet the 20 ms proxy. Investigation searches are capped at one per tick. The quick run plays 900 steps, past the first of these searches ([#100](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/100)).
- `1914-hamlet-shelling` (the mill hamlet as authored, 115 soldiers): ten high-explosive shells change the ground during a battle ([#98](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/98)). Before a shell woke only the soldiers near its ground (ADR 0033), the row measured 6.2 / 42 / 126–131 ms.

### Larger unit counts

Targets for 100, 1,000, and 5,000 units ([SCALE.md](../../SCALE.md)) will be established after Phase 6 measurements once unit caps are decoupled from Skirmish mode limits.

## Consequences

- Every performance change to simulation, terrain, navigation, perception, or inventory is evaluated against recorded `sim-bench` baselines and these budgets.
- Heavy scaling machinery (hierarchical pathfinding, flow fields, ECS libraries, shared memory, or extra simulation Workers) remains deferred unless measurements show simpler optimizations cannot hit these targets.

## Open questions

- Which concrete hardware specification serves as the reference "mid-range laptop" for browser acceptance measurements.
- Supported mobile device targets, pending a supported-device matrix decision.
