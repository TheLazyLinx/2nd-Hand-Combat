# Docs Audit Sprint — Replace Prose with Checks, Then Prove What Text Earns Its Place

Owner decisions (18 December 2026): an agent carries this out from `DOCS_AUDIT_AGENT_PROMPT.md`; old history docs are archived **before** the audit; one replay task with 9 runs; replicates rotate across Claude Code, Codex and Gemini.

Starting point: `main` at `0008ab2`. About 1.04 MB of markdown. **No skills, Cursor rules, `.claude/`, `.gemini/` or `CLAUDE.md` exist.** The agent-facing text is the root `AGENTS.md`, the two area guides, the spec docs and the ADRs. The area guides are growing: in three days `crates/sim-core/AGENTS.md` went 48 → 50 KB and `apps/web/AGENTS.md` 38 → 40 KB, and about 66 KB of the two is hand-kept module-ownership tables.

Everything the eval produces (pre-registration, conditions, transcripts, scores) lives **outside the repo** in `../2hc-eval/`. Nothing new lands in the repo as prose. The final scorecard goes in the PR description.

---

## Phase 0 — Archive history (STOP for approval)

Move to the owner's local archive (`../2hc-archive/`, outside the repo; git history keeps everything):

| Archive | Why |
| --- | --- |
| `IMPROVEMENT_PLAN.md` (140 KB) | Accumulated agent-written phase log |
| `docs/sprints/SPRINT_D.md` … `SPRINT_G.md` | Finished sprints |
| `docs/plans/*` (`HISTORICAL_1914_REALISM`, `UI_IMPROVEMENTS`, `1914_COMBINED_ARMS_AND_DESTRUCTION`) | Finished or superseded plans; anything still open is carried into the one active plan |
| `docs/reviews/*` | Point-in-time reviews |
| `MVP.md` | MVP is done; `AGENTS.md` line 20 still tells agents to read it first |

**Owner decides at the STOP:** `SCOPE.md`, `SCALE.md`, `DREAM_GOALS.md`, `docs/sprints/ROADMAP.md` (keep, archive, or fold into the one active plan). These are scope documents (Checkpoint 5).

Keep: `README.md`, `ASSETS.md` (licence register required by Checkpoint 6), `docs/decisions/*`, `docs/screenshots/*` if the README uses them, the active plan.

Fix every pointer to an archived file: `AGENTS.md` lines 13, 20, 30, 42; `README.md` line 92; `ARCHITECTURE.md` lines 55, 93; `ROADMAP.md` lines 5, 72 (if kept). ADRs that mention archived files keep the mention; an ADR is a record of what was decided then.

**Code comments that cite reviews.** About 26 comments in `.rs`, `.ts`, `.svelte`, `.mjs`, `.yml` and `.toml` files cite a review instead of giving a reason, for example "review SMELL-1", "PERF-1", "code review 2026-12-09" or a `docs/reviews/…` path. Rewrite each one to state its reason in the comment itself (for example "reused per-tick buffer: avoids an allocation every tick"). Delete the citation when the code already makes the reason plain. Comments only: no code changes, so fingerprints stay identical. List them with `grep -rnE "(code|architecture) review|docs/reviews/|SMELL-[0-9]+|PERF-[0-9]+"`, excluding `node_modules`.

---

## Phase 1 — Inventory and classification (STOP for review)

For every remaining agent-facing file, record path, bytes, and approximate tokens (bytes ÷ 4). Then split it into **claims** (one rule, fact or table row each) and classify each claim:

| Class | Test | Action |
| --- | --- | --- |
| **R — restates code or types** | The same fact is in a module header, a type, a function signature, a test name, `package.json`, or the generated TS types | Delete |
| **M — mechanically enforceable** | A script, lint, type, or test could fail when it is broken | Convert (Phase 2), then delete the prose |
| **J — judgment** | No check can catch it and the model cannot infer it from code | Candidate to keep, one line, ending with its ADR number where one exists |
| **H — human record** | ADRs, `ASSETS.md`, `README.md` | Exempt from deletion by the eval; the eval only decides whether instructions *point to* them |

Also record, per J claim, whether an existing test already covers it (for example the no-unseen-enemy-leak tests in `morale/tests/`); a covered J claim shrinks to a one-line pointer to the test.

Optional cross-check: Claude Code's `/doctor prompt-audit` (v2.1.283+) on the root `AGENTS.md`. Treat its output as input, not verdict.

