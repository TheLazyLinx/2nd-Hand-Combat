# ADR 0019: Ground / Beaten-Zone Fire, Friendly-Fire Reticence, and Disobedience Seam

- **Status:** Accepted (approved 2026-12-03)
- **Target phase:** Sprint E Phase 21b
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md)

## Context

Today `Action::Fire` requires a `target_idx: usize` pointing to a currently seen enemy unit (`propose_fire` in `item_actions.rs`). Soldiers cannot fire into a hedgerow where an enemy just disappeared, suppress a reported treeline, execute an Officer Mode "Fire on Ground / Sector" order (ADR 0021), or later fire emplaced heavy machine guns down a grazing lane (Sprint F).

Generalizing targeting to support a ground **beaten zone** unlocks all of those behaviors on top of the existing 3D `ballistics::trace_shot` engine — without special-casing suppression or hits, because traced rounds already interact physically with obstacles, vegetation, ground, near-miss suppression, and soldier bodies of every faction.

Two strict invariants govern the design:

- **Zero unseen-enemy leaks:** Suspected/blind fire reads only the shooter's own `PerceptionMemory` (`Seen` memories or `Reported` contacts) or an explicit order coordinate — never live positions of unseen enemies.
- **Realistic friendly-fire reticence:** Real soldiers are strongly reluctant to fire into or across areas where they know friendly troops are located, while remaining vulnerable to accidental blue-on-blue when allies enter a beaten zone unseen and unreported under fog of war.
- **Module hygiene (E13):** `combat.rs` (806 lines) and `item_actions.rs` (507 lines) must not grow. Target resolution, beaten-zone sampling, friendly-fire safety checks, and the compliance hook live in a new `crates/sim-core/src/aim.rs` module (extracting existing fire-target selection helpers out of `item_actions.rs` and shot-setup helpers out of `combat.rs`).

## Decision

### 1. Generalized `AimTarget` (`crates/sim-core/src/aim.rs`)

Replace direct target fields on `Action::Fire` with a typed `AimTarget`:

```rust
pub(crate) enum BeatenZoneSource {
    /// Explicit Officer Mode "Fire on Beaten Zone" order (ADR 0021) or group volley sector.
    Order,
    /// Opportunistic fire at a shooter's own unexpired Seen/Reported ThreatMemory.
    SuspectedContact,
}

pub(crate) enum AimTarget {
    /// Existing direct aimed fire at a currently observed hostile unit.
    Unit { target_idx: usize, aim_height: f64 },
    /// Area/ground/hedgerow fire swept across a world-space disk.
    BeatenZone {
        center: Point,
        radius: f64,
        source: BeatenZoneSource,
    },
}
```

- When `AimTarget::Unit` is chosen, `aim.rs` executes the exact existing `shot_aim_height_t` and `ShotParams` path with the exact same RNG draws, keeping Phase 21a reference fingerprints bit-identical.
- `AimTarget::BeatenZone` is selected only when:
  1. No higher-priority `AimTarget::Unit` shot is taken (unless an explicit `FireOnBeatenZone` order locks the squad onto the sector; since 22 December 2026 only until an enemy threatens the shooter, see the last amendment), AND
  2. Either the unit/group has an active `FireOnBeatenZone` order (Phase 24), OR `doctrine.fire_at_suspected == true` and the unit has a qualifying unexpired `ThreatMemory`.

### 2. Swept beaten-zone sampling and 3D `ballistics::trace_shot`

When executing `AimTarget::BeatenZone { center, radius, source }`:

1. Clamp `radius` to `[MIN_BEATEN_RADIUS_M, MAX_BEATEN_RADIUS_M]` (`0.5–25.0 m`, provisional).
2. Draw a deterministic sample point inside the disk from the battle RNG (`angle = 2π · u₁`, `r = radius · √u₂`), clamped inside map bounds: `aim_pos = (center.x + r cos θ, center.y + r sin θ)`.
3. Compute `aim_height = ground_height(map, aim_pos) + BEATEN_ZONE_AIM_HEIGHT_M` (provisional `0.75 m` above local ground — torso/prone-to-standing height so rounds sweep horizontally through hedgerows, brush, and low walls rather than pitching straight into the soil at the disk edge).
4. **Immediate-muzzle obstruction check:** Verify that the ray from the shooter's muzzle to `center` at `BEATEN_ZONE_AIM_HEIGHT_M` clears at least the first `MIN_CLEAR_MUZZLE_M` (`3.0 m`, or full distance if closer) against solid obstacles and terrain so soldiers hugging a stone wall do not shoot blindly into their own wall. (Distant walls, hedgerows, and ridges *between* shooter and beaten zone are intentionally allowed to intercept rounds naturally inside `trace_shot`.)
5. **Dispersion & trace:** Pass `ShotParams { shooter_idx, aim_pos, aim_height, max_range: weapon.max_range, sigma_rad, suppression_pad }` into `ballistics::trace_shot`. `sigma_rad` uses the unit's normal `ShooterModifiers` (stance, suppression, morale, fatigue, equipment).
6. **Physical effects:** Hits, vegetation stops, obstacle impacts, near-miss suppression (`morale/events.rs`), and `ImpactEvent` emission (`ImpactSource::Shot`) flow automatically from `trace_shot`. Soldiers concealed behind a hedgerow or inside woodland are suppressed — and occasionally wounded — purely from physical bullets passing through their space.

### 3. Opportunistic suspected-contact fire (`Doctrine.fire_at_suspected`)

- New doctrine field (staged in Phase 21b, portable in schema v6): `fire_at_suspected: bool`, default **`false`**.
- When `true`, a unit that `can_attack`, has no directly visible valid `AimTarget::Unit`, and has a primary non-expired `ThreatMemory` within `min(doctrine.engagement_distance, weapon.range)` may fire at a `BeatenZone` centered on `mem.position`:
  - **Radius:** `max(SUSPECTED_BASE_RADIUS_M, mem.error_radius)` (provisional `SUSPECTED_BASE_RADIUS_M = 2.0 m`; multi-hop `Reported` contacts automatically sweep a wider zone proportional to their uncertainty!).
  - **Recency cap:** only fires while `age_seconds <= SUSPECTED_FIRE_MAX_AGE_SECONDS` (provisional `6.0 s`, strictly within `TUNING.memory_expiry_ticks = 10 s`).
  - **Ammo conservation:** pauses suspected fire once `rounds_available(unit) <= SUSPECTED_AMMO_RESERVE` (provisional `20` rounds) so soldiers keep ammunition for seen enemies.
  - **Cadence:** suspected fire applies `SUSPECTED_COOLDOWN_MULTIPLIER` (provisional `1.5×`) to weapon cooldown so suppressive blind fire consumes ammo at a sustainable pace.
- **No-leak guarantee:** `ThreatMemory` stores only the position at `observed_tick` (plus sharing jitter for `Reported`). Teleporting an unseen enemy after sight is lost never alters aim coordinates, RNG draws, or shot trajectories.

### 4. Strong friendly-fire reticence (known allies vs. fog-of-war allies)

Before selecting or firing `AimTarget::BeatenZone`, `aim::assess_friendly_safety(...)` checks every **known friendly unit** against both the beaten zone and the firing corridor.

**Who is a *known friendly* unit (no omniscient leak)?**
A living non-hostile unit `F` (`F != shooter`) is known to `shooter` iff at least one of the following holds:

1. **Direct sight:** `dist(shooter, F) <= shooter.def.spotting_range * F.def.conspicuity` and `map::detectable_t(terrain, shooter, F, false)` is true.
2. **Voice proximity:** `dist(shooter, F) <= effective_voice_range(shooter, F)` (the shooter hears allies right next to or immediately ahead of them).
3. **Recent friendly sight memory:** `shooter` directly saw `F` within the last `FRIENDLY_MEMORY_SECONDS` (provisional `5.0 s`), checked against `F`'s last-seen position (optional compact per-unit cache or exact sight + voice check; if deferred to a lightweight check, known allies are evaluated using `spatial.query_segment` + `spatial.query_radius` so cost is bounded to the handful of allies near the line of fire).

