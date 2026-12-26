# ADR 0023: Two-Layer Wound and Combat Fitness Model

- **Status:** Accepted (approved 2026-12-04; Q1 = shorter 1.5 m buddy stabilization range, Q2 = Yes `ResultReason::Elimination`)
- **Amended by:** [ADR 0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §1–§2 (owner-approved first-hit trauma table; self-aid and buddy stabilization are a timed 5 s field dressing, not instant)
- **Target phase:** Sprint F Phase 28 (simulation, snapshots & UI; Checkpoint 3) & Phase 31 (schema v7 starting fitness/illness hooks)
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0015](0015-melee-and-the-bayonet-charge.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0020](0020-objective-zones-and-territorial-victory.md)

## Context

Today `Vitals` holds flat `{ hp: 100.0, max_hp: 100.0 }`: a single `55`-damage rifle round leaves a soldier at `45 HP` fighting at full accuracy and speed (until `fallback_hp` triggers), and a second shot kills them outright — there is no distinction between **walking wounded**, **incapacitated WIA** (survives battle if stabilized), and **KIA**, no bleeding, no physical hit-zone difference for prone soldiers or future 1915+ steel helmets, and no unified readiness metric that couples combat trauma with non-battle attrition (malnutrition, dehydration, dysentery, chronic stress) for future campaigns.

At the same time, we explicitly want **no organ-level micromanagement**: soldiers stay fast, readable, deterministic, and within the existing `COMPACT_UNIT_BYTES = 72` binary snapshot stride.

## Decision

### 1. Opt-in `WoundSpec` on `UnitSpec`

Mirroring `MoraleSpec` (ADR 0014), add `pub wounds: Option<&'static WoundSpec>` to `UnitSpec`:
- **Active (`Some(&STANDARD_WOUNDS)`)** on all production unit specs (`infantry`, `fr-infantry-1914`, `de-infantry-1914`, `fr-officer-1914`, `de-officer-1914`, and Sprint F MG crew specs).
- **Disabled (`None`)** on `#[cfg(test)]` legacy test dummies (`test-dummy`, `test-scout`), keeping small-arena legacy unit tests unaffected.

### 2. Layer 1 — Unified Condition / Fitness (`0.0..=100.0`)

`Vitals` tracks `condition: f64` (`0.0..=100.0`, default `100.0`, optionally seeded per soldier via `UnitPlacement.starting_condition` in schema v7):

- **Degraded by:**
  - Direct combat trauma (wound impacts and active bleeding).
  - Sustainment deficits (food/water `< 25` add gradual condition drain beyond immediate `needs_factor`).
  - Optional non-battle condition tag (`NonBattleCondition::{Dysentery, Exhausted, ChronicStress}` on `UnitPlacement` for scenario/campaign hooks: caps starting/effective condition ceiling and adds mild exertion/hydration drain without special-case UI clutter).
- **Effects on performance (smooth, no sudden cliffs for walking soldiers):**
  - **Stamina ceiling:** effective exertion cap scales smoothly with `condition` (low-condition soldiers wind faster during charges and long runs).
  - **Movement speed factor:** `1.0 - 0.30 * (1.0 - condition / 100.0)` (down to `0.70×` when severely degraded).
  - **Aim steadiness (dispersion):** feeds `ShooterModifiers` (`1.0 + 0.60 * (1.0 - condition / 100.0)`).
  - **Collapse check:** if `condition` drops to `0.0` while `LightlyWounded`, the soldier collapses to `Incapacitated` (WIA); if `condition` drops to `0.0` while `Incapacitated` and still bleeding, the soldier bleeds out to `Killed` (KIA).
- **Legacy `hp` compatibility:** While `wounds.is_some()`, `vitals.hp` mirrors `condition` for `Healthy` / `LightlyWounded` (and `0.0` only for `Killed`; `Incapacitated` retains its positive `condition` while `can_act() == false`), so existing UI health bars and `fallback_hp` doctrine thresholds continue to mean *"withdraw at or below X% condition"*.

### 3. Layer 2 — Discrete Injury States & Physical Hit Zones

```rust
pub enum InjuryState {
    Healthy,        // Full combat capability
    LightlyWounded, // Walking wounded: fights through injury with speed/aim/exertion penalties
    Incapacitated,  // WIA: down & combat-ineffective; bleeds slowly until stabilized; survives battle
    Killed,         // KIA: dead (Behavior::Dead)
}

pub enum HitZone {
    Head,
    Torso,
    Limb,
}
```

