# Soldier inventory v1

These rules describe the approved infantry inventory slice. Values are gameplay tuning, not standards for real equipment. Rust owns inventory, needs, decisions, action execution, and outcomes. Scenarios may define custom named or per-unit loadouts composed from game-wide catalog items, while omitting a loadout uses the unit type's default loadout; there is no visual loadout editor UI.

| Item | Starting amount | Weight each | Volume each | Hands to use |
| --- | ---: | ---: | ---: | ---: |
| Rifle | 1 | 4 kg | 6 L | 2 |
| Rifle round | 60 | 0.012 kg | 0.015 L | Consumed by rifle |
| Bayonet | 1 | 0.62 kg | 0.5 L | Fixed to rifle (timed action) |
| Grenade | 0 (custom loadouts) | 0.4 kg | 0.4 L | 1 |
| Entrenching tool | 1 | 1 kg | 1 L | 2 |
| Medical kit | 2 | 0.5 kg | 0.6 L | 2 |
| Ration | 2 | 0.5 kg | 0.8 L | 1 |
| Water | 2 | 0.5 kg | 0.5 L | 1 |

Capacity is 20 kg and 15 L. The starting load weighs 9.34 kg and occupies 6.20 L in setup (9.244 kg and 6.08 L after battle start loads the 8-round rifle tube magazine from carried ammunition): the rifle occupies both hands as one item and contributes weight but no carried volume. All held items contribute weight. Frag grenades (`frag-grenade`) remain in the game-wide item catalog for custom scenario loadouts rather than the generic infantry default loadout. A soldier holding on open, brush, or mud ground uses the entrenching tool to scrape a rifle pit unless his doctrine's `entrenchOnHold` is off ([ADR 0031](docs/decisions/0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §5, [ADR 0032](docs/decisions/0032-regulation-doctrine-charge-trigger-entrenching-and-national-specs.md) §2, see [TERRAIN.md](TERRAIN.md)).

Using an item atomically stows held equipment, uses the item, and restores equipment when capacity permits. The transition must respect capacity throughout and cannot leave a partial action. At most one action executes per soldier per fixed tick. Consumable actions have no duration and do not interrupt movement; timed actions (magazine reloads, bayonet fixing, and drawing/sheathing officer blades) occupy the unit's action cooldown. The priority is disengagement free strike, medical kit, water, ration, mandatory empty reload, grenade, firearm/melee attack (point-blank shot when ready in melee, else strike), opportunistic reload top-up, and blade sheathing. Normal tactical positioning continues; grenade throws are opportunistic.

## Load and needs

Food and water start at 100. They drain at real-time combat rates ([ADR 0013](docs/decisions/0013-time-compression-for-multi-day-sequences.md) §4 resting rates × 2.5): food by 0.00145 per second and water by 0.0029 per second, so a 30-minute battle costs about 3 food and 5 water. At or below 50, a soldier automatically consumes the corresponding item when available, restoring 40 up to 100. Below 25, a shortage slowly drains condition ([ADR 0023](docs/decisions/0023-two-layer-wound-and-combat-fitness-model.md) §2), down to a floor of 15.5 for an unwounded soldier.

The movement load multiplier is `1 - 0.25 * weight / 20 - 0.15 * volume / 15`. The needs multiplier is `1 - 0.15 * food_deficit - 0.25 * water_deficit`, where each deficit is `clamp((25 - meter) / 25, 0, 1)`. These multiply the fixed-step movement budget uniformly; they do not change route topology. The live movement readout represents the resulting movement effect, including terrain, load, and needs.

## Grenades and rifle

Grenade doctrine is per soldier: Never, Clusters (default), Any safe target, or Empty rifle only. Throw range is 2-6 units, default 6; cluster threshold is 2-8 visible enemies, default 2; friendly safety margin is 0-2 units, default 0.25. Range must exceed blast radius plus safety margin. A throw targets the nearest qualifying personally visible enemy, breaking ties by ID. Clusters count visible enemies reachable by the blast. A clear straight throw between eye heights (1.6 m for standing infantry) is required; lobbed throws do not collide with obstacles in flight. Rifle fire checks visible enemies in distance order (breaking ties by ID) until one within effective weapon range (`400 m` for standard and 1914 rifles) offers a valid shot, and approach/repositioning clamp engagement distance to the equipped weapon's range (scenario analysis warns when doctrine engagement distance exceeds equipped weapon range). Both rifle fire and grenade throws follow the same movement/firing doctrine: stationary combat behaviors (`Engaging`, `Defending`) may attack; moving behaviors (`Advancing`, `FallingBack`, `Investigating`) may attack only when `fire_while_moving` is enabled (default off).

