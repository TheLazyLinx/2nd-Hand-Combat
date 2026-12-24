# ADR 0016: The 1914 Setting and Realistic Calibration

- **Status:** Accepted (approved 2026-11-29)
- **Target phase:** Sprint D Phases 16–17
- **Amended by:** [ADR 0017](0017-officer-sidearms-blades-and-weapon-switching.md) §8 (sourced weapon dimensions and masses; derived reach replaces the `reach` values in §5; the German bayonet is the long `sg-98-bayonet`, not `sg-98-05-bayonet`)
- **Amended:** 2026-11-29, §7 records the measurements, the approved optimizations A–C, E–G, I, L, M, and P–U, staggered breaking (ADR 0014 amendment), and the step gate raised from 20 ms to 40 ms by the project owner
- **Related:** [ADR 0001](0001-performance-targets.md), [ADR 0002](0002-base-materials-and-custom-loadouts.md), [ADR 0012](0012-world-scale-and-terrain-resolution.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0015](0015-melee-and-the-bayonet-charge.md), [INVENTORY.md](../../INVENTORY.md), [MAP_MAKER.md](../../MAP_MAKER.md), [TERRAIN.md](../../TERRAIN.md)

## Context

The current catalog is deliberately compressed: the legacy `infantry` spots at 14 m, the `rifle` is effective to 12 m with 360 MOA shooter spread, and maps are capped at 128 × 128 m ([INVENTORY.md](../../INVENTORY.md), "Provisional dispersion calibration"). An August 1914 attack crosses 250–300 m of open ground under aimed rifle fire, which the compressed values cannot represent.

Constraints: one world unit stays one metre (ADR 0012); the legacy catalog, oracles, and all 15 × 10 fingerprints stay frozen; the dense 1 m terrain grid is kept (kilometre-scale terrain from ADR 0012 is out of scope); performance is measured, not assumed (ADR 0001).

## Decision

### 1. Realism through new catalog entries (D2)

1914 units, weapons, and items are **new** `UnitSpec`, `WeaponSpec`, and `ITEMS` entries with realistic values. There is no global realism switch. Legacy `infantry`, `rifle`, and their items keep their compressed values, and scenarios choose entries per unit as today (ADR 0002).

### 2. Per-unit `TacticsSpec` (D3)

Scale-dependent tactical radii move from global `TUNING` into `UnitSpec.tactics: &'static TacticsSpec`:

| Field | Legacy value (exactly today's `TUNING`) | 1914 value (provisional) | Current readers |
| --- | ---: | ---: | --- |
| `reposition_radius` | 3.0 | 10 m | `decisions/reposition.rs` |
| `fallback_radius` | 5.0 | 40 m | `decisions/fallback.rs`, ally query in `battle.rs` |
| `investigate_max_radius` | 24.0 | 250 m | `decisions/investigate.rs` |
| `investigate_max_cost` | 40.0 | 400 | `decisions/investigate.rs` (Dijkstra cost budget) |
| `threat_moved_distance` | 2.0 | 5 m | `decisions/fallback.rs`, route reuse in `navigation.rs` |

Every reader switches to the unit's own spec. Arrival tolerances, score tolerance, and cadence constants are scale-independent and stay in `TUNING`. The move is a pure refactor: the oracles and fingerprints must be unchanged, and any drift is a bug to fix, not a fingerprint to update.

### 3. Magazines and reloading

- `WeaponSpec.magazine: Option<MagazineSpec { capacity, reload: Reload }>`, with `Reload::PerRound { seconds }` or `Reload::Clip { rounds, seconds }`. The legacy `rifle` has `None` and keeps today's behaviour (each shot draws one round straight from inventory ammunition), so fingerprints don't change.
- `WeaponState.loaded: u32`. At `Battle::new` the magazine is filled from inventory ammunition, so the loadout's round count includes the loaded rounds. Firing decrements `loaded`. "Out of ammunition" for withdrawal doctrine means `loaded + carried rounds == 0`.
- `Action::Reload` is a timed action on the action cooldown, so it obeys one action per tick:
  - `PerRound` loads one round per action. It is interruptible: the soldier can fire after any round. It is selected when `loaded == 0`, or as a top-up when `loaded < capacity` and no hostile is currently `Seen`.
  - `Clip` loads `min(rounds, capacity − loaded, carried)` in one action of `seconds`. It is selected when `capacity − loaded ≥ rounds` (for the Gewehr 98, when empty).
  - *Amendment (2026-12-05, owner-approved fingerprint refresh):* `Clip` may carry `single_round_seconds`. With it, a partly filled magazine is topped up out of contact one cartridge at a time, like a `PerRound` top-up. The Gewehr 98 has 2.0 s (thumbing rounds into the box); the C96 has none. Before, a German left with 1–4 rounds after a contact could not reload until he had fired them off, while a Lebel tube was topped up to 8 in every lull.
  - *Amendment (23 December 2026):* a top-up waits for a lull. "No hostile currently `Seen`" was true whenever the enemy ducked for a moment, so men in a firefight took 2 s off the rifle to replace a single round. A soldier now tops up only when he is under no fire and, for 10 s (`LULL_SECONDS`, provisional), has not fired and has not seen, been hit by, or heard reported an enemy. An empty magazine is still refilled at once.
- Reload priority sits just above weapon fire in `item_actions.rs` when `loaded == 0`, and below it for top-ups.

### 4. Conspicuity

`UnitSpec.conspicuity: f64` (legacy `1.0`). The observer's spotting budget against a target becomes `observer.spotting_range × target.conspicuity` in the three spotting comparisons in `map.rs` (`detectable_t` and the matching exposure and aim paths). Perception radius queries use `spotting_range × battle_max_conspicuity`, precomputed in `Battle::new`. With every conspicuity at `1.0` the arithmetic is exact, so legacy sight is bit-identical.

### 5. 1914 catalog (all `// Provisional`; also recorded in [INVENTORY.md](../../INVENTORY.md) when implemented)

| Entry | Values |
| --- | --- |
| `fr-infantry-1914` | `speed 1.4`, `charge_speed_multiplier 2.2`, `spotting_range 300`, `marksmanship_moa 20`, **`conspicuity 1.25`** (madder-red trousers, blue greatcoat), `voice_range 30`, `report_delay_seconds 2.0`, `max_hp 100`, standing geometry as legacy infantry, `tactics` = 1914 column above, `morale` = ADR 0014 table, `prone` = ADR 0014 `ProneSpec`, `melee_skill 1.0`, capacity 20 kg / 15 L |
| `de-infantry-1914` | Same as the French entry except **`conspicuity 1.0`** (feldgrau) |
| `lebel-1886` | 4.2 kg, two hands, `range 400`, `max_range 800`, `damage 55`, `dispersion_moa 4`, `cooldown 3.5 s`, `magazine 8`, `Reload::PerRound { seconds: 2.0 }`, butt stroke `MeleeSpec { reach 0.8, strike 1.0 s, damage 30, attack 0.8, defence 0.9 }`, bayonet `lebel-bayonet` |
| `gewehr-98` | 4.1 kg, two hands, `range 400`, `max_range 800`, `damage 55`, `dispersion_moa 4`, `cooldown 2.7 s` (3.0 s until the 5 December 2026 owner request for a slightly faster Mauser bolt), `magazine 5`, `Reload::Clip { rounds: 5, seconds: 4.5 }`, butt stroke as the Lebel, bayonet `sg-98-05-bayonet` |
| `8mm-lebel` / `792-mauser` | Cartridge items: 29 g / 12 mL and 26 g / 11 mL each |
| `lebel-bayonet` | Long épée bayonet (~52 cm blade): 0.7 kg / 0.5 L stowed; `MeleeSpec { reach 1.8, strike 1.3 s, damage 60, attack 1.0, defence 1.0 }`, `fix_seconds 4.0`, `shooter_multiplier 1.05` |
| `sg-98-05-bayonet` | Shorter bayonet (~37 cm blade): 0.6 kg / 0.4 L stowed; `MeleeSpec { reach 1.6, strike 1.2 s, damage 60, attack 1.0, defence 1.0 }`, `fix_seconds 4.0`, `shooter_multiplier 1.04` |
| `field-dressing` | 0.1 kg / 0.15 L; uses the existing medical action, `heal 10` |
| Loadouts | Rifle, 120 rounds, bayonet, entrenching tool, field dressing ×1, ration ×2, water ×2. **No grenades.** French ≈ 11.5 kg / 5.7 L stowed and German ≈ 10.9 kg / 5.4 L stowed, inside 20 kg / 15 L (French `load_factor ≈ 0.80`); the packs that were usually dropped before an attack are not modelled. |

The bayonet blade lengths and reach values must be checked against sources before they are finalized (Phase 16 handoff). Damage `55` against `100` HP means one hit leaves a soldier badly wounded and two kill. The morale effect of that wound (ADR 0014) is what usually takes him out of the fight. This is revisited with the doctrine report; a real wound and incapacitation model is a later sprint.

### 6. Map cap 384 × 256 (D4)

- `EditorRules.max_dimension` is replaced by `max_width: 384` and `max_height: 256`. This is a Catalog wire change, not a portable-scenario change, so **no `schemaVersion` bump**. The validation message, the Map Maker inputs (`MakerSidebar.svelte`, `MapMaker.svelte`), [MAP_MAKER.md](../../MAP_MAKER.md), and the `ts-rs` types are updated together. Larger maps are rejected with a clear issue.
- `MVP.md` and `README.md` state the 128 × 128 cap. Editing them is a scope-document change that needs **explicit approval** before it lands.
- Memory: dense terrain and search buffers at ~180 bytes per cell (ADR 0012) come to ≈ 18 MB at 98,304 cells. That is acceptable for a desktop tab and is reported in the benchmark handoff.

### 7. Performance gates (measure, don't assume)

Known risks at this scale:

- 300 m spotting makes radius queries cover ~75 × 75 grid cells.
- A 300 m ray crosses ~600 cuts, which overflows `map::Cuts`'s 96-entry inline buffer into a heap allocation per ray.
- About 3,000 hostile sight pairs are evaluated per tick in the 48 v 32 fixture.
- Dijkstra budgets for investigation grow roughly 10×.

Phase 16 adds a `384x256` open-map benchmark and a 1914 fixture to `sim-bench`, and reports mean, p99, and worst step, the stage breakdown, and Map Maker analysis time. **Stop and report options before adding any optimization machinery** if:

- Map Maker analysis of a 384 × 256 map exceeds **100 ms**, or
- the native worst step in the 1914 fixture exceeds **40 ms** (raised from 20 ms by the project owner on 29 November 2026; ADR 0001's browser worst-case target is also 40 ms, and browser steps run slower than native ones). Since 21 December 2026 the fixture must also keep its mean within **4 ms** and its p99 within **10 ms** (ADR 0001).

Candidate options to report, not pre-build: staggering perception for distant pairs, a larger inline `Cuts` buffer, per-chunk height bounds to skip open terrain (ADR 0012 §4), and a lower decision cadence for out-of-contact units.

#### Measurements and approved options (29 November 2026)

The first measurement failed the step gate: the 1914 fixture averaged 116 ms per step, with a worst step of 863 ms. Two sight passes per tick cost about 90 ms, because every one of about 3,000 hostile pairs was checked twice. Map Maker analysis took 42 ms and passed. The project owner approved three options:

- **A. Distance-tiered sight** (`perception.rs`). Pairs within `TUNING.sight_near_radius` (50 m) are checked on every pass. Farther pairs are checked fresh every `TUNING.sight_far_refresh_ticks` (5) ticks, staggered by observer ID, in the pre-movement pass. In between they hold the observer's own last result. A revealed far hostile that is not currently seen is checked at once. The cost is up to 0.25 s of detection delay beyond 50 m. Legacy spotting is 14 m, so legacy sight is unchanged.
- **B. A larger `Cuts` buffer.** The inline buffer grows from 96 to 1,024 break points, so rays of a few hundred metres no longer allocate. Results are identical.
- **C. Quiet decision cadence** (`TacticsSpec.quiet_decision_interval_ticks` and `contact_radius`). A 1914 soldier with no seen enemy within 100 m decides every 20 ticks instead of 10. The 1914 investigation search budget falls from 400 to 150. Legacy tactics keep a 10-tick cadence.

After A–C, the fixture averages 36 ms per step, with a worst step of 359 ms, and still fails the gate. Sight costs about 10 ms per step. The rest comes from three sources:

- broken soldiers replanning protected routes to the retreat edge (up to 413 ms in one tick, about 55 ms per tick while they route);
- route planning on the first ticks (up to 162 ms);
- sorting about 600 break points on each long ray.

The project owner then approved three more options and raised the step gate to 40 ms:

- **E. Bounded routing searches** (`morale/gate.rs`, `movement.rs`). A broken soldier keeps following its route and replans at most every `ROUTING_REPLAN_SECONDS` (2 s). Both the routing decision and movement weigh only the nearest `ROUTING_THREAT_LIMIT` (4) remembered threats. This applies only to morale units, so legacy units are untouched.
- **F. Staggered start** (`TacticsSpec.stagger_first_decision`, 1914 units only). First decisions, and so first route plans, spread over the first `quiet_decision_interval_ticks` (20 ticks, 1 s) by unit ID. The window was first 10 ticks; widening it to 20 halved the start-up cost (one 215 m first route costs about 3 ms).
- **G. Merged break points** (`map::breaks`). The grid-line, row, and diagonal cuts are already ordered along the segment, so a three-way merge replaces the sort. A frozen copy of the sort-based builder in `oracles.rs` checks the result bit for bit.

After E–G, the fixture averages 20.0 ms per step, with a worst step of 317 ms (6 steps over 50 ms). It still fails the 40 ms gate. The start ticks now cost about 26 ms. The spikes come from soldiers breaking together: one protected routing search costs about 21 ms, because each of about 5,000 half-cell points traces long exposure rays to the nearest threat, and 13 soldiers broke on one tick (273 ms). The project owner then approved option I and asked for breaking to be staggered as well. Option K (protected retreat only against close enemies) was declined, because it would stop routs being funnelled into killing fields:

- **Staggered breaking** (ADR 0014 amendment): soldiers hesitate up to 1 s, spread by unit ID, before they break.
- **I. A routing search budget** (`ROUTING_SEARCHES_PER_TICK`, 1). At most one protected routing search runs per tick. A broken soldier waiting for its turn keeps any route it is still following. Otherwise it runs straight back to the retreat edge on a fastest route, which costs about a millisecond, and asks again on the next tick. One is the limit because a single search costs about 21 ms, so two in one tick would already exceed the gate.

After these, the fixture averages 18.8 ms per step, with a worst step of 45.5 ms and no step over 50 ms.

The project owner then approved option M, noting it may need adjusting as more factors shape routes:

- **M. Fastest routes ignore threat-list changes** (`TacticsSpec.fastest_route_ignores_threats`, 1914 units only). Threats do not enter fastest-route costs, so a new or moved threat no longer replans a fastest route. Goal, preference, and reveal changes still replan. M made no measurable difference to this fixture, because the start-up cost turned out to be first route plans rather than replans. That is what led to the wider F window above.

With M and the 20-tick F window, the fixture averages 18.4–18.7 ms per step. The worst step is 42.0–50.5 ms across runs (run-to-run noise is about ±5 ms). The start ticks are about 20 ms. Every remaining peak over 33 ms is a routing tick: one protected search (22–37 ms, rising as more soldiers route) plus a sight peak.

The project owner then approved option L:

- **L. Cheaper risk in routing searches.** `SearchParams.coarse_risk` samples protected cost at cell centres only, not at edge midpoints, and only routing searches use it. `ROUTING_THREAT_LIMIT` narrows from E's nearest four to the nearest one.

L helped less than estimated. On open ground the first sample at a cell is already fully exposed, so the loop stopped before the midpoints anyway. One search still pops about 1,600 cells at about 12 µs each, about 19 ms in all, nearly all of it one four-ray exposure check of a 200 m line per cell. The fixture now averages 16.4–16.7 ms per step, with a worst step of 41.5–43.6 ms across benchmark runs and 36 ms in per-tick traces. The project owner **accepted** this on 29 November 2026. Long-ray cost, which drives both sight and routing searches, is to be revisited after Phase 17 (coarse height bounds, ADR 0012 §4; or a coarser routing-risk lattice).

#### Phase 17: the real terrain (29 November 2026)

*Bois-le-Comte* (§8) has hedgerows, woodland, an orchard, walls, and houses. The flat fixture had none of these, and the first run cost 0.6–4 s per step. Two causes dominated. German firing-position searches scored every cell within 10 m against all 49 known French soldiers along long sight lines through vegetation, about 700 ms per decision. Retreat searches toward a 78 m-distant edge covered about 6,400 cells, about 140 ms each. The project owner approved the following options. All apply to 1914 tactics or morale units only, so legacy units are unchanged:

- **P.** Firing-position searches weigh only the nearest 4 known threats (`TacticsSpec.reposition_threat_limit`).
- **Q.** Firing-position candidates are a ring sample, rings 2 m apart with points about 4 m apart along each ring (about 50 cells), instead of every cell (`reposition_sample_spacing`).
- **R.** Switching between visible targets no longer forces a new decision; gaining a first target or losing all of them still does (`decide_on_retarget`).
- **U.** Retreats are planned in stages of about 30 m toward the edge (`ROUTING_STAGE_METRES`). A soldier who reaches a stage asks for the next at once.
- **T.** Retreats are replanned every 6 s instead of 2 s, plus an ID-spread stagger of up to 2 s.
- **S.** Far sight lines are re-sampled every 10 ticks instead of 5 (`TUNING.sight_far_refresh_ticks`).

A pinned soldier's investigation search is now skipped. The morale gate always discarded its result, so outcomes are bit-identical, but on this map the search cost about 300 ms.

After these changes and the M1–M3 morale tuning (ADR 0014), three seeds average 30–44 ms per step, with worst steps of 202–430 ms. The remaining spikes are retreat searches (about 60–80 ms each, up to 200 ms), occasional investigation searches by soldiers who are not pinned (100–300 ms), and some defenders' engage proposals (about 65 ms). The project owner then approved V and W:

- **V. Capped retreat stages** (`ROUTING_STAGE_COST_FACTOR`, 4). A stage search stops at 4× the stage's straight-line travel time. A soldier with no protected stage within the cap runs straight back on a fastest route, and that counts as his plan until his next replan. A cap of 2 was tried first: protected cost on open ground is about 3× travel time, so it capped 414 of 417 searches, and the soldiers re-asked every tick. Only if the straight-back route also fails does the uncapped search run, so a reachable edge is never missed by the cornered check.
- **W. Bounded investigation** (`TacticsSpec.investigate_within_hold_radius`, 1914 only). The 1914 investigation budget falls from 150 to 60. A `hold` soldier searches only within his hold radius, with the cost capped to match; a soldier who can already observe the remembered spot does not investigate, and one with no qualifying spot marks the memory investigated.

After V and W, three seeds average 35–44 ms per step, with worst steps of 169–224 ms, all in decisions. Further options are reported in the Sprint D handoff.

### 8. Built-in scenario and framing (D9)

- A Rust-side scenario preset list in the catalog, next to the map presets and validated by Rust tests, holds *Bois-le-Comte, 22 August 1914*. It is a fictional village inspired by the Ardennes fighting, with no real regiments or named people. The factions are "Republic of France" and "German Empire", with colours from data (no assets).
- France: a section of ~48 (a lieutenant plus 4 escouades of ~12) in a two-level group tree, `Patrol`, `chargeDistance` 60–80 m. Germany: a Zug of ~32 (a leader plus 4 Gruppen of ~8), `Hold`, `chargeDistance` 0. Time limit ~1,800 s; victory by `Rout` or `Elimination`.
- The Skirmish launch entry and "Open in Map Maker" UI plan is stated briefly before it is built (Phase 17).
- **Amendment (29 November 2026), fire and movement:** at the project owner's request the French section is split. The 1re and 2e escouades hold the start line as a fire base (`Hold`, `engagementDistance` 400 m, `chargeDistance` 0), and the 3e and 4e escouades and the lieutenant assault (`Patrol`, 60 m, charge 70 m) without firing on the move.
- **Amendment (29 November 2026):** the browser validates with Skirmish mode rules, whose cap of 8 soldiers per faction stopped this preset from starting. The project owner raised `SKIRMISH_MAX_PER_FACTION` to 100. Presets are now tested against Skirmish rules, not engine rules. A battle this size may run slower than real time in the browser; outcomes are unaffected.

## Consequences

- Realistic and compressed content coexist in one catalog, and the legacy suite stays a stable regression baseline.
- Tactical radii become data, which removes hidden scale assumptions from decision code.
- Magazine and reload behaviour become distinct per weapon, giving a visible French and German difference in sustained fire.
- The 384 × 256 cap is the first stress test of the dense-grid model at realistic rifle ranges. The measurements decide whether ADR 0012's representation work moves earlier.

## Required tests (Sprint D Phase 16 checklist)

Gewehr 98 fires 5 then clip-reloads, Lebel fires 8 then reloads per round, and 60 s sustained fire differs accordingly; a French soldier is spotted at a longer range than a German one on the same terrain; legacy oracles and every fingerprint unchanged after the `TacticsSpec` move; a 384 × 256 map validates and analyzes, and larger maps are rejected with a clear issue.

## Open Questions

- Whether ADR 0001's 100 ms Map Maker analysis target (stated for 128 × 128) should be restated per cell count for larger maps. This is decided only if the measurement misses it.
- Whether the French and German entries should differ in marksmanship or discipline, or stay symmetric apart from conspicuity and equipment so doctrine and morale carry the comparison.
- Verified bayonet and rifle dimensions (blade length, overall length) for the final `reach_m` values.

## Amendment: a moving man who fires (24 December 2026)

A man moving more than 0.3 m between checks is identified twice as fast. Checks are usually half a second apart, but while a shot reveals him he is checked every tick, in which nobody moves 0.3 m, so firing cancelled the effect of moving. The distance is now in proportion to the time since the last check, 0.6 m/s at any interval; at the ordinary half second nothing changes. Test: `recognition_tests.rs`, `a_man_who_fires_as_he_moves_is_identified_faster_than_one_who_fires_standing`.

## Amendment: walls slow recognition (issue #137, 22 December 2026)

**Context.** Identification time counted a lowered body and vegetation, but not a wall. In *Bois-le-Comte* the French officer had identified all 28 Germans behind the farm wall within 3.2 s, before a shot was fired, almost exactly as fast as with every wall removed. The owner chose that walls slow spotting, and that there is no limit for now on how many men an observer can watch at once.

**Decision.** Identification time is also divided by the share of the man the observer can see past walls and the ground: how many of his three body sample heights are clear from the observer's eyes. Two in view take 1.5 times as long and one takes three times. When only his eyes show it takes four times as long (`MAX_WALL_COVER`, provisional, the cap vegetation has). The factor multiplies the others. Detection, near sight, recognition within the hold window and the doubled rate for movement and shots are unchanged.

**Tests.** `recognition_tests.rs`: the time for walls of 0.2, 0.7, 1.1 and 1.5 m against open ground, and a man behind a wall listed at least twice as late as one in the open.

**Consequences.**

- *Bois-le-Comte*, seed as authored: the French officer knows 1 German at 5 s, 13 at 10 s and all 28 at 13.7 s (before: all 28 at 3.2 s). The French, who start in the open, are known as fast as before.
- No standard doctrine fingerprint changes.
- Battle results, 360 s at most: the winner is the same in every *Bois-le-Comte* and *La Ferté* seed that finished both before and after (10 seeds each); all six *Château-Bois* seeds were still running at 360 s. In *Encounter* (34 seeds) the French win 13 instead of 17; 12 seeds change winner, 8 of them towards the Germans, which chance alone would often produce.
- One existing test (`aim/hold_tests.rs`) now has the shooter know the man behind the wall when it starts; its assertions are unchanged.

## Amendment: recognition, three-state spotting (19 December 2026, accepted by the owner the same day)

**Context.** Sight was binary: any enemy an observer could detect (`map::detectable_t`) was at once fully seen. He was shown to the viewer, entered threat memory, was reported to friends and could be shot. A shot revealed the firer, as an instant full sighting, to every enemy in range, even through vegetation. At 1914 ranges this let a rifleman engage a man the moment he showed.

**Decision.** Beyond `sight_near_radius` (50 m) spotting has three states (`recognition.rs`): no cue, a cue (a patch of ground where something showed), and an identified man. The owner chose each rule below.

- **A cue is private.** A far man the observer detects is a cue until he is identified. Only identified men enter the observer's sightings, so a cue reaches no viewer, threat memory, report, morale, tactics or after-action record. It serves only the observer's own area fire (ADR 0019, cue amendment).
- **Identification time.** `ID_SECONDS_AT_FULL_RANGE` (3 s, provisional) at the observer's full budget against this man (`spotting_range × conspicuity`), proportionally less closer in. That is about a second per 100 m for a 300 m observer and a man standing in the open, a little less for the French uniform. It is multiplied by the square root of how far the man's body is lowered below standing, and by the vegetation spotting cost per metre along the line (capped at 4). A man moving more than 0.3 m between checks is identified twice as fast. Watching counts only on consecutive checks, on the existing far-sample cadence (item S). There is no randomness.
- **A shot draws the eye.** While a shot reveals the firer (`REVEAL_TICKS`), observers check him every pass, as before, and identify him twice as fast. A shot is no longer an instant identification.
- **Keeping identification.** An identified man who shows again within `AIM_HOLD_SECONDS` (5 s), within 3 m of where he was identified, is recognised at once. Otherwise he must be identified again, with half his earlier progress kept. Progress is forgotten `memory_expiry_ticks` (10 s) after his last detection.
- **Near sight is unchanged.** Within 50 m a detected man is identified at once, as before, and is remembered, so he stays known if he moves out beyond near sight.

Detection itself (range, sight line, vegetation budget, a reveal seeing through vegetation) is unchanged.

**Tests.** `recognition_tests.rs` (eight tests):

- a far man is a cue until watched for his identification time;
- only consecutive checks count;
- movement and a revealing shot halve the time;
- recognition within the hold window, and resumption at half progress after it;
- forgetting after memory expiry;
- the identification time follows distance, conspicuity and a lowered body;
- the sight pass lists a far man only once identified, and a near man at once;
- a cue permits only suspected area fire.

`tests/recognition.rs`: a man at 200 m reaches faction 0's view and the observer's contact memory only after identification, between 40 and 60 ticks; a man at 30 m on the first tick.

**Consequences.**

- Direct fire beyond 50 m opens about 1–4 s later, more against a prone or concealed man.
- Nine standard doctrine fingerprints change: `engagement_long`, `engagement_short`, `fire_on_move_off`, `fire_on_move_on`, `medical_low_health`, `medical_never`, `position_balanced`, `position_concealment` and `position_cover`. The owner approved the refresh (ADR 0007, checkpoint 3, 19 December 2026).
- Twenty-four existing tests assumed instant identification at range. Tests of fire rather than identification now open with each side knowing the other (`Battle::identify_all_for_test`, `SightMarks::identified_for_test`, `Battle::identify_for_test`), or step through the identification time; no assertion was loosened. The owner approved these edits (checkpoint 4).
- On *La Ferté* (`sim-bench fire1914`, seeds 1–4), the French 3:1 as authored still ends in four French wins (198–296 s). Direct rifle fire changes as follows:

  | Side | Rounds before | Rounds after | Enemy hits per round before | Enemy hits per round after |
  | --- | ---: | ---: | ---: | ---: |
  | French, Lebel | 946 | 862 | 24.3% | 26.0% |
  | German, Gewehr | 625 | 719 | 29.9% | 33.0% |

  Firing later, at men watched longer and often closer, makes each round more accurate. Lowering hit rates is left to the range estimate (next item).
