# Forward Roadmap — 2nd Hand Combat

Status: **planning direction** (recorded 2 December 2026 following Sprint D and the 1 December review remediation).

This document records the multi-sprint direction agreed with the project owner so contributors and agents share the same North Star without relying on chat history. It does **not** alter the approved scope documents ([SCOPE.md](../../SCOPE.md), [MVP.md](../../MVP.md), [SCALE.md](../../SCALE.md), [DREAM_GOALS.md](../../DREAM_GOALS.md)); updates to those files remain behind human Checkpoint 5 ([AGENTS.md](../../AGENTS.md)).

---

## North Star

### 1. One deterministic simulation, three ways to play

Every mode runs on the same browser-independent Rust simulation core (`crates/sim-core`) and shares the same terrain, ballistics, morale, equipment, and fog-of-war rules:

| Mode | Player role | Future campaign archetype | Target horizon |
| --- | --- | --- | --- |
| **Vanilla / Doctrine Mode** *(Skirmish)* | Configure pre-battle doctrine, formations, and standing plans; watch autonomous combat unfold | *Order of Battle* style — carry an independent combat element through a war (e.g. BEF in WW1) | Live now (deepened in Sprints E–F) |
| **Officer Mode** | Physical commander on the battlefield issuing squad-level orders with organic under-the-hood command delay, morale compliance, and 2IC succession | *Close Combat III* style — carry units across battles, fronts, and years; buy/sell equipment and sub-units; veteran officers earn wider command, stacked orders, and Plan B/C contingencies | **Sprint E** (v1) → **Sprint F** (v2) |
| **Soldier Mode** | Direct top-down control (~85° camera feel, WASD + mouse aim) of one soldier inside the same battle, earning better gear and local NCO command | *Running with Rifles* style — a campaign spans a battle (e.g. Verdun), with the option to carry rank and character forward across campaigns (e.g. make sergeant at the Marne → carry over to Verdun) | **Post-Sprint F** (after Officer + 1914 systems are proven) |

Mode selection follows a clean sub-mode structure (akin to *Company of Heroes* sub-modes) so Skirmish, Officer Mode, Soldier Mode, and Map Maker coexist cleanly without duplicating simulation rules.

### 2. Chronological escalation: August 1914 → modern warfare (Ukraine)

The long-term setting arc spans **WW1 (1914) through modern warfare (Ukraine)** so history itself drives mechanical progression instead of designing every modern system at once:

- **August 1914 (current foundation + Sprints E–F):** Infantry combat stripped to its barest elements — bolt-action rifles, pistols, bayonets, officer blades, cloth caps, no grenades, no LMGs, no SMGs, no steel helmets, rigid formations, heavy crew-served machine guns. Ideal for proving squad cohesion, command delay, morale, wounds, and crewed weapons cleanly.
- **Wider 1914 armies (post-Sprint F):** British **BEF** (SMLE 10-round stripper clip + Vickers MG) first; later **Serbia, Austria-Hungary, and Russia**.
- **1915 → 1916 → 1917 → 1918:** Chronologically layer early grenades (recalibrated to real throw ranges), trenches and wire, steel helmets (interacting with the head/torso/limb wound model), light machine guns, infiltration / shock-troop tactics, SMGs, indirect fire/artillery, and early armour.
- **Later eras → modern warfare (Ukraine):** Combined arms, vehicles, radios/digital comms, cross-trained modern fireteams, decoys, electronic/acoustic signatures, drones, and kilometre-scale multi-day operations ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md), [ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)).

### 3. Historical tactics live in doctrine, not hardcoded scripts

Rigid 1914 tactics (*volley fire, valuing formation over cover, waiting on the officer, low initiative, high inertia*) are modelled as **data-driven doctrine rules and presets** rather than era locks. With the same soldiers, map, and seed, a player can compare August 1914 close-order doctrine directly against late-war or modern loose skirmish doctrine and observe why tactics evolved.

---

## Sprint Sequence

Each sprint follows a **"mix master"** rhythm: one concrete playable showcase goal paired with complementary simulation, UX, and tooling progress across multiple tracks.

