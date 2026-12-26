# ADR 0026: Aiming Time, Fire Tempo, and Command-Paced Volleys

- **Status:** Accepted by the owner on 2026-12-06, together with the `schemaVersion` 8 bump and the doctrine-meaning change ([ADR 0007](0007-agent-workflow-and-human-checkpoints.md)). Drafted the same day from the owner decisions recorded in the code-health review of 6 December 2026. Outcome fingerprints are still refreshed only with approval at implementation time, with before/after reports.
- **Target phase:** post-Sprint F balance phase
- **Related:** [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md) (two-term dispersion, extended here), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md) §4 (volley cadence, partly superseded here), [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md), [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md), [ADR 0025](0025-fire-postures-and-kneeling.md)

## Context

Today a rifleman's time between shots is his weapon's bolt cycle (`WeaponSpec::cooldown`: Lebel 3.5 s, Gewehr 98 2.7 s), multiplied only by `pinned_cooldown_multiplier` ([aim/mod.rs](../../crates/sim-core/src/aim/mod.rs)). His spread is a fixed `marksmanship_moa` (20 MOA for 1914 infantry), combined in quadrature with the rifle's 4 MOA. Three problems follow:

1. **The bolt is always the bottleneck.** G98 squads put out about 30% more fire at every range. The rifle duel gives the G98 16–18 of 20 in volley and 10–17 of 20 at will (`rifle-study --seeds 20`, 6 December 2026). The owner wants 55–60% at 100 m and 50–55% beyond (§8).
2. **No reaction time.** A gunner engages a target revealed on the previous tick. On *La Ferté*, both MG 08s and the German riflemen hit the French St-Étienne crew on tick 2 at 150–200 m. The French base of fire is gone within 5 s in every variant.
3. **Volley pace comes from rifle mechanics.** ADR 0018 §4 (amendment) paces volleys by the mean sustained rifle cycle. In practice the section leader sets the pace.

The owner also wants this to be a lever for doctrine, weapons, and training, with these differences:
- The Lebel is quicker to line up a shot, but the G98 is better for precision.
- Wounds and fatigue slow cycling.
- Suppression slows cycling only for poorly drilled soldiers.

## Decision

### 1. A shot takes three phases

`interval = cycle + line_up + aim`, each phase evaluated per shot in execution (`aim::execute_fire` and its successor), never in decisions:

- **Cycle:** working the bolt, or the reload when the magazine is empty (`magazine.rs`), as today, scaled by §5.
- **Line up:** getting a rough sight picture on the target:
  - `line_up_new` for a target he has not just fired on;
  - `line_up_follow` for a follow-up shot on the same target.

  Both scale by the rifle's `line_up_factor` and by target difficulty: range, the exposed fraction already computed for aiming, and vegetation concealment. They also scale by the shooter's stress (§5).
- **Aim:** trades time for precision. The shooter term of the dispersion narrows from a snap value toward a floor:

  `shooter_moa(t) = floor + (snap − floor) · exp(−t / tau)`

  `floor = max(unit training floor, rifle sight floor)`. The existing `ShooterModifiers` (moving, stance, fatigue, suppression, morale, equipment, wounds) keep multiplying the result. The rifle's mechanical MOA stays separate and unchanged, combined in quadrature as today.

The time already spent on a phase is kept in per-soldier `AimState` (target ID, phase, ready tick). A target change resets line-up. A posture change, reload, or move interrupts aiming (the ADR 0025 transition times still apply). There are no new rays: target size and exposure reuse what target selection already computes.

**Why this gives the owner's curve.** Close in, the target is large, little aim is needed, and the interval is dominated by cycle and reload: the G98's mechanical edge shows. At range, aim dominates, the Lebel's faster line-up offsets the G98's tighter floor, and training and doctrine count most.

### 2. Rifle and unit data (catalog, not scenario)

- `WeaponSpec` gains `line_up_factor` and `sight_floor_moa`. Mechanical `dispersion_moa` stays 4.0 for both rifles (owner decision).
- `UnitSpec` gains:
  - `aim: AimSkill { line_up_new_s, line_up_follow_s, snap_moa, floor_moa, tau_s }`, replacing the fixed `marksmanship_moa` (kept as the rest-state value for grenades and legacy test specs);
  - `drill` (0–1).
- French and German line infantry are **equal** for now (owner decision). Per-soldier rifle training comes later as a `WeaponProficiency`, like `HeavyMg`.

Provisional starting values, to be calibrated against §8:

| Value | Lebel | Gewehr 98 |
| --- | --- | --- |
| `line_up_factor` | 0.85 | 1.0 |
| `sight_floor_moa` | 14 | 10 |

Line infantry: `line_up_new` 1.2 s at 100 m (+0.6 s per further 100 m), `line_up_follow` 0.4 s, `snap` 60 MOA, `floor` 10 MOA, `tau` 1.0 s, `drill` 0.85.

### 3. Doctrine: fire tempo and latitude

Two new doctrine fields, inherited like the others (faction → groups → soldier):

- **`fireTempo`: `rapid` | `aimed` | `deliberate`** (default `aimed`). It is the aiming rule:
  - `rapid` aims a fixed short time (about 0.3 s);
  - `aimed` aims until the shooter spread is about half the target's angular height, capped at 4 s;
  - `deliberate` aims to near the floor (about 3 × `tau`).
- **`tempoLatitude`: `strict` | `limited` | `free`** (default `limited`). It sets how far the soldier may depart from `fireTempo` by himself:
  - `strict` never departs;
  - `limited` moves one step (to `rapid` within 50 m or against a charging enemy, to `deliberate` beyond 300 m);
  - `free` picks the tempo from range and target size.

The new fields arrive with **scenario `schemaVersion` 8** (owner decision; see §7). Defaults for the built-in doctrine presets (owner decision):