#### Physical hit-zone determination (`crates/sim-core/src/wounds/zones.rs`)

- **3D firearm hits:** Extend `ballistics::ShotTrace` with `hit_height_above_ground: Option<f64>` computed directly from `(ray.z0 + ray.dz_total * t_lo) - ground_height(impact)` at zero extra raycast cost.
  - Standing (`body_height = 1.75 m`): `z_frac = hit_height / body_height`:
    - `z_frac >= 0.88` (`>= 1.54 m`) → `Head`
    - `0.40 <= z_frac < 0.88` (`0.70..1.54 m`) → `Torso`
    - `z_frac < 0.40` (`< 0.70 m`) → `Limb`
  - Prone (`body_height = 0.45 m`): soldier presents head/shoulders/torso toward incoming fire; `z_frac >= 0.80` → `Head`, `0.25 <= z_frac < 0.80` → `Torso`, `< 0.25` → `Limb` (plus partial cover intercepts lower body geometry physically!).
  - **Future helmet hook (1915+):** `WoundSpec` / unit gear reserves `head_armor_factor: f64` (`0.0` for 1914 cloth caps; 1915 Adrian / 1916 Stahlhelm reduce head trauma/KIA chance cleanly later).
- **Grenade blasts & melee strikes:** Resolve `HitZone` deterministically from seeded battle RNG (`Head 15% / Torso 50% / Limb 35%` for blasts; `Head 20% / Torso 50% / Limb 30%` for melee).

#### Trauma & state transition table (calibrated Phase 28 1914 rifle `55` base damage)

Scale incoming damage `d` relative to `REF_DAMAGE = 55.0` (`severity = d / 55.0`), combined with hit zone, repeat-hit escalation, and seeded RNG rolls:

| Hit zone | Condition loss (`d = 55`) | First-hit probabilities (from `Healthy`) | Repeat / wounded escalation | Bleeding rate (cond/s) |
| --- | ---: | --- | --- | ---: |
| `Head` | `60–90` | `40%` `Killed` (KIA), `45%` `Incapacitated` (WIA), `15%` `LightlyWounded` | `+25%` KIA if already wounded | `0.70 / s` (WIA), `0.45 / s` (Light) |
| `Torso` | `28–46` | `4%` `Killed` (KIA), `14%` `Incapacitated` (WIA), `82%` `LightlyWounded` | `+20%` KIA / `+56%` WIA on repeat torso hit while wounded | `0.35 / s` (WIA), `0.15 / s` (Light) |
| `Limb` | `18–30` | `1%` `Killed` (KIA), `12%` `Incapacitated` (WIA), `87%` `LightlyWounded` | `+5%` KIA / `+32%` WIA if already wounded | `0.18 / s` (WIA), `0.08 / s` (Light) |

*(Calibration note, Phase 28: first-hit torso trauma was tuned from the draft 70% instant knockout down to 18% instant knockout + sharp repeat-hit escalation, with realistic battlefield-minute bleeding rates, so small-unit medical/fallback doctrines remain observable across 7/7 cross-seed `doctrine_suite` checks while 1914 platoon engagements produce an authentic ~2.1× WIA:KIA ratio and meaningful walking wounded.)*

