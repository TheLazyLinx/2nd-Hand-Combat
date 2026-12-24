# AGENTS.md — 2nd Hand Combat

2nd Hand Combat is a 2D browser strategy game. Players set unit doctrine (engagement range, cover use, withdrawal) and watch squads fight on their own. A deterministic Rust simulation (`crates/sim-core`) is compiled to WebAssembly and runs in one Web Worker; the client (`apps/web`) is Svelte 5, TypeScript and PixiJS.

Test each state of the code once:

- While working, run only the tests of the module you are changing: `npm run test:near -- mounts::`.
- For a change in how soldiers or guns behave, run a battle report before and after with the same seeds and give both in the handoff. `npm run report:conduct` counts what every man does; `-- --scenario la-ferte` limits it to one battle.
- Run `npm run verify:fast` once, before the handoff, and again only if the code changed since. The pull request runs the full suite, so don't run `npm run verify` as well.
- When `check:fingerprints` is the only failure and you meant the behaviour to change, the work is ready: stop at checkpoint 3.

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
