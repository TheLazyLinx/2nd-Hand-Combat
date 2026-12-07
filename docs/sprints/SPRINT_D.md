# Sprint D — Morale, Melee, and August 1914

Status: complete (updated 30 November 2026; Phases 13–19 complete; 1914 sprite-sheet rendering deferred to a separate art sprint).
Home in the repository: `docs/sprints/SPRINT_D.md`.

> **Numbering note:** Phases 13–19 below are *Sprint D* phases. Repository history already contains an earlier "Phase 13" (commit `69611d8`: GitHub Pages deployment and forward ADRs 0012–0013). Where ambiguity matters, refer to these as "Sprint D Phase 13" and so on.

## Goal

By the end of this sprint, the game can run one built-in scenario in which a French infantry section attacks a German-held village edge in August 1914. Suppression, morale, fatigue, bayonet charges, and melee decide the outcome, not just hit points.

Order of priority: **morale first, melee second, then the 1914 materials and scenario that showcase both.** Officer and Soldier modes are explicitly **not** in this sprint. This sprint must not block them either (see "Leave room for the modes").

## Why this order

- Morale is the system the next sprint's Officer mode depends on (soldiers who hesitate, refuse, and break) and that melee depends on (most bayonet charges were decided before contact).
- Morale and melee are built and tested scale-agnostically on `#[cfg(test)]` unit and weapon specs, following the existing `TEST_SCOUT_SPEC` / `TEST_CARBINE_SPEC` pattern. They don't wait for the 1914 content.
- The 1914 materials come third because they mostly add catalog entries and calibration. If the sprint runs long, the systems are done and only content is missing.

## Out of scope

Officer mode, Soldier mode, live orders, machine guns, artillery, cavalry, trenches, wire, building interiors, kilometre-scale terrain (ADR 0012), time compression (ADR 0013), new terrain surfaces, and audio assets.

> **Scope change (29 November 2026, project owner):** officer sidearms (Modèle 1892 revolver, Mauser C96, C96 "Red 9") and officer blades (sabre M1882, Degen 1889) are now **in scope** (ADR 0017, Phase 16).
>
> **Scope change (30 November 2026, project owner):** 1914 sprite-sheet rendering (`assets/sprites/1914/`, registered in [ASSETS.md](../../ASSETS.md)) is **skipped for Sprint D** and deferred to a separate art sprint. **Phase 18** covers live weapon/magazine/morale UI and procedural canvas cues; **Phase 19** is added to normalize Sprint D's systems (morale, stance, melee, magazines, and scale) across the whole game.

---

## Decisions this plan assumes

Each line is the recommended default. Approving the plan approves these. Each one still gets recorded in an ADR in Phase 13.