Rifle shots use two-term angular dispersion rather than a flat hit chance: the weapon's static mechanical spread (`dispersion_moa`) and the shooter's error (`marksmanship_moa` scaled by situational modifiers: `moving_fire_multiplier` is still `1.0`, while the stance, fatigue, suppression, and morale slots are live across all infantry and officers under [ADR 0014](docs/decisions/0014-suppression-morale-fatigue-and-stance.md)) combine in quadrature (`σ_total = sqrt(σ_weapon² + σ_shooter²)`). Catalog MOA values represent the diameter of the 50%-containment circle (`1 MOA = π / 10,800 rad`, `σ_axis = moa_rad / (2 × √(2 ln 2)) ≈ moa_rad / 2.3548`). Horizontal and vertical errors are drawn independently via seeded Box–Muller sampling in unit-ID order, and each shot is traced in 3D from `muzzle_height` (1.4 m standing, 0.35 m prone) toward the horizontal centre of the target at the vertical centre of its visible sample span until `max_range` (`800 m` for rifles) or map exit. The first collision wins among any living soldier cylinder (`body_radius` 0.25 m, `body_height` 1.75 m standing / 0.55 m prone, any faction excluding the shooter), solid obstacles, ground heightfield, and below-canopy vegetation. Struck soldiers take full weapon damage (`55` for rifles) regardless of faction, so friendly units on the line of fire can be hit.

A grenade lands at the intended aim point plus a seeded 2D normal offset with `σ = (throw_dispersion ⊕ marksmanship) × throw_distance` and detonates immediately with radius 1.5 m and 40 damage. Terrain and solid obstacles block blast fragments from 0.3 m above the actual landing point to any of a victim's target sample heights (`0.4`, `0.9`, `1.4 m` standing; `0.15`, `0.30`, `0.45 m` prone); vegetation does not block blast. All nearby victims of any faction can be hit, including unseen units. The doctrine friendly safety check evaluates the intended aim point (any ally, including the thrower, within blast radius plus safety margin prevents the throw regardless of intervening walls), so a real dispersed miss can injure nearby allies. Grenades and rifle share an attack cooldown: a grenade sets it to three seconds and a generic bolt-action rifle shot to 3.5 seconds (plus timed 2.0 s per-round reloads on its 8-round tube magazine). Every shot and blast records a bounded impact event (tick, shooter ID, origin, impact point, kind, hit unit ID, friendly-fire flag) streamed with snapshots so the renderer draws tracers and impact marks solely from simulation events.

### Realistic dispersion and weapon calibration

Following Sprint D Phase 19 and Sprint E Phase 21a, baseline `infantry` and `rifle` share the realistic metre-scale calibration introduced in [ADR 0016](docs/decisions/0016-the-1914-setting-and-realistic-calibration.md) (ballistic, timing, and morale numbers remain provisional gameplay tuning):

| Parameter | Current value | Reasoning |
| --- | ---: | --- |
| Infantry `marksmanship_moa` | `20 MOA` | Dominates rifle spread (`20 >> 4` MOA). Combined with the rifle (`20.4 MOA`), open hit rates fall smoothly over real rifle distances (~95%+ at 40 m, ~40% at 120 m, ~15% at 240 m) while suppression, morale, and prone stance widen or tighten effective spread. |
| Rifle `dispersion_moa` / `range` / `max_range` | `4 MOA` / `400 m` / `800 m` | Separates static mechanical spread from shooter skill, models a stripped-down Lebel-style 8-round tube magazine reloaded per round (`2.0 s`) with `3.5 s` bolt-action cycle, and traces misses downrange so cover, terrain, and bystanders can be struck. |
| Grenade `throw_dispersion_moa` | `360 MOA` | Combined in quadrature with marksmanship, keeps throws mostly inside the 1.5 m blast radius at 5–6 m while allowing occasional dispersed misses near the safety margin. |
| `moving_fire_multiplier` | `1.0` | Re-specified as a shooter-term dispersion multiplier; kept at `1.0` during initial calibration. |
| Vegetation stop (`Brush` / `Woodland`) | `0.04 / m` / `0.10 / m` | Continuous world-space stopping rate below canopy height so foliage physically intercepts rounds without eliminating close-range fights. |

At 100 m behind a 0.9 m partial-cover obstacle, these values meaningfully reduce hit rate while producing obstacle impacts on the wall, preserving discrimination across all 7 statistical checks in the standard doctrine suite.

### Aiming time (Sprint G, ADR 0026)