| Preset | `fireTempo` | `tempoLatitude` |
| --- | --- | --- |
| 1914 Fire Base | `aimed` | `limited` |
| 1914 Close Order (volleys) | `aimed` | `strict` |
| Loose Skirmish | `aimed` | `free` |
| 1914 Skirmish Line, 1914 March Column | default (`aimed`) | default (`limited`) |

### 4. Heavy machine guns: easy inside the arc, slow to re-lay

Inside the traverse arc, the gun aims easily (owner decision):
- A new target costs a short lay, `mg_lay_new` of about 0.5 s (doubled for an untrained crew), plus the existing burst timing.
- Walking bursts onto the same target or zone costs nothing extra.

Outside the arc, the existing pivot (`pivot_seconds`: 4.0 s MG 08, 3.5 s St-Étienne) is followed by a full lay of about 1.0 s. The gun no longer engages a target revealed on the previous tick at full accuracy. §5's stress scaling applies to the lay.

### 4a. Ranged-in sectors (owner decision)

Given time in position, a crew ranges its gun on the ground it covers. The scenario states whether that has happened:

- **Data:** `EmplacedWeaponPlacement` gains `rangedIn` (boolean, schema v8). When true, the traverse arc around the placement's initial facing is **ranged in** at the start of the battle. Map Maker defaults it to true for guns placed `Emplaced`. Migrating a v7 document sets it to true for `Emplaced` placements and false otherwise.
- **Inside a ranged-in sector:** bursts are centred on the target. Only the §4 lay and normal dispersion apply.
- **Outside one:** the first bursts carry a **ranging error**. This covers a gun turned beyond its arc, one just moved or re-emplaced, or one placed with `rangedIn` false.
  - The beaten zone's centre is offset along the line of fire by an error drawn from the battle RNG in execution (provisional σ = 10% of range).
  - Each burst whose strike the gunner can see halves the error.
  - Once the error is below the gun's normal beaten-zone depth, the current arc is recorded as ranged in for the rest of the battle.
- **Given time:** a gun that stays emplaced and idle in one facing ranges in its current arc after `ranging_time_s` (provisional 120 s). This is the scenario presumption, applied during the battle.
- **Storage:** each mount keeps a small fixed list of ranged-in facings (provisionally 4) with no per-tick allocation. Moving the gun clears the list.

The same seam is meant for indirect fire later (registered targets for artillery). Artillery is not part of this ADR.

### 5. Condition slows cycling and aiming

- **Wounds:** cycle and reload scale by the ADR 0023 fitness hook (the same curve as `wounds::dispersion_multiplier`). Line-up scales by the same.
- **Fatigue:** above 50 exertion, cycle and reload slow up to 1.3× at 100, matching `exertion_move_penalty`'s shape.
- **Suppression:** cycle and reload slow by `1 + k · suppression / 100 · (1 − drill)`. A well-drilled soldier (`drill` near 1) works the bolt by reflex and is barely slowed; a poorly drilled one, such as a later partisan, is. Suppression also lengthens line-up and raises the aim floor for everyone, through the existing `suppression` modifier slot.
- `pinned_cooldown_multiplier` is **removed**. Its effect is now covered by the pinned soldier's suppression and posture.

### 6. Volleys are timed by the leader, not by his men (supersedes the ADR 0018 §4 volley cadence)

The leader does not check that each man is ready (owner decision). He paces the volleys from his training and from what he sees at the target.

**Drill interval (owner decision):** the time from one fire command to the next is just enough for a soldier to open the action, load a round, and fire, plus one second:

`volley_interval = cycle + aim + 1.0 s`

- **`cycle`:** ~~the rifle's catalog cycle (`WeaponSpec::cooldown`) … the slowest is used~~ **Amended 7 December 2026 (owner decision, Sprint G Phase 42):** one drill cadence for all 1914 line infantry, `VOLLEY_DRILL_CYCLE_SECONDS` = 2.7 s, whatever rifles the squad carries. See [Amendment: common drill cadence](#amendment-common-drill-cadence-7-december-2026).
- **`aim`:** the aim time the squad's `fireTempo` gives at the current range and target (§3).
- **1.0 s:** the margin (`VOLLEY_MARGIN_SECONDS`).

The interval does not include reloading. A man who must reload an empty magazine misses commands until he is loaded again.

Within that interval the leader:

1. **Observes** the effect on the target. If the target is gone or out of sight, he picks a new one.
2. **Commands:** about 2.0 s for a new target and range, 0.8 s to repeat on the same target. Scaled by the leader's stress and by voice range under noise (ADR 0021). A new-target command that does not fit the interval lengthens that one interval to `command + aim`.
3. **Gives the fire order:** the men aim together at the squad's `fireTempo` and fire on the order, with the existing 0.40 s ripple.

A man who is **not ready** at the fire command (still cycling, reloading, or changing posture) acts on his **fire discipline**:

- **Correct:** he holds and fires with the next command.
- **Incorrect:** he fires as soon as he is ready, on his own, breaking the cadence. That shot is not part of the volley. He may again be out of step for the next command.

Which he does is drawn per man and per command from the battle RNG in execution. Provisionally, P(break) = `(1 − drill) × (1 + suppression / 100)`, capped at 1. Line infantry (`drill` 0.85) mostly hold.

The existing ready-fraction wait and readiness hold (`VOLLEY_READY_FRACTION`, `VOLLEY_MAX_HOLD_SECONDS`) and the sustained-cycle gate are removed. Rifle mechanics now decide how many men are ready for each command, not when the command comes. Members outside voice range keep their existing ADR 0018 behaviour: they fire at will, or in degraded self-defence under `Initiative::Low`. The rest of ADR 0018 is unchanged.

### 7. Scenario schema v8 (owner decision)

`schemaVersion` goes from 7 to 8 for:
- the two doctrine fields (§3);
- `rangedIn` on emplaced weapons (§4a).