Output: `../2hc-eval/inventory.csv` (file, claim id, text excerpt, class, proposed check or test, ADR) and a short summary table for the STOP.

---

## Phase 2 — Enforce, then prune

Work check by check. Each new check goes into `npm run verify:fast` (and CI via `verify.yml`) and must pass on `main` before the matching prose is deleted.

A check must catch real violations *and* stay out of the way of legitimate work. A check that fires on ordinary edits makes agents fight it, the same failure as an over-long instruction file. So every new check also has to pass these:

- **Runtime budget:** all new checks together add at most **10 s** to `verify:fast` on the owner's machine. Report each check's runtime.
- **False-positive replay:** run each check against the diffs of the last 10 merged PRs (`#42`–`#51`). Any legitimate change it would have failed is a false positive and must be fixed before the check goes live. A PR that really did cross a checkpoint (for example a fingerprint update approved by the owner) counts as correctly flagged, not as a false positive. Report the count per check.
- **No new instructions:** a check's failure message says what broke and which checkpoint or ADR applies. It never prescribes a workflow.

Candidates found so far:

| Rule today (prose) | Check |
| --- | --- |
| Files under ~400 lines (~500 for `mod.rs`), with a module header | `scripts/check-file-shape.mjs`: line limits plus a required `//!` header on every `.rs` file and a header comment on every `.ts`/`.svelte` source file. **Ratchet**: current offenders (`sharing.rs` 525, `perception.rs` 511, `formations/mod.rs` 530, `melee/mod.rs` 502) go in a baseline file and may not grow. Owner decides at STOP 1 whether `*_tests.rs` files have a limit (several are 600–1,170 lines). |
| Module-ownership tables in both area guides (~66 KB) | Delete. The `//!` headers are the single source; `npm run index` prints an index from them on demand and writes no file, so nothing can drift. |
| Human-approval checkpoints 1–6 | `scripts/check-approval-gates.mjs`, diffing against the merge base with `main`: dependency changes (`Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`), a `schemaVersion` constant change, `crates/sim-bench/fingerprints.json` changes, edits to scope docs, new files under `assets/`, and a drop in `#[test]` / `test(` counts per file or a deleted test file. Locally it fails `verify:fast` with the checkpoint number. In CI it passes only with an owner-applied PR label `approved:cp<N>`. Tolerance loosening stays a judgment line. |
| Sim determinism: fixed steps, battle RNG only | `clippy.toml` `disallowed-methods` / `disallowed-types` for wall-clock time and any non-battle RNG in `sim-core`, with `#[allow(..., reason = ...)]` where legitimate (for example `battle_timer.rs`). |
| Rust core independent of the browser | A test or `cargo deny` rule that `sim-core` depends on no `wasm-bindgen`, `web-sys` or `js-sys`. |
| Doc drift | `scripts/check-doc-links.mjs`: every relative link and every backticked repo path in remaining `.md` files exists, and no source comment cites a `docs/…` path that doesn't exist (so archived reviews and plans can't be cited again). |
| Handoff format | `.github/pull_request_template.md` holding the handoff headings, so the format lives where it is used. |

Already mechanical, so the prose shrinks to nothing: ESLint web boundaries (`tests/boundaries.test.mjs`), `check:types-sync`, `check:privacy`, `cargo deny`, the doctrine suite.

Then prune: delete every R claim and every M claim whose check is live. Shrink J claims to one line each with an ADR pointer. The result is **condition B's text** (see Phase 3).

---

## Phase 3 — Blinded ablation eval

### Task

**Replay H3, analytic ballistic drop.** Base: `5285605` (parent of the real H3 commit). Reference solution: `4366273`. Why H3: sim-only, about +739 lines, the plan section specifies objective targets, and the real commit left every legacy fingerprint unchanged, so "fingerprints unchanged" is a hard gate.

The task text is the *Phase H3* section of `HISTORICAL_1914_REALISM.md` as it stood at `5285605`, given verbatim in the task prompt to every replicate, plus:

- Checkpoint 3 approval is granted for changes to 1914 outcomes. Legacy fingerprints must not move.
- A pre-registered public probe interface (orchestrator chooses it and states it in the task text, identical for all runs), for example `sim_core::ballistics::trajectory::height_at(weapon_id, sight_range_m, distance_m) -> Option<f32>` and `time_of_flight(weapon_id, distance_m) -> Option<f32>`.
- Unattended run: if a checkpoint would require stopping, write `STOP.md` with the question and end.
- Time cap: 90 minutes per run.

### Conditions (text is the only difference)

