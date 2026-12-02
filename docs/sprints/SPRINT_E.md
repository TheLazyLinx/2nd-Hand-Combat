# Sprint E — 1914 Command & Cohesion

Status: **planned** (drafted 2 December 2026, revised the same day after plan review; ADRs 0018–0021 not yet written or approved; `SCOPE.md` updated for Officer Mode under Checkpoint 5 on 2 December 2026).
Home in the repository: `docs/sprints/SPRINT_E.md`.
Forward context: [docs/sprints/ROADMAP.md](ROADMAP.md).

> **Numbering note:** Phases 20–26 below continue from Sprint D Phases 13–19 ([docs/sprints/SPRINT_D.md](SPRINT_D.md)). Refer to them as "Sprint E Phase 20" and so on.

## Goal

By the end of this sprint, **2nd Hand Combat** can be played either in **Vanilla Doctrine Mode** or as a physical commander in **Officer Mode v1** across two authentic August 1914 scenarios: an **upgraded *Bois-le-Comte, 22 August 1914*** (with village objective zones and real 1914 squad cohesion) and a **new 1914 Encounter Battle** (French and German columns advancing into fog of war to deploy and seize a crossroads/bridge).

Instead of behaving like decentralized modern skirmishers, squads can fight with authentic 1914 doctrine — **formations** (`Loose`, `Line`, `Skirmish Line`, `Column`), **valuing formation over cover**, **volley fire**, **waiting on the officer**, **low initiative**, and **high inertia** — while **ground/beaten-zone fire**, **objective zones**, **voice attenuation under fire**, **playback speed**, and **on-map storytelling** make battles tactical, readable, and fun to play.

## Why this order

1. **Baselines, historical test & new infantry baseline first (Phases 20–21):** Establish real browser WASM numbers for *Bois-le-Comte* post-Dec 1 and run the controlled **Lebel vs. Gewehr 98** platoon reload study before changing combat rules. Swap the generic infantry baseline at the start of Phase 21 so every new Sprint E test and fingerprint is written once, against the final baseline, instead of being rewritten at the end of the sprint.
2. **Beaten-zone fire before formations & Officer Mode (Phase 21):** Both 1914 volley fire and Officer Mode's "Fire on Ground / Sector" order rely on generalizing fire targeting from entity-only to `Point / BeatenZone`. Building that foundation first avoids rewriting targeting twice.
3. **Squad doctrine & formations before Officer Mode (Phase 22):** Officer Mode issues **squad-level** orders (formations, fire discipline, advance/hold/assault). Squads must know how to hold formation, pace themselves to their leader, and pay deployment inertia before an officer can command them.
4. **Objectives & voice attenuation before Officer Mode (Phase 23):** Objective zones give battles territorial goals beyond Elimination/Rout, and voice attenuation under fire makes physical officer positioning immediately meaningful on day one of Officer Mode.
5. **Officer Mode v1 (Phase 24), then the single schema v6 bump, then UX clarity (Phase 25), then scenarios (Phase 26):** Keeps each layer testable natively in Rust before wiring presentation. The schema bump waits until every new portable field (Phases 22–24) has been implemented and exercised, so field shapes are stable and no second bump is needed.

## Out of scope

Crew-served heavy machine guns and weapon mounts (Sprint F), two-layer wound and combat fitness model (Sprint F), officer experience / stacked order queues / Plan B & C conditionals and disobedience execution (Sprint F), physical runner units (later; v1 uses a running-speed delay), British BEF / Serbia / Austria-Hungary / Russia (Horizon), Soldier Mode (Horizon), Campaigns and Puzzles (Horizon), 1915+ gear (recalibrated grenades, trenches, wire, steel helmets, LMGs), art sprite sheets, audio assets, kilometre-scale terrain ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)), and multi-day time compression ([ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)).

---

## Decisions this plan assumes

Each line reflects the owner's agreed direction from the 2 December 2026 planning session and plan review. Detailed technical specs will be recorded in **Proposed ADRs 0018–0021** in Phase 20 and submitted for explicit human approval before simulation code changes begin.