| Sprint | Theme & Showcase Goal | Core Deliverables | Status |
| --- | --- | --- | --- |
| **Sprint D** *(Phases 13–19)* | Morale, melee, and *Bois-le-Comte, 22 August 1914* | Morale/suppression/exertion/stance, melee & bayonet charges, magazines, officer sidearms/blades, 384 × 256 maps, base-game normalization | **Complete** ([SPRINT_D.md](SPRINT_D.md)) |
| **Sprint E** *(Phases 20–26)* | **1914 Command & Cohesion** — physical Officer Mode and authentic 1914 squad combat across upgraded *Bois-le-Comte* + a new 1914 Encounter scenario | 1914 formations (`Loose`, `Line`, `Skirmish Line`, `Column`), volley fire, inertia/low initiative, doctrine presets; beaten-zone / ground / suspected fire with friendly reticence; objective zones; voice attenuation under fire; **Officer Mode v1** (physical officer, click-move + follow distance, command delay, 2IC handover, opt-in All-seeing toggle); playback speed & on-map storytelling; Lebel vs. Gewehr 98 platoon reload study; new stripped-down generic infantry baseline | **Complete** ([SPRINT_E.md](SPRINT_E.md)) |
| **Sprint F** *(Phases 27–33)* | **1914 Firepower, Flesh & Contingencies** — wider France vs. Germany 1914 combat with heavy MGs, wounds, and planned contingencies | Crew-served Heavy MGs on real mounts (German **MG 08** *Schlitten* sled, French **St-Étienne Mle 1907** tripod), individual crewmen, mid-combat re-facing/re-crewing, malfunctions, per-soldier training proficiency tags; two-layer **Wound & Combat Fitness** model (Condition 0–100 + Injury States + hit zones); **Officer Mode v2** (experience-scaled order stacks, Plan B/C conditionals, early disobedience) | **Complete** ([SPRINT_F.md](SPRINT_F.md)) |
| **Sprint G** *(Phases 34–43)* | **Health, Balance & Fire Discipline** — pay down Sprint E–F debt and make 1914 tactics work: a 3:1 attack with competent tactics wins 25–33% of the time (no artillery yet) | Fixes from the [6 December 2026 code health review](../reviews/2026-12-06-code-health-review.md) (bugs, viewer lock, file caps, `step_with` split, generated wire constants); *La Ferté* flank and support gun; corridor formations; "another squad has reached its position" plan condition; aiming time, fire tempo, ranged-in MGs, and leader-timed volleys ([ADR 0026](../decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)); schema v8; calibration | **Complete** (merged 7 December 2026, `f002c5e`); the BAL-1 balance pass stays open ([SPRINT_G.md](SPRINT_G.md)). Follow-up: [9 December 2026 code review](../reviews/2026-12-09-code-review.md) remediation, complete 11 December 2026 (PRs #29–#37), in [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md#post-sprint-g-review-remediation-complete--11-december-2026) |
| **UI & 1914 Realism** *(Phases U1–U7, H1–H6)* | **Polish and authenticity** — a refined Field Manual UI across every screen, and verifiable 1914 accuracy within the infantry and heavy-MG scope | [UI_IMPROVEMENTS.md](../plans/UI_IMPROVEMENTS.md) (design tokens, clocks, inspectors, after-action report, camera hotkeys, Officer Mode and Map Maker docks, Doctrine Editor) and [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md) (1914 sidearms and NCOs, 5-man MG crews and cyclic bursts, ballistic drop, wounds and pacing, regulation doctrine with schema v9, full-strength OOBs). Buildings and artillery stay a separate Checkpoint 5 proposal ([1914_COMBINED_ARMS_AND_DESTRUCTION.md](../plans/1914_COMBINED_ARMS_AND_DESTRUCTION.md)) | **Active** (accepted 12 December 2026; U1–U6 and H1–H6 done; U7 and the `BAL-1` engine fixes proposed in H6 remain) |
| **Sprints H+** *(horizon)* | Wider 1914 → 1915+ escalation, Soldier Mode, Campaigns, Scale | Order decided after Sprint G: BEF (1914) and later Serbia/Austria-Hungary/Russia; **Soldier Mode** (higher tick/input rate, WASD + aim, ~85° feel, NCO callouts); 1915–1918 escalation; the three campaign loops; kilometre terrain ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)) & multi-day time compression ([ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)) | **Horizon** |

---

## Explicitly Deferred (Do Not Build Prematurely)

- **Sprite-sheet art sprint** (`assets/sprites/1914/` remains registered in [ASSETS.md](../../ASSETS.md) but unbundled while procedural canvas storytelling carries readability).
- **Audio** (on the radar, deferred until core modes and mechanics stabilize).
- **Kilometre-scale heightfield/vector terrain** ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)) and **multi-day time compression** ([ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)) — needed later, not for Sprints E–F.
- **Cross-browser / mobile targets** — desktop Chromium remains the supported target for now.
- **Open-source licensing** — repository licence remains private / all rights reserved until the owner decides otherwise.
- **Soldier Mode, Campaign persistence/economy, Puzzles, grenades recalibration (1915), trenches/wire, artillery, vehicles, and multiplayer** — wait for their designated sprints.

---

## Governance & Checkpoints

All six human-approval checkpoints in [AGENTS.md](../../AGENTS.md) and [ADR 0007](../decisions/0007-agent-workflow-and-human-checkpoints.md) remain in force across every sprint:

1. New Rust or npm dependencies.
2. Any scenario `schemaVersion` bump (batched to at most one bump per sprint).
3. Doctrine meaning changes or `crates/sim-bench/fingerprints.json` baseline updates (always accompanied by before/after doctrine reports).
4. Loosening test tolerances or deleting tests.
5. Editing scope documents (`SCOPE.md`, `MVP.md`, `SCALE.md`, `DREAM_GOALS.md`).
6. Adding or regenerating art/audio assets (`ASSETS.md`).

Related: [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md) · [SPRINT_D.md](SPRINT_D.md) · [SPRINT_E.md](SPRINT_E.md) · [SPRINT_F.md](SPRINT_F.md) · [SPRINT_G.md](SPRINT_G.md) · [ADRs](../decisions/README.md)
