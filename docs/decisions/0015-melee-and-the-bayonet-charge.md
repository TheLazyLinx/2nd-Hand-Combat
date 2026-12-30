# ADR 0015: Melee and the Bayonet Charge

- **Status:** Accepted (approved 2026-11-29)
- **Target phase:** Sprint D Phase 15
- **Amended by:** [ADR 0017](0017-officer-sidearms-blades-and-weapon-switching.md) §8 (reach derived from real weapon dimensions instead of hand-set `reach_m`)
- **Related:** [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [INVENTORY.md](../../INVENTORY.md)

## Context

All combat today is ranged: traced rifle shots and dispersed grenades. In August 1914 attacks were pressed home with the bayonet, but most charges were decided **before contact**: the defenders broke, or the attackers went to ground under fire. Melee therefore depends on morale (ADR 0014), and the charge is mainly a morale event that sometimes ends in a short close-quarters contest.

Constraints carried forward: legacy fingerprints frozen; one action per soldier per tick; simultaneous damage; battle RNG only, in ID order; no unseen-enemy leaks; point-blank fire goes through the normal ballistics.

## Decision

### 1. Equipment and specs

- `MeleeSpec { reach_m, strike_seconds, damage, attack, defence }` (all `// Provisional`). `reach_m` is the **edge-to-edge** striking distance: centre distance minus both `body_radius` values.
- `WeaponSpec.melee: Option<MeleeSpec>` is the weapon used without a bayonet (rifle **butt stroke**: shorter reach, less damage).
- A bayonet is a stowed inventory item (new `ItemCategory::Bayonet`) with a `BayonetSpec { melee: MeleeSpec, fix_seconds, shooter_multiplier }`. `WeaponSpec.compatible_bayonets: &'static [ItemId]` lists which bayonets fit.
- `WeaponState.bayonet: Option<ItemId>` records a fixed bayonet. A fixed bayonet keeps its weight but releases its stowed volume, and the change respects capacity atomically, like other item transitions. The fixed bayonet's `MeleeSpec` replaces the butt stroke, and its `shooter_multiplier` (slightly above `1.0`) applies to the shooter term through a new `ShooterModifiers.equipment` slot (`1.0` for legacy).
- The legacy `rifle` has `melee: None` and no compatible bayonets, so legacy units never strike, never charge, and never change fingerprints. A unit with no melee spec that is attacked defends with `unarmed_defence`.

### 2. Fixing the bayonet

`Action::FixBayonet` is a timed action. It sets the action cooldown to `fix_seconds`, during which the soldier can take no other action (no fire, strike, item use, or grenade). It may keep moving at its current, non-charge speed. Policy (`Doctrine.bayonet`):

| Policy | Meaning |
| --- | --- |
| `never` | Never fixes; melee uses the butt stroke. |
| `onCharge` (default) | Fixes when a charge is triggered, then starts the charge run. |
| `fixed` | Starts the battle with the bayonet fixed (pre-battle preparation, no in-battle action). |

### 3. Engagement and initiative

- During the combat stage (post-movement positions), each living, present, non-surrendered unit with a hostile within reach finds its **melee opponent** with a spatial radius query: the nearest hostile within its own reach, ties broken by lower ID. A unit is **in melee contact** when any such hostile is within `max(own reach, that hostile's reach)`. In-contact units get `Behavior::Melee` and hold position unless their intention is falling back.
- `MeleeState { opponent, strike_cooldown, contacts_last_tick }` is stored on the unit.
- **Initiative:** when A and B become each other's **new** opponents in the same tick, the shorter-reach side's strike cooldown is raised to at least `initiative_delay_seconds`. With equal reach, the higher-ID unit is delayed. A pairing that is new for only one side delays nobody.

### 4. Contest

- `Action::Strike { target_idx }`. In melee contact, action priority becomes:
  1. **Point-blank fire**: if a round is loaded (ADR 0016; ammunition available for no-magazine weapons) and the weapon cooldown is ready, fire at the opponent through the normal `trace_shot`.
  2. **Strike**, if the strike cooldown is ready.

  Medical, food, water, and grenade actions are not selected while in melee contact.
- Strike success: `p = A / (A + D_eff)`, where
  - `A = attack × skill × exertion_f × morale_f × wound_f × charge_f`
  - `D = defence × skill × exertion_f × morale_f × wound_f × prone_f`
  - `exertion_f = 1 − melee_exertion_penalty × exertion / 100`; `morale_f` Steady `1.0`, Shaken `0.8`, Pinned `0.7`; `wound_f = 0.5 + 0.5 × hp / max_hp`
  - `charge_f = charge_impact_bonus` on the attacker's first strike after it arrives while Charging, else `1.0`; `prone_f = prone_melee_defence` when the defender is prone, else `1.0`
  - `D_eff = D / N`, where `N ≥ 1` is the number of hostiles whose current opponent is the defender (**outnumbering**)
  - `skill = UnitSpec.melee_skill` (default `1.0`); units without morale use Steady and zero exertion
- One uniform draw per strike from the battle RNG, inside the existing per-unit action loop in unit-index (= ID) order. A success queues `damage` into the **same simultaneous damage pass** as shots and blasts, so two soldiers can kill each other in the same tick, and lethal damage still beats same-tick healing.
- Strikes are recorded as bounded impact events with a new `ImpactSource::Melee` so the renderer can show them without computing them. The fog-of-war origin rules (ADR 0011) apply unchanged.

### 5. Disengaging

If unit U was inside enemy E's reach at the end of the previous tick's combat, moved this tick, and is now outside E's reach, then E gets **one free strike** at U this tick. It ignores E's strike cooldown, uses the normal contest with `N = 1`, and **replaces** E's selected action for the tick, which keeps one action per tick. If several units disengage from E at once, E strikes the lowest-ID one.

### 6. Firing into a melee

Not special-cased. Third-party shooters use normal target selection and `trace_shot`, so rounds can strike friendly bodies in or near the melee ("misses are real"). Point-blank fire by a participant is also traced and can hit a friend standing behind the opponent.

### 7. Surrender in melee

A Broken unit in melee contact surrenders (ADR 0014) instead of fighting.

### 8. The charge (doctrine, schema v5)

- `Doctrine.charge_distance: f64` (metres; `0` = never). Default **`0`**, so the default doctrine keeps today's behaviour. Bounds go in `doctrine_rules()` (provisional `0–200`, step `1`). `Doctrine.bayonet: BayonetPolicy`, default `onCharge`.
- **Trigger** (decision stage): the unit is Steady or Wary (ADR 0014, amendment of 30 December 2026), has a melee-capable weapon, has `exertion ≤ charge_max_start_exertion`, and the remembered position of its nearest **known** (`Seen` or `Reported`) hostile is within `charge_distance`. Shaken, Pinned, Broken, and Surrendered units never start a charge (enforced by the morale gate).
- **Execution:** `Behavior::Charging`. If the policy is `onCharge` and no bayonet is fixed, the unit fixes it first, then runs at `UnitSpec.charge_speed_multiplier` × its normal speed on a `Fastest` route toward the target's latest known position. It does not fire or throw, which overrides `fire_while_moving`. Exertion builds at `exertion_charge_per_second / load_factor`.
- **Winded:** once `exertion ≥ charge_winded_exertion`, the charge continues at normal (×1.0) speed rather than ending, so long charges arrive later and more tired (weaker melee factors, more time under fire). With the provisional values and the 1914 loadout (`load_factor ≈ 0.80`), a charge started at the walking ceiling (30) becomes winded after ~21 s, about 65 m at `1.4 × 2.2 m/s`. So `chargeDistance` 80 vs 30 is a real trade-off.
- **Ends** on melee contact (→ `Melee`), on losing the target (no known hostile within `1.5 × charge_distance`), or on becoming Pinned or Broken.
- `UnitSpec.charge_speed_multiplier` is `1.0` for legacy infantry, which cannot charge anyway.

### 9. Shock check

- **Defender test.** A morale-enabled defender that is not Broken or Surrendered, with at least one **Seen** hostile in `Behavior::Charging` within `shock_range`, tests on first entry and then at most once per `shock_check_interval_seconds` while that holds:
  - `hold = morale / 100 − suppression / 200 + leader_bonus (if leadership) + cover_bonus (if in cover) + numbers_per_unit × clamp(friends − chargers, −numbers_cap, numbers_cap) − 0.2 × (discipline − 1)`
  - `friends` = present, unbroken friendly units within `cohesion_radius`; `chargers` = Seen charging hostiles within `shock_range`.
  - Roll `u`. The defender holds if `u < max(hold, 0.05)` (amendment of 30 December 2026 below). Otherwise it breaks: morale is lowered to `broken_below − 1`, and the ADR 0014 surrender check runs immediately (cornered → Surrendered).
- **Attacker test.** A Charging unit that receives a friendly-casualty morale event (ADR 0014) tests `go_on = morale / 100 − suppression / 200 + leader_bonus`. On failure it goes to ground: suppression is raised to at least `pinned_above`, which ends the charge with the unit Pinned and prone.
- **Determinism:** both tests roll in the morale stage, in unit-index order, after events are consumed and before states latch. These are the only RNG draws in the morale stage.
- **No-leak:** only **Seen** chargers count. A charging unit's behaviour is visible state of a currently observed unit. Reported contacts carry no behaviour and never trigger a shock check.

### 10. Wire contract

New `Behavior` variants `charging` and `melee` (compact codes `11`, `12`), `BayonetPolicy`, `ItemCategory::Bayonet`, `ImpactSource::Melee`, and the doctrine fields `chargeDistance` and `bayonet`, which are part of the **single schema v5 bump** (needs approval). Every new type gets serde and ts-rs attributes, a `ts_export_tests` entry, and `npm run gen:types`. The compact stride is unchanged.

### 11. Provisional constants (all `// Provisional`, in `definitions.rs`)

| Constant | Value | Constant | Value |
| --- | ---: | --- | ---: |
| `initiative_delay_seconds` | 0.6 s | `charge_impact_bonus` | 1.3 |
| `unarmed_defence` | 0.3 | `prone_melee_defence` | 0.6 |
| `melee_exertion_penalty` | 0.5 | `exertion_melee_per_second` | 4.0 |
| `exertion_charge_per_second` | 2.5 | `charge_max_start_exertion` / `charge_winded_exertion` | 60 / 95 |
| `shock_range` (1914) | 50 m | `shock_check_interval_seconds` | 5 s |
| `leader_bonus` / `cover_bonus` | 0.15 / 0.10 | `numbers_per_unit` / `numbers_cap` | 0.05 / 4 |

Test-only specs, scaled to the ≤ 32 m test maps: `shock_range 6 m`; test bayonet `MeleeSpec { reach 1.6, strike 1.2 s, damage 50, attack 1.0, defence 1.0 }`, `fix_seconds 4.0`, `shooter_multiplier 1.05`; test butt stroke `{ reach 0.9, strike 1.0 s, damage 30, attack 0.8, defence 0.9 }`. The 1914 values are in ADR 0016.

### 12. Implementation clarifications (Sprint D Phase 15)

These record how the accepted decision was built; none reverses it.

- **Bayonet volume:** a fixed bayonet stays in stowed inventory accounting (weight and volume). Releasing its stowed volume when fixed is deferred; it changes no current outcome because no action depends on the freed volume.
- **Who is in contact:** only units whose held weapon has a `MeleeSpec` get melee contact state. A unit without one, standing next to an enemy, keeps its normal behaviour and defends with `unarmed_defence` if struck.
- **`shock_range`** is scale-dependent, so it lives in `MoraleSpec` (test `6 m`, 1914 `50 m`), not in the scale-independent `MELEE` constants.
- **Surrender timing:** the cornered check (including melee contact) is evaluated every stage, and a unit that breaks and is cornered in the same stage surrenders at once, as §9 intends.
- **Strikes** reveal the striker like firing does, and missed strikes are recorded as `ImpactKind::Parried`.
- **Hold and the charge:** the `hold` mission filter lets a charge leave the post, so a holding unit with `chargeDistance > 0` can counter-charge and then returns to its placement.
- **Working the bolt does not stop a thrust (24 December 2026):** §4 gives a man the strike whenever its cooldown is ready, but the shared action cooldown also held it back while he worked his bolt. He now leaves the bolt and strikes. A reload, fixing a bayonet, or a dressing still keeps his hands.
- **Outreached (24 December 2026):** a man in contact only because the enemy's reach is longer than his own has no opponent to strike, and he used to do nothing at all, loaded rifle or not. He now fires point-blank at the nearest hostile who reaches him (`MeleeState::outreached_by`). With no round loaded he steps in until he can strike ([#192](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/192)); a reload already begun is finished first.

### Amendment: a steady defender holds for certain (30 December 2026)

- **Problem:** the defender's chance to hold was capped at 0.95, and he was tested again every 5 s for as long as he saw a man charging within 50 m. In the second battle of *The Cottages*, with each French squad split between the cottages and the line in front of them, 50 of 75 men who broke this way did so at the cap: Steady men, their leader and friends beside them, facing one charging German. Once out of cover, 82% of all who broke were killed or incapacitated, against 24% of the rest.
- **Rule:** a defender whose `hold` is 1 or more always holds. Below that nothing changes, and even a hopeless man stands one time in twenty. The attacker's test keeps its cap (`shock_max_go_on`, 0.95).
- **Measured** on the same seeds before and after, together with the wear rule of the same date (ADR 0014). In that defence (24 battles) French breaks fall from 186 to 36, surrenders from 22 to 4 and deaths from 315 to 256. This rule alone gives 44, 6 and 246. French wins of 40 go from 24 to 20 at *La Ferté*, from 19 to 14 in the *Encounter* and stay at 32 at *The mill hamlet*. *Bois-le-Comte* and *Château-Bois* (10 each) remain German wins.
- **Tried and dropped:** testing a man only once per charge. Breaks fell only to 127, and French wins in the *Encounter* fell from 6 to 2 of 10.
- **Tests:** `morale/system/shock_tests.rs`.
- **Owner decision:** 30 December 2026.

## Consequences

- Charges are mainly morale contests, and melee is a short, deterministic, outnumbering-sensitive contest that reuses the existing action, cooldown, and damage machinery.
- Melee logic lives in a new `melee.rs` (contact detection, pairing, contest, free strikes). `combat.rs` only calls into it and keeps owning the simultaneous damage pass.
- Legacy battles never create a melee pairing or charge, so they do no melee work and draw no extra RNG.

## Required tests (Sprint D Phase 15 checklist)

Longer reach strikes first in a new pairing; two attackers against one defender: the lone defender loses ≥ 80% over 10 seeds; disengaging grants a free strike; point-blank fire can hit a friendly unit (statistical); fixing takes `fix_seconds` and blocks other actions; `chargeDistance` X vs 0 observable difference; Steady defenders with their leader hold more often than Shaken leaderless ones (≥ 80% over 10 seeds); melee is deterministic for the same scenario and seed.

## Open Questions

- **Group charge:** whether an acting leader's charge should pull nearby Steady members into it (it is triggered per soldier for now). This may fit better with Officer-mode orders.
- Whether to model unfixing the bayonet to recover its shooting penalty.
- Whether point-blank fire should outrank striking for every weapon, or be a `MeleeSpec` choice.