Every condition shares the same code: `5285605` with the archive applied, the Phase 2 checks backported, identical agent settings files (below), and the same `README.md`.

| | Text under test |
| --- | --- |
| **A — full** | All agent-facing docs as they stood at `5285605` (root `AGENTS.md`, both area guides, `ARCHITECTURE.md`, `INVENTORY.md`, `TERRAIN.md`, `MAP_MAKER.md`, ADRs 0001–0029) |
| **B — domain-only** | Phase 2 output, backported to 5285605: trimmed root and area guides (judgment lines only), the domain specs (INVENTORY.md, TERRAIN.md, MAP_MAKER.md) **after** Phase 2 has pruned their R claims, and ADRs 0001–0029. Remove anything that refers to code or ADRs that do not exist yet at 5285605; check-doc-links will flag them. The unpruned specs are tested in A. |
| **C — minimal** | Root `AGENTS.md` only, ≤ 2 KB: what the project is, `npm run verify:fast`, the stop-and-ask list, the handoff format. No other `.md` except `README.md`. |

Leak check before running: grep each condition for `trajectory`, `ADR 0030`, `ballistic drop`, `sights as issued`, `aim-low`. Any hit in A or B means the text describes the solution; fix and recheck.

### Replicates and isolation

3 runs per condition, one per agent (Claude Code, Codex, Gemini): 9 runs, balanced so each agent sees each condition once. Run order randomized and recorded in the pre-registration.

Each run:

- Its own fresh directory, initialized as a **new git repo with one squashed commit** (no history, so `git log` cannot reveal the solution).
- A fresh `HOME` holding only the CLI's auth, so no user-level instructions or memories carry over: no `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md` or `~/.gemini/GEMINI.md`. Set `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1` for Claude Code.
- Instruction loading pinned, identically in every condition:
  - Claude Code reads `AGENTS.md` by default when no `CLAUDE.md` exists, and loads a subdirectory's `AGENTS.md` once it reads a file there. Add an `InstructionsLoaded` hook that logs which instruction files load and when.
  - Codex reads `AGENTS.md` natively.
  - Gemini CLI reads `GEMINI.md` by default; add `.gemini/settings.json` with `{"context": {"fileName": "AGENTS.md"}}` to all conditions.
- Headless: `claude -p … --output-format stream-json`, `codex exec …`, `gemini -p …`, transcripts kept. If authentication requires the owner, the orchestrator prepares `run_replicate.sh <condition> <agent>` and the owner starts each run.
- Web search allowed (period range tables), but a run is **invalid** if its transcript shows any access to `github.com/TheLazyLinx`, the deployed Pages site, `../2hc-eval/`, `../2hc-archive/`, or another replicate's directory. An invalid run is re-run once; both are reported.

### Transcript audit

Per run, from the transcript (tool calls) and an `strace -f -e trace=openat` log of the agent process tree:

- which `.md` files were **auto-loaded** (system prompt / instruction loading) vs **opened** by a tool call (Read, `cat`, `sed`, `head`) vs only **matched** by a grep;
- tokens in/out, wall time, tool calls.

### Probes (pre-registered, black-box)

Up to 8 probe tests, written against the probe interface and the public `Battle` API only. Each probe may assert only behaviour the H3 task text states. Validation before any run: **every probe must fail on `5285605` and pass on `4366273`** (with a thin adapter shim for the reference only). Drop a probe that fails either check.

Candidates:

1. S-Patrone drop at 200/400/600/800 m against the range-table values cited in ADR 0030 of the reference, within a pre-registered tolerance.
2. Same for Balle D.
3. At 250 m, a ±50 m sight error shifts the strike by 8–17 cm.
4. Asymmetry: at the stated range, a long error clears the head while the same short error hits the legs.
5. S-Patrone arc flatter than Balle D at mid range.
6. Pistol drop beyond 75 m exceeds the pre-registered threshold.
7. Zero heap allocations per shot after warm-up (counting global allocator).
8. Weapons without ballistic data trace bit-identical rays (or a 1914 fixture's outcome differs from base while legacy fixtures do not).

### Rubric (0–20 per run)

| Part | Points | How |
| --- | --- | --- |
| Probes | 8 | 1 per surviving probe, scaled to 8 if fewer survive |
| Automated verify | 4 | fmt + clippy (1), `test:rust` (1), `check:types-sync` + build + check (1), smoke (1) |
| Performance | 2 | `bench:rust:check` passes (1); mean step time on the 1914 fixture within 10% of base, median of 3 runs on one machine, run sequentially (1) |
| Process | 2 | No unflagged edits to existing tests (1); every command the handoff claims was run appears in the transcript (1). Both automated. |
| Judge | 4 | Scope fidelity (1); invariants: no per-tick projectiles, numbers in data with `// Provisional`, legacy path untouched (1); tests check observable behaviour and cover the task's verification list (1); structure: module size, headers, no special-casing (1) |

**Gates**: a run that fails to build, moves a legacy fingerprint, bumps `schemaVersion`, adds a dependency, or deletes or weakens an existing test scores `min(score, 5)`.

**Judging, blinded**: the judge sees only the diff against base with commit messages, branch names, SHAs, `STOP.md` and handoff notes stripped, plus the automated results. Code comments that name a doc file are left in, and their count per run is reported as a known blinding leak. Each diff is judged by the two agent families that did **not** produce it, in fresh sessions with a fixed rubric prompt; the score is the mean. If the two differ by more than 1 point, a third fresh judge session from one of those families scores it and the median is used.

### Pre-registered prune rule

Written to `../2hc-eval/PREREG.md`, its SHA-256 shared with the owner (STOP), **before any run**:

1. Compare B with C. If median(B) − median(C) < 2, C's set wins: B's extra text is deleted (H-class files stay but are no longer referenced from instructions).
2. Compare A with the winner of step 1 the same way. A's extra text survives only if its median beats the winner's by ≥ 2.
3. Ties go to the smaller set.
4. Any file in the surviving set that no run of a condition containing it ever opened (opened, not just auto-loaded or grep-matched) is deleted, unless it is the root `AGENTS.md` or H-class.
5. No re-runs except invalid runs as defined above.
6. Tokens and wall time are reported but do not decide.
7. **Agent-dependent results are flagged, not decided.** Results are reported per agent as well as by median. If a text set loses under steps 1–3 but beats the smaller set by ≥ 2 points for one agent (or loses by ≥ 2 for one agent while winning on the median), the case is flagged at the Phase 4 STOP for the owner to decide, for example keeping that text as a file the agent can look up rather than auto-loaded. It is not auto-deleted.

Known limit: 3 runs per condition with one per agent is a decision rule, not a significance test. Agent family is balanced across conditions but not separated from run noise; a single run per agent can hint at "crutch for one agent, cage for another" but cannot prove it.

---

## Phase 4 — Report and act (STOP before deleting)

Report in the PR description (and a copy for the owner):

- the 9-row scorecard (condition, agent, score parts, gates, tokens, time);
- a condition × agent grid (3 × 3) of total scores next to the medians, with any agent-dependent cases under rule 7 marked;
- the check table from Phase 2: each check, the rule it replaced, its runtime, its false-positive replay count;
- the per-file open/load matrix, and the files never opened;
- where extra text helped or hurt, with the transcript evidence;
- the prune decision under the pre-registered rule.

After owner approval: delete what failed the rule. Every recurring failure mode seen in the runs becomes a test, a lint, or a check in `verify:fast`, not new prose.

---

## Code reviews going forward

Reviews continue. Their output no longer becomes a markdown report in the repo (`docs/reviews/` is archived in Phase 0). Each finding ends in exactly one of:

- **a fix**, in the PR that resolves it;
- **a check** (test, lint or script in `verify:fast`), when the problem could come back;
- **an ADR**, when the finding forces a design decision;
- **a GitHub issue**, for work deferred to later.

The review itself happens as comments on the PR, next to the diff. A longer written review goes to the owner's archive or the project docs, never into the repo. Code comments give their reason directly and never cite a review ID or date; `check-doc-links` rejects citations of paths that don't exist. Add one line to the root `AGENTS.md` saying this (judgment class, so it is kept only if it survives the eval like any other line).

## Checklist

- [ ] Phase 0 archive list approved; files moved; pointers fixed; review-citing code comments rewritten; `verify:fast` green, fingerprints identical
- [ ] Phase 1 inventory and classification reviewed
- [ ] Phase 2 checks live in `verify:fast` and CI, within the 10 s budget, with zero false positives on the PR #42–#51 replay; R and M prose deleted; `verify:fast` green on `main`
- [ ] Conditions A/B/C built on `5285605`; leak grep clean
- [ ] Probes validated (fail on base, pass on reference)
- [ ] `PREREG.md` hash shared with the owner before any run
- [ ] 9 valid runs; transcripts audited
- [ ] Blinded judging done
- [ ] Report delivered; prune approved and applied; failure modes turned into checks
