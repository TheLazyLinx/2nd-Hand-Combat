# ADR 0014: Suppression, Morale, Fatigue, and Stance

- **Status:** Accepted (approved 2026-11-29)
- **Amended:** 2026-11-29, friendly casualty shock gains a notice radius and a loss threshold (see "Amendment: thresholded casualty shock" below), and breaking gains a short hesitation (see "Amendment: staggered breaking" under §6); both approved by the project owner
- **Target phase:** Sprint D Phase 14
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0013](0013-time-compression-for-multi-day-sequences.md), [ADR 0015](0015-melee-and-the-bayonet-charge.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md)

## Context

Today a soldier fights until its HP reaches the doctrine `fallback_hp` or zero. Nothing models being shot at without being hit, losing nerve, tiring, or going to ground. `ShooterModifiers` in `dispersion.rs` already reserves `stance`, `fatigue`, `suppression`, and `morale` slots (all fixed at `1.0`). Sprint D needs these effects to decide the 1914 scenario, and the next sprint's Officer mode needs morale to be able to **refuse an intention**, not only degrade aim.

Constraints carried forward:

- **Legacy behaviour is frozen.** All 15 × 10 baseline fingerprints in `crates/sim-bench/fingerprints.json` and the reference oracles must stay bit-identical.
- **No unseen-enemy leaks** (ADR 0011). Morale may read only the unit's own `PerceptionMemory` (`Seen` / `Reported`), physical events that reach the unit, and friendly state.
- **Determinism:** fixed 20 Hz step, battle RNG only, ID-ordered resolution, and simultaneous damage in `combat.rs`.
- **Decisions stay separate from execution.**

## Decision

### 1. Opt-in per unit spec

- `UnitSpec.morale: Option<&'static MoraleSpec>`. The legacy `INFANTRY_SPEC` gets `None` (D1). A unit without a `MoraleSpec` has no `MoraleState`, never changes stance, never records suppression, and every live `ShooterModifiers` slot stays exactly `1.0`. Multiplying by `1.0` is exact in IEEE-754, so the legacy dispersion product is bit-identical.
- `UnitSpec.prone: Option<&'static ProneSpec>` holds the prone body geometry. A unit can only be `Prone` if it has both `morale` and `prone` specs.
- Phase 14 tests use new `#[cfg(test)]` specs (`TEST_MORALE_SPEC` plus a test unit that references it) following the `TEST_SCOUT_SPEC` pattern. The 1914 values arrive in Phase 16 (ADR 0016).

### 2. State

A new `MoraleState` component on `Unit` (only when the spec has `morale`):

| Field | Range | Meaning |
| --- | --- | --- |
| `morale` | `0–100` | Willingness to keep fighting. Starts at `MoraleSpec.base_morale`. |
| `suppression` | `0–100` | Short-term pressure from rounds and blasts passing close. Decays quickly. |
| `exertion` | `0–100` | Acute physical fatigue (the "acute" half of the ADR 0013 exertion meter; chronic fatigue stays deferred). |
| `stance` | `Standing` / `Prone` | Physical posture (D7). |
| `state` | `Steady` / `Wary` / `Shaken` / `Pinned` / `Broken` / `Surrendered` | Derived from latches below, highest precedence wins: `Surrendered > Broken > Pinned > Shaken > Wary > Steady`. |
| `fled` | bool | Set when a Broken unit leaves the map at its retreat edge. Kept separate from `state` because fleeing is a presence change, not a morale level. |

`state` is derived from three latches so that hysteresis is explicit: a **morale band** (`Steady` / `Wary` / `Shaken` / `Broken`; `Wary` since the amendment of 24 December 2026), a **pinned latch** driven by suppression, and a **surrendered** flag, which only his own side can clear (amendment of 30 December 2026).

### 3. Step pipeline placement

```
sustainment → perception & sharing → morale (new, morale.rs) → decisions → morale gate → movement → combat (records morale events) → results
```

- `combat.rs` does not change morale directly. While resolving the tick it appends **morale events** (near miss, nearby impact or blast, wound, friendly casualty, break or surrender of a friend) to a per-battle buffer in deterministic order (shooter unit-ID order, the same order shots are already resolved in). This keeps the simultaneous pre-fire reveal and damage invariant intact.
- The morale stage at the start of the next tick consumes the buffer, sums contributions per unit in unit-index order, applies decay, recovery, and continuous inputs, and updates the latches. The 50 ms latency is deliberate: it keeps morale changes out of the same-tick simultaneous resolution.
- The morale stage draws **no RNG** in Phase 14. The shock check (ADR 0015) is the only morale roll, and it uses a defined draw order.

### 4. Inputs (all physical, perceived, or friendly)