A soldier whose unit definition carries an aim skill (`UnitSpec.aim`; every 1914 soldier, French and German alike) replaces the fixed `marksmanship_moa` with a shooter spread that depends on aiming time ([ADR 0026](docs/decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)). Each shot cycles the action, lines up the sight on the target, then aims. The longer he aims, the tighter the spread: `floor + (snap − floor) · exp(−t / tau)`, where the floor is the larger of the soldier's training floor and the weapon's sight floor. His `fireTempo` doctrine sets how long he aims, and `tempoLatitude` how far he may adapt it to range. Units without an aim skill (the standard infantry) keep the fixed `marksmanship_moa`. Weapon and mechanical dispersion (`dispersion_moa`) still combine in quadrature as above.

| Field | Where | 1914 value | Meaning |
| --- | --- | ---: | --- |
| `line_up_factor` | weapon (`lineUpFactor`) | Lebel 0.85, Gewehr 98 1.0, M1892 and C96 0.7 | Multiplies the soldier's line-up time: how quickly the weapon comes onto a target. |
| `sight_floor_moa` | weapon (`sightFloorMoa`) | Lebel and Gewehr 98 10, M1892 and C96 30 | Best shooter spread the sights allow (50%-circle diameter). |
| `line_up_new_s` / `line_up_per_100m_s` | aim skill (`lineUpNewS`, `lineUpPer100mS`) | 1.0 s / 1.0 s | Rough sight picture on a new target at 100 m, plus this per further 100 m (nearer targets take less, down to half). |
| `line_up_follow_s` | aim skill (`lineUpFollowS`) | 0.2 s | Line-up for a follow-up shot on the same target. |
| `snap_moa` / `floor_moa` / `tau_s` | aim skill (`snapMoa`, `floorMoa`, `tauS`) | 60 MOA / 10 MOA / 1.5 s | Spread with no aiming time, the training floor, and the aiming time constant. |

