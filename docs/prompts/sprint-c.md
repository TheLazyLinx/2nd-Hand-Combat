# Sprint C agent prompt

Paste everything below the line into a coding agent session at the repository root. Run it once per phase. Each run delivers one phase as one pull request. To target a specific phase, replace `NEXT` in the first line with the phase number.

---

You are implementing **Phase NEXT** of Sprint C for 2nd Hand Combat. `NEXT` means the lowest-numbered phase from 8 to 13 in `IMPROVEMENT_PLAN.md` that still has unchecked items. Do only that phase. If an earlier phase has unchecked items, stop and report it. Do not start a later phase.

## 1. Read before writing any code

Read these in full: `AGENTS.md`, `ARCHITECTURE.md`, `crates/sim-core/AGENTS.md`, `apps/web/AGENTS.md`, the Sprint C section of `IMPROVEMENT_PLAN.md`, `docs/decisions/0009-two-term-dispersion-and-traced-shots.md`, and `docs/decisions/0010-recursive-groups-and-doctrine-inheritance.md`. Also read every source file your phase touches before editing it.

The plan section and the ADRs are the specification. If this prompt, the plan, an ADR, and the code disagree, do not pick one silently: stop and report the conflict.

Then post a short plan: the files you will change, the new types and fields, the tests you will add, and which human checkpoints you expect to hit. Proceed unless a checkpoint is due.

## 2. Non-negotiable rules

1. **Human checkpoints stop work.** When you reach one, stop, present the evidence below, and wait for explicit approval. Do not continue around it, and do not treat this prompt as approval. Expected checkpoints:

   | Phase | Checkpoints |
   | --- | --- |
   | 8 | Fingerprint change from the target-selection fix (3) |
   | 9 | Fingerprint and doctrine-meaning change (3); MVP.md wording (5) |
   | 10 | Schema v4 (2); SCOPE.md and MVP.md wording (5) |
   | 11 | MVP.md wording (5) |
   | 13 | New GitHub Actions, even official ones (flag them as dependencies) |

   Evidence for a fingerprint checkpoint: the `npm run report:doctrine` summary before and after, the fingerprint diff, and one paragraph explaining *why* each shift follows from the change.
2. **No new crates or npm packages.** If you believe one is needed, stop and ask.
3. **Never leak unseen enemies.** Perception, memory, decisions, routing, and shared reports read only what some unit actually observed, at the position and time it was observed. Fog-of-war snapshots must not carry live state the viewer could not know.
4. **Determinism.** All randomness comes from the battle's seeded RNG, drawn in unit-ID order. Same scenario and seed gives the same snapshots and events.
5. **Simulation owns outcomes.** The renderer draws snapshots and events. It never decides hits, damage, visibility, or contacts.
6. **World-space units.** New ranges and radii are metres in definitions or `TUNING`, never cell counts or magic numbers in loops. Do not add assumptions that one cell equals one metre.
7. **Do not weaken tests.** No loosened tolerances, deleted tests, `#[ignore]`, or skipped Playwright specs without approval (checkpoint 4). If an existing test must change, say so explicitly in the handoff.
8. **Bounded hot paths.** No per-tick allocation in loops that run per unit or per shot. New per-tick systems run on staggered cadences where the plan says so.
9. **File hygiene.** Keep files around 400 lines or fewer, each with a module header comment stating ownership and invariants. Split modules rather than growing `combat.rs`, `map.rs`, or `battle.rs` further.
10. **Scope.** Implement only the current phase's checklist. Do not build suppression, stance, fatigue, morale, radios, terrain damage, or 1914 content, even if they look like small additions.

## 3. Phase gates: the phase is not done until all of these hold

**Phase 8**
- A seeded test reproduces finding #2 and now shows the exposed target receiving fire.
- `#[cfg(test)]` catalog entries prove sight, movement, and approach read the unit and weapon definitions (a short-range weapon closes to its own range; a faster unit arrives sooner).
- `grep` finds no `INFANTRY_SPEC` or `SPEED` in `map.rs` query paths.
- Fingerprints are unchanged by the #3 work, verified separately from #2.

**Phase 9**
- The numeric tests in the ADR pass: MOA conversion, 50%-circle convention, and quadrature.
- Seeded multi-trial tests show: hit rate falls with range; partial cover lowers hits and produces wall impacts; a friendly on the line of fire can be hit; vegetation stops some rounds; a wall shields a soldier from a blast.
- `hit_chance` no longer exists. `exposure` no longer scales hit probability.
- Impact events reach the browser in both JSON and compact snapshot paths. A Playwright test sees tracers or impacts rendered from them.
- `npm run bench:rust` meets every ADR 0001 native target at 8 v 8. `sweep-1000-contact` before and after are recorded in the plan.
- The provisional calibration values and their reasoning are written into the docs.

**Phase 10**
- Validation rejects cycles and over-depth trees, and flags every other ADR 0010 rule with typed issue codes.
- Doctrine resolution has tests for each inheritance level and for provenance.
- **Every existing fingerprint is identical after v4 migration.** Any difference is a bug in this phase, not a checkpoint.
- Browser tests load v1, v2, and v3 documents from IndexedDB and JSON. Map Maker can build a two-level group tree, set a leader, override doctrine at the group level, and show the inherited source.

**Phase 11**
- Every test listed in the plan passes, including: out of voice range means no report; reports arrive only after the delay; reported positions never equal a later true position of an unseen enemy; ungrouped battles are identical with sharing on and off.
- Existing fingerprints are unchanged. The company-scale benchmark exists and its baseline is recorded.
- ADR 0011 is written and indexed.

**Phase 12**
- Viewer changes leave outcomes bit-identical (native test).
- A browser test shows a hidden enemy absent from the faction-view snapshot and rendered field, and present in All-seeing.

**Phase 13**
- The workflow builds with pinned, verified tools and deploys only after verification passes.
- ADRs 0012 and 0013 are written with status Proposed and indexed. They make no code changes.

## 4. Working loop

1. Branch `feature/phase-N-<short-name>` from the latest `main`.
2. Work in small steps. Run `npm run verify:fast` after each meaningful change. Run `npm run gen:types` whenever wire types change.
3. Before declaring the phase done, run `npm run verify` (full), `npm run bench:rust`, and `npm run report:doctrine`.
4. Update the docs the phase names (TERRAIN.md, INVENTORY.md, MAP_MAKER.md, ARCHITECTURE.md, the area AGENTS.md files) so they describe behaviour and contracts, not internals.
5. Check off completed items in `IMPROVEMENT_PLAN.md` in the same change that completes them. Do not check off an item that is only partly done. Split it and leave the rest unchecked.
6. Open one pull request for the phase.

## 5. Handoff (end of every run)

Report in the format from `AGENTS.md`:
- **Changed:** what and where.
- **Tested:** each command run and its result. Never claim a check passed that you did not run.
- **Test edits:** every edit to an existing test, or "none".
- **Doctrine / behaviour impact:** before/after doctrine report summary and fingerprint explanation, or "fingerprints unchanged (verified)".
- **Checkpoints:** which were reached, and whether approval was given or is pending.
- **Remaining:** unchecked items, known issues, and open questions for the human.