| Input | Computation | Leak argument |
| --- | --- | --- |
| **Near miss** | `trace_shot` widens its `spatial.query_segment` pad from `0.5 m` to `max(0.5, battle_max_suppression_radius)`, where the battle maximum is precomputed in `Battle::new` and is `0.0` when no unit has morale (pad stays `0.5`, legacy path unchanged). During the existing body query it records candidates (unit index, closest-approach parameter, distance). After the **final** `best_t` is known (including vegetation stops), only candidates whose closest approach lies strictly before the impact parameter count. Distance is the 3D gap between the traced segment and the candidate's vertical body axis, minus `body_radius`. Contribution: `near_miss_suppression × (1 − d / suppression_radius)`. The shooter and the unit actually hit are excluded (a hit is a wound, not also a near miss). Any faction is suppressed, including by friendly rounds (at half strength, amendment of 24 December 2026 below). | Uses only the round's physical path. The suppressed unit gains **no** threat memory and no shooter position; firing reveal (`REVEAL_TICKS`) is the existing, separate perception rule. Widening the pad selects more spatial cells but cannot change the hit result: the cylinder test and the lower-ID tie-break are order-independent. |
| **Nearby impact** | An impact (ground, obstacle, vegetation, or max range inside the map) within `suppression_radius` counts only if the line from the unit's eye to a point `0.05 m` back along the round's path is clear (`clear_t`). An impact on an obstacle counts without that sight (amendment of 19 December 2026 below). Contribution: `impact_suppression × (1 − d / r)`. | Physical event; impact positions are already public impact events. |
| **Blast** | Blasts within `blast_suppression_radius_factor × blast_radius` add suppression when fragments can reach the man, falling off with distance. A shell that bursts on a wall adds half behind it ([ADR 0034](0034-light-field-artillery.md), 25 December 2026). | Physical event; existing fragment line-of-sight rule. |
| **Own wound** | `morale −= wound_morale_per_hp × damage`. | Own state. |
| **Friendly casualty** | When an ally is killed, breaks, or surrenders, each morale-enabled unit of the same faction within its `voice_range` of the casualty's position, **or** within spotting range with clear sight of it (`visible_t`), loses `casualty_shock` (killed) or `break_shock` (broke or surrendered). If the casualty was its group's **acting leader**, the shock is doubled for those observers and every living direct member of that group also loses `leader_loss_shock`. | Friendly state only. Candidates come from a spatial radius query; casualties are rare, so the extra line-of-sight checks are bounded. |
| **Flanked** | From non-expired `Seen` or `Reported` threats within `flank_radius`: with one ahead of him and another beside or behind him, more than `flank_arc_degrees` (90°) apart, lose `flanked_loss_per_second`, less in a building (amendment of 30 December 2026 below). | `PerceptionMemory` only. |
| **Outnumbered** | Known threats within `flank_radius` versus present, unbroken friendly units within the same radius (plus self): lose `outnumbered_loss_per_second × min(threats / friends − 1, 2)` when the ratio exceeds 1. | Known threats only; friendly positions are allowed. |
| **Leadership** | The unit's group's acting leader is present, not Broken or Surrendered, and within `voice_range`. | Friendly state. |
| **Cohesion** | Count of present, unbroken friendly units within `cohesion_radius`. | Friendly state. |
| **Cover** | The unit's existing protection readout against its primary known threat (the value already shown in the inspector). | Uses the remembered threat position, never live enemy state. |
| **Exertion** | Builds while moving at `exertion_walk_per_second / load_factor`, but walking never pushes it above `exertion_walk_ceiling`, so a normal-pace advance is sustainable. Charging and melee build it faster and without that ceiling (ADR 0015). It recovers at rest. | Own state. |
| **Sustenance** | `sustainment::shortage` on nutrition or hydration halves morale and exertion recovery. | Own state. |

#### Amendment: thresholded casualty shock (29 November 2026)

At 1914 scale the original rule made every soldier on open ground see every casualty within 300 m, and one volley broke 45 of 48 French soldiers in a single tick. The project owner asked for less shock overall and a threshold: a few men falling in a full unit should not break it, but a tenth and then another tenth within seconds should.

- **Notice radius:** sight notice also requires the casualty to be within `casualty_notice_radius` (1914: 50 m). Voice range still always notices.
- **Recent losses:** each soldier keeps `recent_losses`, the weight of friendly losses it has noticed, halving every `casualty_half_life_seconds` (1914: 5 s). A death weighs 1, a fallen acting leader 2, and a comrade breaking 0.5.
- **Threshold:** local strength is the soldier's combat-effective friends within notice reach plus its recent losses. While recent losses stay within `casualty_threshold` (1914: 0.10) of local strength, each noticed death costs the light `casualty_shock` (1914: 3). Every death past the threshold costs `casualty_surge_shock` (1914: 50). `break_shock` (1914: 3) and `leader_loss_shock` (1914: 10) apply as before.
- **Effect at 1914 values:** a leaderless, cohesive line loses about 4 morale for the first tenth and breaks on a second tenth within seconds. A line with its leader in voice range is Shaken by the second tenth and breaks on a third.
- **Test spec:** `casualty_surge_shock` equals `casualty_shock` (12) and the notice radius is unbounded, so the Phase 14 rule and tests are unchanged.

The project owner expects morale to be overhauled once more factors are modelled; these values are a stopgap, not a final model.

#### Amendment: his own side's rounds frighten a man half as much (24 December 2026)

Rounds from his own side made up 23% to 38% of all suppression in the four 1914 battles, mostly from men firing within 10 m of him. The project owner decided that they should still suppress, but about half as much. A soldier now feels `FRIENDLY_FELT_SHARE` (0.5, provisional) of a near miss or nearby impact from a round his own side fired. Blasts are unchanged. Over seeds 1-12, men spent less time pinned in most cases and no battle's wins shifted by more than one.

### 5. Morale update (per tick, `dt = STEP`)

- `suppression += Σ contributions; suppression −= decay × dt`, where decay is `suppression_decay_per_second`, multiplied by `suppression_decay_cover_multiplier` when in cover or prone. Clamped to `0–100`.
- Morale losses are summed, then scaled by `discipline × resist`, where `resist = leader_factor × cohesion_factor × cover_factor`:
  - `leader_factor = leader_loss_multiplier` (0.6) when leadership is present, else `1.0`.
  - `cohesion_factor = 1 − min(cohesion_cap, cohesion_per_ally × allies)`.
  - `cover_factor = cover_loss_multiplier` when in cover, else `1.0`.
  - Losses include the continuous suppression term `suppression_loss_per_second × suppression / 100 × dt`, plus wounds, casualties, flanking, and outnumbering.
- Recovery: when `suppression < recovery_suppression_max` and the unit has had no `Seen` threat for `recovery_quiet_seconds`, `morale += morale_recovery_per_second × dt`, doubled with leadership and halved with a sustenance shortage, up to `base_morale`. A **Broken** unit recovers morale only with leadership present.