Allies who enter the beaten zone from behind a ridge, building, or dense woods out of sight and out of voice range are **unknown** to the shooter and are intentionally *not* excluded — allowing genuine accidental blue-on-blue in fog of war.

**Safety margins (all `// Provisional`):**

- **Beaten-zone exclusion:** Withhold fire if any known friendly lies within `radius + FRIENDLY_ZONE_MARGIN_M` (`+ 5.0 m`) of `center`.
- **Line-of-fire corridor exclusion:** Along the 2D segment from `shooter` to `center` (extended by `radius + FRIENDLY_ZONE_MARGIN_M`), compute each known friendly's longitudinal projection `s` (`0 < s <= dist + radius + 5.0 m`) and lateral distance `perp`. Withhold fire if:
  - `perp < max(FRIENDLY_CORRIDOR_MIN_M, s * 3.0 * sigma_rad)` (`FRIENDLY_CORRIDOR_MIN_M = 2.5 m`), AND
  - the nominal muzzle-to-aim ray height at `s` is within `FRIENDLY_OVERHEAD_CLEARANCE_M` (`1.5 m`) above `F`'s standing/prone body top (`ground_height(F) + F.def.body_height + 1.5 m`). (This lets an elevated ridge fire base safely fire *over* known friendly troops in a sunken lane below, while withholding flat-ground fire across allies!)

Direct `AimTarget::Unit` fire keeps existing behavior in Sprint E so Phase 21a reference fingerprints stay unchanged; the same corridor geometry is reusable for Sprint F.

### 5. Compliance-gate seam for Sprint F disobedience

Introduce a pure decision/action compliance check in `aim.rs` (later shared with `orders/` in Phase 24):

```rust
pub(crate) enum WithholdReason {
    FriendlyInZone,
    FriendlyInCorridor,
    MuzzleObstructed,
    MoraleRefusal,
}

pub(crate) enum FireCompliance {
    Allow,
    Withhold(WithholdReason),
}
```

- In Sprint E, `evaluate_fire_compliance(unit, target, safety)` returns `Withhold(FriendlyInZone | FriendlyInCorridor)` whenever `assess_friendly_safety` flags a known friendly on a `BeatenZone` shot, cleanly withholding fire even on an Officer Mode `FireOnBeatenZone` order (surfacing a `Withheld — friendlies near target` status cue in Phase 24/25).
- In Sprint F, this exact seam expands to active disobedience (e.g., refusing danger-close orders under `Shaken` morale, firing without authorization, or overriding reticence under ruthless doctrine) without changing `item_actions.rs`, `combat.rs`, or `ballistics.rs`.
- **Update (6 December 2026, Sprint G Phase 36):** Sprint F shipped disobedience through `orders::compliance` (ADR 0024) instead, so the unused `MoraleRefusal` variant was removed. `WithholdReason` keeps the three safety reasons.

### 6. Wire contract and snapshots

- `Doctrine`, `DoctrineOverrides`, and `DoctrineProvenance` gain `fire_at_suspected: bool` (default `false`; portable in schema v6 at end of Phase 24).
- Beaten-zone shots emit ordinary `ImpactEvent { source: ImpactSource::Shot, ... }` entries, so tracers, impacts, friendly-fire flags, and fog-of-war origin hiding work automatically with zero compact-snapshot stride changes (`COMPACT_UNIT_BYTES = 72`).

## Consequences

- Squads can lay suppressive fire into hedgerows, orchards, and suspected positions using the real 3D ballistics and suppression pipeline.
- Known friendlies enjoy strong safety margins, while poor coordination under fog of war carries authentic blue-on-blue risk.
- Phase 22 (`Volley` at beaten zones), Phase 24 (Officer Mode `FireOnBeatenZone`), and Sprint F (heavy MG beaten zones + disobedience) all plug directly into `aim.rs`.
- Extracting target selection out of `item_actions.rs` and shot setup out of `combat.rs` shrinks both oversized files (E13).

## Required tests (Sprint E Phase 21b checklist)