| # | Decision | Default in this plan | Checkpoint |
| --- | --- | --- | --- |
| D1 | Morale on the legacy `infantry` spec | **Off this sprint.** `UnitSpec.morale: Option<&'static MoraleSpec>`; the legacy spec gets `None`, so existing outcome fingerprints stay untouched. Turning it on for legacy infantry is one separate, approved change at the end of the sprint, with before/after doctrine reports. | 3 |
| D2 | How realism is introduced | **New catalog entries, not a global profile switch.** 1914 units and weapons are new `UnitSpec`/`WeaponSpec` entries with realistic values. The legacy `infantry`/`rifle` keep their compressed values. | — |
| D3 | Scale-dependent tactical radii | Move `reposition_radius`, `fallback_radius`, `investigate_max_radius`, `investigate_max_cost`, and `threat_moved_distance` from global `TUNING` into a per-unit `TacticsSpec` referenced by `UnitSpec`. Legacy infantry keeps today's exact values, so the oracles and fingerprints stay identical. | — |
| D4 | Map size cap | Raise `max_dimension` from 128 to **384 × 256** (width × height), gated on benchmarks. Needs `MVP.md` and `README.md` edits. | 5 |
| D5 | Scenario schema | **One bump to schema v5** covering every new portable field (doctrine: `mission`, `chargeDistance`, `bayonet`). Ask once, not per field. | 2 |
| D6 | Victory | Add `ResultReason::Rout`: a faction loses when it has no combat-effective units (dead, broken, surrendered, or fled count as not effective). Objective zones are a stretch goal. | — |
| D7 | Stance | A minimal **Standing / Prone** stance, needed because "pinned" without going to ground makes no sense. Prone lowers the eye, muzzle, and target heights, and activates the reserved `ShooterModifiers.stance` slot. | — |
| D8 | Surrender | Surrender exists. Surrendered soldiers stop acting, are never chosen as targets, and count as casualties in the results. Killing prisoners is not modelled. | — |
| D9 | Scenario framing | A fictional village, *Bois-le-Comte*, inspired by the Ardennes fighting of 22 August 1914. No real regiments or named people. | — |
| D10 | ADR numbering | ADRs 0009 and 0010 are referenced in the code but missing from `docs/decisions/`. **Do not reuse 0009/0010.** New ADRs are 0014–0016. Flag the gap in the handoff. | — |
| D11 | Officer equipment (added 29 November 2026) | Officers carry a pistol and a blade and switch between them as a timed action; the `bayonet` doctrine widens to "cold steel" (ADR 0017). The Red 9 is used in the 1914 scenario as a **deliberate anachronism** (service from 1916). | ADR 0017 approval |
| D12 | Art assets (updated 30 November 2026) | Owner-made sprite sheets and generator scripts remain registered in `ASSETS.md`, all rights reserved, permitted for project use; battlefield sprite rendering is deferred to a separate art sprint. | Approved |

---

## Phase 13 — Decision records (no simulation code)

- [x] **ADR 0014: Suppression, morale, fatigue, and stance.** Covers the model below, its inputs and outputs, the no-leak argument, hysteresis, and the tuning constants (all provisional).
- [x] **ADR 0015: Melee and the bayonet charge.** Covers reach and initiative, the contest formula, outnumbering, disengagement, firing in melee, the shock check, and determinism.
- [x] **ADR 0016: The 1914 setting and realistic calibration.** Covers D2–D4, the 1914 unit and weapon table, magazines and reloading, conspicuity, and the map cap.
- [x] Add all three to `docs/decisions/README.md` as **Proposed**.
- [x] **STOP for human approval** of the ADRs before Phase 14. (Approved 29 November 2026.)

---

## Phase 14 — Suppression, morale, fatigue, and stance

### State (new `MoraleState` component on `Unit`)

`morale: 0–100`, `suppression: 0–100`, `exertion: 0–100`, `stance: Standing | Prone`, and
`state: Steady | Shaken | Pinned | Broken | Surrendered`.

Per-unit constants live in a `MoraleSpec` on `UnitSpec`, with all values provisional: base morale, discipline (a multiplier on morale loss), the suppression radius, the decay and recovery rates, and the thresholds with hysteresis gaps.

### Inputs (all physical or perceived, never omniscient)

| Input | How it's computed | Notes |
| --- | --- | --- |
| Near misses | In `ballistics::trace_shot`, widen the existing `spatial.query_segment` strip from 0.5 m to the largest suppression radius and record each living unit's closest approach to the traced segment, **up to the segment's actual end point** (a wall stops the round, so nobody behind it is suppressed). Suppression added falls off with distance. A hit doesn't also count as a near miss. | Rounds fired from concealment still suppress (they're physical). This doesn't reveal the shooter. |
| Nearby impacts and blasts | Grenade blasts and impacts within the radius. | Reuse `recent_impacts` data where possible. |
| Friendly casualties | When a unit is killed, incapacitated, or breaks, allies within voice range **or** with line of sight to it lose morale. A loss of an acting leader hits harder, and hits the whole group. | Use the casualty position, not a broadcast to the whole faction. |
| Own wounds | Morale loss scaled by the damage taken. | |
| Flanked or outnumbered | Known threats spread across more than about 90° of bearing, or more threats than allies nearby. | **Known** threats only (`Seen` or `Reported`). |
| Charge shock | Handled in Phase 15. | |
| Leadership | The acting group leader alive, not broken, and within voice range reduces morale loss and allows a rally. | `Battle::acting_leader(group_id)` already exists. |
| Cohesion and cover | Living, unbroken allies nearby and being in cover both slow morale loss. | |
| Exertion | Builds while moving (scaled by `load_factor`) and faster while charging or in melee; recovers at rest. | |
| Sustenance | An existing nutrition or hydration shortage slows morale and exertion recovery. | Reuse `sustainment::shortage`. |