### 6. States, hysteresis, and effects

| Transition | Enter | Leave |
| --- | --- | --- |
| Steady ↔ Shaken | `morale < shaken_below` (60) | `morale ≥ shaken_recover` (70) |
| Pinned latch | `suppression ≥ pinned_above` (60) | `suppression ≤ pinned_release` (30) |
| Broken | `morale < broken_below` (20) | **Rally** to Shaken: `morale ≥ rally_morale` (40) **and** `suppression ≤ rally_suppression_max` (20) **and** leadership present (any unbroken leader of his side, amendment of 24 December 2026) |
| Surrendered | Broken **and** a `Seen` hostile within `surrender_range` **and** no escape (in melee contact, no route to the retreat edge, or the bearing to the retreat goal lies within `surrender_escape_arc_degrees` of a `Seen` hostile inside `surrender_range`); **or** Broken, pinned by fire (`suppression >= pinned_above`) and a `Seen` hostile within `pinned_surrender_range` (amendment of 23 December 2026). The way out is the route he would run, and friends beside him keep him from surrendering (amendment of 30 December 2026) | Freed by a friend, to Shaken (amendment of 30 December 2026) |
| Fled | Broken and within `flee_edge_distance` of its retreat edge | Permanent |

| State | Decision effect (morale gate) | Execution effect |
| --- | --- | --- |
| Steady | none | none |
| Shaken | never starts a charge (ADR 0015) | `morale` shooter multiplier; advance and investigate movement × `shaken_advance_multiplier` |
| Pinned | goes prone; replaces advance, investigate, and patrol with hold, except one short repositioning to cover within `pinned_move_radius` chosen by the existing reposition scoring | `morale` shooter multiplier; weapon cooldown × `pinned_cooldown_multiplier`; prone crawl speed |
| Broken | replaces any intention with **Routing**: goal is the nearest reachable point on the faction's retreat edge, `Protected` route against remembered threats, speed × `rout_speed_multiplier` | does not fire or throw; stands up |
| Surrendered | no intentions | no movement or actions; excluded from perception, threat lists, targeting, cohesion, and acting-leader resolution. The body stays physical, so stray rounds and blasts can still strike it (not special-cased; deliberately killing prisoners is not modelled) |
| Fled | none | removed from the spatial grid, perception, physics, and acting-leader resolution |

**Retreat edge:** for each faction, the map edge nearest its mean starting position among those that lead away from the enemy (amendment of 30 December 2026), computed once in `Battle::new`. Ties break in a fixed order (north, south, west, east). No schema change is needed.

**Acting leader:** for command purposes (sharing and leadership), `acting_leader` treats Surrendered and Fled units as absent, like dead units. A Broken acting leader stays the acting leader but gives no leadership bonus. For legacy units nobody can be Surrendered or Fled, so resolution is unchanged.

#### Amendment: 1914 morale tuning M1–M3 (29 November 2026)

On *Bois-le-Comte* (Phase 17) one side broke within about 20 s, long before the French could close. With the project owner's approval, the 1914 spec changes as follows; the Phase 14 test spec is unchanged:

- **M1. Own section only** (`casualty_notice_group_only`): beyond voice range, a soldier notices casualties by sight only within its own group. Local strength for the threshold counts the same soldiers.
- **M2. Softer surge:** `casualty_threshold` rises from 0.10 to 0.15 and `casualty_surge_shock` falls from 50 to 25. A leaderless line is shaken, not broken, by a tenth and then another tenth within seconds; a tenth then a quarter breaks it.
- **M3. To ground sooner:** `pinned_above` falls from 60 to 40 and `pinned_release` from 30 to 20. Going prone under fire, rather than running, is the typical 1914 reaction.

After M1–M3, three seeds last 29–58 s with 7–26 casualties per side, and either side can win.

**M4. Cover steadies (29 November 2026):** `cover_loss_multiplier` falls from 0.75 to 0.5 in the 1914 spec. A soldier at least half hidden from his main threat loses morale at half the rate. The project owner judged that a French attack across open ground against rifles in a walled village should usually fail. On *Bois-le-Comte* the French then win 2 of 10 seeds instead of 5.

#### Amendment: staggered breaking (29 November 2026)

A soldier whose morale falls below `broken_below` hesitates before breaking: it stays Shaken for `0..=break_delay_seconds` (1914: 1 s), spread across that window by a deterministic hash of its unit ID (no RNG). If its morale climbs back to `broken_below` during the hesitation, it does not break. A charge shock failure (ADR 0015 §9) still breaks at once. The break casualty event, and so `break_shock` for nearby friends, fires when the soldier actually breaks, so panic spreads over about a second instead of a single tick. The test spec uses `0.0`, keeping the Phase 14 timing.

### 7. Live shooter modifiers

| Slot | Value (provisional) |
| --- | --- |
| `suppression` | `1 + suppression_aim_factor × suppression / 100` (1.0 → 2.0) |
| `morale` | Steady `1.0`, Shaken `shaken_aim_multiplier` (1.25), Pinned `pinned_aim_multiplier` (1.5) |
| `fatigue` | `1 + exertion_aim_factor × exertion / 100` (1.0 → 1.6) |
| `stance` | Standing `1.0`, Prone `ProneSpec.shooter_multiplier` (0.7: **better** than standing) |

Exertion also scales movement by `1 − exertion_move_penalty × max(0, exertion − 50) / 50`.

### 8. Stance (D7)

