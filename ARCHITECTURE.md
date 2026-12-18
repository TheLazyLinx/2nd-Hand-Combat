# Architecture

## Committed direction

- The game runs in a browser from a normal link, including a link on a CV. Visitors install nothing.
- Static hosting: the simulation runs on the visitor's device, with no server or accounts. First-load size and initialization time matter.
- Keep simulation, decision-making, rendering, and interface responsibilities separate.
- Build a small first playable game while preserving practical extension points.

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

## Data and execution

- Use entity IDs and composable, data-oriented state rather than a deep soldier/vehicle class hierarchy.
- Separate static equipment and doctrine definitions from changing unit state; inventory and needs belong to units, separate from perception.
- Use faction IDs rather than a fixed two-team boolean.
- Seeded randomness keeps scenarios and doctrine comparisons repeatable (`crates/sim-bench/tests/doctrine_suite.rs`).
- Let map generators and future importers produce a common map representation.
- Let every game mode produce a common scenario for the same simulation.

## Open choices and deferred work

- Whether division-scale dense combat (> 1,000 close-contact units) warrants hierarchical pathfinding, visibility caching, or formation aggregation ([ADR 0008](docs/decisions/0008-scaling-spatial-grid-and-storage-layout.md)).
- Final doctrine evaluation algorithm, rule conflicts, inheritance, and editor detail.
- Future timestep, multi-day time compression, sustainment rates, snapshot representation, and persistence schema ([ADR 0013](docs/decisions/0013-time-compression-for-multi-day-sequences.md)).
- Kilometre-scale world and terrain, air altitude, and recalibration of provisional ranges and dispersion ([ADR 0012](docs/decisions/0012-world-scale-and-terrain-resolution.md)).
- Replay determinism, recording format, and seeking.
- Alternative static hosts, dependency versions, and the supported browser/device matrix.

Do not implement campaign services, map importers, multiplayer, LLM integration, terrain deformation, or large-scale simulation machinery merely to preserve the possibility of adding them.