- Beaten-zone fire into a hedgerow suppresses an unseen enemy behind it via `trace_shot` near-misses without adding the enemy to the shooter's perception memory.
- **No-leak:** teleporting an unseen, non-firing enemy behind a hedgerow leaves suspected-contact beaten-zone aim points and RNG draws bit-identical.
- **Friendly-fire reticence:** placing a seen or voice-range friendly unit inside the beaten zone or firing corridor withholds fire (`0` shots fired); moving that friendly out of the corridor resumes fire.
- **Fog-of-war blue-on-blue:** a friendly unit hidden behind a hedgerow/wall out of sight and voice range inside the beaten zone does *not* block fire and can be struck naturally (statistical across seeds).
- Elevated fire base safely fires over a known friendly unit in a sunken lane when overhead clearance exceeds `1.5 m`.
- Determinism across seeds; Phase 21a reference fingerprints remain bit-identical (`fire_at_suspected` defaults to `false`).

## Open Questions

- Whether `Direct` (`AimTarget::Unit`) shots should also gain an optional friendly-corridor check in a future sprint (off in Sprint E to avoid altering direct-fire fingerprints and point-blank melee friendly fire tested in ADR 0015). **Partly settled** by the direct-fire amendment below: the first 3 m only.
- Whether beaten-zone suppression radius or `BEATEN_ZONE_AIM_HEIGHT_M` (`0.75 m`) should adjust automatically for prone vs. standing suspected targets; keep constant `0.75 m` in Sprint E so beaten-zone fire never inspects unseen target stance.

## Amendment: fire at a cue (19 December 2026, accepted by the owner the same day)

**Context.** Three-state spotting (ADR 0016, recognition amendment) adds a state between unseen and seen: a far man the shooter has detected but not yet identified, held as a cue, a patch of ground where something showed. A cue never enters threat memory, so §3 could not use it.

**Decision.** Suspected-contact fire (§3) takes the shooter's primary threat memory as before. When that memory does not qualify, it falls back to his own freshest cue (`PerceptionMemory::cue`), with the base radius `SUSPECTED_BASE_RADIUS_M` (a cue carries no relay error). Every other rule of §3 applies unchanged: the `fire_at_suspected` toggle, the 6 s recency cap measured from the cue's detection tick, the engagement distance, the ammunition reserve, the cadence multiplier and the friendly-safety checks. A cue never permits direct fire. It is the shooter's own: it is never shared, shown or remembered as a threat.

**Tests.** `recognition_tests.rs`, `a_cue_permits_only_suspected_area_fire_under_the_existing_doctrine_and_recency_rules`. Without the doctrine a cue gives no target. With it, the beaten zone is centred on the cue with the base radius, and fire stops once the cue is older than the recency cap.

**Consequences.** With `fire_at_suspected` off, nothing changes. Units that have it (the La Ferté and Château-Bois defenders) can now put area fire on a man they glimpsed but have not made out.

## Amendment: a friend at the muzzle (21 December 2026)