- `ProneSpec { eye_height, muzzle_height, body_height, target_heights, crawl_speed_multiplier, shooter_multiplier, down_seconds, up_seconds }`. Going prone or standing up is a timed transition that uses the action cooldown, so it obeys the one-action-per-tick rule. Movement is allowed only at crawl speed while prone.
- Sight, spotting, shot exposure, aim height, and the body cylinder use the unit's **current body geometry**. For `Standing` this is exactly the `UnitSpec` values, so legacy queries are unchanged. Threat memories keep the geometry that was observed. Phase 14 picks the least invasive way to pass posture into the existing `&UnitSpec`-parameterized queries in `map.rs` and `ballistics.rs` (for example a static prone companion spec), after inspecting the call sites and checking that the oracles still match.
- A Pinned unit goes prone. A unit stands when it is no longer Pinned and its decision requires moving at full speed, or when it becomes Broken.

### 9. Mission doctrine (schema v5, D5)

`Doctrine.mission: Patrol | Hold`, default `Patrol` (exactly today's behaviour). `Hold` keeps the unit within `TacticsSpec.reposition_radius` of its placement (ADR 0016), picks cover there with the existing `position_preference`, investigates nothing beyond that radius, and goes prone when Pinned. Adding `mission` to portable scenarios is part of the **single schema v5 bump**, which needs explicit approval before it lands.

### 10. The morale gate (room for Officer mode)

`decisions::decide_with` keeps producing the doctrine proposal. A new pure function `morale::gate(proposal, &MoraleState, ctx) -> Decision` then applies the state effects above. A future command channel will insert orders as proposals **before** the gate, so "will this soldier comply?" is answered in one place. No command channel is built in this sprint.

### 11. Wire contract and snapshots

- New `Behavior` variants: `pinned`, `routing`, `surrendered`, `fled` (camelCase, `ts-rs`, `ts_export_tests`, `npm run gen:types`). Compact codes `7..=10` fit in the existing `u8`.
- New wire types `MoraleStateKind` and `Stance`, plus an optional `UnitSnapshot.morale: Option<MoraleSnapshot { state, morale, suppression, exertion, stance }>` (`None` for legacy units).
- **Compact stride stays 72 bytes.** The reserved byte 71 carries `morale_state` (bits 0–2, `0` = none) and `prone` (bit 3). Numeric morale, suppression, and exertion travel on the JSON path and the inspected-unit update path, like contacts (ADR 0011). The TypeScript decoder and its tests are updated in the same change.
- `ResultReason::Rout` (D6). `FactionResult` gains `surrendered` and `fled` counts. `survivors` = alive, present, not surrendered; `casualties` = killed + surrendered (D8); `fled` is reported separately; `survivors + casualties + fled = total`.
- `results::evaluate` order: no faction with a living unit → `SimultaneousElimination`; no hostile pair among factions with living units (fled and surrendered soldiers still count as living here, so a side that ran or gave up loses by `Rout`, not `Elimination`; clarified during Phase 14) → `Elimination`; no hostile pair among factions with at least one **combat-effective** unit (alive, present, not Broken, not Surrendered) → `Rout`, won by the sole effective faction, or a draw if none is effective; otherwise `Timeout` or ongoing. For legacy units, effective equals surviving, so `Rout` cannot fire.
- `sim-bench`'s `fingerprint_snapshot` is **not** changed for legacy units. If morale-aware fingerprints are added for new scenarios, they hash morale fields only when `UnitSnapshot.morale` is present, so the 15 legacy entries stay byte-identical.

### 12. Provisional constants (`MoraleSpec`, all `// Provisional`)

Starting values for the 1914 specs. The test spec uses the same values except for the radii, which are scaled to the ≤ 32 m test maps (`suppression_radius 1.5`, `flank_radius 15`, `cohesion_radius 4`, `surrender_range 3`, `pinned_move_radius 2`).

| Constant | Value | Constant | Value |
| --- | ---: | --- | ---: |
| `base_morale` | 80 | `discipline` | 1.0 |
| `suppression_radius` | 3.0 m | `near_miss_suppression` | 25 |
| `impact_suppression` / `blast_suppression` | 15 / 40 | `blast_suppression_radius_factor` | 3.0 |
| `cover_protection_threshold` | 0.5 | | |
| `suppression_decay_per_second` | 8 | `suppression_decay_cover_multiplier` | 1.5 |
| `suppression_loss_per_second` | 3.0 | `wound_morale_per_hp` | 0.5 |
| `casualty_shock` / `break_shock` | 12 / 6 | `leader_loss_shock` | 15 |
| `flank_radius` | 150 m | `flank_arc_degrees` | 90 |
| `flanked_loss_per_second` | 1.5 | `outnumbered_loss_per_second` | 0.5 |
| `flanked_building_multiplier` | 0.5 | | |
| `leader_loss_multiplier` | 0.6 | `cohesion_radius` / `cohesion_per_ally` / `cohesion_cap` | 10 m / 0.05 / 0.30 |
| `cover_loss_multiplier` | 0.75 | `morale_recovery_per_second` | 1.0 |
| `recovery_suppression_max` / `recovery_quiet_seconds` | 20 / 5 s | `shaken_below` / `shaken_recover` | 60 / 70 |
| `pinned_above` / `pinned_release` | 60 / 30 | `broken_below` / `rally_morale` / `rally_suppression_max` | 20 / 40 / 20 |
| `surrender_range` / `surrender_escape_arc_degrees` | 15 m / 60 | `flee_edge_distance` | 1.0 m |
| `surrender_friends` / `surrender_friend_radius` | 3 / 10 m | | |
| `rout_speed_multiplier` | 1.4 | `shaken_advance_multiplier` | 0.8 |
| `pinned_cooldown_multiplier` | 2.0 | `pinned_move_radius` | 5 m |
| `suppression_aim_factor` / `exertion_aim_factor` | 1.0 / 0.6 | `shaken_aim_multiplier` / `pinned_aim_multiplier` | 1.25 / 1.5 |
| `exertion_walk_per_second` / `exertion_recovery_per_second` | 0.4 / 2.0 | `exertion_walk_ceiling` / `exertion_move_penalty` | 30 / 0.3 |
| `ProneSpec` eye / muzzle / body height | 0.35 / 0.30 / 0.45 m | `ProneSpec.target_heights` | 0.10 / 0.22 / 0.35 m |
| `ProneSpec` crawl / shooter / down / up | 0.25 / 0.7 / 1.0 s / 1.5 s | | |

### Amendment: a strike on a man's own cover (19 December 2026)

- **Before:** a nearby impact counted only if the man could see the point where the round struck. A man behind a wall cannot see its far face, so a round striking the wall he sheltered behind never suppressed him, however close.
- **Now:** an impact on an obstacle within `suppression_radius` counts whether or not he sees it. He hears and feels it. Ground, vegetation and max-range impacts still need sight.
- **Still true:** a round stopped by a wall never counts as passing a man behind it (no near miss), so he takes at most `impact_suppression`.
- **Effect:** in La Ferté (4 seeds) German rifle rounds in the French 3:1 variant fall from 1,021 to 839, and France wins all four seeds rather than three. Other variants move within seed noise. No outcome fingerprint changes.
- **Owner decision:** adopted by the owner on 19 December 2026. A wider `suppression_radius` was trialled at the same time and rejected for too large an effect: at 6 m, sections broke from suppression alone.

### Amendment: slower to break under casualties (20 December 2026)

- **Before:** `casualty_threshold` was 0.15 (M2). In a six- or eight-man section the second death within a few seconds already surged at 25 morale for each man who noticed it. In the advance fixture (`sim-bench advance1914`) two or three casualties set off a section-wide break.
- **Now:** `STANDARD_MORALE.casualty_threshold` is 0.35, at the owner's direction. A section absorbs about a third of its strength lost within seconds at the light `casualty_shock`. Losses past that still surge. `casualty_surge_shock`, `break_shock` and the half-life are unchanged. The Phase 14 test spec is unchanged.
- **Why the threshold:** casualty shock was what broke the sections. With the surge switched off, the defenders in the advance fixture lose 3 trials of 20 rather than 12. Without the outnumbered drain, the result is unchanged.
- **Sweep**, advance fixture, seeds 1–20, live, support throughout. The values are trials the defenders lose, with the median end in seconds:

  | Threshold | Defenders lose |
  | ---: | --- |
  | 0.15 | 12, at 27 s |
  | 0.25 | 14, at 29 s |
  | 0.30 | 11, at 31 s |
  | **0.35** | **9, at 52 s** |
  | 1.0 (no surge) | 3, at 121 s |

  At 0.35 with the laid-on aim (ADR 0026), the defenders lose 8, at 81 s. With support ending early they lose 3, not 10.
- **Effect on La Ferté** (`fire1914`, seeds 1–4): fights last longer, and more end with the objective held at the time limit. Some sections now fight on until they are wiped out rather than break. Five of the 28 battles end in elimination, against none before.
- **Tests:** two existing tests in `morale/tests/casualties.rs` stated the old threshold, and their scenarios were restated for 0.35:
  - `a_second_tenth_lost_within_seconds_shakes_and_a_quarter_breaks_the_line` is now `a_second_fifth_lost_within_seconds_shakes_and_two_fifths_more_break_the_line`. A fifth, then another fifth within seconds, shakes the line; a fifth, then two fifths, breaks it.
  - `a_mass_break_spreads_over_the_hesitation_window` now kills 60% at once rather than 40%.
- **Owner decision:** the owner directed a higher break threshold on 20 December 2026, and approved the test edits and the fingerprint refresh the same day (ADR 0007, checkpoints 3 and 4).

### Amendment: sections wear down and give way (23 December 2026)

- **Problem (issue #69):** casualty shock fades within seconds (half-life 5 s). A section that lost its men one by one never felt its losses and fought to the last man. With the movement fix of the same date, 91 of the 347 sections that lost half their men (26%) never gave way. Nobody surrendered: a broken man had to be within 15 m of an enemy with no way out.
- **Wearing down** (`morale/system/attrition.rs`): each man of a section who is killed or put out of the fight lowers, for good, the most morale his comrades can have. The limit falls evenly from `base_morale` to `broken_below`, which a man reaches when `attrition_break_share` (0.60) of his section has fallen. Men differ by up to `attrition_break_spread` (0.20) either way, spread by unit ID without RNG. A leader by him adds `attrition_leader_share` (0.10). Groups of fewer than four do not wear down. Men who run or surrender do not count here; seeing them go is already `break_shock`.
- **Surrender under fire:** a Broken man pinned by fire, with a `Seen` hostile within `pinned_surrender_range` (60 m), surrenders. He cannot get up and run, and the enemy is close enough to take him. The 15 m rule is unchanged.
- **No leak:** both rules use only a man's own section and hostiles he currently sees.
- **Test spec:** all four values are 0 in the Phase 14 test spec, so both rules are off there.
- **Evidence:** no source found gives a breaking point for a section. [Clark's 1954 study](https://dupuyinstitute.org/2018/04/27/what-is-a-breakpoint/) of 43 battalions of the Second World War averaged about 40% losses at the breaking point, with a very wide spread. [McQuie](https://dupuyinstitute.org/2017/06/23/battle-outcomes-casualty-rates-as-a-measure-of-defeat/) found that forces usually quit with far fewer losses, and that casualties seldom decided it. Half a section is therefore a judgement, not a measured value.
- **Measured** on the 1914 scenarios with both changes of this date, against the movement fix alone. The seeds are not the same set on both sides:

  | | Before | Now |
  | --- | ---: | ---: |
  | Bois-le-Comte, French–German wins | 1–13 | 5–15 |
  | Encounter | 10–11 | 7–13 |
  | La Ferté | 4–6 | 9–5 |
  | Château-Bois | not run | 0–10 |
  | Sections that lost half and never gave way (first three) | 91 of 347 | 7 of 328 |

  Half of the sections that give way have lost between 40% and 60% of their men by then, depending on side and scenario. Surrenders average 0 per battle at Bois-le-Comte and Château-Bois, 3 in the Encounter and 10 at La Ferté. The issue's own run (`fire1914 --seeds 4 --scenario la-ferte`) had 5 eliminations in 28 battles; it now has none in 32.
- **Tests:** `a_holding_line_stays_where_it_is_as_its_leaders_fall` (`formations/post_tests.rs`) now uses a squad of eight rather than six, because three men lost of six now breaks some of the others.
- **Owner decision:** on 23 December 2026 the owner chose giving way at around half down, and surrender under fire. The outcome fingerprint of `grenades_any_safe` changes with it, which needs checkpoint 3 approval.

### Amendment: rallying, a leader lost once, and Wary men (24 December 2026)

- **Problem:** an audit of the four 1914 battles (seeds 1–4) found no rally in 586 breaks. A Broken man needed `rally_morale` (40), but the losses of his section (amendment of 23 December) held most Broken men below it for good. He also needed his own leader, who had usually broken too. About a third of the leader-loss shocks (76 of 246) were for a leader who had already broken and then fell or surrendered. Shaken men of a worn-down section could seldom reach `shaken_recover` (70): one man lost of eight already caps them near 67.
- **Rallying** (`morale/system/rally.rs`): any unbroken leader of his side within earshot steadies a Broken man, not only his own. Clear of the enemy (no hostile seen for `recovery_quiet_seconds`, suppression below `recovery_suppression_max`), he stops running and recovers there until he rallies. The wear of his section no longer keeps him below `rally_morale`, but he gets no more than that, and every man lost afterwards lowers it again.
- **A rallied man stays where he rallied** (`gate::stay_where_rallied`) while he is Shaken, and fights from there. He goes forward again once he is calmer, or on an order delivered after he rallied. Without this rule, rallied men went straight back to the attack in ones and twos and were shot.
- **A leader is lost once:** his section feels `leader_loss_shock`, and the doubled notice, the first time he breaks, surrenders or falls. After that his fall counts as any other man's, unless he rallied in between.
- **Wary**, between Steady and Shaken: a Shaken man, out of contact and out of fire, who has recovered all that his section's losses let him (above `rally_morale`) is Wary. He has half the Shaken penalties to aim, advance and close combat, and does not hesitate over orders. He charges like a Steady man, by himself or on an order (amendment of 30 December 2026; before that he never did). He is Shaken again when his morale falls 10 below that limit, the gap between `shaken_recover` and `shaken_below`. A section worn down to `rally_morale` stays Shaken.
- **A beaten side** (`results::beaten`): a side with rallied, still Shaken men and hardly anyone else (at most `REMNANT_SHARE`, 5%, of its starting strength) no longer keeps the battle going and loses by `Rout`. A side nobody of which has rallied is judged as before, so a small patrol is not beaten early (amended the same day, below). Two beaten sides fight on. While the player's officer can give orders his side is never beaten this way: rallied men obey new orders, and the battle is his to end.
- **No leak, no RNG:** the rules read a man's own state and his own side only.
- **Test spec:** without wear nobody is Wary there. Rallying and the single leader loss apply.
- **Measured** on the 1914 battles. Breaks and rallies are totals over seeds 1–4; wins and length are over seeds 1–12, before and after:

  | | Breaks | Rallies | French–German wins | Mean length |
  | --- | ---: | ---: | ---: | ---: |
  | Bois-le-Comte | 145 | 0 | 0–12, now 0–12 | 284 s, now 266 s |
  | Encounter | 199 | 22 | 2–10, now 1–11 | 216 s, now 202 s |
  | La Ferté | 134 | 2 | 6–6, now 6–6 | 733 s, now 469 s |
  | Château-Bois | 94 | 20 | 0–12, now 0–12 | 342 s, now 236 s |

  At Bois-le-Comte the French break in full view of the German line, so nobody gets clear of it. All 48 battles now end in a rout; before, 8 ended in a stalemate and 5 on an objective. Without the rule for a beaten side the winner is the same in all 48, but a few men rallied at Château-Bois kept firing until their ammunition was gone, and those battles lasted 1,111 s on average.
- **Owner decision:** on 24 December 2026 the owner chose that men should rally, rarely but not too rarely; that a leader's loss should count once; and that worn-down men should not become Steady again but should reach a state between Steady and Shaken. The same day the owner approved ending a battle once a side has hardly anyone left but rallied men. The rates, the Wary penalties and the rule that a rallied man stays put are provisional.

### Amendment: a shaken side left in peace is beaten too (24 December 2026)

- **Problem:** a side left with Shaken men was beaten only if one of them had rallied. In 4 of 36 *Château-Bois* battles about ten Frenchmen who had never broken sat Shaken where they were, out of contact, until the battle ended as a stalemate after 20 to 25 minutes.
- **Rule** (`results::beaten`): a side with Shaken men and hardly anyone else (the same 5%) is also beaten when nobody has rallied, once none of its men still fighting has seen an enemy, or lost heart over a wound or a comrade's fall, for `LEFT_IN_PEACE_SECONDS` (60 s, provisional) and none is suppressed. Rounds of his own side do not keep a battle going. The wait gives those who can recover the time to do so. Two beaten sides still fight on, and the player's side is still never beaten while his officer can give orders.
- **Test:** `results_tests.rs`, `a_side_of_shaken_men_left_in_peace_is_beaten_though_nobody_rallied`.
- **Owner decision:** 24 December 2026.

### Amendment: the crew of a lost gun does not keep a beaten side in the battle (26 December 2026)

- **Problem:** in 13 of 20 battles of *The mill hamlet* the French attack was spent, but the crew of their 75, which has no shells left after about 145 s, was still Steady. Those men were more than 5% of the side, so the battle went on for 300 s after the last shot and ended as a stalemate.
- **Rule** (`results::beaten`, `MountSystem::serves_lost_gun`): when it is judged whether a side has hardly anyone left but Shaken men, Steady men who serve a gun that will not fire again are left out. That is the crew of a gun with nothing left to fire, and the trained men of the team whose gun was destroyed. A side with no Shaken men is judged as before, and so is the player's side while his officer can give orders.
- **Measured** on the same 20 battles with and without the rule: 14 end by `Rout` about 300 s sooner with the same winner, 5 are unchanged, and one that the French would have won 226 s later is now lost. The mean length falls from 646 s to 388 s.
- **Tests:** `results_tests.rs`, `the_crew_of_a_lost_gun_does_not_keep_a_beaten_side_in_the_battle`; `mounts/shell_tests.rs`, `a_crew_serves_a_lost_gun_once_it_is_empty_or_destroyed`.
- **Owner decision:** 26 December 2026.

### Amendment: flanked only from the side or the rear (30 December 2026)

- **Problem:** a man counted as flanked when the enemies he knew of spanned more than 90°, whichever way he faced. A broad attack from straight ahead flanked every defender once it came close (#319). Only the first 32 enemies by ID were looked at, so a man behind him could be missed (#306).
- **Rule** (`morale/system/flank.rs`): he is flanked when one enemy he knows of stands ahead of his front and another beside or behind it, more than 90° apart. Enemies all on one side of him never flank him, since he can turn to face them. Every known enemy within `flank_radius` counts, and neither their number nor their IDs matter.
- **His front:** the enemies must lie so about both his side's front (away from its retreat edge) and his squad's (`FormationSystem::squad_front`: where it marches, or once halted the front it keeps until a threat lies 45° off it). With the squad's alone, a squad that wheeled toward one end of a wide line would be flanked by the other end. With the side's alone, a squad that turned to meet an attack would be flanked by the men it faces. A man without a squad, or whose squad is in loose order, has only his side's.
- **Buildings:** in a room whose roof still holds he loses `flanked_building_multiplier` (0.5, provisional) of the rate. A bunker, once there is one, is to count the same. A foxhole or rifle pit gives no relief.
- **Tried and dropped:** taking the nearest known enemy as his front. Real lines are ragged, so two thirds of the false flanking in *The Cottages* remained.
- **Measured** on the same seeds with the old and the new rule. *La Ferté* and *The mill hamlet*, where squads do come round the side, keep 5.23 of 5.60 and 1.47 of 1.49 flanked man-minutes per battle (10 seeds). *Château-Bois*, where every enemy stood ahead, falls from 0.82 to none. In the second battle of *The Cottages* with two squads in the cottages (24 seeds) it falls from 34 man-minutes a battle to none, but French breaks hardly move: 333 before, 326 after.
- **The value for buildings** cannot be read off the built-in battles, where nobody indoors is flanked. With the cottages attacked from both sides at once (16 seeds), 196 of 419 men in them broke at 1.0, 129 at 0.75, 109 at 0.5, 128 at 0.25 and 169 at 0. Less than 1 helps; the differences between the lower values are within chance.
- **Tests:** `morale/system/flank_tests.rs`, `morale/tests/flanking.rs`.
- **Owner decision:** 30 December 2026.

### Amendment: men who fall after they broke do not wear their squad down (30 December 2026)

- **Problem:** the amendment of 23 December says that men who run or surrender do not count towards a squad's wear, but one who was shot as he ran did count. His comrades paid twice, for seeing him go and for his fall, and each man who broke pushed the next one closer to it. Of the men a squad had lost by the time one of its men broke, a third had already broken in the defence of the cottages described in ADR 0015 (amendment of the same date).
- **Rule** (`MoraleSystem::update`, `SquadTally::fallen`): a man who is Broken when he falls does not wear his squad down, in this battle or carried into the next. One who has rallied counts again. Seeing or hearing him fall still shocks those near him (§4).
- **Measured** alone, on 12 battles for the cottages with two whole squads in the open behind them: French breaks fall from 168 to 136. With the charge rule of the same date they fall to 127. With the scenario's own posts they do not fall (189 before, 205 after). The other battles are in ADR 0015, amendment of the same date.
- **Tests:** `battle/record_tests.rs`, `men_who_fall_after_they_broke_do_not_wear_their_squad_down`.
- **Owner decision:** 30 December 2026.

### Amendment: broken men run from the enemy, and do not surrender among friends (30 December 2026)

- **Problem:** the retreat edge was the one nearest a side's mean starting position, wherever the enemy was (#322). The outpost in the first battle of *The Cottages* ran across the front, and so did the Germans in the second battle of *The counterattack*, whose side kept the edge of the first battle (#326). Almost every surrender (978 of 989 in 160 battles fought with the edge below) came from the rule for men held down by fire, which ignored their friends: 293 of those men had three or more unbroken friends in sight within 10 m (#299).
- **Retreat edge** (`morale/system/edge.rs`): the nearest edge within 60° of straight away from the enemy's mean starting position. It is chosen anew at the start of a second linked battle. A side's front, the opposite direction, follows it.
- **Surrender** (`morale/system/surrender.rs`): a Broken man surrenders to an enemy he sees when he is held down by fire within 60 m of him, or, within 15 m, when he has no way out or his way out leads toward him in the open. The way out is the route he has planned, not the bearing of the edge, so a door or a way round counts. He does not surrender while `surrender_friends` (3) unbroken friends, or as many as the enemies he sees within that range, are within `surrender_friend_radius` (10 m) and can see him. In melee contact he always surrenders.
- **Timing:** a man who breaks looks for a way out first, so one whose way is barred surrenders a tick later than before.
- **Measured** on the same seeds before and after (160 battles, linked ones included): surrenders fall from 1008 to 844. More men are shot while broken, 2620 against 2416, since a man who does not surrender runs under fire. French wins of 40 stay at 14 in the *Encounter* and 32 at *The mill hamlet* and go from 20 to 22 at *La Ferté*. In the second battle of *The counterattack* they are 36 and 35 of 56.
- **Tried and dropped:** any one friend is enough (surrenders fall to 728, but French wins in the *Encounter* to 8 of 40). Only as many friends as enemies (241 men still surrender beside three or more friends). No surrender for men held down by fire (6 surrenders in 100 battles instead of 507, and about 470 more men shot). Broken men who lie flat until the fire slackens (no fewer were shot).
- **Tests:** `morale/system/edge_tests.rs`, `morale/tests/surrender.rs`, `battle/resume_tests.rs`. The outcome fingerprint of `fire_on_move_on` changes: on its map of 100 m by 20 m, broken men used to run off the long side, across the enemy's front.
- **Owner decision:** 30 December 2026.

### Amendment: Wary men charge (30 December 2026)

- **Problem:** Wary men never charged, not even on an order. A squad that lost a few men on its way could then never storm its objective. With the escape rule above, the outpost of *The cottages* runs out of sight to the east, and in 7 of 80 attacks whole French squads stood 30 m from cottages held by one or two men until the time ran out.
- **Rule** (`decisions/charge.rs`, `orders/compliance.rs`): a Wary man charges like a Steady one, by himself or on an order. A Shaken man still does not, and now also refuses the order while he is pinned (`orders/pinned.rs`). A pinned man who is Steady or Wary still obeys or refuses by his one roll (ADR 0024 §4).
- **Measured** on the same seeds: the plans take the cottages in 77 of 80 attacks (70 without this rule, 72 before both amendments), and none stalls before one or two men. French wins of 40 are 14 in the *Encounter*, 31 at *The mill hamlet* and 23 at *La Ferté*. In the second battle of *The counterattack* they fall from 35 to 29 of 56, since worn squads now charge and break more often.
- **Pinned and Shaken men** refusing too, measured apart on the same seeds: French wins are 12 of 40 in the *Encounter* (14 before), 31 of 40 at *The mill hamlet* (31) and 40 of 80 at *La Ferté* (44). The other built-in battles keep their winners.
- **Tests:** `decisions/charge_tests.rs`, `morale/tests/rally.rs`, `orders/pinned_tests.rs`.
- **Owner decision:** 30 December 2026.

### Amendment: prisoners can be freed, and are replaced between battles (30 December 2026)

- **Problem (#323):** a prisoner stayed one for the whole battle, even with his own side all around him and no enemy left near.
- **Freed** (`morale/system/rescue.rs`): an unbroken friend within `surrender_friend_radius` (10 m) who can see him frees him in `rescue_seconds` (3 s), as long as no friend by him sees an enemy able to fight within the surrender range (60 m). These are the friends who might have kept him from surrendering and the enemies who could take him. An enemy they do not see does not count, so that a freed man never gives one away.
- **The freed man** is like one who has just rallied: Shaken, with `rally_morale`, and staying where he is until he gets a new order. He has his own weapons back, since nobody can pick one up. He is no longer counted as surrendered, and can be taken again. Nobody goes out of his way to free a prisoner.
- **Between linked battles** (`battle/muster.rs`): whoever is still a prisoner is sent away, whoever holds the ground. A new man of his kind takes his place in his squad, one for one. No other loss is replaced, and reinforcements still come in squads of their own. A side with nobody fit still cannot fight on.
- **Measured** on the same seeds before and after (184 battles, linked ones included): 112 of 1066 prisoners are freed, and 45 of them end the battle fit, 52 dead or badly wounded, 3 as prisoners again. French wins go from 25 to 22 of 80 in the *Encounter*, from 31 to 32 of 40 at *The mill hamlet* and from 19 to 22 of 40 at *La Ferté*. The other battles keep their winners.
- **Distances:** among 419 prisoners, a friend within 3, 5 and 10 m would free 10, 18 and 41 of them if enemies in sight within 60 m count as guards, and 16, 26 and 59 if only those within 15 m do.
- **Tests:** `morale/tests/rescue.rs`, `battle/replacement_tests.rs`, `operation/report_tests.rs`.
- **Owner decision:** 30 December 2026.

## Consequences

- Units can now be suppressed, pinned, broken, routed, or surrendered, so fights can end in a `Rout` before anyone is eliminated.
- Legacy battles do no morale work and draw no extra RNG, so fingerprints stay identical (verified each phase, not assumed).
- Perception, spatial, and fog code gain "present / not surrendered" predicates. For legacy units these equal today's `hp > 0.0` checks.
- `combat.rs` grows only an event-recording hook. The logic lives in a new `morale.rs` (under ~400 lines, split if needed).
- Morale can veto an intention through the gate, which leaves the seam ready for Officer mode.

## Required tests (Sprint D Phase 14 checklist)

Near-miss suppression and the wall stop; hits not double-counted; dispersion ordered by suppression, Shaken, and prone (statistical); Pinned stops advancing and then recovers; leader present vs absent breaks later (≥ 80% over 10 seeds); Broken routes, stops firing, and flees; cornered Broken surrenders; surrendered never targeted; `Rout` accounting; no-leak (teleporting an unseen, non-firing enemy leaves the observer's morale bit-identical); viewer invariance (extend `tests/fog.rs`); `Hold` vs `Patrol` observable difference; legacy fingerprints unchanged.

## Open Questions

- Whether leader-loss news should reach distant group members after `report_delay_seconds` instead of on the next tick.
- Whether `Hold` units should go prone pre-emptively when they have a known threat and no cover, not only when Pinned.
- Voice attenuation under fire (ADR 0011 open question; Sprint D stretch goal 3).
- An incapacitation model (a wounded soldier out of the fight without being dead). Deferred to a later wound-model sprint.
