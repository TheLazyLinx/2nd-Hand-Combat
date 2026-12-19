# AGENTS.md — 2nd Hand Combat

2nd Hand Combat is a 2D browser strategy game. Players set unit doctrine (engagement range, cover use, withdrawal) and watch squads fight on their own. A deterministic Rust simulation (`crates/sim-core`) is compiled to WebAssembly and runs in one Web Worker; the client (`apps/web`) is Svelte 5, TypeScript and PixiJS.

Run `npm run verify:fast` on every change.

Stop and ask the owner before any of these checkpoints:

1. Adding a dependency (Rust crate or npm package).
2. Changing the scenario `schemaVersion`.
3. Changing what a doctrine means, or updating outcome fingerprints (`crates/sim-bench/fingerprints.json`).
4. Loosening a test tolerance, or deleting or skipping a test.
5. Editing a scope document (`SCOPE.md`).
6. Adding art or audio assets.

End with a handoff under these headings:

- **Changed**: what you changed, by file or module.
- **Tested**: each command you ran and its result.
- **Test edits**: every existing test you changed, and why.
- **Doctrine / behaviour impact**: what plays differently.
- **Remaining**: what is left, and any open question.
