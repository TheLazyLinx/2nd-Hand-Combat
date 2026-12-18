# AGENTS.md — `apps/web`

Area guide for Svelte, TypeScript, Worker, and PixiJS frontend work. Follow root [AGENTS.md](../../AGENTS.md) and [ARCHITECTURE.md](../../ARCHITECTURE.md) first. Each module's header comment states what it owns; `npm run index -- apps/web` lists them.

## Rules

- Rendering never resolves hits, movement, sight, or victory. TypeScript checks only the portable envelope and field shapes; Rust (`validate` / `analyze`) checks values, enums, and ranges (`tests/browser/doctrine-parity.spec.ts`).
- Use `$state.raw` for plain domain objects passed to `structuredClone` or `postMessage` ([ADR 0005](../../docs/decisions/0005-svelte-5-runes-migration.md)).
- Before beta a `schemaVersion` bump does not migrate: old documents are listed, deletable, and not opened. Once the owner declares beta, migrate in memory and never rewrite stored IndexedDB records.
- Browser tests run the real Worker/WASM path. A new field gets tests of UI editing, the IndexedDB and JSON round-trip, and Worker behaviour.
- Browser tests wait on a condition (`expect.poll`, `toPass`, a Worker message), not a fixed sleep; `expectNoFramesWhilePaused` proves a paused battle stays frozen.