**Context.** §4 left direct fire unchecked. In close order that was no rare accident: in the 1914 encounter battle three rifle rounds struck friends for every four that struck enemies, most of them a man within three metres of the muzzle ([#120](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/120)).

**Decision.** A soldier does not take a direct target while a friend stands in the first `MIN_CLEAR_MUZZLE_M` (3 m) of his line to it. The friend blocks it if his body, with 0.1 m to spare, reaches the line. A friend a step to the side, or lying below the line, does not. The enemy then counts as a man the shooter cannot shoot now, so the holding rule of ADR 0026 §1 applies: he keeps his aim while a friend passes, or takes another man who is clear. With nobody else to shoot, a standing man steps aside just far enough to see past a friend who stays put (less than 0.4 m). He waits for one on the move. Without this a squad leader, whose place in Line is behind his firing rank, could never fire. Farther friends on the line remain a risk he takes (ADR 0009), as do friends beside the target in a melee (ADR 0015). Machine guns and field guns follow the same rule from the height of their own muzzle, also between the rounds of a burst; the crew waits or takes another target, and never moves the gun for it.

**Tests.** `aim/muzzle_friend_tests.rs`.

## Amendment: a friend farther along the line (22 December 2026)

**Context.** After the amendment above, soldiers still shot friends standing just beyond 3 m on their line of aim, most often a squad leader firing through his own men from his place 4 m behind them in Skirmish Line ([#123](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/123)). Every such hit was on the line of aim, not a stray round.

**Decision.** The rule reaches the whole line to the target, not only its first `MIN_CLEAR_MUZZLE_M`. Within those 3 m every friend still counts. Beyond them, only a friend the shooter knows of counts (`is_known_friendly`: within voice range or in his sight, §4); one he does not know of remains a risk he takes (ADR 0009). The width and height tests are unchanged: the friend's body with 0.1 m to spare reaching the line of aim, so friends lying below the line and spread around it are no part of the check. The nearest friend in the way decides the side step. A step at the muzzle moves the line at the friend by its share `1 - s / d` (friend at `s`, target at `d`), so the step grows with the friend's distance along the line, up to `MAX_SIDE_STEP_M` (1 m, provisional). Where more would be needed, he takes another man or waits. Guns follow the same rule from their muzzle.

**Tests.** `aim/muzzle_friend_tests.rs`: a friend he knows of anywhere short of the target blocks the shot; the step past him grows with his distance and stops at the limit; a friend out of voice range and sight does not stop him; a rifleman 4 m and 8 m behind a friend steps aside and fires without hitting him.

**Consequences.** In two 150 s runs each of the encounter, mill hamlet, Bois-le-Comte and La Ferté, friend hits from shots fell from 65 to 1, with rounds fired about the same (5,870 before, 5,738 after). Over 10 seeds as authored, wins France–Germany: encounter 6–4 to 5–5, mill hamlet 4–6 to 1–9, La Ferté 0–10 and Bois-le-Comte 10–0 unchanged, Château-Bois 0–10 unchanged. The French attack on the mill hamlet loses most: men in depth behind their own line now hold their fire.

## Amendment: several friends on the line, and a friend on the move (22 December 2026)

**Context.** The amendment above sized the side step for the nearest friend only. With two friends on either side of the line, each step cleared one and put the line back on the other, so the soldier kept stepping and never fired, and the steps together had no limit ([#126](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/126)). A friend anywhere on the line with a movement goal also made him wait where he stood. That rule was meant for a man crossing in front of the muzzle, but it held a whole section's fire for a squad advancing along its line far ahead, and for one that had stopped with its goal still set ([#127](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/127)).

**Decision.** The side step is the shortest one, at most `MAX_SIDE_STEP_M`, that clears every friend he knows of on the line or beside it, so it never moves the line onto a friend who stood clear of it. Where no single step does, he takes another man or waits. He waits in place only for a friend in the way who is on the move (with a goal, and moving last tick) within `MIN_CLEAR_MUZZLE_M`. Past that distance, or for a friend who has stopped, he steps aside like for any other friend. A single friend in the way gets the same step as before.

**Tests.** `aim/muzzle_friend_tests.rs`: one step clears two friends on either side of the line; a step that would put the line on a friend beside it goes the other way; a friend on the move far along the line, or one stopped with a goal, gets a step aside; one on the move close in front still makes him wait.

## Amendment: a squad firing on a zone defends itself (22 December 2026, owner decision, #132)

**Context.** An explicit `FireOnBeatenZone` order came before every direct target, and only a cancel or another zone ended it. A squad ordered onto a zone let the enemy shoot it down without answering, also when the zone was out of range or fire on it was withheld, and still did so after an order to hold or charge.

**Decision.**

- **He answers an enemy who threatens him.** The rule is the one that releases held fire (`aim/hold_fire.rs`): the enemy has fired on him within `fire_target_memory_seconds` (5 s), or is within `HOLD_FIRE_CLOSE_RANGE_M` (25 m). Each soldier judges for himself, so the men nobody shoots at keep up the fire on the zone. Other enemies in view do not draw his fire.
- **He finishes the shot he has begun on such a man**, because lining up and aiming can take longer than the 5 s. With no threat he can shoot now, he fires on the zone; he does not hold his aim for a man to show again.
- **A new manoeuvre ends the zone** (`MoveAdvance`, `Hold`, `AssaultCharge`, `FallBackRally`), for riflemen and for the squad's emplaced gun. A zone ordered after a hold stands beside it. In a standing plan the same holds for each step.

An emplaced gun's own self-defence is unchanged: its crew already answers an enemy in its arc who fires on it (ADR 0022).

**Tests.** `aim/ordered_zone_tests.rs`.

**Consequences.** Fire on a zone thins out while the enemy shoots back. Standing plans that hold or fire on a zone and then advance now stop firing on it when they move.

## Amendment: a step begun is finished (23 December 2026, #161)

**Context.** The side step was judged again every tick, so a man stepped a few centimetres, stopped, and stepped again. Two men in each other's way both stepped, each following the other sideways. A man lying down got to his feet for it.

**Decision.** He finishes a step he has begun, unless he is sent somewhere meanwhile. Of two men in each other's way, the first in the roll steps and the other waits for him, as for a man passing in front of his muzzle. He shifts aside in the posture he is in.

**Tests.** `aim/friends_on_line_tests.rs`, `movement.rs` and `morale/tests/posture.rs`.

## Amendment: a crest just in front of him (25 December 2026, #208)

**Context.** The muzzle check of §2 looks at the first 3 m only. At *Château-Bois*, men of the fire base lay a little behind the edge of their crest, 7 to 9 m from it, and about three in ten of their rounds at the ordered zone went into it.

**Decision.** For fire at a zone, ordered or suspected, the line from the muzzle to the zone must also clear the ground and walls within 10 m (`NEAR_GROUND_M`, provisional), on the near half of the way. Otherwise the soldier withholds his fire, as for an obstructed muzzle. Walls and ridges farther off may still take the round on its way, as §2 intends.

**Consequences.** Over seeds 1 to 12 of *Château-Bois*, French rounds at zones that stopped within 40 m fell from 164 of 580 to 20 of 394. The French still lost all 12.

**Tests.** `aim/ordered_zone_tests.rs`, `he_does_not_fire_at_a_zone_through_the_bank_in_front_of_him` (fails without the rule).

## Amendment: two magazines at a spot that shows nobody (25 December 2026, owner decision, #208)

**Context.** Fire at a suspected spot (§3) had no limit but the ammunition reserve. A man who kept glimpsing somebody he could not shoot at went on firing at the same place: 23 rounds in a row in one *La Ferté* stand-off, and 232 German rounds into a hillside in another. In ordinary battles he seldom fires more than 3.

**Decision.** A soldier gives one suspected spot at most two full magazines of his rifle (`aim/blind.rs`), 10 rounds from a Gewehr 98. After that he holds his fire on that spot and on any within 25 m of where he began (provisional). An aimed shot at an enemy starts the count again, and a spot elsewhere gets a count of its own. A glimpse alone does not: suspected fire needs one every few seconds in any case (§3), so it would never stop. Fire on an ordered zone is not limited.

**Tests.** `aim/blind_tests.rs` (all fail without the rule).

## Amendment: room to spare after a step aside (27 December 2026, owner decision)

**Context.** A man stepped only 2 cm past a friend's edge. As soon as he picked another enemy the friend was on his line again and he stepped back. At *La Ferté* a German squad leader, whose place is 6 m behind his line, did so 17 times in one battle. Such steps were 74% of the Germans' short moves there, and one in five was followed by a shot within 5 s.

**Decision.** He steps 0.3 m past the friend's edge (`SIDE_STEP_SPARES_M`, provisional). The longest step stays 1 m. Where that or another friend leaves no room for 0.3 m, he steps 2 cm past as before, so he can still shoot past every friend he could before.

**Consequences.** Over 8 seeds of *La Ferté*, Germans who stepped again within 10 s went from 396 to 280, and at the mill hamlet from 196 to 75. Over 40 seeds, French wins went from 18 to 13 at *La Ferté* and from 33 to 34 at the hamlet.

**Tests.** `aim/muzzle_friend_tests.rs`, `one_step_past_a_friend_also_clears_the_line_to_a_man_beside_his_target` (fails without the change).
