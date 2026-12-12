# ADR 0029: Five-Man MG Crews, Setup Pacing, and Cyclic-Rate Bursts

- **Status:** Accepted (plan accepted by the owner 12 December 2026, phase H2 of [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md); five-man crews owner-approved the same day). Changes 1914 outcomes (*La Ferté*, *Château-Bois*); the owner approved them at Checkpoint 3 on 12 December 2026, with no `fingerprints.json` change.
- **Amends:** [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md): §1's setup and pack times, burst cadence, jam and heat accounting; §5's "every round in a burst" now spreads over ticks. Proficiency rules (§3), mount states and orders are unchanged.
- **Related:** [ADR 0028](0028-1914-sidearms-carbine-binoculars-and-ncos.md) (Pistole 08, Berthier, binoculars), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) §4 (gun laying and ranging), [ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md) (friendly reticence)

## Context

A heavy-MG team was three pistol-armed men. Setting the gun up took 5–6 s, and a whole burst of 5–6 rounds was fired within one 50 ms tick. The gun did not check during the burst whether the gunner, the target or the feed was still there. Historical crews were four to five men, a sled- or tripod-mounted gun weighing 51–62 kg took far longer to set up, and the guns fired at a cyclic rate of 400–600 rounds a minute.

## Decision

### 1. Five-man teams (`definitions/ww1/mg_crews.rs`)

| Role | German MG 08 team | French St-Étienne team |
| --- | --- | --- |
| Leader | `de-mg-leader-1914` *Gewehrführer*: Pistole 08, 24 rds, binoculars, dressing, rations; NCO steadiness | `fr-mg-leader-1914` *chef de pièce* (caporal): Mle 1892 revolver, 24 rds; NCO steadiness |
| Gunner | `de-mg-crew-1914`: P08, 24 rds, 250 × 7.92 mm; `HeavyMg` | `fr-mg-crew-1914` *tireur*: revolver, 24 rds, 144 × 8 mm Lebel strips; `HeavyMg` |
| Loader | `de-mg-crew-1914` (helper) | `fr-mg-crew-1914` *chargeur* |
| No. 4 | `de-mg-ammo-1914`: P08, 24 rds, 500 × 7.92 mm | `fr-mg-aide-1914` *aide-chargeur*: Berthier, 144 × Lebel; `HeavyMg` |
| No. 5 | `de-mg-ammo-1914` | `fr-mg-ammo-1914` *pourvoyeur*: Berthier, 288 × Lebel |

- Every German crewman carries the Pistole 08 (IR 63). Close protection comes from the infantry the gun supports, not from rifles in the crew.
- The Berthier for the French *aide-chargeur* and *pourvoyeur* is **provisional** until a source confirms *mousqueton* issue to MG crews (ADR 0028 §2).
- The team leader leads the squad's group and does not serve the gun. Casualties pass the gun down the existing ADR 0022 takeover order: trained men first, then the nearest, so a French gun goes to its *aide-chargeur* before an untrained man.
- `DE_MG_TEAM` and `FR_MG_TEAM` are the role lists used by the built-in scenarios (`mg_teams1914.rs`) and the squad templates (`squads.rs`). The ADR 0022 unit IDs keep their meaning as gunner/loader.

### 2. Setup, pack and pivot (`mounts/spec.rs`, provisional)

| Gun | Setup | Pack | Pivot |
| --- | --- | --- | --- |
| MG 08 (*Schlitten*) | 30.0 s (was 6.0) | 25.0 s (was 5.0) | 4.0 s |
| St-Étienne (tripod) | 25.0 s (was 5.0) | 20.0 s (was 4.0) | 3.5 s |

Untrained crews still take × 1.8. Moving a gun is now a commitment; turning it within its mount is not.

### 3. Bursts at the cyclic rate (`mounts/burst.rs`)

- `EmplacedWeaponSpec.cyclic_rpm`: MG 08 **480**, St-Étienne **400** (both provisional: the MG 08's lock gave 450–600; the St-Étienne's rate was adjustable, and 400 is a chosen service setting).
- **Cadence is integer arithmetic**, the exact form of the plan's fractional accumulator: a round is due once `tick × cyclic_rpm ≥ next_round`, and each round adds `TICKS_PER_MINUTE` (1,200) to `next_round`. Any rate is exact over time, and a gun never fires faster than its rate. Starting a burst lifts `next_round` to `tick × cyclic_rpm`, so at most one round is ever banked.
- `cycle_seconds` (0.70 s / 0.80 s) now means **from one burst's start to the next burst's start** (× 2.0 untrained, × morale cooldown). Consequence: the MG 08's 6 rounds take 0.75 s at 480 rpm, longer than its cycle, so it fires back-to-back bursts at a sustained **480 rpm** (was ≈ 514). The St-Étienne's 5 rounds take 0.60 s, so it pauses until its 0.80 s cycle: sustained **375 rpm**, as before. The owner chose this start-to-start reading on 12 December 2026 over a pause after each burst ends, which would have lowered the MG 08's sustained rate.
- **Checked every tick:** a burst halts at once if the gun leaves `Emplaced`, empties, jams or starts a reload; if its gunner changes, falls, leaves the seat, is in melee, drops below the sights or is told to hold fire; if a target soldier can no longer act (bursts stop when the target falls); or, for an ordered beaten zone not accepted danger-close, if a known friendly is now in the zone or corridor. A danger-close burst that was accepted is not re-checked.
- **Per-round jam and heat:** the per-burst jam chance and heat of ADR 0022 are spread over the burst's rounds (`jam_chance / burst_rounds`, `heat_per_burst / burst_rounds` each round), so a full burst has nearly the same risk as before and a cut-short burst less. An air-cooled gun that overheats stops after that round.
- Ranging (`GunLay::after_burst`) is applied once, when the burst ends, if any round was fired. A burst that ends with an empty feed starts the reload from the crew's belts at once.
- Every round traces with the battle RNG in a fixed order; nothing reads unseen enemies. The snapshot reports the gun busy only between bursts.

## Consequences

- 1914 outcomes change wherever an MG fires or moves: fewer rounds wasted on fallen targets, slower relocation and two more soldiers per team. The H2 PR carries the before/after `report` and `report1914 --seeds 20`.
- The *La Ferté* and *Château-Bois* force counts grow by two soldiers per gun.
- Old saved scenarios placing three-man teams still load: the unit IDs are unchanged (pre-beta, no conversion).
- `trace_shot` calls per gun are spread across ticks rather than bunched, with the same total.

## Open Questions

- Whether the French *chef de pièce* carried field glasses. He carries none until a source says so; the German *Gewehrführer* does.
- Sources for the setup and pack times and for the Berthier issue (§1–2) before they leave provisional.