Every value is provisional (calibrated in Sprint G Phase 42 against the owner's rifle-duel bands). Both service rifles keep the same 4 MOA mechanical dispersion: the Lebel's handicap is its slower bolt and tube reload, and its edge is a quicker line-up. The catalog sends the weapon fields on each `WeaponDefinition`, and the soldier's skill as `aim` on each unit definition (`AimSkillDefinition`, `null` without one).

When rifle ammunition is empty, the soldier withdraws by default; Continue is the alternative doctrine. Stalemates resolve through the battle time limit.

## Medical doctrine

Medical policies are Never, Out of contact (default), and Low HP. The health threshold is 1-99, default 50; the safe interval is 0-30 seconds, default 5; cooldown is 1-60 seconds, default 10. Both active policies require health at or below the configured threshold. Out of contact also requires no visible enemies and the configured interval since contact or damage. Low HP ignores contact and the safe interval. A kit heals 25, capped at 100. Lethal damage wins over healing in the same tick; a committed kit is still spent.

## Persistence and boundaries

Scenario schema version 9 stores faction definitions, recursive `groups`, optional named scenario loadouts and per-unit loadout overrides composed from game-wide catalog items, nullable `timeLimit`, territorial `objectiveZones`, optional `officerMode` setup defaults, optional heavy MG `emplacedWeapons` (with `rangedIn` from version 8), per-unit MG `proficiencies` and starting condition, group standing plans, and partial faction/group/unit doctrine overrides (including `fireWhileMoving`, `mission`, `chargeDistance`, `bayonet`, `maxShootersPerTarget`, `formation`, `formationSpacing`, `formationOverCover`, `fireDiscipline`, `initiative`, `deploymentInertia`, `fireAtSuspected`, from version 8 `fireTempo` and `tempoLatitude`, and from version 9 `chargeTrigger` and `entrenchOnHold`). Before beta, documents from older versions do not open (see [MAP_MAKER.md](MAP_MAKER.md)); loading does not rewrite records or bump the IndexedDB schema. Save, rename, duplicate, and export produce version 9. Old documents omit custom loadouts and receive the unit type's default loadout. Reset restores the full starting battle state.

### August 1914 catalog

Catalog entries also model 1914 French and German infantry and officers at the same realistic scale ([ADR 0016](docs/decisions/0016-the-1914-setting-and-realistic-calibration.md), [ADR 0017](docs/decisions/0017-officer-sidearms-blades-and-weapon-switching.md)). Lengths and masses are sourced (ADR 0017 §8); ballistic, timing, and morale values are provisional.

| Item | Mass as carried | Length | Notes |
| --- | ---: | ---: | --- |
| Lebel Mle 1886/93 | 4.24 kg | 1,303 mm | 3.5 s bolt cycle; 8-round tube, reloaded one round at a time (2 s); range 400 m; damage 55 |
| Épée bayonet Mle 1886 | 0.62 kg | 640 mm | 520 mm projection; fixed reach 1.97 m |
| Gewehr 98 | 4.09 kg | 1,250 mm | 2.7 s bolt cycle; 5-round stripper clip (4.5 s); single-cartridge top-up out of contact (2.0 s each); range 400 m; damage 55 |
| Seitengewehr 98 (long) | 0.75 kg | 650 mm | 520 mm projection; fixed reach 1.92 m |
| Modèle 1892 revolver | 0.84 kg | 240 mm | 6 rounds; opening the cylinder (2 s) then each round (1.5 s); range 25 m |
| Pistole 08 (Luger) | 0.88 kg | 222 mm | German default sidearm ([ADR 0028](docs/decisions/0028-1914-sidearms-carbine-binoculars-and-ncos.md)); 8-round box changed whole (3 s); range 25 m; mass and length provisional |
| Mauser C96 / C96 "Red 9" | 1.13 kg | 312 mm | 10-round charger (6 s); range 50 m; private-purchase / 1916 options for custom loadouts only |
| Mousqueton Berthier Mle 1892 | 3.05 kg | 945 mm | 3-round en-bloc clip, loads only when empty (3 s); range 300 m; the French MG *aide-chargeur* and *pourvoyeur*'s weapon (provisional, ADR 0029) |
| Field binoculars | 0.50 kg | 110 mm | officers; 450 m spotting while still, steady, and not firing; lets a nearby MG range on strikes its gunner cannot see (ADR 0028) |
| Sabre M1882 / Degen 1889 | 1.11 / 1.10 kg | 1,000 / 960 mm | one-handed; reach 1.80 / 1.77 m; drawn in 1 s, sheathed in 1.5 s |
| Field dressing | 0.10 kg | 120 mm | heals 10; applying it, to himself or a bleeding comrade within 1.5 m, takes 5 s without firing (ADR 0031 §2) |

1914 riflemen carry the rifle, 120 rounds, bayonet, entrenching tool, a field dressing, two rations, and two water. NCOs (*caporal*, *sergent*, *Unteroffizier*) carry the rifleman's kit. Officers carry a pistol (French Mle 1892, German Pistole 08), 24 rounds, a blade, field binoculars, a field dressing, a ration, and water. Heavy-MG teams have five men ([ADR 0029](docs/decisions/0029-five-man-mg-crews-setup-pacing-and-cyclic-bursts.md)). Every German crewman carries the Pistole 08 and 24 rounds: the *Gewehrführer* adds binoculars, a dressing, two rations and two water; gunner and helper each 250 rounds of belted 7.92 mm; each ammunition bearer 500. The French *chef de pièce*, *tireur* and *chargeur* carry the Mle 1892 revolver and 24 rounds, the last two with 144 Lebel rounds in strips each. The *aide-chargeur* (144) and *pourvoyeur* (288) carry the Berthier carbine. A magazine is filled from carried rounds before battle (loading from carried rounds does not count as a fired use; actual shots fired record ammunition use, and live snapshots expose loaded magazine rounds, reload state, fixed bayonets, and drawn blades via `WeaponStatusSnapshot`). Officers draw the blade for a charge, or in contact with an empty pistol, under the `bayonet` ("cold steel") doctrine; while drawn the pistol cannot fire.

### Close combat

Weapons may carry a melee mode (butt stroke) and a list of compatible bayonets ([ADR 0015](docs/decisions/0015-melee-and-the-bayonet-charge.md)); both the baseline `rifle` (with standard `bayonet`) and the 1914 rifles support butt strokes and bayonet charges. Fixing a bayonet is a timed action that occupies the action cooldown; `bayonet` doctrine `fixed` fixes it before the battle. In close-combat contact a soldier fires point-blank through normal ballistics when a round is ready, otherwise strikes; strikes succeed with `A / (A + D / n)` where `n` is the number of enemies on the defender, and leaving an enemy's reach grants it one free strike.

Inventory state and needs belong to units, separate from perception. Decisions select intentions; execution applies inventory, movement, and combat effects. Withdrawal and inventory UI inspect each soldier's equipped weapon ammunition rather than hardcoded rifle IDs. Catalog and snapshots cross the single Worker/WASM boundary in bulk. Calibers beyond per-weapon ammo IDs, a visual loadout editor UI, resupply, loot, and tool actions remain deferred.
