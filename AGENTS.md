# AGENTS.md — 2nd Hand Combat

PROJECT: A 2D, sprite-based browser strategy game. Players configure unit doctrine (engagement range, cover use, withdrawal, etc.) and watch units fight autonomously. The first playable version is a small Sandbox battle, not a full campaign or large-scale war simulator. It must run from a link with no installation.

PRIORITIES: Correct behavior, readable code, clear module boundaries, smooth browser performance, and room to extend the game without building future features now.

PROJECT DOCUMENTS:
- `ARCHITECTURE.md` — committed direction, ownership, and open choices.
- `docs/decisions/` — numbered Architecture Decision Records (ADRs) for approved choices.
- `crates/sim-core/AGENTS.md` — Rust simulation area guide.
- `apps/web/AGENTS.md` — Svelte/TypeScript/PixiJS area guide.
- `TERRAIN.md`, `INVENTORY.md`, `MAP_MAKER.md` — gameplay-rule boundaries for terrain, inventory, and Map Maker.
- `SCOPE.md` — gameplay direction, modes, and the long-term North Star.
- `README.md` — overview, local commands, and licensing status.

Read `ARCHITECTURE.md` and the relevant area guide before implementing changes. Check the repository before assuming files, directories, commands, or tests exist. Where a document marks a choice as proposed or undecided, do not treat it as settled.

## HUMAN APPROVAL REQUIRED

Changing the meaning of a doctrine or loosening a test tolerance needs explicit human approval; an approved asset is logged in `ASSETS.md` before inclusion ([ADR 0007](docs/decisions/0007-agent-workflow-and-human-checkpoints.md)).

## CRITICAL RULES

- **4. Separate decisions from execution.** Perception and doctrine choose intentions; movement and combat systems carry them out. Do not bury doctrine logic in the renderer or UI.
- **6. Keep world and screen coordinates separate.** Use entity IDs and data-driven definitions for units, weapons, and doctrine. Avoid unnecessary inheritance and one-off hardcoding.
- **7. Use one simulation Worker initially.** Do not add threads, shared memory, or a backend without a measured need.
- **8. The MVP is complete; work is now towards production.** Active scope and direction live in `SCOPE.md`; open work is tracked in GitHub issues.
- **9. Do not implement future features by default.** No campaign economy, puzzles, vehicles, multiplayer, map importers, LLM controllers, advanced doctrine editors, or division-scale systems unless explicitly requested.
- **10. The core gameplay test is doctrine.** With the same scenario and seed, changing doctrine must produce an observable, understandable difference in unit behavior (`crates/sim-bench/tests/doctrine_suite.rs`).
- **11. Keep code modular.** Do not put unrelated logic in entry points, UI components, render loops, or large catch-all files. Reuse existing code before creating new abstractions.
- **12. Fix root causes.** Do not hide bugs with empty catches, ignored errors, misleading defaults, or disabled checks. Handle expected failures explicitly and surface unexpected ones.
- **13. Optimize where it matters.** Avoid wasteful work in simulation loops and unnecessary allocations or boundary crossings. Profile before adding complex scaling systems.
- **14. Inspect before editing.** Follow existing patterns and make the smallest coherent change. Do not overwrite unrelated work, refactor unrelated modules, or add dependencies without a reason.
- **15. Do not invent tooling.** Use commands and scripts supported by the actual repository. Do not add throwaway scripts, generated files, or scaffolding without a task-specific need.
- **16. Keep the game safe to distribute.** No license has been selected; do not add or declare one without approval.
- **17. Do not make repository-level changes unasked.** No commits, pushes, pull requests, publishing, or changes to repository settings unless the task calls for them.
- **18. Ask only when blocked by a material decision.** For a larger change, state a brief plan. For routine details, use existing conventions and proceed.

## CODE HYGIENE & VERIFICATION

- Keep source files under ~400 lines where practical (~500 lines for Rust `mod.rs` module roots), with a short module-header comment stating ownership and key invariants.
- Run `npm run verify:fast` on every change and `npm run verify` before merging.

## TEST RULES

1. Test **observable behavior**, not merely object construction, private fields, or dependency wiring.
2. For simulation work, prefer native Rust tests. Verify decisions, movement, targeting, damage, battle results, and relevant failure cases.
3. Use controlled scenarios and seeds to test doctrine differences and reproducibility. Do not claim deterministic replay across platforms without evidence.
4. For browser/adapter work, verify the real Worker/WASM path where practical. Mock-only tests do not establish that integration works.
5. Keep tests focused: one behavior per test, clear inputs, and meaningful assertions. Cover failure paths for invalid inputs or broken interfaces.
6. Do not accept tests whose only check is "does not throw" when an observable result can be asserted.
7. Run the relevant available tests and build checks after changes. Do not claim a test passed if it was not run; do not invent commands for tests that do not exist.

Keep the repository understandable without relying on chat history or an agent's private notes. A review finding ends as a fix, a check, an ADR, or a GitHub issue; code comments give their reason directly and never cite a review ID or date.
