# AGENTS.md — `crates/sim-core`

Area guide for Rust simulation work. Follow root [AGENTS.md](../../AGENTS.md) and [ARCHITECTURE.md](../../ARCHITECTURE.md) first. Each module's `//!` header states what it owns; `npm run index -- crates/sim-core` lists them.

## Key invariants

- Identical scenario and seed give identical snapshots in one environment; ties break by ID or index (`tests/behavior.rs` `same_seed_repeats_and_timeout_is_reported`).
- Every friend-or-foe check calls `types::is_hostile` (or `any_hostile_pair`), so a future relations table changes one function.
- A soldier never disobeys in a way that takes him out of cover, judged by `morale::in_cover_from` against his primary known threat ([ADR 0024](../../docs/decisions/0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md) §4).
- Perception, memory, protected routing, decisions, and morale never read unseen enemy positions (`src/morale/tests/invariants.rs`, `tests/fog.rs`; ADR 0011, ADR 0014).
- Shots, reveals, and damage resolve simultaneously against the pre-fire state (`src/combat_tests.rs`).
- Values the browser must agree on are defined once in Rust and exported by `types/ts_constants.rs`; TypeScript imports them and never copies them.
- `crates/sim-wasm` adapts `sim-core` and holds no gameplay rules or validation.

## New content

- Base materials (items, weapons, surfaces) stay game-wide in Rust ([ADR 0002](../../docs/decisions/0002-base-materials-and-custom-loadouts.md)).
- A new item or weapon needs native tests for capacity, weight and volume accounting, action selection, execution, and determinism.
- A new surface needs tests of movement speed and spotting or concealment; a new scenario field needs Rust validation tests and a browser round-trip test.
