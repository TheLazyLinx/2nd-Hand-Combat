# ADR 0009: Two-Term Angular Dispersion and Traced Shots

- **Status:** Accepted (human decision, 28 November 2026 sprint planning)
- **Target phase:** 9
- **Related:** [IMPROVEMENT_PLAN.md](../../IMPROVEMENT_PLAN.md), [TERRAIN.md](../../TERRAIN.md), [INVENTORY.md](../../INVENTORY.md), [ADR 0003](0003-fire-on-the-move-doctrine.md)

## Context

A rifle shot currently hits when one seeded roll is below `hit_chance × exposure × moving_fire_multiplier` (`0.7 × …`). Range has no effect: a shot at 2 m and a shot at 12 m are equally likely to hit. A miss has no location, so it cannot hit anyone else, strike cover, or feed a later suppression model.

The long-term direction includes artillery, machine guns, and air platforms with engagement ranges of several kilometres, and soldier state (fatigue, suppression, morale) that should change how well a soldier shoots. Those effects need a shared, physically meaningful accuracy model rather than a growing list of hit-chance multipliers.

## Decision

### Two dispersion terms, combined in quadrature

Every shot has an angular dispersion built from two independent terms:

1. **Weapon term** (`WeaponSpec.dispersion_moa`): the mechanical spread of the weapon and ammunition. Static per weapon.
2. **Shooter term**: the soldier's error at the moment of firing. `UnitSpec.marksmanship_moa` multiplied by the product of situational modifiers. This sprint applies only the moving modifier (`moving_fire_multiplier`, re-specified as a shooter-term dispersion multiplier and still `1.0`). Stance, fatigue, suppression, and morale modifiers are reserved slots for later phases and must plug into this same product.

Per axis, `σ_total = √(σ_weapon² + σ_shooter²)`. Terms are never added linearly. For rifles the shooter term dominates; for indirect fire both terms matter.

### Convention

- `1 MOA = π / 10 800 rad` (≈ 2.909 cm at 100 m).
- A catalog MOA value is the **diameter of the circle expected to contain 50% of shots**. For a circular normal distribution with per-axis standard deviation σ, that diameter is `2 × 1.1774 σ`, so `σ_axis = moa_rad / 2.3548`.
- Horizontal and vertical errors are drawn independently from the battle's seeded RNG (Box–Muller over the existing stream), two draws per shot, in unit-ID order.

### Shots are traced, not rolled

1. **Aim point:** the horizontal centre of the target's body at the vertical centre of its currently visible span (from the existing target sample heights).
2. **Muzzle:** the shooter's position at `UnitSpec.muzzle_height`.
3. **Line of fire:** the muzzle-to-aim direction rotated by the drawn horizontal and vertical errors, traced in 3D until it reaches `WeaponSpec.max_range` or leaves the map.
4. **Collision order:** the first hit along the line wins, among:
   - any living soldier's body (`UnitSpec.body_radius`, `UnitSpec.body_height`), regardless of faction, excluding the shooter;
   - obstacles (existing rectangular solids with heights);
   - the ground heightfield;
   - vegetation: segments below a surface's vegetation height roll a seeded stop chance per metre travelled (`SurfaceDefinition.vegetation_stop_per_metre`).
5. **Damage:** a soldier hit takes the weapon's damage, whether or not they were the intended target. Friendly fire is therefore possible.

`exposure` no longer multiplies hit chance. Partial cover now works geometrically: rounds strike the wall. Exposure remains in use for aim-point selection and for decisions.

Effective range (`WeaponSpec.range`, used by decisions and target selection) and maximum trace range (`WeaponSpec.max_range`) are separate fields.

### Grenades follow the same rule

- The landing point is the aim point plus a 2D normal offset with `σ = (throw term ⊕ shooter term) × throw distance`. Throws are lobbed and do not collide with obstacles in flight this phase.
- Fragments damage every soldier within the blast radius, of any faction, when the segment from a point 0.3 m above the landing point to any of the soldier's body sample heights is clear of obstacles and ground.
- The existing doctrine safety check still evaluates the intended aim point. A real miss can now hurt allies, which is intended.

### Impact events

Each shot and blast records a bounded impact event (tick, shooter ID, origin, impact point, and what was hit: soldier and whether friendly, obstacle, ground, vegetation, or max range). Events cross to the browser with snapshots so the renderer can draw tracers and impacts. They are the input for suppression in the next sprint, and the hook for future terrain damage. Terrain does not change state this phase; damaged trees and cover remain future work ([DREAM_GOALS.md](../../DREAM_GOALS.md)).

## Consequences

- Range falloff, friendly fire, rounds stopping in cover, and impact locations emerge from one model, and later modifiers combine with physical meaning.
- **Outcome fingerprints will change.** This is a doctrine-meaning change and requires human approval with before/after doctrine reports (checkpoint 3).
- **Calibration is provisional.** One world unit is one metre ([TERRAIN.md](../../TERRAIN.md)) while current weapon and spotting ranges (12 m and 14 m) and maps (≤ 128 m) are far shorter than real engagements. At these distances realistic dispersion hits almost every exposed target. `marksmanship_moa` and `dispersion_moa` are tuned so the standard doctrine suite remains discriminating, and are recorded as provisional until the world-scale decision lands (Phase 13).
- One 3D grid traversal per shot. It reuses the Phase 1 ray kernel and must stay within [ADR 0001](0001-performance-targets.md) targets at 8 v 8; company-scale cost is measured, not gated.
- Wire types change (impact events, catalog fields). Regenerate TypeScript types. Scenario `schemaVersion` does not need to change, because these are catalog and snapshot fields, not scenario fields.

## Open Questions

- Systematic error shared by a burst or salvo (bias) versus per-round dispersion. Needed for machine-gun beaten zones and artillery adjustment. Leave a place for a per-engagement bias term without implementing it.
- Bullet drop and time of flight for long-range weapons. To be added as additional error terms or a ballistic arc once ranges grow.
- Hit location, penetration through soft cover, and over-penetration.