### Outputs

- `ShooterModifiers.suppression`, `.morale`, `.fatigue`, and `.stance` become live (they're reserved slots today). Prone gives a **better** shooter term than standing.
- **Shaken:** worse aim, won't start a charge, slower to advance.
- **Pinned:** goes prone, stops advancing, may only make short moves to nearby cover, and fires less often.
- **Broken:** routs away from known threats toward its faction's retreat edge, doesn't fire, and can rally once the leader is near and suppression has decayed. Each faction's retreat edge is the map edge nearest that faction's mean starting position, computed in `Battle::new`, so no schema change is needed. A broken unit that reaches the edge leaves the battle as **fled**.
- **Surrendered:** a broken unit with a hostile within a short range and no escape route surrenders. Surrender is permanent.
- New `Behavior` variants as needed (for example `pinned`, `routing`, `surrendered`), serialized in camelCase and regenerated with `npm run gen:types`.
- The snapshot and inspector expose the morale state, suppression, and exertion. If the 72-byte compact stride has to change, update the encoder, the TS decoder, and their tests together, and call it out in the handoff.
- `results.rs` gains `ResultReason::Rout` (D6).

### Doctrine (schema v5, D5)

- `mission: Patrol | Hold` (default `Patrol`, which is today's behaviour). `Hold` stays near the placement, uses the existing position preference to pick cover inside `TacticsSpec.reposition_radius`, and goes prone when Pinned.

### Tests (native, observable)

- [x] A near miss raises suppression; a round stopped by a wall doesn't suppress units behind the wall; a hit isn't double-counted.
- [x] Suppressed and Shaken shooters disperse more, and prone shooters less (statistical, across seeds).
- [x] A Pinned unit stops advancing and recovers after suppression decays.
- [x] With the same scenario and seeds, a group **with** its acting leader breaks later than one without (≥ 80% across 10 seeds).
- [x] A Broken unit routes, doesn't fire, and leaves at the retreat edge. A cornered Broken unit surrenders, and surrendered units are never targeted.
- [x] `Rout` ends the battle with correct survivor and casualty accounting.
- [x] **No-leak:** morale never reads an unseen enemy's position. (In-crate `morale/tests.rs`: the `#[cfg(test)]` morale spec is not visible to `tests/*.rs`; mirror into `tests/fog.rs` once public 1914 specs exist in Phase 16.)
- [x] **Viewer invariance:** changing the fog-of-war viewer leaves outcomes bit-identical. (In-crate for the same reason; existing `tests/fog.rs` still passes unchanged.)
- [x] `mission: Hold` vs `Patrol` produces an observable difference with the same seed.
- [x] The legacy fingerprints are **unchanged** (D1).

---

## Phase 15 — Melee and the bayonet charge

### Equipment

- A bayonet is a stowed item that **fixes** onto a compatible rifle as a timed action (provisional 3–5 s; it uses the existing one-action-per-tick rule and the action cooldown). A fixed bayonet adds reach and a small provisional shooter-term penalty.
- Without a bayonet, a rifle can still deliver a butt stroke: shorter reach and less damage.
- Add a `MeleeSpec { reach_m, strike_seconds, damage, attack, defence }`, attached to weapon and bayonet definitions. Test-only specs come first; the real 1914 values arrive in Phase 16.

### Resolution (in combat execution, keeping the simultaneous-damage invariant)

- **Engagement:** hostiles within reach (found with a spatial-grid radius query) enter `melee`.
- **Initiative:** when a pairing is new, the side with the longer reach strikes first. Ties break by unit ID.
- **Contest:** each strike resolves with probability `attack_factor / (attack_factor + defence_factor)`, where each factor combines skill × exertion × morale state × wounds. A defender facing N attackers splits its defence factor across them. All randomness comes from the battle RNG, resolved in ID order.
- **Disengaging:** leaving reach gives each adjacent enemy one free strike.
- **Firing in melee:** a loaded rifle can fire point-blank. The shot goes through the normal `trace_shot`, so friendly fire into a melee happens naturally ("misses are real").
- **Surrender in melee:** a Broken unit in melee contact surrenders instead of fighting.

### Charge (doctrine, schema v5)

- `chargeDistance` (0 = never charge). A Steady unit whose nearest **known** enemy is within this distance fixes its bayonet (if its policy allows) and charges: it runs at `UnitSpec.charge_speed_multiplier`, builds exertion fast, and doesn't stop to fire.
- `bayonet: Never | OnCharge | Fixed` (default `OnCharge`).
- **Shock check:** a defender with a charging enemy closing inside a shock range makes a morale test. Suppression, leadership, cover, and the relative numbers it can see all modify it. A failure means it breaks, or surrenders if cornered. The attackers test too when they take casualties during the charge, and a failure means they go to ground (Pinned). That's the August 1914 pattern.

### Tests

- [x] The longer reach strikes first in a new pairing.
- [x] Two attackers against one defender: the lone defender loses more often (≥ 80% across 10 seeds).
- [x] Disengaging gives the adjacent enemy a free strike.
- [x] Point-blank fire into a melee can hit a friendly unit (statistical).
- [x] Fixing a bayonet takes the specified time and blocks other actions while it happens.
- [x] `chargeDistance` X vs 0 gives an observable behavioural difference with the same seed.
- [x] Shock check: Steady defenders with their leader hold more often than Shaken defenders without one (≥ 80% across 10 seeds).
- [x] Melee is deterministic for the same scenario and seed.

---

## Phase 16 — August 1914 materials and realistic scale

### Catalog entries (all numbers provisional; record them in ADR 0016 and `INVENTORY.md`)

| Entry | Key values (starting points) |
| --- | --- |
| `fr-infantry-1914` | Walk ≈ 1.4 m/s, charge ×2.0–2.3, spotting ≈ 300 m in the open, marksmanship ≈ 15–25 MOA, **conspicuity ≈ 1.25** (madder-red trousers and blue greatcoat), realistic `TacticsSpec` radii, `MoraleSpec` present |
| `de-infantry-1914` | Same as the French spec except **conspicuity ≈ 1.0** (feldgrau) |
| `lebel-1886` rifle | 8-round tube magazine, **reloaded one round at a time** (slow); aimed-fire cooldown ≈ 3–4 s; effective range ≈ 400 m; mechanical spread ≈ 3–5 MOA |
| `gewehr-98` rifle | 5-round internal magazine, **stripper-clip reload** (≈ 4–5 s per clip); aimed-fire cooldown ≈ 3 s; effective range ≈ 400 m; mechanical spread ≈ 3–5 MOA |
| Ammunition | Separate `8mm-lebel` and `792-mauser` cartridge items (`ammo_item` is already per weapon) |
| Bayonets | `lebel-bayonet` (long épée bayonet) and `sg-98-bayonet` (long Seitengewehr 98, owner's choice on 29 November 2026; ADR 0017 §8 supersedes `sg-98-05-bayonet`). Reach and lengths are provisional; verify them before finalizing. |
| Damage | A full-power rifle hit should usually take a soldier out of the fight: provisionally about 55 against 100 HP. Revisit with the doctrine report. A real wound model is a later sprint. |
| 1914 loadouts | Rifle, about 120 rounds, bayonet, entrenching tool, field dressing, ration, water. **No grenades.** It must fit within the weight and volume limits. |

### Engine changes

- [x] **Magazines and reloading** on `WeaponSpec` (`magazine_capacity`, plus `reload: PerRound { seconds } | Clip { rounds, seconds }`) and `WeaponState` (`loaded`). The legacy `rifle` keeps no-magazine behaviour, so fingerprints don't change.
- [x] **Conspicuity** on `UnitSpec`, applied in detection (`detectable_t` and the spotting path) as a multiplier on effective spotting range or concealment.
- [x] **`TacticsSpec`** move (D3), with oracles and fingerprints verified unchanged.
- [x] **Map cap 384 × 256** (D4; `MVP.md` / `README.md` approved and updated 29 November 2026): update `editor_rules().max_dimension` (or split it into a max width and max height), the validation message, `MAP_MAKER.md`, and, after approval, `MVP.md` and `README.md`.
- [x] (the 1914 fixture first **failed the 20 ms gate**; approved options A–C, E–G, I, L, M, thresholded casualty shock, and staggered breaking built 29 November 2026; gate raised to 40 ms; the remaining 41.5–43.6 ms worst step was **accepted by the project owner**, to be revisited with long-ray cost after Phase 17) **Benchmarks:** add a `384x256` open map and a 1914 scenario fixture to `sim-bench`. Report the mean, p99, and worst step, plus Map Maker analysis time. **Measure, don't assume:** if the analysis exceeds 100 ms, or browser-proxy steps exceed 50 ms worst-case, stop and report the options (for example, staggering perception for distant pairs) before optimizing.

### Tests

- [x] The Gewehr 98 fires 5 rounds and then does a clip reload; the Lebel fires 8 and then reloads round by round. Sustained fire over 60 s differs accordingly.
- [x] With the same terrain and range, a French soldier is spotted at a longer range than a German one.
- [x] Legacy oracles and every baseline fingerprint (`crates/sim-bench/fingerprints.json`, currently 15 scenarios × 10 seeds) are unchanged after the `TacticsSpec` move.
- [x] A 384 × 256 map validates and analyzes. Larger maps are rejected with a clear issue.

---

## Phase 17 — Scenario: *Bois-le-Comte, 22 August 1914*

### Concept

Morning mist lifting over harvested and standing fields. The French attack north across about 250–300 m of mostly open ground with hedgerows, a sunken lane, and a woodland edge on one flank. The Germans hold the village edge: stone walls (low obstacles), houses (full obstacles), and an orchard (brush).

The interesting question is whether the French can close the distance before morale and rifle fire stop them, and whether using the woodland flank or the sunken lane changes that.

### Forces (adjust for performance)

- **France:** one *section* of about 48 soldiers (a lieutenant plus 4 *escouades* of about 12) in a two-level group tree. Doctrine: `Patrol` toward the village, with `chargeDistance` around 60–80 m. (29 November 2026: split into a fire base, the 1re and 2e escouades holding the start line, and an assault by the 3e and 4e escouades and the lieutenant.)
- **Germany:** one *Zug* of about 32 soldiers (a leader plus 4 *Gruppen* of about 8) in a two-level tree. Doctrine: `Hold`, with `chargeDistance` 0 by default. A counter-charge is a doctrine experiment.
- Factions named "Republic of France" and "German Empire". Colours from data, no assets.
- Time limit about 1,800 s. The victory conditions are `Rout` or `Elimination`.

### Plumbing

- [x] A Rust-side built-in **scenario preset** list in the catalog, next to the map presets, validated by Rust tests (`definitions/scenarios.rs`, `catalog().scenarios`). The map faces east, 384 × 256, because the 256 m height cap leaves too little ground for a northward attack. Engagement distance widened to 2–400 m, capped per soldier by weapon range (approved 29 November 2026).
- [x] (the Skirmish cap raised from 8 to 100 per faction by the project owner on 29 November 2026 so it can start; browser smoke test) A Skirmish entry to launch the scenario directly, plus "Open in Map Maker" to edit a copy. Built as a "Built-in scenarios" group in the Skirmish map list, and an "Open in Map Maker" button that opens an unsaved copy (hidden during Map Maker test battles so a draft is never replaced).
- [x] Add the scenario to `sim-bench` and to the doctrine report (`sim-bench report1914`, separate from the legacy fingerprint suite).

### Acceptance

- [x] It runs to a result within the time limit on 10 seeds with no panics. Report the outcome distribution, casualties, the time each side spent in each morale state, and the number of charges and melee contacts. (29 November 2026: 50 runs over five variants end by `Rout` in 20–120 s; results in `IMPROVEMENT_PLAN.md`.)
- [x] **Doctrine contrast (the core gameplay test):** at least two changes that produce visible, explainable differences. (29 November 2026: a French fire base vs everyone advancing, 2 vs 0 French wins in 10, and fire spreading on vs off, 2 vs 4. `chargeDistance` has no effect, because the assault never closes; the project owner accepted this as the expected 1914 result. A `Protected` route variant is deferred for performance.)
- [x] Performance numbers are recorded in `IMPROVEMENT_PLAN.md` like the earlier phases. (29 November 2026: native means 37–48 ms, worst steps 204–264 ms, about real time natively; browser speed not yet measured.)

---

## Phase 18 — Live combat & morale presentation (procedural UI; complete 30 November 2026)

Sprite-sheet rendering (`assets/sprites/1914/`) is deferred to a dedicated art sprint. Phase 18 delivers the non-asset wire additions, live inspector readouts, and procedural battlefield visual cues:

- [x] `WeaponStatusSnapshot` wire readout (`readyItemId`, `bladeDrawn`, `magazineLoaded`, `magazineCapacity`, `reloading`, `fixedBayonet`, `switching`) on `UnitSnapshot` and `UnitContactsUpdate`, viewer-gated under fog of war while preserving the 72-byte compact snapshot stride.
- [x] Accurate magazine `uses` accounting (`fill_at_start` and magazine reloads deduct reserve rounds without inflating fired `uses`; actual shots fired increment `uses`) and accurate `"Out of ammunition"` display in `InventoryDisplay.svelte` (counting chambered/loaded rounds as well as carried reserves).
- [x] Live behavior, weapon/magazine/reload/bayonet/blade readout in `LiveUnitStatus.svelte` (both JSON and compact-snapshot battles).
- [x] Procedural battlefield cues in `battle-layer.ts` without extra unit textures: prone posture flattening, distinct melee/parry impact marks, and batched state rings for shaken, pinned, broken/routing, surrendered, and charging/melee soldiers.
- [x] Real-browser and native Rust tests covering `WeaponStatusSnapshot`, fog privacy, magazine `uses`, and compact-snapshot live status.

## Phase 19 — Normalize Sprint D systems across the whole game (complete 30 November 2026)

Bring Sprint D's morale, stance, close combat, magazines, and realistic scale from the opt-in 1914 slice back across the entire base game (lifting the temporary legacy freeze in D1/D2):

- [x] Normalized base-game `infantry` (`1.4 m/s`, `300 m` spotting, `30 m` voice, `20 MOA`, `STANDARD_MORALE`, prone posture, `STANDARD_TACTICS`, `charge_speed_multiplier: 2.2`) and `rifle` (`400 m` range, `800 m` max range, `55` damage, `4 MOA`, `3.0 s` cycle, 5-round clip `4.5 s`, butt stroke + standard `bayonet` item), scaled all 3 built-in maps and Map Maker defaults to `128 × 80`, and updated default doctrine (`engagement_distance: 100 m`, `fallback_hp: 50`).
- [x] Enabled morale, stance, close combat, and magazines uniformly across all standard Skirmish units and built-in maps; kept `#[cfg(test)]` `test-dummy` / `test-rifle` / `LEGACY_TACTICS` strictly for small-arena unit tests.
- [x] Eliminated fallback-search worst-step spikes on `128 × 80` maps by sharing nearest-4 `scored_threats`, adding two-tier ring sampling (`fallback_cells`), pre-filtering safer candidates, and bounding Dijkstra (`run_dijkstra_bounded`); fixed scale-normalized `PositionPreference::Concealment` scoring. Coarse height bounds for long rays (ADR 0012 §4) remain deferred to a dedicated performance pass.
- [x] Captured before/after `report:doctrine` tables across all 15 scenarios × 10 seeds (preserving all `>= 80%` statistical assertions) and updated `crates/sim-bench/fingerprints.json` (**owner sign-off recorded 1 December 2026** for Phase 19's `fingerprints.json` baseline and `behavior.rs` / `oracles.rs` / `doctrine_suite.rs` updates, checkpoint 3).
- [x] Verified with full `npm run verify` (all Rust, benchmark, type-sync, lint, privacy, build, and real-browser Playwright tests including `@stress`) and updated `INVENTORY.md`, `TERRAIN.md`, `MVP.md`, `ARCHITECTURE.md`, `crates/sim-core/AGENTS.md`, `IMPROVEMENT_PLAN.md`, and `README.md`.

## Post-Sprint-D Review Remediation (1 December 2026)

All 14 findings (`H1`–`H4`, `M1`–`M7`, `L1`–`L3`) from `CODE_ARCHITECTURE_REVIEW_2026-12-01.md` and open items #1 & #4 in `Issue and Bug list.md` (now [docs/reviews/2026-12-01-issue-and-bug-list.md](../reviews/2026-12-01-issue-and-bug-list.md)) were validated and remediated (with explicit owner approval on 1 December 2026 for updated `fingerprints.json` baselines, sibling-group inventory visibility, and melee over low 0.9 m walls):

- [x] **Perception, fog, melee, morale, and routing correctness (`H1`, `H2`, `H3`, `M1`, `M7`, `L1`, `L2`):**
  - `H1`: Far-tier perception sightings now retain `observed_tick` + `fresh`, re-verify LOS/detectability before firing or publishing live snapshots, and never refresh position behind cover between samples.
  - `H2`: `Group` viewer hides sibling-group private fields (`contacts`, `target_id`, `terrain.protection`, `morale`, `weapon`) across JSON, compact binary, and inspection while keeping sibling markers and inventories inspectable.
  - `H3`: Melee contact, disengagement free strikes, and pairing now require `map::any_target_ray_clear_t` from `muzzle_height` to `target_heights` (blocking 2.4 m+ solid walls and prone cover while permitting standing strikes over 0.9 m walls; future geometry note: gate melee on unobstructed strike motion and `> 50%` exposed body surface area once richer body geometry lands).
  - `M1`: Newly contacted Broken soldiers surrender before melee pairing and combat action selection so they never get a free strike before surrendering.
  - `M7`: Round-robin routing-search tokens prevent blocked retreats from triggering uncapped routing searches or false cornered surrenders.
  - `L1` / `L2`: Widened `sharing.rs` cadence arithmetic to `u64` and added `sheathing: bool` on `WeaponStatusSnapshot`.
- [x] **Contracts, transport, editor, and test hardening (`H4`, `M2`, `M3`, `M5`, `M6`, `L3`):**
  - `H4` / `M3`: Atomic single-transaction `renameScenario` in `scenario-library.ts` and async load-token stale-reply guards in `MapMaker.svelte`.
  - `M2` / `M5`: Promoted duplicate group/faction/unit IDs into the structural validation gate and moved scenario inventory preview + held-weapon range authority into Rust `ScenarioAnalysis.unit_inventories`.
  - `M6`: Compact binary snapshot byte 70 bit 4 (`COMPACT_FLAG_HAS_TARGET = 1 << 4`) now gates full unsigned `u32` `target_id` at bytes `36..40` (72-byte stride unchanged).
  - `L3`: Tracked `shots_by_behavior` in `sim-bench` and updated `fire_while_moving_increases_shots_while_advancing_across_seeds` to compare advancing shots directly.
- [x] **Long-ray coarse chunk bounds & protected-route performance (`M4`):** Implemented 8×8 coarse height/obstacle/uniform-surface chunks (ADR 0012 §4), lazy `BestMatching` approach search, tight admissible A* speed bounds with exact straight-line shortcut, top-tier early exit in `fallback.rs`, closed-list `2.5×` weighted coarse Protected A*, flat adjacency bitmask in scenario analysis, explicit `PASS`/`FAIL`/`ACCEPTED EXCEPTION` budget reporting (`sim-bench bench --check-budgets`), and real Worker step-latency measurement in Playwright `@stress` tests. All 13 benchmark scenarios and Map Maker analysis now pass ADR 0001 / ADR 0016 budgets.

## Stretch goals (deferred)

1. **Objective zones:** a scenario field held when only one faction's combat-effective units are inside for N seconds.
2. **Voice attenuation under fire** (left open in ADR 0011): combat noise shortens voice range.
3. **1914 battlefield sprite rendering:** deferred to a dedicated art sprint (assets registered in `ASSETS.md`).

## Leave room for the modes (don't build them)

- Morale must be able to **gate an intention**, not only change aim. The next sprint's orders will pass through "will this soldier comply?" Keep morale effects inside decisions and execution, never in the renderer.
- Don't hardcode "doctrine is the only source of intentions." Keep the `decisions` → execution seam clean so a future command channel can feed it.

## Human checkpoints in this sprint

| When | What |
| --- | --- |
| End of Phase 13 | Approve ADRs 0014–0016 |
| Phase 14 | Schema v5 bump (D5); any change to the compact snapshot layout gets an explicit note |
| Before Phase 16 | Approve ADR 0017 (sidearms, blades, weapon switching, `bayonet` → cold-steel meaning change) — approved 29 November 2026, with reach derived from real weapon dimensions (§8) |
| Phase 16 | `MVP.md` / `README.md` edits for the map cap (D4) |
| Phase 18 | Sprite assets deferred to a separate art sprint (approved 30 November 2026); `MVP.md` updated as superseded |
| Phase 19 | Approve base-game normalization, before/after doctrine reports, and updated `fingerprints.json` baselines (**approved 1 December 2026**) |
| Post-Sprint-D review | Approve `H3` low-wall melee rule, `H2` sibling inventory visibility, explicit `sim-bench` budget reporting, and updated `fingerprints.json` baselines (**approved 1 December 2026**); compact snapshot byte 70 bit 4 (`COMPACT_FLAG_HAS_TARGET`) noted above |
| Any phase | Any fingerprint change, loosened tolerance, or deleted test |

## Definition of done

- Phases 13–19 are checked off here, with a short summary and benchmark table for each phase added to `IMPROVEMENT_PLAN.md`.
- `npm run verify` passes. Legacy fingerprints are unchanged until Phase 19's approved baseline update.
- `ARCHITECTURE.md`, `INVENTORY.md`, `MAP_MAKER.md`, `crates/sim-core/AGENTS.md`, and `README.md` reflect the new rules and modules. The new modules (for example `morale/` and `melee/`) are under about 400 lines, with header comments.
- Handoff in the `AGENTS.md` format, including the doctrine report summaries.
