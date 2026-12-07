# ADR 0009: Ballistic Dispersion and Traced Shots

- **Status:** Accepted (Phase 9). **Recorded retrospectively on 2026-12-06:** the original record was cited in code and in ADRs 0013, 0022, and 0023 but never committed (review DOC-1). This file describes the model as implemented in [dispersion.rs](../../crates/sim-core/src/dispersion.rs) and [ballistics.rs](../../crates/sim-core/src/ballistics.rs) at commit `3530a5b`. It adds no new decisions.
- **Target phase:** 9 (implemented)
- **Related:** [ADR 0012](0012-world-scale-and-terrain-resolution.md) (recalibrating ranges beyond the small grids), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md) (modifier slots, near misses), [ADR 0015](0015-melee-and-the-bayonet-charge.md) (fixed-bayonet penalty), [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md) (mount muzzle height), [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md) (hit height, wound penalty), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) (time-dependent shooter term, implemented in Sprint G Phase 40)

## Context

Hits must come from physical shots on the map, not from a hit-chance roll. Cover, vegetation, crests, and soldiers in the line of fire then matter without special cases, and the same shot model serves rifles, pistols, machine guns, and thrown grenades. Precision must separate what the weapon and ammunition can do from what the shooter does with them, so that training and situation can be modelled without touching weapon data.

## Decision

### 1. Two dispersion terms, combined in quadrature

Every shot's angular error comes from two independent terms:

- **Weapon term:** the weapon's catalog `dispersion_moa` (mechanical precision of the weapon and ammunition). Situation never changes it.
- **Shooter term:** the soldier's `marksmanship_moa` multiplied by `ShooterModifiers`. For a soldier with an aiming skill (`UnitSpec.aim`, the 1914 catalog), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) §2 replaces `marksmanship_moa` with a term that shrinks with aiming time: `floor + (snap − floor)·exp(−t/τ)`, where `floor` is the larger of his skill floor and the weapon's `sight_floor_moa`. The modifiers and the quadrature are unchanged.

They combine as `sigma = sqrt(sigma_weapon² + sigma_shooter²)`, never added linearly.

### 2. MOA convention

A catalog MOA value is the **diameter of the circle containing 50% of shots** (1 MOA = π/10 800 rad, about 2.9 cm at 100 m). It converts to a per-axis standard deviation by dividing by `2·sqrt(2·ln 2)` (about 2.3548), the 50% containment diameter of an isotropic 2D normal distribution.

### 3. Shooter modifiers

`ShooterModifiers` is a product of multipliers on the shooter term only: `moving`, `stance`, `fatigue`, `suppression`, `morale`, `equipment`, and `wounds`. `morale::shooter_modifiers` fills them:

- **Units without morale** use `moving` only (legacy behaviour), plus wounds and a fixed bayonet.
- **Units with morale** add suppression and exertion factors, Shaken and Pinned multipliers, and stance:
  - calm prone steadies aim, but a Pinned soldier does not get the prone bonus;
  - kneeling and resting in cover steady aim, taking the better of the two.

New situational effects plug into this product without changing the dispersion model.

### 4. Traced 3D shots

Each shot is one straight ray:

- **Origin:** the muzzle at the shooter's ground height plus the spec's `muzzle_height`. Emplaced mounts use their own muzzle height.
- **Aim and error:** the ray aims at a point and height above ground on the target. It is deflected by a horizontal and a vertical angular error drawn from `N(0, sigma²)` (Box–Muller).
- **Length:** it stops at the weapon's `max_range` or the map edge.

The first hit along the ray stops it, checked against:

- living soldier cylinders of any faction except the shooter (ties go to the lower ID);
- obstacles at their height;
- the ground (crests and terrain);
- vegetation, which stops the round with a per-metre probability inside the canopy, using one exponential budget per shot.

Rounds do not drop, ricochet, or penetrate. A struck soldier's hit height feeds hit zones (ADR 0023). Bodies the ray passed close to before it stopped are near misses for suppression (ADR 0014). A body behind whatever stopped the round is never a near miss.

### 5. Grenades

A thrown grenade lands at the aim point plus a 2D normal offset with `sigma = sigma_angular × throw distance` (catalog `throw_dispersion_moa`, 360 MOA by default). Lobbed throws do not collide in flight. A landing point inside an obstacle cell is pulled back to the obstacle face on the thrower's side. Fragments reach a victim if a line from 0.3 m above the landing point to any of the victim's body sample heights is clear of obstacles and ground. Vegetation does not block fragments.

### 6. Randomness and cost

- **Randomness:** all draws come from the battle's seeded SplitMix64 stream, during execution only, never in decisions. The same scenario and seed give the same shots.
- **Cost:** tracing reuses the map's grid break points and `SpatialGrid::query_segment` and allocates nothing per shot.

## Consequences

- Cover, exposure, crests, vegetation, and friendly bodies in the line of fire all come from geometry. Friendly fire is possible by construction.
- Weapon data stays a property of the weapon. Training and situation live only in the shooter term, which ADR 0026 makes time-dependent (aiming) for soldiers with an aiming skill.
- Ranges and dispersion values were calibrated for the current small grids. Kilometre-scale recalibration is open (ADR 0012).

## Tests

- **Unit tests in `dispersion.rs`:**
  - the MOA conversion;
  - the 50% circle convention (analytic and sampled);
  - quadrature (3 ⊕ 4 = 5) and modifiers that scale only the shooter term;
  - deterministic Box–Muller draws.
- **[tests/ballistics.rs](../../crates/sim-core/tests/ballistics.rs):** traced shots against bodies, obstacles, ground, and vegetation; dispersed grenades; bounded impact events.
