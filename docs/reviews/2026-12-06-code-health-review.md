# Code Health Review — 6 December 2026

Scope: whole repository at `3530a5b` (after the Sprint E and Sprint F merges). Covers bugs, architecture and boundary problems, code smells, file-size debt, performance risks, balance, tooling, and documentation drift.

Method: I read the core paths (`battle.rs`, the WASM adapter, Worker, `BattleClient`, `LiveBattle`, Skirmish and Officer Mode setup, fog, orders, inventory, results, and the renderer update loop). I scanned the whole tree for panics, lint suppressions, allocations in per-tick code, duplicated rules, and line counts. I took the balance and performance figures from the recorded `report1914`, `mg-study`, and `bench` tables in `IMPROVEMENT_PLAN.md` and did not re-run them. Findings marked **(code reading)** come from reading the code and were not reproduced in a browser.

Baseline at the time of review: `npm run test:rust` passed (362 tests, 0 failed, 0 ignored). Browser, lint, and benchmark suites were not re-run for this review.

This review changes no code, tests, fingerprints, or scope documents. **Status: closed 7 December 2026** (Sprint G Phase 43). Every finding is fixed or deferred with a reason; see [Resolution](#resolution-sprint-g-closed-7-december-2026).

## Rating scale

| Severity | Meaning |
| --- | --- |
| **Critical** | Data loss, crash, or broken core loop on a common path. None found. |
| **High** | A user-visible bug on a reachable path, or a gap that defeats a core project goal (doctrine readability, balance targets, browser stall ceiling). |
| **Medium** | A real defect on an uncommon path, an architecture or boundary violation, or debt that is actively slowing work. |
| **Low** | A smell, small inefficiency, or documentation drift with little immediate impact. |

**Effort**: **S** = under half a day, **M** = one or two days, **L** = several days or a phase of its own.

## Summary

| ID | Finding | Area | Severity | Effort |
| --- | --- | --- | --- | --- |
| [BUG-1](#bug-1) | Skirmish cannot start a custom scenario that has Officer Mode defaults | Web / adapter | **High** | S |
| [BAL-1](#bal-1) | A 3:1 attack with competent tactics does not reliably reach its win target (now 25–33%; defender bias itself is intended) | Balance | **High** | L |
| [BAL-2](#bal-2) | The *La Ferté* flank is destroyed at the lane entrance; the French support gun dies within 5 s | Behaviour / balance | **High** | M |
| [PERF-1](#perf-1) | Worst-step spikes of 400 ms or more on reachable 1914 setups are not gated by any budget | Performance | **High** | M |
| [ARCH-1](#arch-1) | 17 production files exceed the line cap, 4 of them by 2–3× | Code hygiene | **Medium** | L |
| [ARCH-2](#arch-2) | `Battle::step_with` is a ~400-line god function | Simulation core | **Medium** | M |
| [ARCH-3](#arch-3) | The viewer lock and commander sync live in `sim-wasm`, and the lock can be bypassed | Adapter boundary | **Medium** | S |
| [ARCH-4](#arch-4) | Hand-copied wire constants in TypeScript (compact layout, plan limits) | Rust/TS contract | **Medium** | M |
| [ARCH-5](#arch-5) | The item registry is positional, hand-numbered, and duplicated for `cfg(test)` | Simulation data | **Medium** | M |
| [ARCH-6](#arch-6) | Production paths behave differently under `cfg(test)` | Simulation core | **Medium** | M |
| [ARCH-7](#arch-7) | Modules were split by size, not by responsibility (`orders/view.rs`) | Simulation core | **Medium** | S |
| [BAL-3](#bal-3) | *Vaux-sur-Semois* misses its balance target and is dominated by flank asymmetry | Balance | **Medium** | M |
| [BAL-4](#bal-4) | Timeout objective victory hands contested scenarios to the initial owner | Balance / rules | **Medium** | S |
| [PERF-2](#perf-2) | Fog visibility is recomputed up to ~7× per published frame | Performance | **Medium** | S |
| [TOOL-1](#tool-1) | The CI "pinned Rust toolchain" step does not pin anything | CI / determinism | **Medium** | S |
| [SMELL-1](#smell-1) | 35 `too_many_arguments` suppressions: missing context structs | Simulation core | **Medium** | M |
| [SMELL-2](#smell-2) | TypeScript duplicates Rust validation rules | Web | **Low** | S |
| [SMELL-3](#smell-3) | Two subtree helpers; group hierarchy logic lives in `fog.rs` | Simulation core | **Low** | S |
| [SMELL-4](#smell-4) | Two hostility predicates; the "diplomacy hook" is bypassed | Simulation core | **Low** | S |
| [SMELL-5](#smell-5) | Stagger and phase scheduling duplicated four times | Simulation core | **Low** | S |
| [SMELL-6](#smell-6) | Tuning literals scattered through decision and order code | Simulation core | **Low** | M |
| [SMELL-7](#smell-7) | Dead-code allowances with misleading comments | Simulation core | **Low** | S |
| [BUG-2](#bug-2) | The Worker leaks a `WasmBattle` when the start viewer is rejected | Worker | **Low** | S |
| [BUG-3](#bug-3) | Setup analysis can stay empty after a failed saved-scenario check | Web | **Low** | S |
| [PERF-3](#perf-3) | Per-tick heap allocations in the step, combat, and order paths | Performance | **Low** | S |
| [TEST-1](#test-1) | Oversized browser specs and a few fixed-time waits | Tests | **Low** | M |
| [DOC-1](#doc-1) | Documentation drift (missing ADRs, stale status lines, stale issue list) | Docs | **Low** | S |


## Resolution (Sprint G, closed 7 December 2026)

Every finding was scheduled in [SPRINT_G.md](../sprints/SPRINT_G.md). Phase numbers refer to Sprint G phases; each phase's record holds the detail and measurements.

| ID | Status | Phase | Outcome |
| --- | --- | --- | --- |
| [BUG-1](#bug-1) | Fixed | [36](../sprints/SPRINT_G.md#phase-36--quick-fixes-and-documentation-drift-no-outcome-change) | A Skirmish run drops `officerMode`; browser test in `map-maker.spec.ts`. |
| [BUG-2](#bug-2) | Fixed | 36 | The Worker frees the `WasmBattle` when the start viewer is rejected. |
| [BUG-3](#bug-3) | Fixed differently | 36 | `checkStructure` no longer supersedes setup analysis. No test: the failure needs a race a browser test cannot reliably produce. |
| [BAL-1](#bal-1) | **Deferred** | 39, 42 | Owner, Checkpoint G2 (7 December 2026): left open for a separate manual balance pass. The tools are in place: the arrival condition (Phase 39) and the covered-flank variants. At 30 seeds: *La Ferté* 3:1 frontal 16/30, 3:1 sunken-lane flank 0/30, *Château-Bois* fire and manoeuvre on arrival 5/30. |
| [BAL-2](#bal-2) | Fixed | [35](../sprints/SPRINT_G.md#phase-35--la-ferté-the-flank-and-the-support-gun-bal-2), 40 | The flank reaches its assault line and the St-Étienne survives. MG pivot speed is handled by ADR 0026 §4. The assault itself still fails, which is BAL-1. |
| [BAL-3](#bal-3) | Closed, edge accepted | 40, 42 | Root cause fixed in the engine: a column took its files from member order, so one side's followers swapped files as the march began. *Vaux*, 30 seeds: as authored France 9 / Germany 16 / 5 draws; mirrored France 9 / Germany 19 / 2 draws. The owner accepted the remaining German edge at G2. |
| [BAL-4](#bal-4) | Fixed | 42 | Owner decision: the time-limit result reports `ObjectiveHeld` separately from `Objective` (captured). |
| [PERF-1](#perf-1) | Fixed | [37](../sprints/SPRINT_G.md#phase-37--structural-refactor-and-performance-rust-fingerprints-identical) | Investigation search budget and no re-arm on unreachable contacts. Budgeted `1914-vaux-loose` row: unloaded in Phase 43, mean 8.4 ms, worst 46.2 ms (≤ 50 ms exception). |
| [PERF-2](#perf-2) | Fixed | 37 | One `ViewerFrame` per publish; one `publish_frame` WASM call. |
| [PERF-3](#perf-3) | Fixed | 37 | Step, combat, and decision scratch buffers. Order-path `BTreeSet`s and compliance strings left, bounded by plans and events. |
| [ARCH-1](#arch-1) | Fixed | 37, 38, 43 | Every file the review listed is under its cap. Files still over the cap, each with a reason, are listed in Phase 43. |
| [ARCH-2](#arch-2) | Fixed | 37 | `step_with` runs named stages in `battle/step.rs` and `battle/decide.rs`. |
| [ARCH-3](#arch-3) | Fixed | 36 | `viewer_policy.rs` in `sim-core`; native tests and `officer-viewer-lock.spec.ts`. |
| [ARCH-4](#arch-4) | Fixed | [38](../sprints/SPRINT_G.md#phase-38--contracts-and-web-hygiene-no-outcome-change) | `compact_layout.rs` and the plan limits are generated into TypeScript; `check:types-sync` covers them. |
| [ARCH-5](#arch-5) | Fixed | 37 | One compile-time item registry with stable string IDs. |
| [ARCH-6](#arch-6) | Fixed | 37 | Test-only specs and wrappers moved to fixtures; the remaining `cfg(test)` items in production files never run inside a step. |
| [ARCH-7](#arch-7) | Fixed | 37 | `orders/view.rs` is read-only; the mutating stages moved to `orders/plans.rs`. |
| [SMELL-1](#smell-1) | Fixed | 37 | 5 allowances remain, each with a one-line reason. |
| [SMELL-2](#smell-2) | Fixed | 38 | TypeScript shows the Rust `check_order` result; `planIssues` deleted. |
| [SMELL-3](#smell-3) | Fixed | 37 | `groups::subtree_ids`, linear and deterministic. |
| [SMELL-4](#smell-4) | Fixed, with a deviation | 37 | `types::is_hostile` is the single predicate (the scenario method was removed, not kept as the entry point). |
| [SMELL-5](#smell-5) | Fixed | 37 | `schedule.rs`. |
| [SMELL-6](#smell-6) | Fixed | 37 | `TUNING.search` and `TUNING.orders`; Phase 42 calibrated through them. |
| [SMELL-7](#smell-7) | Fixed | 36 | Dead items removed. |
| [TOOL-1](#tool-1) | Fixed | 36 | CI installs from `rust-toolchain.toml` and fails on a mismatch. Not yet run on GitHub. |
| [TEST-1](#test-1) | Fixed | 36, 38 | Specs split by feature; the fixed waits replaced by condition waits. |
| [DOC-1](#doc-1) | Fixed | 36, 43 | ADR 0010 rewritten, stale rows and status lines fixed, issue list archived; Sprint G docs updated in Phase 43. |

---

## Bugs

<a id="bug-1"></a>
### BUG-1 — Skirmish cannot start a custom scenario that has Officer Mode defaults — **High**, effort S (code reading)

**Where:** [skirmish-setup.svelte.ts:57-67](../../apps/web/src/components/skirmish/skirmish-setup.svelte.ts#L57-L67), [skirmish-setup.svelte.ts:210-216](../../apps/web/src/components/skirmish/skirmish-setup.svelte.ts#L210-L216), [worker.ts:309-317](../../apps/web/src/worker.ts#L309-L317), [sim-wasm/src/lib.rs:56-66](../../crates/sim-wasm/src/lib.rs#L56-L66), [MakerSidebar.svelte:240-248](../../apps/web/src/components/maker/MakerSidebar.svelte#L240-L248)

**What happens:** in Map Maker, ticking *Include Officer Mode defaults* creates `officerMode` with `allowAllSeeingViewer: false`. **Test battle**, or opening that saved scenario in Skirmish, keeps the block (`fromCatalog` clones `initial.scenario` as is). Skirmish then always starts with `viewer: { kind: 'allSeeing' }`. In the Worker, `set_viewer_json` refuses any non-Commander viewer while `allow_all_seeing_viewer` is false. The start throws, and the screen goes to the `error` phase with "Officer Mode locks viewer to Commander POV…".

Even when All-seeing is allowed, Skirmish runs a battle with the Officer Mode order system and a bound commander but offers no order UI.

**Coverage gap:** `map-maker.spec.ts` enables Officer Mode defaults but only exports the file. No test starts that scenario in Skirmish.

**Fix direction:** decide what a Skirmish run of an Officer-Mode-authored scenario means. Either strip `officerMode` from the Skirmish copy (Vanilla run), or route it to Officer Mode. Add a browser test for "Test battle" with Officer Mode defaults ticked.

<a id="bug-2"></a>
### BUG-2 — The Worker leaks a `WasmBattle` when the start viewer is rejected — **Low**, effort S

**Where:** [worker.ts:314-317](../../apps/web/src/worker.ts#L314-L317)

`const next = new WasmBattle(...)` is created, then `next.set_viewer_json(...)` may throw (BUG-1 path). `next` is never `free()`d, so the whole battle's WASM memory leaks until the Worker is terminated. Wrap the viewer call in `try` and `next.free()` on failure.

<a id="bug-3"></a>
### BUG-3 — Setup analysis can stay empty after a failed saved-scenario check — **Low**, effort S (code reading)

**Where:** [live-battle.svelte.ts:141-164](../../apps/web/src/components/live-battle.svelte.ts#L141-L164)

`checkStructure` bumps `analysisRevision`, which discards any in-flight setup analysis, but leaves `analyzed` pointing at the current scenario. If the saved record fails the structural check, the setup scenario object does not change. `analyze()` then returns early (`scenario === this.analyzed`), so `analysis` stays `null` until the next edit, along with the readiness readout. Reset `this.analyzed = null` in `checkStructure`.

---

## Balance and behaviour

Source: `report1914 --seeds 10`, `mg-study`, and the Vaux 60-seed tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md) (Sprint F Phase 32–33). The owner deferred these balance passes on 6 December 2026. They are listed here so the next pass starts from one place.

<a id="bal-1"></a>
### BAL-1 — A 3:1 attack with competent tactics does not reliably reach its win target — **High**, effort L

A strong defender bias is **intended** (owner, 6 December 2026). In 1914, without LMGs, mortars, rifle grenades, or artillery support, a prepared defence should beat an equal attacker. The defect is narrower: **3:1 local superiority with competent tactics should win 25–33% of seeds** (owner target, revised on 6 December 2026 from "at least 50%" because there is no artillery yet). Current results:

| Scenario | 3:1 variant | French wins (10 seeds) |
| --- | --- | --- |
| La Ferté | as authored | 3 |
| La Ferté | all reinforcements join the sunken-lane flank | 0 (the flank stalls, see [BAL-2](#bal-2)) |
| Château-Bois | as authored | 0 |
| Château-Bois | fire and manoeuvre | 1 |

These results do not yet measure balance, because the "competent tactics" variants do not actually carry out their tactics:

- The flank stalls ([BAL-2](#bal-2)).
- Fire and manoeuvre is a timed swap, because plans have no "when the other squad arrives" condition.

*La Ferté* 3:1 as authored (3 of 10) is already inside the revised band. That is a frontal attack, though, not the competent-tactics case. The tactics variants (flank, fire and manoeuvre) win 0–1 of 10 because they are not carried out.

**Recommendation:** fix BAL-2 and add the arrival condition first. Then re-measure against the 25–33% target over 30 seeds before tuning anything (MG suppression, approach posture, [BAL-4](#bal-4)).

<a id="bal-2"></a>
### BAL-2 — The *La Ferté* sunken-lane flank never reaches the guns — **High**, effort M

The "1re escouade flanks through the sunken lane" variant gives **DE Objective 10 of 10 at 1800 s**, with only 13.6 / 0.8 casualties. The 3:1 flank variant gives the same (21.6 / 1.2). A full-length battle with fewer than one German casualty means the flanking squad never closes, so this is a behaviour problem rather than a tuning one.

**Investigation (6 December 2026, read-only):** I ran a scratch trace harness outside the repository against `sim-core` and `sim-bench`, using seeds 1–3, with no repository changes. The flank does not stall. It is destroyed at the lane entrance within about 30 s, and the remaining ~1700 s is the clock running out. Four causes, from largest to smallest:

1. **The French base of fire is dead within 5 s of the start, in every La Ferté variant.** The St-Étienne crew in the crest copse can see, and be seen by, both MG 08s at 200 m from the first tick. The gun fires one 5-round burst on tick 1–4, and the crew is hit from **tick 2** (0.10 s) by both MG 08s and by riflemen at about 150 m. All three are down by 5 s, and the gun fires 5 rounds in the whole battle. Removing its opening order changes nothing, because it opens direct fire on tick 2–4 anyway. Nothing suppresses the MG 08s for the rest of the battle. Underlying problem: **no reaction or lay time**. A gunner engages a target revealed on the previous tick and hits with his first burst at 200 m. The crew also starts standing.
2. **The lane is not dead ground where it crosses the western crest.** The lane is cut 1.4 m into the +4 m crest (floor about +1.1 to +2.6 m at x 70–85). It runs straight toward the German gun line, so the MG 08s on the +6 m terrace fire along its length from 225–265 m, and its banks give no cover. All three runs stop at x ≤ 84. A scratch-only 3.0 m-deep lane reaches x ≈ 100 and is still destroyed on the crest. East of the crest, the lower-terrace lip does mask the lane from the guns.
3. **Skirmish Line takes the squad out of the lane.** At most 4 of 10 men are ever inside the cut (y 35–45); the line spreads across y 24–64, over the banks and open crest. In a scratch-only Column run, all 10 men are in the cut at 55–60 s. Under fire they spill onto the banks, and the outcome barely changes, because cause 2 dominates.
4. **The MG 08 pivots onto out-of-arc targets in 4 s**, so its initial arc does not protect the lane.

**Fix directions** (decisions for the owner):
- Reaction and lay time belongs in the agreed aiming model (line-up time for a new target, longer for a heavy MG traversing and laying).
- Revise the scenario: place the St-Étienne out of the MG 08s' initial view or start it silent, with a prone crew, and bend the lane behind the crest or carry it in dead ground.
- Make narrow-corridor movement keep a squad in file, either with a plan-step formation or with formation slots that respect the route corridor.
- Then add a native regression test that the flank reaches its assault line.

<a id="bal-3"></a>
### BAL-3 — *Vaux-sur-Semois* misses its balance target and is dominated by flank asymmetry — **Medium**, effort M

The owner asked for a very slight German edge from the better rifle. As authored, France leads 33 / 20 / 7 over 60 seeds. Mirroring the map north–south swings the result to 15 / 39, a much larger effect than rifles, uniforms, or volley cadence. The rifle study shows volley synchronisation, not rifle quality, decides Lebel vs Gewehr 98: at will the record is 26 / 26.

**Recommendation:** balance the map's two flanks first (the toll-house and the garden wall), then revisit the rifle and volley edge.

**Root cause of the rifle edge (found 6 December 2026):** the time between shots is the weapon's bolt cycle (`weapon.cooldown`, Lebel 3.5 s, G98 2.7 s), slowed only when the soldier is pinned ([aim/mod.rs:340](../../crates/sim-core/src/aim/mod.rs#L340)). There is no time for finding or aiming at a target. The shooter's 20 MOA spread is fixed and does not improve with aiming time. The bolt is therefore always the bottleneck, and G98 squads put out about 30% more fire at every range. In the 6 December `rifle-study --seeds 20`, the G98 wins 16–18 of 20 in volley and 10–17 of 20 at will. See [Owner decisions](#owner-decisions-6-december-2026) for the agreed direction.

<a id="bal-4"></a>
### BAL-4 — Timeout objective victory hands contested scenarios to the initial owner — **Medium**, effort S (design decision)

**Where:** [results.rs:95-100](../../crates/sim-core/src/results.rs#L95-L100), [objectives/mod.rs:216-236](../../crates/sim-core/src/objectives/mod.rs#L216-L236)

At the time limit, a faction that strictly owns more zones wins by `Objective`. Zones start with `initialOwner`, so a defender that simply survives wins. Most German *Château-Bois* wins are of this kind (9 of 10 as authored, at about 1640 s). The rule is defensible, but it removes any draw or attacker-pressure outcome and hides attacker progress. Consider recording "held" separately from "captured", or using a capture-progress tiebreak. **Changing this rule changes doctrine outcomes and fingerprints, so it needs owner approval (ADR 0007).**

---

## Performance

<a id="perf-1"></a>
### PERF-1 — Worst-step spikes of 400 ms or more on reachable 1914 setups are not gated — **High**, effort M

- Unloaded native measurement: *Vaux* "Loose Skirmish" worst step is **403 ms** (Phase 33 recheck).
- Loaded `report1914`: worst steps reach **894 ms** (Vaux Loose) and **1,344 ms** (French Loose vs German Column).
- *Château-Bois* worst steps are still 98–100 ms unloaded after the order-route fix.

ADR 0001 sets `>50 ms steps == 0` natively and a `<250 ms` Worker stall ceiling in the browser. WASM runs slower than native. Players reach these setups through the *Loose Skirmish* preset in Skirmish, yet `bench:rust:check` budgets only its 12 benchmark rows, which do not include these variants. A hitch of more than a second is likely in the browser.

**Recommendation:** add at least one Loose-doctrine 1914 variant to the budgeted benchmark set (as an accepted-exception row if needed), profile the spike (earlier spikes were routing protected searches and ray tests), and cap per-tick search work the way `ROUTING_SEARCHES_PER_TICK` does for routing.

<a id="perf-2"></a>
### PERF-2 — Fog visibility is recomputed up to ~7× per published frame — **Medium**, effort S

**Where:** [battle.rs:202-381](../../crates/sim-core/src/battle.rs#L202-L381), [sim-wasm/src/lib.rs](../../crates/sim-wasm/src/lib.rs), [worker.ts:136-173](../../apps/web/src/worker.ts#L136-L173)

Each `*_for_viewer` method calls `viewer_vis()`, which runs `ViewerVisibility::compute`. That pass allocates several `Vec<bool>` of the unit count and runs `detectable_t` ray tests for non-fresh sightings. A compact publish calls compact units, impacts, viewer contacts, groups, objectives, mounts, officer, inventory, and inspection, so a non-All-seeing viewer pays this 6–8 times per frame. Compute it once per publish (for example, a `Battle::publish_frame(viewer)` returning every viewer-filtered part, or a cache keyed by `(tick, viewer)`).

<a id="perf-3"></a>
### PERF-3 — Per-tick heap allocations in hot paths — **Low**, effort S

- [battle.rs:465](../../crates/sim-core/src/battle.rs#L465) and [battle.rs:535-543](../../crates/sim-core/src/battle.rs#L535-L543): `contacts`, `decisions`, and `routing_granted` are allocated every tick, although `Battle` already keeps scratch buffers.
- [combat.rs:100-172](../../crates/sim-core/src/combat.rs#L100-L172): `near_misses`, `suppression_scratch`, `hits`, `buddy_aids`, and `heals` are allocated every tick.
- [orders/view.rs:30-34](../../crates/sim-core/src/orders/view.rs#L30-L34): each active plan builds a `HashSet` subtree every tick through an O(groups² × depth) walk (see [SMELL-3](#smell-3)), plus `String` event payloads.

None of these break a budget today, but they run counter to AGENTS.md rule 13 and are cheap to move into scratch fields.

---

## Architecture and boundaries

<a id="arch-1"></a>
### ARCH-1 — 17 production files exceed the line cap — **Medium**, effort L

The cap is about 400 lines, or 500 for `mod.rs`. Counts below exclude inline `mod tests` blocks:

| File | Production lines | Cap |
| --- | ---: | ---: |
| `crates/sim-core/src/map.rs` | 1,360 | 400 |
| `crates/sim-core/src/navigation.rs` | 1,147 | 400 |
| `crates/sim-core/src/battle.rs` | 888 | 400 |
| `crates/sim-core/src/inventory.rs` | 876 | 400 |
| `crates/sim-core/src/definitions/mod.rs` | 841 | 500 |
| `crates/sim-core/src/validation.rs` | 761 | 400 |
| `crates/sim-core/src/unit.rs` | 723 | 400 |
| `crates/sim-core/src/decisions/mod.rs` | 707 (about 290 are inline acceptance tests) | 500 |
| `crates/sim-bench/src/bench.rs` | 650 | 400 |
| `crates/sim-bench/src/doctrine_suite.rs` | 617 | 400 |
| `crates/sim-core/src/ballistics.rs` | 602 | 400 |
| `crates/sim-core/src/types/doctrine.rs` | 596 | 400 |
| `crates/sim-core/src/definitions/ww1.rs` | 557 | 400 |
| `crates/sim-core/src/item_actions.rs` | 444 | 400 |
| `crates/sim-core/src/groups.rs` | 437 | 400 |
| `crates/sim-core/src/mounts/crew.rs` | 431 | 400 |
| `crates/sim-core/src/types/snapshot.rs` | 401 | 400 |

Web files over 400 lines: `style.css` (1,047), `tactical-layer.ts` (465), `DoctrineEditor.svelte` (463), `scenario-library.ts` (443), `worker.ts` (439), `map-view.ts` (421), `battle-layer.ts` (409). Browser specs: `skirmish.spec.ts` (1,966) and `scenario-library.spec.ts` (1,329).

Several individual functions are also very long: `map::eval_rays_chunked_t` (~290 lines), `map::spotting_cost_chunked_t` (~230), and `Battle::step_with` (~400, see [ARCH-2](#arch-2)).

**Suggested splits:**
- `map.rs` → `map/{bounds,rays,spotting,exposure,movement}.rs`, with the `#[cfg(test)]` wrapper functions moved into a test module.
- `navigation.rs` → `navigation/{scratch,astar,dijkstra,route}.rs`.
- `inventory.rs` → item registry vs. `Inventory` accounting.
- `validation.rs` → structural vs. draft/start vs. analysis.
- `unit.rs` → perception memory vs. combat state vs. vitals.

The geometry and path oracles in `oracles.rs` already guard bit-identical behaviour, so these splits can be verified mechanically.

<a id="arch-2"></a>
### ARCH-2 — `Battle::step_with` is a ~400-line god function — **Medium**, effort M

**Where:** [battle.rs:429-830](../../crates/sim-core/src/battle.rs#L429-L830)

The function inlines perception bookkeeping, the routing-budget grant loop, decision scheduling (stagger, cadence, in-contact interval), ally gathering for withdrawal, the compliance gate, and decision application. It also contains a `#[cfg(test)]` block (see [ARCH-6](#arch-6)). The documented pipeline (sustainment → perception → morale → orders → formations → decisions → movement → combat → objectives → results) is a good shape, but it is hard to see in code.

**Recommendation:** extract `schedule_decisions`, `grant_routing_searches`, `apply_decisions`, and `gather_withdrawal_allies` into a `battle/` module (`battle/{mod,schedule,apply}.rs`) without changing order or RNG draws, and check the result with fingerprints.

<a id="arch-3"></a>
### ARCH-3 — The viewer lock and commander sync live in `sim-wasm`, and the lock can be bypassed — **Medium**, effort S

**Where:** [sim-wasm/src/lib.rs:40-88](../../crates/sim-wasm/src/lib.rs#L40-L88), [fog.rs:117-126](../../crates/sim-core/src/fog.rs#L117-L126)

`crates/sim-core/AGENTS.md` says "Never put gameplay rules or validation logic inside `crates/sim-wasm`", yet three Officer Mode rules live only there:

- the Commander POV lock (`allow_all_seeing_viewer`);
- the initial viewer binding;
- following 2IC handover in `advance`.

Native consumers (tests, sim-bench) never exercise them.

The lock only checks `matches!(requested, Viewer::Commander { .. })`, so `Viewer::Commander { unit_id: <any unit, including an enemy> }` passes. `ViewerVisibility::compute` accepts any unit ID, and the next `advance` re-syncs the viewer to the real commander. Pausing therefore lets a player view from an enemy soldier's perspective.

**Recommendation:** move viewer policy into `sim-core` (for example, a `Battle::resolve_viewer(requested) -> Result<Viewer, _>` that rejects any Commander ID other than the active commander), and cover it with native tests.

The same file hard-codes the 5-step batch cap, duplicated in `worker.ts` as `MAX_CATCHUP_STEPS`.

<a id="arch-4"></a>
### ARCH-4 — Hand-copied wire constants in TypeScript — **Medium**, effort M

**Where:** [compact-snapshot.ts:32-150](../../apps/web/src/lib/compact-snapshot.ts#L32-L150), [worker.ts:32-33](../../apps/web/src/worker.ts#L32-L33), [order-plan.ts:34-39](../../apps/web/src/lib/order-plan.ts#L34-L39)

`ts-rs` generates the JSON types, but three contracts are copied by hand:

- **Compact snapshot layout:** the 72-byte stride, byte offsets 24/28/32/68/70/71, and the flag and shift masks are hard-coded in `compact-snapshot.ts`. `worker.ts` duplicates `COMPACT_UNIT_BYTES = 72` and byte 70's has-target flag rather than importing them.
- **Officer plan limits:** `ENGINE_MAX_STEPS = 4`, `ENGINE_MAX_BRANCHES = 2`, `BRANCH_MAX_STEPS = 2`, and `LABEL_MAX = 48` mirror the `pub(crate)` Rust constants in `orders/experience.rs` and `orders/validation.rs`.

Nothing in `check:types-sync` catches drift in these values. A Rust change to the byte layout would mis-decode silently.

**Recommendation:** expose these limits through `Catalog` (as `editorRules` already does for map limits). Have Rust export a layout descriptor (offsets and masks) through `gen:types`, or add a native test that asserts the TS constants by parsing `compact-snapshot.ts`.

<a id="arch-5"></a>
### ARCH-5 — The item registry is positional, hand-numbered, and duplicated for `cfg(test)` — **Medium**, effort M

**Where:** [inventory.rs:16-34](../../crates/sim-core/src/inventory.rs#L16-L34), [inventory.rs:188-245](../../crates/sim-core/src/inventory.rs#L188-L245), [definitions/ww1.rs:21-39](../../crates/sim-core/src/definitions/ww1.rs#L21-L39)

`ItemId(n)` is an index into `ITEMS`, and the numbers are assigned by hand across two files:

- `ITEM_BAYONET = 22` comes after the 1914 items `7..=21`.
- `ITEMS` is written out twice: 23 entries for production and 27 under `#[cfg(test)]`.
- The `ww1::ITEMS[0..14]` entries are spliced in by literal index.

Adding an item means renumbering constants and editing both arrays in step. `item_spec(id)` indexes without a bounds check. The next item or vehicle sprint will hit this.

**Recommendation:** build the registry from one ordered list and derive IDs from it (a `const` table plus a `const fn` position lookup, or a generated table). Keep test items in a separate test-only registry instead of a second production array. Add a test asserting every `ITEM_*` constant matches its spec's string ID.

<a id="arch-6"></a>
### ARCH-6 — Production paths behave differently under `cfg(test)` — **Medium**, effort M

- [battle.rs:433-442](../../crates/sim-core/src/battle.rs#L433-L442): `step_with` resyncs the terrain cache and resizes scratch buffers, but only in test builds. Unit tests that mutate units or the map run a code path that production never runs.
- [inventory.rs:188-245](../../crates/sim-core/src/inventory.rs#L188-L245): the item table differs between `cfg(test)` and normal builds. Unit tests in `src/` therefore see a different catalog from integration tests in `tests/`, `sim-bench`, and the browser.
- `map.rs` (11 `#[cfg(test)]` wrappers), `navigation.rs`, `combat.rs`, and `decisions/mod.rs` keep test-only legacy entry points inline in production files, which inflates [ARCH-1](#arch-1).

**Recommendation:** replace in-step test hooks with explicit test helpers (for example, a `Battle::test_mutate(|units, map| …)` that resyncs afterwards). Move test-only wrappers into `#[cfg(test)] mod` files.

<a id="arch-7"></a>
### ARCH-7 — Modules were split by size, not by responsibility — **Medium**, effort S

**Where:** [orders/view.rs:1-186](../../crates/sim-core/src/orders/view.rs#L1-L186)

The module header and the area guide both describe `view.rs` as "Read-only directive resolution … and viewer-filtered snapshot helpers". It actually holds the mutating per-tick stages `step_group_plans`, `wake_finished_hesitations`, and `update_commander_follow`. They appear to have moved there when `orders/mod.rs` was cut from 931 to 428 lines. Put plan stepping in `queue.rs` or a new `orders/plans.rs`, and keep `view.rs` read-only as documented. The same pattern is worth checking in the other Sprint F extractions (`combat_tests.rs` and `melee/actions.rs` were clean).

---

## Code smells

<a id="smell-1"></a>
### SMELL-1 — 35 `#[allow(clippy::too_many_arguments)]` suppressions — **Medium**, effort M

They are spread across `orders/` (11), `mounts/` (4), `perception.rs` (3), `morale/` (3), `formations/` (2), `combat.rs`, `aim/`, `navigation.rs`, `unit.rs`, and others. `combat::execute_with_context` takes 17 arguments, several of them `Option<&mut System>`. The same tuple (`scenario`, `units`, `terrain`, `pre_observations`, `tick`, `rng`) is threaded through every stage.

**Recommendation:** introduce a borrowed per-tick `StepContext<'a>` (immutable world view) plus explicit `&mut` system handles. This also makes [ARCH-2](#arch-2) easier.

<a id="smell-2"></a>
### SMELL-2 — TypeScript duplicates Rust validation rules — **Low**, effort S

- [order-plan.ts:271-300](../../apps/web/src/lib/order-plan.ts#L271-L300): `planIssues` "mirrors" `validate_order_plan`, covering step counts, label length, and objective IDs.
- [scenario-library.ts:120-130](../../apps/web/src/lib/scenario-library.ts#L120-L130): faction colour range, name length, and patrol direction are checked in TS.

`apps/web/AGENTS.md` says TypeScript never duplicates Rust gameplay validation and keeps checks to the portable envelope. Prefer a Worker `validateOrderPlan` round-trip (the Worker already round-trips `analyze`), or document the mirror as a deliberate UX exception with a parity test.

<a id="smell-3"></a>
### SMELL-3 — Two subtree helpers; group hierarchy logic lives in `fog.rs` — **Low**, effort S

[fog.rs:373-393](../../crates/sim-core/src/fog.rs#L373-L393) (`group_subtree_ids`) is used by orders, objectives, and fog. [formations/slots.rs:251-270](../../crates/sim-core/src/formations/slots.rs#L251-L270) (`allowed_group_ids`) is a second fixed-point version that sits in a formation-geometry file. Both are O(groups² × depth) because of `groups.iter().find` per step. Move one implementation into `groups.rs`, ideally over a precomputed parent index.

<a id="smell-4"></a>
### SMELL-4 — Two hostility predicates — **Low**, effort S

[types/scenario.rs:57-62](../../crates/sim-core/src/types/scenario.rs#L57-L62) defines a free `is_hostile(a, b)`, documented as the hook for a future diplomacy table. `Scenario::is_hostile` wraps it. About 18 call sites in `aim/`, `melee/`, `mounts/`, `perception.rs`, `fog.rs`, and `consumables.rs` call the free function directly, so a future relations table would have to change all of them. Keep the scenario method (or a `Relations` value) as the only entry point.

<a id="smell-5"></a>
### SMELL-5 — Stagger and phase scheduling duplicated four times — **Low**, effort S

`id.wrapping_mul(7)` phase and `stagger_first_decision` window logic appears at [battle.rs:554-560](../../crates/sim-core/src/battle.rs#L554-L560), [battle.rs:573-586](../../crates/sim-core/src/battle.rs#L573-L586), [movement.rs:68](../../crates/sim-core/src/movement.rs#L68), and [perception.rs:92](../../crates/sim-core/src/perception.rs#L92). One `fn phase(id)` / `fn first_decision_deferred(...)` helper prevents the copies from drifting. A drift would change outcomes silently.

<a id="smell-6"></a>
### SMELL-6 — Tuning literals scattered through decision and order code — **Low**, effort M

Search budgets and radii appear inline, for example:

- `radius * 1.5`, `radius * 1.15`, `risk_budget.min(1.5)` in `decisions/fallback.rs`;
- `3.0 * 2.0 * reposition_radius` in `decisions/investigate.rs`;
- `slot_dist > 0.6` in `decisions/mod.rs`;
- `<= 25.0` and `<= 15.0` charge-target radii in [orders/directive.rs:216-217](../../crates/sim-core/src/orders/directive.rs#L216-L217).

There are also 80 loose `pub(crate) const …: f64` values outside `definitions/`. The balance work in BAL-1 to BAL-3 needs these in `TUNING`, `TacticsSpec`, or named constants, so a pass can find and sweep them.

<a id="smell-7"></a>
### SMELL-7 — Dead-code allowances with misleading comments — **Low**, effort S

- [definitions/ww1.rs:31-33](../../crates/sim-core/src/definitions/ww1.rs#L31-L33): `ITEM_C96_RED9` is commented "Referenced by the Bois-le-Comte scenario preset", but the preset uses the string `"c96-red9"` and the constant is unused, hence `#[allow(dead_code)]`.
- [aim/safety.rs:32-33](../../crates/sim-core/src/aim/safety.rs#L32-L33): `WithholdReason::MoraleRefusal` is a "Sprint F disobedience seam". Sprint F shipped disobedience through `orders::compliance` instead, so the variant is still unused.
- [definitions/melee.rs:37-41](../../crates/sim-core/src/definitions/melee.rs#L37-L41) and `:55-56`: length fields are reserved for future collision. This is acceptable, but worth tracking.

Delete the first two, or wire them up.

---

## Tooling and tests

<a id="tool-1"></a>
### TOOL-1 — The CI "pinned Rust toolchain" step does not pin anything — **Medium**, effort S

**Where:** [.github/workflows/verify.yml](../../.github/workflows/verify.yml) ("Install pinned Rust toolchain")

The step only prints `rustc`, `clippy`, and `fmt` versions and checks that the `wasm32-unknown-unknown` target is installed. There is no `rust-toolchain.toml` in the repository, and `scripts/tooling.mjs` uses a local `.tools/` toolchain only if one exists. CI therefore runs whatever Rust the `ubuntu-24.04` image ships.

**Correction (6 December 2026, Sprint G Phase 36):** `rust-toolchain.toml` does exist (channel 1.99.1, clippy, rustfmt, wasm32 target; added in `813bfb4`). The gap was CI never installing from it or checking the active compiler. The CI step now runs `rustup toolchain install` and fails unless `rustc` is the pinned channel.

The project relies on seeded, same-environment determinism and owner-approved `fingerprints.json`. A silent compiler or `libm` change on the runner can move fingerprints or clippy results without any code change. Add a `rust-toolchain.toml` (channel, components, wasm32 target) and have CI install exactly that.

<a id="test-1"></a>
### TEST-1 — Oversized browser specs and a few fixed-time waits — **Low**, effort M

- `tests/browser/skirmish.spec.ts` (1,966 lines) and `scenario-library.spec.ts` (1,329 lines) are hard to navigate. Split them by feature (setup, live, viewer, perf `@stress`).
- There are five `waitForTimeout` calls (`skirmish.spec.ts` ×3, `inventory.spec.ts` ×1, `playback-and-overlays.spec.ts` ×1). Replace them with condition waits where possible to reduce flakiness on slower CI runners.
- Missing coverage: BUG-1 (Officer-Mode-authored scenario in Skirmish), the ARCH-3 viewer lock, and the BAL-2 flank completion.

---

## Documentation drift

<a id="doc-1"></a>
### DOC-1 — Documentation drift — **Low**, effort S

| Item | Where |
| --- | --- |
| ADR 0009 (dispersion) and ADR 0010 are cited in code and `crates/sim-core/AGENTS.md`, but no `0009-*.md` or `0010-*.md` exists in `docs/decisions/` and neither is in its README index. **Update 6 December 2026:** ADRs 0009 and 0010 rewritten from the implementation. | `dispersion.rs`, `ballistics.rs`, `groups.rs`, `sharing.rs`, `types/*.rs` |
| The `types.ts` row says `ScenarioDocument` v6; it is v7. | `apps/web/AGENTS.md` |
| The `MissionDoctrineFields` row says "Schema v5 doctrine controls". | `apps/web/AGENTS.md` |
| The status line ("updated 4 December 2026 … Phases 25–26 are next") contradicts the Sprint E and F completion sections below it. | `IMPROVEMENT_PLAN.md` line 3 |
| The file's items are all resolved, it is not listed among the project documents, and its name has spaces. Archive it or fold it into this review series. | `Issue and Bug list.md` |
| The E13 table still quotes Sprint E start sizes (`battle.rs` 1,364). | `docs/sprints/SPRINT_E.md` |
| Rule 8 ("The MVP is infantry Sandbox combat") reads as current scope, while `MVP.md` says the MVP is complete and superseded. **Scope document: owner approval needed to change.** **Update 6 December 2026:** reworded with owner approval ("The MVP is complete; work is now towards production"). | root `AGENTS.md` |
| The guide says to update `ts_export_tests` "in `src/types/mod.rs`"; those tests are in `src/types/ts_export_tests.rs`. | `crates/sim-core/AGENTS.md` |

---

## What is in good shape

- **Boundaries:** `sim-core` stays browser-free (enforced by test). WASM, Worker, and renderer isolation is enforced by ESLint with regression tests.
- **Determinism:** collections that affect outcomes are ordered (`HashSet` and `HashMap` are used only for membership and lookups). Decisions never touch the battle RNG.
- **Web code:** there are no empty `catch` blocks, `any`, `@ts-ignore`, or `eslint-disable` in `apps/web/src`. The Worker and client handle errors explicitly.
- **Rust panics:** there are no `unwrap` or `panic` calls in production code beyond trivial slice-to-array conversions and one guarded `unreachable!`.
- **Renderer:** it rebuilds per snapshot (~10 Hz), not per animation frame, and pools labels and sprites.
- **Verification tooling:** reference oracles, fingerprints, budget gates, and real Worker/WASM browser tests are already in place, so the refactors in ARCH-1, ARCH-2, and SMELL-1 can be verified mechanically.

## Owner decisions (6 December 2026)

Agreed in review discussion. These record direction only; implementation still needs an ADR and the ADR 0007 checkpoints (doctrine meaning, fingerprints).

1. **Defender bias is intended.** The balance target is that a 3:1 attack with competent tactics wins **at least 50%** of seeds ([BAL-1](#bal-1)). *(Revised by 22: 25–33%.)*
2. **How much the rifle matters:** the better rifle's edge should be largest at close range and fade with distance. At range, aiming time, precision, and shooting skill should outweigh the rifle. Mechanical dispersion for WW1 rifles and ammunition should be 4–5 MOA (both rifles are 4.0 MOA today).
3. **Add an aiming model** that gives doctrine, weapons, and training a lever. The Lebel should be quicker to line up a shot but worse at precision shooting than the G98.
4. **Volley pace is the leader's command.** The leader gives the men time to cycle the bolt or thumb in a round before he orders the next volley. *(Refined by 19: he times this from training, not by checking each man.)*
5. **Add a plan condition for "another squad has reached its position"**, so fire and manoeuvre can be coordinated instead of timed.
6. **BAL-2 is worth investigating** before any tuning.
7. **Rifle duel targets** (identical soldiers, only the rifle differs): the G98 wins about **60% at 100 m**, where nobody reloads and cycle time, handling, and accuracy decide (the Lebel's gross accuracy is not much worse). It stays at about **55% from 200 m out**, where reloading matters. *(Revised by 23: 55–60% and 50–55%.)*
8. **Both rifles keep the same mechanical MOA.** The Lebel's precision weakness lives in aiming (its best-case sight picture), not in the rifle's dispersion.
9. **Doctrine controls aiming:** a fire tempo field (for example Rapid / Aimed / Deliberate) and a latitude field for how far a soldier may adapt the tempo himself to range and target.
10. **Training is equal for now:** line infantry on both sides. Per-soldier rifle training comes later, as the heavy-MG proficiency did.
11. **Cycling slows with condition:** wounds and enough fatigue slow bolt cycling and reloading. Suppression also slows cycling, but only for poorly drilled soldiers: a well-drilled soldier works the bolt by reflex. This matters for later irregular units such as partisans.
12. **Machine guns aim easily inside their traverse arc.** Difficulty comes only when the whole mount must be shifted (pivot plus a full re-lay). Recorded in [ADR 0026](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md) §4.
13. **La Ferté map fix ([BAL-2](#bal-2)):** besides the formation and lane fixes, the French St-Étienne needs concealment and, if possible, cover. Proposed data changes: out of the MG 08s' initial line of sight (or silent until the assault starts), a prone crew, and the lane bent behind the western crest.
14. **Formation slots respect the route corridor** (option 2 of the BAL-2 fixes): a squad moving along a narrow covered route compresses its formation to the corridor instead of spreading out of it. This is an engine behaviour change and will move outcome fingerprints (needs approval when implemented).
15. **Ranged-in guns:** scenarios state whether a machine gun (and later artillery) has pre-ranged its sector, presuming a crew given time would do so. A target outside a ranged-in sector costs a ranging penalty: the gun was turned fully around, or has just been moved to that position. Recorded in ADR 0026 §4a.
16. **Scenario schema goes to v8** for the ADR 0026 fields.
17. **Fire-tempo preset defaults** as proposed in ADR 0026 §3.
18. **ADR 0009 rewritten** from the implementation ([0009-ballistic-dispersion-and-traced-shots.md](../decisions/0009-ballistic-dispersion-and-traced-shots.md)). ADR 0010 is still missing (DOC-1).
19. **Volleys are timed by the leader, not by his men.** He waits a trained interval while watching the effect on the target, then gives the order. He does not check each man. A man not ready at the command either holds for the next one (correct, disciplined) or fires as soon as he can (incorrect, breaks the cadence), depending on his discipline. Recorded in ADR 0026 §6, replacing the "wait for ready men" draft.
20. **ADR 0026 accepted** (aiming time, fire tempo, ranged-in guns, leader-timed volleys, schema v8). One `drill` value covers bolt reflexes and volley discipline for now.
21. **Volley interval:** just enough for a soldier to open the action, load a round, and fire, plus one second (ADR 0026 §6).
22. **3:1 target revised to 25–33%** while there is no artillery. Revisit when artillery becomes a factor.
23. **Rifle duel bands:** the G98 wins **55–60%** at 100 m and **50–55%** from 200 m out. These are bands, not the top of each range.
24. **Arrival news travels with the command delay:** a squad waiting on another squad's arrival learns of it through the existing commander-intel delay, not at once.
25. **BAL-4: report "held" separately from "captured".** The time-limit winner rule is unchanged. The result says whether the winner held objectives it owned from the start or captured them.
26. **Sprint G plan approved** ([SPRINT_G.md](../sprints/SPRINT_G.md), Checkpoint G0) with the changes in 22–25.

## Suggested order of work

**Superseded by the Sprint G plan:** [docs/sprints/SPRINT_G.md](../sprints/SPRINT_G.md) schedules every finding into Phases 34–43. The list below is the original suggestion.

1. **Quick fixes (S):** BUG-1, BUG-2, BUG-3, ARCH-3, TOOL-1, SMELL-7, DOC-1.
2. **Before the balance pass:** BAL-2 (behaviour bug), PERF-1 budget row, SMELL-6 (name the tuning knobs), BAL-4 decision (owner).
3. **Balance phase:** BAL-1 and BAL-3 against explicit win-rate targets, re-running `report1914` and `mg-study`.
4. **Structural phase (fingerprints must stay unchanged):** ARCH-2 with SMELL-1, then ARCH-1 file splits, ARCH-5, ARCH-6, ARCH-7, SMELL-3 to SMELL-5, PERF-2, PERF-3.
5. **Contracts:** ARCH-4, SMELL-2.

Approval checkpoints (ADR 0007) apply to BAL-1 to BAL-4: they change doctrine outcomes and fingerprints. Root `AGENTS.md` rule 8 in DOC-1 is a scope-document edit and also needs approval.