| # | Decision | Agreed direction | Checkpoint |
| --- | --- | --- | --- |
| E1 | Historical tactics as doctrine | 1914 tactics (*volley fire, formation over cover, waiting on the officer, low initiative, high inertia*) live as **doctrine fields and presets**, not era locks. Players can compare 1914 close-order vs. loose skirmish doctrine on identical units and seeds. | ADR 0018, 3 |
| E2 | Extensible formation baseline | Start with four formations: `Loose` (today's individual behavior), `Line`, `Skirmish Line`, and `Column`. Data-driven so later eras can add more without refactoring. | ADR 0018 |
| E3 | Ground / blind / beaten-zone fire | Generalize fire targeting to support aiming at a ground **beaten zone** (under orders, blind, or at suspected/reported contacts). Units are **very reticent** to fire near seen/known friendly units and avoid doing so; unseen/unreported allies in fog of war still risk natural blue-on-blue. Reserve a compliance-gate hook for future **disobedience** (Sprint F). | ADR 0019 |
| E4 | Objective zones | Scenarios may define capture/hold objective zones contributing to territorial victory (`ResultReason::Objective`) alongside `Elimination`, `Rout`, `Timeout`, and `Stopped`. | ADR 0020 |
| E5 | Officer Mode as a separate mode | Lives alongside Skirmish and Map Maker (CoH 1 sub-mode model) on the same Rust simulation core. Pure Doctrine Skirmish remains intact with zero live micromanagement. | ADR 0021, 5 (`SCOPE.md` updated 2 Dec 2026) |
| E6 | Physical officer, command delay & 2IC handover | The player inhabits a physical commander unit on the map: **click-to-move** (zero delay for self) plus an option to set a **follow distance** behind a chosen squad. Command delay radiates physically under the hood: fast within attenuated voice/whistle range; beyond it, delivery takes the time a messenger needs to cover the distance at **soldier running speed** (abstract in v1 — no physical runner units yet; real runners come later). If the commander goes down, command transfers automatically to the 2IC / next `acting_leader` with brief command-disruption lag rather than ending the battle/campaign. | ADR 0021 |
| E7 | Officer Mode fog-of-war option | Commander POV fog of war (own sight + squad reports delivered with the same physical delay) is active by default in Officer Mode. Allowing an All-seeing / free viewer is an explicit **scenario/mode setup option** that must be ticked before battle start. | ADR 0021 |
| E8 | Single schema v6 bump | Batch every new Sprint E portable scenario field (1914 squad doctrine fields, objective zones, Officer Mode setup/fog option) into **one** `schemaVersion` bump from **5 → 6**, executed **at the end of Phase 24** once all field shapes are implemented and stable, with automatic in-memory v1–v5 → v6 migration. Until then, Phases 22–24 develop the fields Rust-side (serde defaults, native tests, built-in definitions) while portable documents stay v5. | 2 |
| E9 | New generic infantry baseline | Scrap the old semi-modern generic `infantry` / `rifle` and replace it with a stripped-down **new generic infantry** modeled on 1914 French infantry (Lebel-style rifle: 8-round tube magazine loaded one cartridge at a time, so reloading is no faster than a single-shot rifle; bayonet; no grenades). Done **at the start of Phase 21**. Keep the 3 existing handcrafted maps (`Training Ground`, `Ridge and Hollow`, `Woodland Crossing`). Grenade doctrine stays reachable through Map Maker custom loadouts ([ADR 0002](../decisions/0002-base-materials-and-custom-loadouts.md)), and grenade-doctrine test coverage is preserved via explicit test loadouts/fixtures. | 3, 4 |
| E10 | Playback speed boundary | Playback multipliers (`0.5×`, `1×`, `2×`, `4×`, plus optional UI pause-on-contact) live purely in Worker/presentation scheduling and **never** alter deterministic Rust simulation steps or outcomes. | — |
| E11 | Flagship scenarios | Two playable 1914 showcases at sprint end: upgraded *Bois-le-Comte, 22 August 1914* (with objective zones + 1914 squad doctrine) and one **new 1914 Encounter Battle** (French and German columns advancing into fog of war to seize a crossroads/bridge). Both playable in Vanilla Doctrine Mode and Officer Mode. | — |
| E12 | Deterministic live orders | Live orders are applied only at simulation tick boundaries, stamped with their tick, and recorded in an order log. The same scenario, seed, and order log reproduce the same outcome. | ADR 0021 |
| E13 | Oversized files do not grow | `combat.rs` (806 lines), `item_actions.rs` (507), and `battle.rs` (1,364) already exceed the ~400-line guideline. New Sprint E logic goes into new modules, and code is extracted from those files where Sprint E touches them. | — |

---

## Phase 20 — Decision records & opening baselines (no simulation code)

Establish approved technical specs and clean baseline measurements before touching simulation code or schemas.

- [x] **Update [SCOPE.md](../../SCOPE.md) for Officer Mode live orders** (Checkpoint 5, approved and applied 2 December 2026).
- [ ] **ADR 0018: 1914 Squad Formations, Volley Fire, Inertia, Initiative, and Doctrine Presets.** Specifies slot-anchored formation geometry (`Loose`, `Line`, `Skirmish Line`, `Column`), leader-paced movement, formation-over-cover scoring, synchronized volley cadence & suppression bursts, wait-on-officer / low-initiative stalling, column-to-line deployment inertia, and catalog doctrine presets.
- [ ] **ADR 0019: Ground / Beaten-Zone Fire, Friendly-Fire Reticence, and Disobedience Seam.** Specifies `AimTarget::Unit | AimTarget::BeatenZone`, swept beaten-zone dispersion over `trace_shot`, no-leak rules for suspected/reported contacts, strong known-friendly avoidance margins, and the reserved compliance-gate seam for Sprint F disobedience.
- [ ] **ADR 0020: Objective Zones and Territorial Victory.** Specifies portable objective zone shapes/parameters, capture/contest rules (combat-effective units only, excluding Broken/Surrendered/Fled), hold timers, `ResultReason::Objective`, and Map Maker validation.
- [ ] **ADR 0021: Officer Mode v1 and Voice Attenuation Under Fire.** Specifies physical commander identity, click-move + squad follow distance, squad-level live order vocabulary (`Move / Advance`, `Hold`, `Assault / Charge`, `Fall Back / Rally`, `Fire on Beaten Zone`, `Formation`, `Fire Discipline`), the command delay model (voice range; running-speed messenger delay beyond it, with no physical runner units in v1), the commander report pipeline (own sight + squad reports delivered with the same delay), tick-stamped order application and order log, voice attenuation from physical combat noise, `morale::gate` compliance/hesitation, automatic 2IC (`acting_leader`) handover, and the opt-in setup toggle for All-seeing viewer.
- [ ] Add ADRs 0018–0021 to [docs/decisions/README.md](../decisions/README.md) as **Proposed**.
- [ ] **Baseline measurements (no sim edits):**
  - Re-run `sim-bench report1914` natively and measure *Bois-le-Comte* in real desktop Chromium WASM to record post-Dec 1 step latency.
  - Add a controlled **Lebel Mle 1886 (8-round tube, loaded one cartridge at a time) vs. Gewehr 98 (5-round stripper clip)** platoon experiment to `sim-bench` (identical map, morale, and conspicuity; 100 seeds across multiple ranges) and record pre-volley results in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- [ ] Remove the untracked [CODE_ARCHITECTURE_REVIEW_2026-12-01.md](../../CODE_ARCHITECTURE_REVIEW_2026-12-01.md) (owner decision, 2 December 2026: outdated — it predates the 1 December remediation it prompted; do not commit it).
- [ ] **STOP for human approval** of ADRs 0018–0021 and the proposed schema v6 field set before Phase 21 (the bump itself is executed at the end of Phase 24).

---

## Phase 21 — New generic infantry baseline, then ground / beaten-zone fire & friendly-fire reticence (ADR 0019)

### 21a. New generic infantry baseline (Checkpoints 3 & 4)

Land the baseline swap first so the rest of the sprint is built and fingerprinted against it.

- [ ] Scrap the old semi-modern generic `infantry` / `rifle` (5-round clip + grenades) and replace with the stripped-down **new generic infantry** modeled on 1914 French infantry (Lebel-style 8-round tube magazine loaded one cartridge at a time, bayonet, no grenades). Keep `Training Ground`, `Ridge and Hollow`, and `Woodland Crossing` as useful sandbox maps.
- [ ] Preserve full grenade-doctrine coverage in `crates/sim-core` and `crates/sim-bench` using an explicit grenade loadout / test fixture so zero behavioral test coverage is lost; confirm grenade doctrine remains usable through Map Maker custom loadouts.
- [ ] Present full before/after `npm run report:doctrine` comparison tables and obtain explicit owner approval for updated `crates/sim-bench/fingerprints.json`. These become the reference fingerprints for the rest of Sprint E.

### 21b. Ground / beaten-zone fire & friendly-fire reticence (ADR 0019)

Generalize combat targeting so soldiers and squads can fire on terrain sectors, hedgerows, or suspected contacts without leaking unseen enemy positions.

- [ ] Introduce `AimTarget::Unit(usize) | AimTarget::BeatenZone { x, y, radius }`, keeping existing `Unit` targeting bit-identical when no ground/blind fire is requested. Put target resolution and beaten-zone sampling in a new module (e.g. `aim.rs`) rather than growing `combat.rs` or `item_actions.rs`; extract existing targeting code from them as needed (E13).
- [ ] Trace beaten-zone shots through the existing 3D `ballistics::trace_shot` using deterministic RNG sampling across the swept zone (so walls, ridges, foliage, and unseen soldiers intercept rounds physically and trigger normal near-miss suppression).
- [ ] Implement **strong friendly-fire reticence**: abort or withhold ground/blind fire when a personally seen or freshly reported friendly unit lies inside the beaten zone or within a generous safety corridor along the line of fire, while allowing natural accidental blue-on-blue when allies enter unseen/unreported under fog of war.
- [ ] Keep an explicit compliance-check hook at action selection so Sprint F can layer disobedience rules (e.g., refusing danger-close fire orders or firing without authorization) cleanly.
- [ ] Add optional doctrine policy for opportunistic fire at suspected/reported contacts (default off so existing behavior stays unchanged until enabled).
- [ ] **Native tests:** beaten-zone fire suppresses enemies behind a hedgerow without seeing them; unseen enemy positions are never read (no-leak test); known/seen friendlies near the beaten zone suppress/block fire (reticence test); unseen friendlies in fog of war can be struck naturally; deterministic across seeds; Phase 21a reference fingerprints unchanged.

---

## Phase 22 — 1914 Squad formations, volley fire, inertia & initiative (ADR 0018)

Give groups genuine squad-level tactical behavior controlled through doctrine data.

- [ ] **Doctrine fields (no schema bump yet):** add the ADR 0018 fields (`formation`, `formationSpacing` / `formationOverCover`, `fireDiscipline`, `initiative`, `inertia` or the finalized names) to the Rust types with serde defaults that preserve current behavior, and exercise them through native tests and built-in catalog presets. Portable documents stay v5 until the end-of-Phase-24 bump.
- [ ] **Four formations (`Loose`, `Line`, `SkirmishLine`, `Column`):**
  - `Loose` preserves today's independent soldier behavior.
  - Formation-mode squads compute leader-anchored offset slots `(lateral, depth)` along the group's heading, pace movement to keep cohesion, flow around obstacles temporarily, and reform.
  - **Formation-over-cover priority:** doctrine option controlling whether soldiers hold formation slots under fire (breaking only when Pinned/Broken) or scatter to nearby individual cover cells.
- [ ] **Volley fire (`FireDiscipline::{AtWill, Volley}`):**
  - Ready soldiers in a volley-disciplined group hold fire until a synchronized volley window triggered by the acting leader (or group cadence), firing in a tight ripple for concentrated suppression shock at lower sustained rate of fire.
  - Supports firing at both seen targets and designated beaten zones (Phase 21).
- [ ] **Wait-on-officer, low initiative & high inertia:**
  - Low-initiative squads wait on their acting leader to initiate advances, halts, or charges, and stall/hold rather than improvising when the leader is dead or out of voice range.
  - Changing formation (e.g. deploying `Column → Line`) or shifting direction pays explicit **reorganization / deployment inertia** before moving at full speed.
- [ ] **Doctrine presets:** expose curated data-driven presets in `Catalog` (e.g. *1914 Close Order*, *1914 Skirmish Line*, *1914 Fire Base*, *Loose Skirmish*) selectable in Skirmish alongside per-field overrides (Map Maker authoring arrives with the v6 bump).
- [ ] **Post-volley Lebel vs. Gewehr 98 study:** re-run the Phase 20 platoon benchmark under both `AtWill` and `Volley` fire disciplines and record the comparison in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- [ ] **Native & browser tests:** observable doctrine contrasts (`Line` vs. `Loose`, `Column` road speed vs. deployment inertia, `Volley` suppression spike vs. `AtWill` ROF, leaderless low-initiative stall vs. high-initiative push); performance checked via `npm run bench:rust:check`.

---

## Phase 23 — Objective zones & voice attenuation under fire (ADR 0020 & ADR 0021)

Add territorial goals and acoustic battlefield friction before wiring live officer command.

- [ ] **Objective zones (ADR 0020):**
  - Add scenario `objectiveZones` (name, geometry/center & radius or bounds, controlling/contested state, capture/hold duration, optional faction assignment) to the Rust types with validation (portable via the end-of-Phase-24 v6 bump; Map Maker authoring/gizmos land with it).
  - Evaluate capture progress from **combat-effective** units inside each zone (excluding Broken, Surrendered, and Fled) and add `ResultReason::Objective` to `results.rs`, `Results.svelte`, and snapshots.
  - **Tests:** holding an objective for `N` seconds wins cleanly; contested zones pause/decay per ADR 0020; Broken/Surrendered soldiers inside a zone do not hold it.
- [ ] **Voice attenuation under fire (ADR 0021; closes ADR 0011 open question):**
  - Track local physical combat noise per unit/cell from nearby shots, volleys, and blasts (strictly physical events, zero unseen-enemy leaks) and attenuate effective `voice_range` under heavy fire.
  - Apply attenuated voice range consistently across group contact sharing (`sharing.rs`), leadership aura (`morale/system/inputs.rs`), volley cues, and Phase 24 voice orders.
  - **Tests:** intense nearby gunfire measurably shrinks effective voice/relay reach compared to a quiet control with the same seed; no-leak and viewer-invariance invariants preserved.
- [ ] **STOP for human approval (Checkpoint 3):** voice attenuation changes existing Skirmish behavior (contact-sharing and leadership-aura reach under fire). Present before/after `npm run report:doctrine` tables and obtain explicit owner approval for updated `crates/sim-bench/fingerprints.json` before closing the phase.

---

## Phase 24 — Officer Mode v1: Physical command, command delay & 2IC handover (ADR 0021), then schema v6

Deliver the first playable Officer Mode slice cleanly separated from Vanilla Doctrine Mode while running on the exact same Rust simulation core. Order types, delivery delay, and the report pipeline live in a new `orders/` module in `crates/sim-core`; `battle.rs` only wires it in (E13).

- [ ] **Mode entry & setup:** add **Officer Mode** to the app shell ([App.svelte](../../apps/web/src/App.svelte)) alongside Skirmish and Map Maker, able to launch built-in 1914 scenarios or custom Map Maker scenarios. Include an explicit **setup checkbox toggle** (`Allow All-seeing viewer`, unchecked by default) governing whether the player may switch out of Commander POV fog of war.
- [ ] **Physical commander movement:** player owns a designated physical commander unit on the battlefield with **click-to-move** (zero command delay for self) and a **Follow squad at distance `D` m** control (automatically keeping tactical distance behind the chosen group).
- [ ] **Squad-level live orders & command delay:**
  - Wire a typed `CommandOrder` channel into `Battle` and `WorkerCommand` (`Move / Advance`, `Hold`, `Assault / Charge`, `Fall Back / Rally`, `Fire on Beaten Zone`, `Set Formation`, `Set Fire Discipline`) targeting groups/squads (plus immediate voice overrides for soldiers right beside the officer).
  - Compute delivery delay deterministically in Rust from the commander's physical position: fast (~1–2 s) within attenuated voice/whistle range; beyond it, the time a messenger needs to cover the distance at soldier running speed. Keep this behind one delivery function so physical runner units can replace it later.
  - Inject delivered orders as proposals **before `morale::gate`** so Shaken, Pinned, or Broken units hesitate, delay, or fail to comply organically without bypassing simulation rules.
- [ ] **Deterministic order log (E12):** the Worker applies orders only at simulation tick boundaries; each `CommandOrder` carries the tick it was issued on and is recorded in an order log, so replaying the same scenario, seed, and log reproduces the battle.
- [ ] **Commander report pipeline (Commander POV):** the commander's picture of the battle is their own perception plus contact reports from squads, delivered back with the same physical delay model (voice range, then running-speed messenger), built on [ADR 0011](../decisions/0011-contact-sharing-and-fog-of-war.md) contact sharing. Commander POV fog in `fog.rs` renders this delayed picture — never live squad knowledge, never unseen enemies.
- [ ] **Automatic 2IC handover:** when the player's physical commander is killed, incapacitated, or surrenders, command transfers automatically to the next `acting_leader` (2IC / senior NCO) after a brief command-disruption shock/delay, shifting Commander POV and order origin smoothly without ending the battle.
- [ ] **Native & real-browser tests:** live orders pass through deterministic command delay and `morale::gate`; closer officer delivers orders faster than distant officer (and under-fire voice attenuation widens delay); squad reports reach the commander late in proportion to distance; same seed + same order log gives an identical outcome; commander casualty triggers 2IC handover with disruption lag; Commander POV fog of war never leaks unseen enemies and respects the setup opt-in checkbox; real Worker/Playwright smoke test issuing orders in Officer Mode.
- [ ] **Single schema v6 bump (Checkpoint 2) — closes Phase 24:** make the now-stable Phase 22–24 fields portable (1914 squad doctrine fields, `objectiveZones`, Officer Mode setup/fog option) with `serde`, `ts-rs`, `npm run gen:types`, and in-memory v1–v5 → v6 migration in `scenario-library.ts` (preserving existing defaults so v1–v5 documents behave cleanly). Wire Map Maker authoring for doctrine presets, objective zones (gizmos), and Officer Mode setup options. **Tests:** v1–v5 → v6 migration in Rust and IndexedDB/JSON; Map Maker round-trip validation including objective zones.

---

## Phase 25 — Playback speed & on-map visual storytelling

Make both Vanilla Doctrine Mode and Officer Mode a joy to watch and read directly on the canvas (without waiting for the deferred sprite-sheet art sprint).

- [ ] **Tactical playback speed (`0.5×`, `1×`, `2×`, `4×`) & pause-on-contact:**
  - Implement playback rate strictly in Worker scheduling (`apps/web/src/worker.ts`) and UI controls (`SkirmishActionBar.svelte` / Officer bar), clamping wall-clock compute per pump so fast-forward never freezes the main thread and emitting behind-target indicators honestly.
  - Add optional presentation-only "Pause on first contact" toggle.
  - **Determinism test:** identical scenario and seed run at `0.5×`, `1×`, and `4×` produce **bit-identical** battle outcomes.
- [ ] **On-map visual storytelling (`apps/web/src/lib/renderer/`):**
  - Distinct procedural unit role silhouettes (rifleman vs. squad leader vs. physical commander/officer) without adding new art assets.
  - Subtle squad cohesion/leader links and formation facing cues.
  - Objective zone boundaries, ownership tint, and live capture progress rings/bars.
  - Officer Mode overlays: commander voice/whistle radius cue, pending/in-transit order arrows with delivery status, active beaten-zone markers, and volley/suppression cues.
  - Preserve 60 fps main-thread rendering and zero simulation logic in the renderer (enforced by ESLint boundary tests).

---

## Phase 26 — Sprint E flagship scenarios

Finalize Sprint E's playable showcases.

- [ ] **Upgraded *Bois-le-Comte, 22 August 1914*:**
  - Add village-edge objective zone(s) and configure authentic August 1914 squad formations, volley fire, inertia, and doctrine presets (playable in both Vanilla Doctrine Mode and Officer Mode).
- [ ] **New 1914 Encounter Scenario:**
  - Author a second built-in 1914 scenario (384 × 256 m) pitting French and German forces advancing in `Column` toward a contested crossroads/bridge objective under fog of war, testing recon, column-to-line deployment inertia, beaten-zone suppression, objective capture, and Officer Mode command.
- [ ] **Verification, benchmarks & documentation:**
  - Run `npm run verify`, `npm run bench:rust:check`, `sim-bench report1914` (both scenarios), and real-browser WASM step-latency checks; record tables in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
  - Update [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [MAP_MAKER.md](../../MAP_MAKER.md), [TERRAIN.md](../../TERRAIN.md), [crates/sim-core/AGENTS.md](../../crates/sim-core/AGENTS.md), [apps/web/AGENTS.md](../../apps/web/AGENTS.md), and [README.md](../../README.md). Pause for Checkpoint 5 approval before updating [MVP.md](../../MVP.md) (which still lists live orders as deferred); `SCOPE.md` was updated in Phase 20.

---

## Leave room for Sprint F & Soldier Mode (don't build them)

- **Planned order stacks & Plan B/C conditionals (Sprint F):** Keep `CommandOrder` structured as a typed order payload so Sprint F can wrap it in an order queue with conditional triggers and officer experience limits without breaking Officer Mode v1.
- **Physical runners (later):** Keep order and report delivery behind one delay function so real runner units (who can be delayed, wounded, or killed) can replace the running-speed timer without touching order semantics.
- **Disobedience (Sprint F):** Keep friendly-fire reticence and order compliance routed through one clear decision/morale compliance gate so Sprint F can add active disobedience rules cleanly.
- **Crew-served mounts & proficiencies (Sprint F):** Keep beaten-zone firing and weapon specs independent of soldier class so emplaced heavy MGs plug into the same beaten-zone and action pipeline.
- **Wounds & Combat Fitness (Sprint F):** Keep `Unit::is_combat_effective()` and `Vitals` cleanly encapsulated so replacing flat HP with Condition + Injury States touches minimal call sites.
- **Soldier Mode (Horizon):** Keep `AimTarget::BeatenZone` / directional ray-trace plumbing and Worker input messages clean so future manual WASD + mouse aiming and higher tick rates can plug into the same simulation core.

---

## Human checkpoints in this sprint

| When | What | Checkpoint |
| --- | --- | --- |
| Phase 20 (done 2 Dec 2026) | `SCOPE.md` updated to admit Officer Mode live orders | 5 |
| End of Phase 20 | Approve Proposed ADRs 0018–0021 and the proposed schema v6 field set | 2, 3 |
| Phase 21a | Approve scrapping old generic `infantry` → 1914-French-style generic infantry, grenade test-fixture preservation, before/after doctrine reports, and updated `fingerprints.json` | 3, 4 |
| End of Phase 23 | Approve voice-attenuation behavior change: before/after doctrine reports and updated `fingerprints.json` | 3 |
| End of Phase 24 | Execute single `schemaVersion` 5 → 6 bump (with v1–v5 in-memory migration) | 2 |
| Phase 26 | Approve any edits to `MVP.md` reflecting Officer Mode and the Sprint E baseline | 5 |
| Any phase | Any new crate/npm dependency, fingerprint drift, loosened tolerance, deleted test, or new art/audio asset | 1, 3, 4, 6 |

---

## Definition of done

- Phases 20–26 are checked off here, with per-phase summaries, benchmark tables, and the pre/post-volley Lebel vs. Gewehr 98 platoon study recorded in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md).
- Both upgraded *Bois-le-Comte* and the new 1914 Encounter scenario run cleanly in Vanilla Doctrine Mode and Officer Mode v1 with observable doctrine contrasts and objective resolution.
- `npm run verify` and `npm run bench:rust:check` pass; new modules stay under ~400 lines with header comments and zero boundary violations; `combat.rs`, `item_actions.rs`, and `battle.rs` end the sprint no longer than they started (E13).
- Handoff follows the [AGENTS.md](../../AGENTS.md) format, flagging any test edits and before/after doctrine reports.