- **Lightly Wounded (`Walking Wounded`) penalties:** additional `0.85×` movement speed, `+25%` dispersion, `+30%` exertion rate, immediate morale shock (smaller than incapacitation), and slow bleeding until treated.
- **Incapacitated (`WIA`):**
  - `Unit::can_act() == false`, `Unit::is_combat_effective() == false`, `Behavior::Incapacitated`.
  - Excluded from active enemy targeting (`perception.rs`), spatial combat queries (`is_present()` keeps them visible on the ground for friendly stabilization/display while `can_act()` gates enemy targeting and objective capture — zero WIA soldiers can hold an objective!).
  - Bleeds slowly (`bleeding_rate` per second) toward `condition == 0.0` (KIA) unless stabilized.
  - **Self-aid & buddy field-dressing stabilization:**
    - `LightlyWounded` soldiers obey existing `MedicalDoctrine` (`OutOfContact` / `LowHealth`) to stop bleeding and restore `+15` condition (`field-dressing`) or `+25` (`medical-supply`).
    - A `Healthy` or `LightlyWounded` ally out of contact within `1.5 m` carrying a spare dressing may stabilize an unstabilized `Incapacitated` comrade (stops bleeding so they survive the battle as **WIA** instead of dying as **KIA** — deterministic, no pathfinding spam!).
    - *Amendment (23 December 2026, [#163](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/163), [#164](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/164)):* "out of contact" means a lull, as for a magazine top-up (ADR 0016 §3): no fire on him and, for 10 s, nobody fired at, seen or reported. An enemy who has ducked for a moment no longer counts. A Broken man does not start to bandage himself; he only broke it off again on the next tick.
    - *Amendment (26 December 2026, decided by the owner):* this replaces Q1's "opportunistic only". An idle man now walks up to 10 m to a bleeding comrade, and the wounded man's own dressing is used first. See the amendment of the same date, "seeing to the wounded", in [ADR 0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md).

### 4. Victory, Results & Compact Snapshot Compatibility

- **Results (`FactionResult`):**
  - Keep `survivors` (combat-capable / `can_act()`), `casualties` (`kia + wia + surrendered`), `surrendered`, `fled`.
  - Add additive fields (`#[serde(default)]`): `kia: u32`, `wia: u32` (incapacitated survivors), `walking_wounded: u32` (living `LightlyWounded` still on feet).
  - Victory semantics (`results.rs`): `Incapacitated` soldiers are neither living combatants (`can_act()`) nor combat-effective (`is_combat_effective()`), so a side whose last soldiers are all `Incapacitated` loses cleanly (by `Elimination` if all are KIA/WIA, or `Rout` if only Broken/Surrendered remain).
- **Compact binary snapshot (`COMPACT_UNIT_BYTES = 72` unchanged!):**
  - Bytes `16..24` (`hp: f64`): carries `condition` (`0.0..=100.0`).
  - Byte `68` (`behavior`): adds `Behavior::Incapacitated = 13`.
  - Byte `71` free upper bits:
    - Bits `4..5`: `InjuryState` (`0 = Healthy`, `1 = LightlyWounded`, `2 = Incapacitated`, `3 = Killed`).
    - Bit `6`: `bleeding` flag (`1` when unstabilized bleeding > 0).
    - Bit `7`: reserved for ADR 0022 `crewing_mount` flag.
- **Full / inspected snapshot (`UnitSnapshot` & `UnitContactsUpdate`):**
  - Add optional `vitals: Option<WoundSnapshot>` (`condition`, `injury`, `bleeding`, `stabilized`, `last_hit_zone`, `non_battle_condition`) — gated by fog-of-war privacy for enemy units just like `morale` and `weapon` (unseen/private enemy wound telemetry never leaks; only visible incapacitated/dead posture shows externally).

## Consequences

- **Positive:** Authentic WW1 casualty ratios (~2–3× WIA to KIA instead of binary 2-hit death), meaningful walking wounded, physical value for prone cover and future steel helmets, zero increase in compact binary bandwidth, and campaign-ready KIA/WIA/fitness hooks.
- **Checkpoint 3 impact:** Replacing flat 55/100 HP damage changes battle outcomes and `crates/sim-bench/fingerprints.json`. Phase 28 stops at Checkpoint 3 with full before/after `npm run report:doctrine` and `report1914` tables before updating `fingerprints.json`.

## Open Questions

1. **Buddy stabilization scope in Sprint F:** Should buddy field-dressing stabilization be opportunistic-only when an out-of-contact soldier is already within `2.5 m` of a bleeding WIA comrade (recommended — zero extra pathfinding cost and no soldiers wandering off mid-firefight), or should soldiers actively walk over to treat fallen squadmates? *(Recommended: **opportunistic within `2.5 m` when out of contact**, plus self-stabilization for `LightlyWounded` and a brief self-bandaging chance for `Incapacitated` soldiers carrying a field dressing.)*
2. **WIA elimination vs. rout reason:** When a faction's last remaining living soldiers are all `Incapacitated` (WIA, zero KIA left standing, zero routed), should `ResultReason` be `Elimination` (whole force put out of action) or `Rout`? *(Recommended: **`Elimination`** — all soldiers are casualties (`KIA + WIA`), distinct from `Rout` where able-bodied men fled or broke.)*