Version 8 adds fields only. The in-memory migration in `scenario-library.ts` fills the defaults: `aimed` and `limited`, and `rangedIn` true for `Emplaced` placements.

*Note, 11 December 2026: the migration is gone. Before beta, version 8 is the floor and older documents are listed as unsupported instead of upgraded (owner decision, remediation PR 4b; see [MAP_MAKER.md](../../MAP_MAKER.md)).*

### 8. Calibration targets (owner decisions)

`rifle-study`, identical line infantry, only the rifle swapped:

*Note, 11 December 2026: the `rifle-study` and `mg-study` harnesses were deleted from `sim-bench` (owner decision, remediation follow-up). Checking these targets again means restoring them from `main` at `89fbff4` (`crates/sim-bench/src/rifle_study.rs`, `rifle_study_scenario.rs`, `mg_study.rs`).*

| Range | G98 win rate, at will and volley |
| --- | --- |
| 100 m open | 55–60% |
| 200 m and beyond (open and low-wall cover) | 50–55% |

The owner set these bands on 6 December 2026, replacing the first proposal of about 60% and about 55%.

Doctrine and posture differences must still dominate rifle differences. In *Bois-le-Comte*, the existing "no fire base" and "no fire spreading" variant swings should stay at least this large.

## Consequences

- Fire becomes slower and more accurate at range and stays fast close in. Engagements at 200–400 m lengthen, and casualties per minute fall. Time limits on built-in scenarios may need review.
- Reaction and lay time protects the first seconds of an exposure. Bases of fire, such as the *La Ferté* St-Étienne, can survive long enough to matter. Scenario fixes for *La Ferté* (concealment and cover for the French gun, out of the MG 08s' initial view, prone crew, lane bent behind the crest) are separate data changes in the same phase.
- Outcome fingerprints change for every standard doctrine scenario and every 1914 report. They are refreshed only with approval. `report1914` and `mg-study` are re-run and recorded.
- Wire:
  - Two doctrine fields, two `WeaponDefinition` fields, the `UnitDefinition` aim and drill fields, and `rangedIn` reach TypeScript through `gen:types`.
  - `DoctrineEditor` gains two controls whose bounds come from the catalog, and `doctrine-overrides.ts` gains two rows.
  - Map Maker's emplaced-weapon panel gains a "Ranged in" checkbox.
  - The schema goes to v8, with a v7 → v8 migration and tests.
- Volleys become less tidy: men who miss a command fall out of step, and poorly drilled squads lose their cadence under fire. Close-order volleys gain a reason to keep good drill.
- Performance: per-shot arithmetic only, with no new terrain rays. `AimState` adds about 16 bytes per unit. The benchmark budgets must still pass.
- Determinism: phase times are deterministic functions of state. Any jitter, if added, is drawn from the battle RNG in execution only.

## Tests

- **Native:**
  - A target revealed on tick *t* is not hit before *t* plus line-up, for riflemen and MGs.
  - An MG inside its arc engages a new target within `mg_lay_new`; outside its arc it takes pivot plus lay.
  - `rapid` fires more and hits less than `deliberate` at 300 m; at 50 m the difference is small.
  - Each `tempoLatitude` setting departs from `fireTempo` only as specified.
  - Volley fire orders come `cycle + aim + 1.0 s` apart on a repeated target, using the slowest rifle in voice range, whether or not every man is ready. A new target lengthens only that interval when the command does not fit.
  - A man reloading an empty magazine misses commands until he is loaded.
  - A man unready at the command holds for the next one at `drill` 1.0. At `drill` 0.0, some unready men fire out of turn, and they do so more under suppression.
  - An emplaced, ranged-in gun's first burst on a target inside its arc is centred on it. After a pivot outside the arc, or with `rangedIn` false, the first burst is offset and later bursts close in.
  - An idle emplaced gun ranges in its current arc after `ranging_time_s`.
  - Wounds and fatigue slow cycling. Suppression slows cycling for `drill` 0.3 and barely for `drill` 0.9.
  - Same seed gives identical outcomes.
- **Rifle study:** within §8 targets over 100 seeds per range.
- **Browser:** the two doctrine fields and `rangedIn` round-trip through Map Maker JSON and IndexedDB and reach the Worker. A v7 document migrates to v8 with the stated defaults.

## Resolved questions (owner, 2026-12-06)

1. **First-burst ranging:** yes, through ranged-in sectors (§4a), so that artillery can reuse it later.
2. **Schema:** bump to v8 (§7).
3. **Preset defaults:** as proposed (§3 table).
4. **ADR 0009:** rewritten as [0009-ballistic-dispersion-and-traced-shots.md](0009-ballistic-dispersion-and-traced-shots.md).
5. **Volley readiness:** the leader fires on his own timing; unready men hold or break according to discipline (§6).
6. **Discipline value:** `drill` covers both bolt reflexes under suppression (§5) and volley fire discipline (§6) for now. A separate `fire_discipline` value may come later, alongside per-soldier rifle proficiency, if the two need to differ (for example, steady but slow reservists).
7. **Volley interval:** open the action, load a round, fire, plus one second (§6).

## Provisional numbers

Set during §8 calibration and recorded in `IMPROVEMENT_PLAN.md`:
- ranging error σ of 10% of range;
- `ranging_time_s` of 120 s;
- the break-probability formula;
- the aim values: line-up 1.0 s on a new target at 100 m plus 1.0 s per further 100 m (never below 0.5 s), 0.2 s on a follow-up; snap 60 MOA, training floor 10 MOA, τ 1.5 s; Lebel `line_up_factor` 0.85 and both rifles' `sight_floor_moa` 10 MOA;
- the volley drill cadence of 2.7 s.

## Amendment: common drill cadence (7 December 2026)

**Context.** Calibration (Sprint G Phase 42, `rifle-study`, 100–400 seeds per range) found the §6 rule could not meet the §8 bands in volley. Both squads fire their first volley together, and at 100 m the second volley, which hits 50–75% after the long aim between orders, decides the fight. With `cycle` the slowest rifle's catalog cycle, the G98 squad's second volley always came first (11.9 s against 12.7 s at 100 m), so the G98 won 81% at 100 m and 64–79% at 200–275 m in the open. Line-up, floor, and τ cannot move the order times. Even a 0.3 s gap gave the G98 73–80%.

**Decision (owner).** The leader paces volleys from one drill cadence common to 1914 line infantry, not from his men's rifles: `volley_interval = 2.7 s + aim + 1.0 s`. Each rifle keeps its own catalog cycle for readiness, reloading, and fire at will. A man whose bolt is slower than the cadence still makes the order, because the aim and the margin come after it; one who is not ready holds or breaks step as in §6.

**Consequences.** Within the interval, a man with the slower bolt has less time left to aim (§1 phases run in order), so the G98 keeps a small accuracy edge in volleys at range. The tighter G98 sight floor of §2 was dropped in the same calibration: it alone gave the G98 84–98% at 200 m and beyond. Measured at 400 seeds per range with the values above, the G98 wins, at will, 57.3 / 53.0 / 49.0 / 52.5 / 58.8% (100 m open, 200 m open, 275 m open, 200 m wall, 275 m wall), and in volley 53.8 / 50.3 / 56.5 / 58.0 / 52.0%. Every value is within 3.75 points of its band (standard error about 2.5 points).

## Amendment: fire spreading counts men who are aiming (7 December 2026)

**Context.** `maxShootersPerTarget` counted friends in voice range who had *fired* at a target within `fire_target_memory_seconds`. Under §1 a man commits to his target when he starts lining up, seconds before he fires, and keeps it until he fires. At first contact nobody had fired yet, so every man lined up on the nearest enemy and stayed there: the doctrine had stopped spreading fire. In the Phase 42 `report1914 --seeds 10`, *Bois-le-Comte* "no fire spreading" gave the same result as authored (France 9 of 10 each).

**Decision.** This is a fix that restores the doctrine's meaning, not a new rule:

- A friend counts against a target's limit while he is lining up or aiming at it, as well as for `fire_target_memory_seconds` after he fires at it.
- Men who see the enemy on the same tick all choose before any of them is counted. So while still lining up, a man gives way when friends ahead of him (lower ID) already fill the limit on his target. Lower IDs keep their target, so the choice settles in one tick and never oscillates.
- Soldiers without an aiming skill (the legacy fire model) never line up, so nothing changes for them.

**Tests.** `aim/spread_tests.rs`: four riflemen and two enemies. With no limit, all four line up on the nearest enemy. With a limit of 2, they split 2 and 2 before anyone fires; this fails without the fix (4 and 0).

**Consequence (owner decision, 7 December 2026).** With the fix, *Bois-le-Comte* "no fire spreading" no longer changes who wins (France 28 of 30 either way), but it costs France: battles run 128 → 190 s and French casualties rise 19.1 → 23.4. Under §1 a man whose target falls before he fires simply lines up on another, so concentrated aimed fire wastes few rounds, and spreading now shows as a faster, cheaper win rather than a different winner. The owner accepted this cost-based swing for the "doctrine still dominates" check (§8). "No fire base" still swings the outcome harder than in Phase 33 (France 28 → 0 of 30).

## Amendment: generic infantry aims too (11 December 2026)

**Context.** Code review 2026-12-09 (finding 2) found that production `infantry`, the soldier Skirmish places by default, still had no aiming skill. Skirmish riflemen therefore fired on their weapon cycle at a fixed 20 MOA, while 1914 riflemen used §1–2, so the game shipped two infantry firing models.

**Decision (owner, remediation PR 4a).** `infantry` takes `LINE_INFANTRY_AIM`, the same skill as 1914 line infantry. The generic rifle keeps `line_up_factor` 1.0 and no sight floor of its own, so the 10 MOA training floor sets its best spread. Every production rifleman now fires through one pipeline.

**Consequences.**
- All 15 standard doctrine fingerprints changed and were refreshed with approval; the before and after reports are in `IMPROVEMENT_PLAN.md` (PR 4a). Every doctrine pair still differs as before.
- Two suite fixtures were retuned so they still show their doctrine (owner decision). `medical_*`: the lines stand 58 m apart instead of 48 m, because at 48 m aimed fire often killed both medics before either could treat a wound. `route_*`: F0 engages at 20 m instead of 12 m, because aimed riflemen hold fire on a man behind the parapet, and at 12 m neither side ever fired.
- The legacy fire model (`aim: None`) remains only in test-only specs. Mechanical tests that need a shot on the first combat step use `test-instant-infantry`, the generic infantry without the skill.

## Amendment: holding the aim (17 December 2026, accepted by the owner the same day)

**Context.** A 1914 battle review found that 1914 attackers never suppress the defenders they fire on. Charges are cut down short of the enemy because the defender is never pinned. A temporary probe of the French fire base (*Bois-le-Comte*, *La Ferté*, *Château-Bois*, 4 seeds each) showed the cause. Under §1 a target change restarts the line-up, and a defender ducks behind his cover between shots (ADR 0027). Whenever his man ducked, the rifleman lined up on another, who ducked in turn, so he rarely finished an aim. In *Bois-le-Comte* the French changed target because the old one had ducked 1,723 times and fired 377 rounds, about 1.4 rounds a man a minute against the Germans' 4.9. Their time with an enemy in sight went mostly on lining up (52%) and aiming (35%).

**Decision.** A rifleman with an aiming skill keeps his aim on a man he can no longer shoot (ducked below his cover, or gone out of sight), instead of starting a new line-up on someone else behind cover. When the man shows again, his aim carries on where it was. The hold ends when any of these happens:

- his threat memory of the man is older than `AIM_HOLD_SECONDS` = 5 s (provisional: a 3.5 s bolt, a 0.4 s rise, and a second to spare). A friend's report that replaced his own sighting counts, since his aim began on a man he saw himself;
- the man falls, which he sees;
- where he last knew the man is out of range;
- he has waited `AIM_HOLD_SECONDS` with his aim complete. This ends the hold on a man who stays in view behind cover that stops the shot, such as a head over a parapet.

A holding man still takes a man in the open, one showing at least `HOLD_YIELDS_TO_EXPOSED` = 90% of his body (provisional). That man will not be gone before the new line-up is done.

While holding he keeps the fire slot (`Action::Aim(None)`). He does not dig or start another action, and a volley member still counts as having a target. The rule reads only his own aim, his threat memory, and the man's fall, never a hidden man's live position. Soldiers without an aiming skill never reach it.

**Tests.** `aim/hold_tests.rs`:

- he holds on a man who ducks out of sight and fires on him when he shows (fails without the hold);
- a friend's report does not end the hold (fails if the hold needs his own sighting);
- a man gone longer than the hold is given up;
- a man in view behind a parapet is given up after the wait (fails without the wait bound);
- a holding man takes a man in the open (fails without the yield).

**Consequences.** Before and after, from `report1914`:

- French fire roughly doubles: *Bois-le-Comte* 1.36 → 2.74 rounds a man a minute, *La Ferté* 0.46 → 1.08.
- The German defenders are still barely suppressed: pinned at most 1.5% of the time either way.
- Two standard doctrine fingerprints change, `position_cover` and `position_balanced`. In both, soldiers fight from behind a low wall. The owner approved the change and the refresh of both (ADR 0007, checkpoint 3, 17 December 2026).

## Amendment: aiming at what he saw (19 December 2026, accepted by the owner the same day)

**Context.** Far sight is sampled (ADR 0016 items A and S): every 10 ticks beyond 50 m: between samples a soldier holds his last sighting of a far enemy, frozen at the sampled position and posture so that unseen movement never leaks. Direct fire ignored that. Selection worked out the aim height and exposed share from the man's live position and posture, and dropped a held sighting when his live position was out of range. `aim::execute_fire` then aimed at his live position. So a rifleman tracked a man exactly between samples, and behind cover he had just stepped into (BAL-1 step 2, `docs/sprints/BAL-1.md`).

**Decision.** A rifleman aims at what he observed. `AimTarget::Unit` carries the aim point, the posture and whether the sighting is fresh:

- on a fresh sighting they are the man as he is, exactly as before;
- on a held sighting they are the last sample. Range, the sight line and the aim height are checked against that point (`map::shot_aim_t`), and line-up and aim timing (§1) use its distance, its cell's concealment and the sampled posture. A charge the man began after the sample does not shorten the aim.

The round is still traced against the real bodies and terrain. If the man has moved, it misses him, or strikes whoever or whatever is really there. The heavy MG's burst (§4) still follows its target and is not changed here.

**Tests.** `aim/observed_aim_tests.rs`:

- a held sighting is aimed at its sample, and the choice is identical wherever the man has gone since (fails with the live aim);
- a fresh sighting is aimed at the man as he is;
- every round at a man walking across the front at 200 m is aimed where he was within the last sample interval, and some are aimed behind him (fails with the live aim).

**Consequences.** On *La Ferté* at 3:1, seeds 1–4 (`sim-bench fire1914`), the authored attack still ends in four French wins, and the fights last longer. Enemy hits per direct rifle round fall from 26.8% to 24.3% for the French and from 35.7% to 29.9% for the Germans. Six standard doctrine fingerprints change: `fallback_high`, `fire_on_move_on`, `fire_on_move_off`, `position_balanced`, `position_concealment` and `position_cover`. The owner approved the change and the refresh (ADR 0007, checkpoint 3, 19 December 2026).

## Amendment: fire only at an identified man (19 December 2026, accepted by the owner the same day)

**Context.** Three-state spotting (ADR 0016, recognition amendment) makes a far man a cue until the observer has watched him long enough to identify him. Target selection (§1) read every sighting as a target.

**Decision.**

- **Selection.** Only identified men are in a shooter's sightings, so direct fire (`AimTarget::Unit`) goes only to an identified man. Identification comes before the phases of §1: line-up begins only once the man is identified. A cue serves area fire alone (ADR 0019, cue amendment).
- **The aim hold.** The holding amendment keeps a rifleman's aim on a man who has gone out of view for up to `AIM_HOLD_SECONDS`. Recognition uses the same window: a man the shooter identified who shows again within `AIM_HOLD_SECONDS`, within 3 m of where he was identified, is recognised at once. So a held aim resumes on a man bobbing up behind his wall. Beyond the window he must be identified again, from half his earlier progress.

**Tests.** `recognition_tests.rs` covers identification, recognition within the hold window, and the sight pass listing only identified men. `tests/recognition.rs` shows a far man reaching the viewer and contact memory only once identified. The existing tests of the aim hold (`aim/hold_tests.rs`) pass unchanged.

**Consequences.** Direct fire beyond 50 m opens about 1–4 s later, more against a prone or concealed man. Existing tests whose subject is fire rather than identification start with each side already knowing the other (`Battle::identify_all_for_test`, `SightMarks::identified_for_test`), or step through the identification time. The owner approved those edits (ADR 0007, checkpoint 4).

## Amendment: a field aim floor of 20 MOA (19 December 2026, accepted by the owner the same day)

**Context.** With observed aim, the range estimate and cover strikes in place (ADR 0016, ADR 0030 and ADR 0014 amendments), line infantry still hit too often. The new `sim-bench hitchman1951` fixture recreates the Fort Belvoir trials of 1951 (Hitchman, ORO-T-160, tables A1–A2): a prone rifleman, a standing head-and-torso target at 187.5 m showing for 3 s or 10 s behind a low wall, and nobody shooting back. Hitchman's lower-qualification soldiers hit with 21.5% of their shots and his experts with 40.3%. At the 10 MOA floor of §2 the fixture's ordinary rifleman hit with 66–70% of aimed shots and 70–74% of deliberate ones: better than Hitchman's experts.

**Decision.** `LINE_INFANTRY_AIM.floor_moa` rises from 10 to 20 MOA. Snap (60 MOA) and τ (1.5 s) are unchanged. The floor is still the larger of the man's and the sight's (§2), so 20 MOA now governs for every 1914 rifle. Owner-picked from this sweep, Lebel, seeds 1–20 (`range1914` unopposed, hits per ten rounds; `hitchman1951`, aimed with a 10 s exposure):

| Floor | Standing man, 200 m | Lying, 200 m | Behind wall, 200 m | Standing man, 300 m | Hitchman, aimed |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10 MOA | 6.40 | 4.50 | 4.35 | 5.10 | 70% |
| 15 MOA | 5.75 | 2.80 | 3.25 | 4.05 | 60% |
| **20 MOA** | **4.95** | **2.05** | **2.25** | **3.00** | **48%** |
| 25 MOA | 4.00 | 1.45 | 1.65 | 2.15 | 34% |

**Tests.** Existing tests in six files were edited, with the owner's approval (ADR 0007, checkpoint 4, 19 December 2026):

- Five only give the slower aim more time:
  - `morale/tests/duck.rs`, both tests, from 20 s to 30 s;
  - `morale/tests/posture.rs`, three tests, from 6 s to 8 s;
  - `definitions/ww1_tests.rs`, the clip-and-loading test, from 62 s to 122 s;
  - `formations/volley_tests.rs`, `switch_target`, from 40 s to 60 s.
- `aim/timing_tests.rs`, `tempo_aim_times_follow_the_adr_rules`: aimed fire now meets half the target's angular height only at 100 m. At 200 m and 600 m it takes the 4 s cap, which the test now asserts.
- `aim/timing_battle_tests.rs`, `rapid_fire_fires_more_and_hits_less_than_deliberate_at_300_m_but_not_at_50_m`, asserted that deliberate fire hits at least twice as often as rapid at 300 m. Now 8 hits in 42 rounds against 6 in 72. At the owner's choice it now asserts only that deliberate fire scores more hits; its separate check that deliberate fire hits more often per round is unchanged.

**Consequences.**

- **The fixture's ordinary rifleman.** Aimed and deliberate fire hit 48–49%, still above Hitchman's 21.5%, and rapid hits 10–11%.
  - Deliberate fire is now barely better than aimed. Aimed fire at 200 m already takes the 4 s cap, which leaves the spread above the floor, so the extra aim of deliberate fire gains little.
  - No shot is fired in a 3 s exposure. Line-up takes about 2 s and aimed fire waits for its spread. The hurried shot at a fleeting target that Hitchman measured is missing from the model. It is left open rather than tuned by the floor.
- **La Ferté** (`fire1914`, seeds 1–4). Hits per direct rifle round:

  | Variant | French | German |
  | --- | --- | --- |
  | As authored | 30.5% → 19.0% | 40.0% → 18.5% |
  | 3:1 | 24.3% → 9.8% | 32.3% → 15.4% |

  The fights last longer, and riflemen fire more rounds: German rounds in the 3:1 variant rise from 839 to 1909.
- **Twelve standard doctrine fingerprints change:** `engagement_long`, `engagement_short`, `fallback_high`, `fallback_none`, `fire_on_move_off`, `fire_on_move_on`, `medical_low_health`, `medical_never`, `position_balanced`, `position_concealment`, `position_cover` and `route_fastest`. The owner approved the change and the refresh (ADR 0007, checkpoint 3, 19 December 2026).

**Open.** The hurried, fleeting shot remains to be modelled (see the next amendment).

## Amendment: the hurried shot (19 December 2026, accepted by the owner the same day)

**Context.** With the 20 MOA floor, aimed fire in the Hitchman fixture still hit 48% of a 10 s exposure, but the comparison was not like for like. Hitchman's men fired within 3 s exposures. Ours took about 2 s to line up at 187.5 m and then aimed for the full 4 s, so they never fired inside 3 s, and the 48% was a shot after 6 s. Regular infantry do not wait for a perfect sight picture on a man who may drop out of sight. The owner chose to model that rather than widen the spread again.

**Decision.**

- **Time in view.** Recognition (ADR 0016, recognition amendment) also keeps, for each man an observer detects, the tick since which he has had him in view without a break longer than the far sample interval. It reaches the shooter with his sighting (`Sighting::in_view_since`, `AimTarget::Unit::in_view_since`), so it reflects only what he saw.
- **The hurried shot.** A man in view for less than `FLEETING_SECONDS` (3 s, provisional) when the shooter starts to line up is fleeting. `aimed` and `deliberate` aim at most `HURRIED_AIM_SECONDS` (1 s, provisional) at him, which brings the spread to about 40 MOA. `rapid` is unchanged.
- **Steadier follow-ups.** A man who stays in view gets the full aim on the next shot. A man who bobs up behind his wall is in view afresh each time, so every shot at him is hurried.

**Tests.**

- `recognition_tests.rs`: time in view runs across samples and restarts after a break.
- `aim/timing_tests.rs`: aimed and deliberate aims are cut to the hurried aim only before `FLEETING_SECONDS`, and a shorter aim is never lengthened.

**Test edits.** Existing tests were edited, with the owner's approval (ADR 0007, checkpoint 4, 19 December 2026).

- Three tests failed because hurried first shots draw from the random stream earlier, which changed later outcomes:
  - **`morale/tests/duck.rs`, `rifleman_in_the_open_never_ducks`.** His first, hurried shot killed the unarmed German before he fired three times. Both ducking tests now keep the German unhurt (`Battle::bench_keep_unhurt`). The duel helper's `GERMAN` constant in `posture.rs` is now visible to them.
  - **`mounts/tests.rs`, `mg_08_grazing_bursts_suppress_and_inflict_casualties_on_advancing_infantry`.** On seed 7 the gun's first 9 rounds downed half the section, which broke before 12 rounds. It now uses seed 8. Seeds 8 to 12 all pass.
  - **`mounts/tests.rs`, `untrained_gunner_cannot_clear_jam_while_trained_crewman_clears_and_resumes_fire`.** The cleared gun killed its lone target with its first round, so its burst stopped at 1. The target is now kept unhurt. With seeds 18 to 22 and no such change, 3 of 5 failed the same way.
- The field is added to the test constructions of `Sighting` in `aim/observed_aim_tests.rs`, `perception_tests.rs` and `ranging_tests.rs`.

**Consequences.**

- **Hitchman fixture**, seeds 1–100, known lane, aimed. The Lebel rifleman fires exactly as the 3 s exposure ends, and hits 18%. Hitchman's ordinary soldiers hit 21.5%. The Gewehr rifleman lines up more slowly and fires at 3.35 s, just too late.
- **Steady fire** at a man in view (`range1914`, seeds 1–20) barely changes, since only the first shot is hurried. Standing man at 200 m: 4.95 → 4.80 hits per ten. Lying man: 2.05 → 2.05.
- **The advance fixture is unchanged.** Both sides have been in view long before they are in range.
- **La Ferté** (`fire1914`, seeds 1–4). Men there keep dropping out of view behind cover and reappearing, so most shots are hurried. Hits per direct rifle round:

  | Variant | French | German |
  | --- | --- | --- |
  | As authored | 19.0% → 6.5% | 18.5% → 9.3% |
  | No MG 08 | 14.4% → 7.9% | 20.5% → 9.4% |
  | 3:1 | 9.8% → 6.3% | 15.4% → 11.0% |

  More rounds are fired: German rounds in the 3:1 variant rise from 1909 to 2452. The authored attack still ends in German wins. Without the MG 08 the French now win 2 of 4, not 1.
- **Four standard doctrine fingerprints change:** `fire_on_move_off`, `fire_on_move_on`, `position_balanced` and `position_cover`. The owner approved the change and the refresh (ADR 0007, checkpoint 3, 19 December 2026).

**Open.**

- A man watching a known lane lines up as slowly as on any new target. In Hitchman's trials he was already pointing at it (see the next amendment).
- The thresholds (3 s and 1 s) are provisional.

## Amendment: a rifle laid on a spot, and an aim that lapses (20 December 2026, rule left to Claude by the owner)

**Context.** After the hurried shot, Hitchman's known-lane trial still showed one gap. A man watching a lane lined up as slowly as on any new target, about 2 s at 187.5 m. The Gewehr rifleman missed the 3 s exposure, and the Lebel only just made it. The same code had a quirk. An aim on a man who dropped out of sight was never dropped, so if he showed again, even minutes later and with nothing else to aim at, the shooter fired at once with a fully settled aim. That skipped both the line-up and the hurried shot.

**Decision.**

- **Laid on a spot** (`aim/laid.rs`). When a soldier begins a line-up, his rifle is laid on that spot: a man's aim point, or a beaten zone's centre and width. It stays laid until he moves 0.5 m, changes posture, or lays it elsewhere, for at most `LAID_SECONDS` (30 s, provisional). A man who shows within `LAID_WITHIN_M` (3 m, as for recognition) of the laid spot takes the quick follow-up line-up of §1. This covers:
  - the rifleman watching a known lane;
  - a man bobbing up again at his loophole;
  - a comrade taking a fallen man's place;
  - a man identified on the patch the shooter was area-firing at.
- **An aim on a man lapses** (`AimState::on_tick`). His aim stays on its man while he lines up, aims, or holds through `AIM_HOLD_SECONDS` with the man out of sight. Once it has been left longer than a far sample interval (0.5 s), it has lapsed. A man showing again then starts a new line-up, quick if he shows where the rifle is laid, rather than an instant settled shot. An aim on ground does not lapse.
- **The hurried aim stays at 1 s.** At 1.5 s the Hitchman fixture reaches 19%, but the medical doctrine test then fails: the 2-against-2 duel uses supplies in 5 of 10 seeds against the 8 required. At 1 s it passes unchanged.

**Tests.** `aim/laid_tests.rs`:

- a man who hides before the shot and shows again at the same spot 10 s later is lined up in a quarter of the time or less. It fails without the rule: 20 ticks either way.
- a man who shows 13 m away takes the full line-up.
- both fail without the lapse: the shooter fires at once on the man's return.

The aim-hold tests (`aim/hold_tests.rs`) pass unchanged.

**The Hitchman fixture.** "Known lane" now shows the target once at the same spot 10 s before the counted exposure, as in the trials, where each man fired at repeated exposures in his lane. Seeds 1–400:

| Rifle | Fires after | Hits |
| --- | ---: | ---: |
| Lebel | 1.35 s | 14.8% |
| Gewehr | 1.40 s | 13.8% |

Hitchman's ordinary soldiers hit 21.5%. A man seeing the target for the first time (unaided) still fires no shot within 3 s.

**Consequences.**

- **Steady fire is unchanged:** the range fixture at 200 m gives 4.80 hits per ten standing, 2.10 lying.
- **The advance fixture:** see the ADR 0014 casualty-threshold amendment, changed at the same time.
- **La Ferté:** hits per direct rifle round stay at about 6–11% in the main variants.
- **Fingerprints:** twelve change, together with the ADR 0014 threshold change: `fallback_high`, `fallback_none`, `fire_on_move_off`, `fire_on_move_on`, `grenades_any_safe`, `grenades_never`, `medical_low_health`, `medical_never`, `position_balanced`, `position_cover`, `route_fastest` and `route_protected`. The owner approved the change and the refresh (ADR 0007, checkpoint 3, 20 December 2026).

## Amendment: a lapsed aim holds no place on a target (21 December 2026)

**Context.** The fire-spreading and lapsing-aim amendments above disagreed (issue #84). A shooter's own aim lapsed once he had left it for longer than a far sample interval, but fire spreading still counted him as aiming at his man. A soldier who began to aim and then moved off could fill a `maxShootersPerTarget` place he was not using, and push a friend off a valid target.

**Decision.** This is a fix that keeps the doctrine's meaning, not a new rule:

- One rule, `AimState::current`, says what a man is aiming at now. The shot plan and the count of friends on a target both use it.
- A man whose aim has lapsed goes back to his old target only if friends, whatever their IDs, have left room for him. Without a limit nothing changes for him.

**Tests.** `aim/spread_tests.rs`: a friend's aim holds his place for a far sample interval and not one tick longer, and a man back from a lapsed aim yields to a friend who has taken his place.

**Consequences.** The standard doctrine report is unchanged. Single 1914 battles, whose squads set a limit, play out differently, but the balance does not move (as authored, seeds 1–10, before → after):

| Battle | Wins | French casualties | German casualties |
| --- | --- | ---: | ---: |
| Encounter | France 8 → 9 | 34.1 → 35.2 | 53.0 → 55.9 |
| *La Ferté* | Germany 10 → 10 | 64.1 → 63.1 | 7.7 → 8.0 |
| *Bois-le-Comte* | France 10 → 10 | 20.1 → 18.2 | 27.2 → 27.4 |

## Amendment: a lapsed aim is over everywhere (21 December 2026)

**Context.** Two more places read a man's aim without asking whether it had lapsed:

- **Volleys (issue #115).** At the order to fire, a man whose aim had lapsed counted as ready. He never drew for breaking step (§6), although he had to line up again.
- **Holding (issue #116).** A man who left his aim and came back within `AIM_HOLD_SECONDS` could hold it on someone still out of sight. Holding made the aim current again, so when the man showed he could be shot at without a new line-up.

**Decision.** Both now use `AimState::current`, the one lapse rule:

- A man with a lapsed aim is not ready for the volley. He holds for the next order or breaks step, like any other unready man.
- A lapsed aim cannot be held. He lines up on someone he can shoot, or afresh on his old man once he shows.

**Tests.** `formations/volley_tests.rs` and `aim/hold_tests.rs`: an aim left for a far sample interval still counts, and one left a tick longer does not. Both fail without the rule.

**Consequences.** The volley rule changes nothing in the standard doctrine suite. The holding rule changes two of its fingerprints, `position_cover` and `position_balanced`, in which soldiers fight from behind a low wall. Over seeds 1–200 both move from 15.0% to 18.0% wins, and from 99.4 to 91.9 damage taken. The owner approved the change and the refresh of both (ADR 0007, checkpoint 3, 21 December 2026).

The 1914 balance does not move (as authored, seeds 1–10, before → after):

| Battle | Wins | French casualties | German casualties |
| --- | --- | ---: | ---: |
| Encounter | France 9 → 9 | 35.2 → 32.7 | 55.9 → 56.2 |
| *La Ferté* | Germany 10 → 10 | 63.1 → 62.6 | 8.0 → 5.9 |
| *Bois-le-Comte* | France 10 → 10 | 18.2 → 19.5 | 27.4 → 27.2 |

## Amendment: a man who shows again is lined up again (23 December 2026)

**Context.** The holding amendment let an aim carry on where it was when a man came back into view. An aim completed while he was down was fired in the instant his head came up, at full accuracy. That took away most of what ducking (ADR 0027) had given men behind cover, and only they duck. *Bois-le-Comte* (61 French against 28 Germans, 12 battles) went from 11 German victories to 4 with that amendment.

**Decision.** Holding still keeps the rifle on the man and off others. When he shows again, the shooter lines up on him again: quickly, if he shows where the rifle is laid, and with the hurried shot of a man only just in view. "Shows again" means a break in view longer than the far sample interval, as elsewhere in this ADR.

**Tests.** `aim/hold_tests.rs`, `a_man_who_shows_again_is_lined_up_again_before_the_shot` (fails without the rule). The other holding tests pass unchanged.

## Amendment: a volley order outlasts a target that ducks (26 December 2026)

**Context.** Each time his men's target changed, the leader worked out a new order with a full 2.0 s command and the aim after it. When nobody showed, he dropped the order altogether. Enemies who bob up behind cover do both all the time, so the order never came due: a squad on *Volley fire* against men behind a wall at 150 m fired 5 rounds where the same squad at will fired 284.

**Decision** (`formations/volley.rs`).

- A new target lengthens the interval once between two orders. After that the leader gives the order he has.
- While nobody shows, he keeps the order for as long as a rifleman holds his aim (`AIM_HOLD_SECONDS`), and gives it when one shows again. No order is given with nothing to fire at.

**Consequences.** At the wall the squad now fires 178 rounds. On open ground nothing changes (130 rounds before and after).

**Tests.** `formations/volley_tests.rs`: `a_squad_still_volleys_at_men_who_keep_ducking_and_showing_elsewhere` (fails without the rule) and `an_order_worked_out_for_men_long_gone_is_dropped`.

## Amendment: extra men share themselves out (26 December 2026, decided by the owner)

With every enemy in reach already at `maxShootersPerTarget`, all further men took the nearest. Each now joins the enemy with the fewest friends on him, the nearer one first. While lining up he changes over only for fewer friends than are ahead of him where he is, so two men do not keep swapping.

**Test.** `aim/spread_tests.rs`, `with_every_target_at_the_limit_the_extra_men_share_themselves_out`.
