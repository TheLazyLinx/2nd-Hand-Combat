# 0006 — Automated verification, generated contracts, and CI

- **Status:** Accepted
- **Date:** 2026-11-19
- **Phases:** 0A, 0B, 0C (implemented)
- **Related:** [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md), [ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md)

## Context

This codebase is primarily built and maintained by agents with human oversight. Architectural boundaries, cross-language wire types, dependency licences, and formatting conventions degrade rapidly when enforced only by prose documentation.

## Decision

Enforce structural and quality invariants automatically through approved dev tooling, local tiered verification scripts, and GitHub Actions CI:

1. **Generated Rust ↔ TypeScript contract (`ts-rs`).** Derive wire types in `crates/sim-core` behind an optional `ts-export` feature (`default-features = false`, zero runtime or WASM impact) and emit `apps/web/src/generated/sim-types.ts` via `npm run gen:types`. Guard against drift with `npm run check:types-sync` and a Rust `serde_json` vs. TypeScript key/variant parity test. `apps/web/src/lib/types.ts` re-exports generated types and holds only browser/Worker protocol and document wrappers.
2. **Rust dependency policy (`cargo-deny`).** Enforce allowed licences (`MIT`, `Apache-2.0`, `Unicode-3.0`), advisories, bans, and crates.io-only sources via `deny.toml` and `npm run deny:rust`, while leaving workspace crates unlicensed until a project licence is selected ([AGENTS.md](../../AGENTS.md) rule 16).
3. **Formatting, linting, and architectural boundaries.**
   - Use Prettier (`prettier-plugin-svelte`) and ESLint (`eslint.config.js`, `--max-warnings=0`) across `apps/web`, `scripts`, and `tests`.
   - Enforce frontend module boundaries in ESLint with regression tests (`tests/boundaries.test.mjs`): only `worker.ts` imports generated WASM; only `BattleClient` instantiates `Worker`; `battlefield.ts` stays snapshot-only; `worker.ts` stays free of PixiJS/Svelte/UI.
   - Enforce `sim-core` browser independence in `crates/sim-core/tests/boundaries.rs`.
4. **Tiered verification commands.**
   - `npm run verify:fast` (run on every change): Rust fmt/clippy/tests, TS contract sync, web fmt/lint, boundary tests, privacy checks/tests, WASM + Vite build, `svelte-check`/`tsc`, and `@smoke` Playwright tests.
   - `npm run verify` (run before merging and in CI): everything in `verify:fast`, plus `deny:rust`, `bench:rust`, and the full Playwright suite (including `@stress` tests). *Amended 11 December 2026 (owner decision 4, remediation PR 5): `bench:rust` is no longer a step, because the sweep only reports and can never fail (review N1); `npm run bench:rust:check` checks the step-time budgets instead, in CI's Performance workflow.*
5. **Continuous integration.** Run `npm run verify` in `.github/workflows/verify.yml` using SHA-pinned GitHub Actions and SHA-256-verified tool binaries (`wasm-pack`, `cargo-deny`), keeping the existing `.github/workflows/privacy.yml` workflow intact. *Amended 6 December 2026 (owner decision): `verify.yml` runs on pull requests, pushes to `main` (which gate the Pages deploy), and manual dispatch; feature-branch pushes run only `privacy.yml`.*

### Amendment — parallel CI and a non-blocking performance workflow (11 December 2026)

Owner decisions 4 and 5 of the 9 December 2026 code review (remediation PR 5). One serial `npm run verify` job had outgrown its timeout, and its wall-clock checks could fail the Pages deploy on a slow runner.

- **Verify (`verify.yml`, blocking, gates Pages)** runs the same npm scripts as `npm run verify`, split into parallel jobs: `rust` (`fmt:check`, `lint:rust`, `test:rust`, `deny:rust`, `check:types-sync`), `web` (`fmt:web:check`, `lint:web`, `test:boundaries`, `check:privacy`, `test:privacy`; no Rust), `build` (`build`, `check`), and `browser`, the non-`@stress` Playwright suite in four `--shard`s (three until 31 December 2026, when loaded shards timed out on 5 s waits). Each shard builds its own copy and runs one Playwright worker on its own runner, avoiding the WebGL contention that ruled out `workers: 2` on one runner.
- **Performance (`performance.yml`, not blocking)** runs `bench:rust:check` and the `@stress` specs after each merge to `main`, weekly, and on demand. It is a separate workflow, so it gates neither pull requests nor the Pages deploy. A failure there means "re-check on a quiet machine", not "revert".
- **Shared setup:** `.github/actions/rust-setup` installs the `rust-toolchain.toml` channel, the checksum-verified `wasm-pack` and `cargo-deny` binaries, and a Rust build cache (`Swatinem/rust-cache`, pinned by commit SHA; approved as a dependency, decision 4). `verify.yml`, `performance.yml`, and `pages.yml` all use it. The cache is saved only from `main`; pull requests restore it.
- **Local:** `npm run verify` remains the single pre-merge entry point and still runs the `@stress` specs; CI's blocking jobs are that set minus `@stress`.

### Amendment — each check once per state of the code (24 December 2026)

Owner decision. The same code was tested up to four times between a fix and its merge, and a moved outcome fingerprint stopped `cargo test` before most tests had run.

- **Working:** `npm run test:near -- <module>` runs one module's tests. `verify:fast` runs once, before the handoff, not on every change; the pull request runs the full suite, so `npm run verify` is no longer expected locally.
- **Fingerprints:** `check:fingerprints` is a step of its own, after everything else, in `verify:fast`, `verify` and the `rust` CI job. `test:rust` leaves that one test out and runs to the end instead of stopping at the first failing binary. Both owner-approval steps, `check:fingerprints` and `check:gates`, run even if the other fails. Approval of a changed fingerprint is unchanged (ADR 0007, checkpoint 3).
- **Behaviour:** `npm run report:conduct` counts what every soldier and gun crew does in the built-in 1914 battles, to find faults and to compare before with after. It reports and never fails: a limit on its numbers would be met by moving the numbers.

## Consequences

- Wire contract mismatches, boundary leaks, formatting churn, and disallowed dependencies fail automatically before human review.
- The approved dev dependencies (`ts-rs`, Prettier, ESLint, `prettier-plugin-svelte`, `cargo-deny`) are codified; any future dependency additions still require human approval ([ADR 0007](0007-agent-workflow-and-human-checkpoints.md)).
- Both local contributors and CI run the same verification npm scripts: `npm run verify` locally, and the same scripts split across parallel jobs in CI (amendment, 11 December 2026).
