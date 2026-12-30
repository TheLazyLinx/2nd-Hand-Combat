# ADR 0018: 1914 Squad Formations, Volley Fire, Inertia, Initiative, and Doctrine Presets

- **Status:** Accepted (approved 2026-12-03)
- **Amended by:** [ADR 0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §3 (Column → Line and Column → Skirmish Line take a 12–18 s shakeout by squad size, × `deploymentInertia`, instead of §6's 6 s and 5 s)
- **Target phase:** Sprint E Phase 22
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0015](0015-melee-and-the-bayonet-charge.md), [ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md), [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md)

## Context

Today every soldier evaluates `decisions::decide_with` independently. Grouping exists for hierarchical doctrine inheritance (`groups.rs`), voice-range contact sharing (`sharing.rs`), and the acting-leader morale aura (`morale/system/inputs.rs`), but grouped soldiers do not hold formation, pace themselves to a leader, fire synchronized volleys, wait on officer initiative, or pay deployment inertia when shifting out of march column.

August 1914 infantry combat depended on those exact tactical habits — and the reason 1914 armies evolved away from close-order formations and volley fire is itself the core doctrine experiment of **2nd Hand Combat** (AGENTS rule 10). Putting these behaviors in data-driven doctrine rules rather than era locks lets players compare August 1914 close-order doctrine directly against loose skirmish doctrine on identical units, maps, and seeds, and supplies the squad-level foundation Officer Mode v1 commands (ADR 0021).

Constraints carried forward:

- **Zero change to existing `Loose` / ungrouped behavior.** Every new doctrine field defaults to current independent behavior so Phase 21a reference fingerprints stay bit-identical when no formation/volley/low-initiative rule is active.
- **No unseen-enemy leaks.** Formation headings, slot anchors, and volley windows read only friendly unit state, patrol/order goals, and the group's own `Seen`/`Reported` memories.
- **Determinism:** fixed 20 Hz step, unit-ID / group-ID ordering, battle RNG only where needed (zero extra RNG in formation geometry or volley timing).
- **Module hygiene (E13):** `battle.rs`, `combat.rs`, and `item_actions.rs` do not grow; formation geometry, reorganization inertia, volley coordination, and presets live in a new `crates/sim-core/src/formations/` module (`<= 400` lines per file).

## Decision

### 1. Doctrine fields (staged in Phase 22; portable in schema v6 at end of Phase 24)

Six fields are added to `Doctrine`, `DoctrineOverrides`, and `DoctrineProvenance` (all `#[serde(default)]` with `camelCase` wire names):

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `formation` | `Formation` (`loose` \| `line` \| `skirmishLine` \| `column`) | `loose` | Squad geometric posture. `loose` preserves today's independent soldier movement and cover seeking. |
| `formation_spacing` | `f64` (metres) | `0.0` | Explicit lateral/file spacing override; `0.0` uses the formation's catalog default. Bounded in `DoctrineRules` (`0.0–15.0`, step `0.5`). |
| `formation_over_cover` | `bool` | `false` | When `true` and `formation != loose`, Steady/Shaken soldiers hold their formation slot under fire instead of scattering to individual cover cells (`Pinned`, `Broken`, `FallingBack`, and `Melee` still break out). |
| `fire_discipline` | `FireDiscipline` (`atWill` \| `volley` \| `holdFire`) | `atWill` | `atWill` fires whenever ready; `volley` holds fire until the group's synchronized volley window opens; `holdFire` (amendment, 5 December 2026, Sprint F Phase 32) fires nothing — aimed, beaten-zone, grenade, or heavy-MG — until an observed enemy has fired on the soldier (or the gun's crew) within `fire_target_memory_seconds` or closes within 25 m (`aim/hold_fire.rs`). |
| `initiative` | `Initiative` (`high` \| `low`) | `high` | `high` preserves today's autonomous decisions; `low` gates advance/halt/investigation/charge transitions on an active leader within attenuated voice range. |
| `deployment_inertia` | `f64` (multiplier) | `1.0` | Scales formation-change and sharp-wheel reorganization time (`0.0` = instant; `1.0` = standard 1914 drill; bounded `0.0–3.0`, step `0.25`). Always `0 s` when `formation == loose`. |

Because `DoctrineOverrides` are partial and `#[serde(default)]` provides the defaults above, Phase 22 develops and exercises all six fields natively while portable documents remain schema v5 until the single schema v6 bump at the end of Phase 24 (decision E8).

### 2. Data-driven formation specs (`formations/mod.rs`, `formations/slots.rs`)

Static `FormationSpec` entries keep formation rules extensible for later eras (e.g., wedge, box, fireteam echelon) without refactoring decision code:

| Formation | Layout | Default spacing (`lateral × depth`) | Leader placement | Road/march bonus | Notes |
| --- | --- | --- | --- | ---: | --- |
| `Loose` | None (individual) | — | Independent | `1.0` | Identical to pre-Phase-22 behavior; zero formation work. |
| `Line` | 1 rank (2 ranks if `> 8` combat-effective followers) perpendicular to heading | `1.5 m × 1.5 m` | `2.5 m` behind centre | `1.0` | Maximum frontal firepower and cohesion; vulnerable to enfilade; high cohesion density. |
| `SkirmishLine` | 1 extended rank perpendicular to heading | `5.0 m × 0.0 m` | `4.0 m` behind centre | `1.0` | Spread frontage reducing multi-man near-miss/blast suppression while retaining line-of-advance control. |
| `Column` | 2 files parallel to heading | `1.5 m × 1.8 m` | Front of column (`+1.5 m` ahead) | `1.10` on `Road` | Narrow frontage for roads, lanes, and woodland gaps; pays deployment inertia before fighting in `Line`/`SkirmishLine`. |

**Anchor and heading:**

- Only groups with `formation != Loose` and at least two combat-effective direct members compute formation slots. (Higher-echelon parent groups with no direct rifleman members do not distort child squad geometry.)
- The anchor is the group's current `acting_leader` (alive, on map, not `Surrendered`/`Fled`; if `Broken`, formation control suspends until a combat-effective leader succeeds or the group rallies).
- Group heading `(hx, hy)` updates deterministically from:
  1. The leader's active movement vector toward its current waypoint/goal when moving (`distance > 1.0 m`), else
  2. The bearing from the leader to its primary known threat (`Seen` or `Reported` — never an unseen enemy), else
  3. The active Officer Mode facing/destination if present (ADR 0021), else
  4. The vector toward the next patrol waypoint (`PatrolDirection`), falling back to `+x` (`(1, 0)`).
- Combat-effective followers are ordered by where they stand (`slots::order_followers`, ties by unit ID) and mapped deterministically to symmetric local offsets `(lateral, depth)` rotated by `(hx, hy)`. `Line` and `SkirmishLine` order them left to right across the heading, so a squad facing west or wheeling 180° never swaps flanks.
- **Column file order (amendment, 7 December 2026, Sprint G Phase 42, owner decision):** a `Column` gives each man the file on his side of its axis, front to back (even ranks the left file, odd ranks the right). A side with more men than its file holds sends its rearmost men to the other file, and a man on the axis, as in a single file, joins the shorter file. Before, a column took its files from member order, so the *Vaux-sur-Semois* road columns, laid the same way for both sides, made every French follower swap files as the march began while the Germans, facing the other way, did not. Mirroring the map swapped which side did it and swung the result (BAL-3: France 16 / Germany 13 as authored against 10 / 19 mirrored, 30 seeds). Tests: `formations/column_order_tests.rs`.
- **Obstacle flow:** If a computed slot lies on a blocked cell (`map::blocked_t`) or outside map bounds, `slots::project_clear` searches concentric offsets up to `3.0 m` in deterministic angle order for the nearest open cell. Soldiers flow around walls and houses temporarily and resume their nominal slot once clear.
- **Corridors (amendment, 6 December 2026, Sprint G Phase 35, owner decision):** while the leader is moving, a formation wider than the corridor it is in closes up into files inside it (`formations/corridor.rs`). Without this rule, a Skirmish Line squad sent down the *La Ferté* sunken lane spread across the banks and open crest, and at most 4 of 10 men were ever in the lane.
  - **Corridor walls:** the leader probes sideways in 0.5 m steps out to the formation's nominal half-width plus 0.5 m. A wall is:
    - an obstacle;
    - the map's edge; or
    - the foot of a bank: the first point 0.3 m above the lowest ground of the last 6 m probed, once the ground beyond rises 1.0 m above that low ground. Measuring from the local low ground catches a cut bank even where a lane crosses a slope. Taking the foot keeps the files on the floor. The probe may run one 6 m run past the half-width to confirm a bank whose foot lies inside it.

    Only walls on both sides make a corridor, so a hillside or a broad, gentle valley leaves the formation unchanged.
  - **Layout:** as many files abreast as fit at 1.5 m spacing, keeping 0.5 m from each wall. Rows trail the leader at 2.5 m, each centred between the walls.
  - **Reopening:** the formation reopens once the corridor is wide enough or the leader stops, so a squad halted in a lane deploys to fight.
  - **Unaffected formations:** a `Column` already fits a 4 m lane, and `Loose` has no slots.
  - **Data only:** reads only static terrain and the leader's position and heading, and draws no randomness.

**Leader pacing and cohesion:**

- While the leader is moving in a non-`Loose` formation, `formations::leader_pace_factor` checks the 75th-percentile lag of combat-effective followers behind their assigned slots:
  - Lag `<= 4.0 m`: leader moves at `1.0×` normal speed.
  - Lag `> 4.0 m`: linear throttle down to `0.60×` at `12.0 m` lag so the leader waits for stragglers instead of outrunning the squad.
- Followers lagging `> 2.5 m` behind their slot receive a catch-up multiplier up to `1.15×` walk speed (adding mild extra exertion at `1.3×` walk exertion rate) so the formation reforms smoothly after crossing mud, slopes, or hedgerow gaps.

### 3. Formation over cover (`formation_over_cover`)

- When `formation_over_cover == true` and `formation != Loose`:
  - `decisions/reposition.rs` constrains candidate firing positions to within `1.5 m` of the soldier's assigned formation slot (instead of `tactics.reposition_radius`), preventing Steady/Shaken soldiers from scattering independently behind distant walls or hedgerows.
  - `Pinned`, `Broken`, `FallingBack`, `Charging`, and `Melee` override slot-holding normally — once suppression pins a soldier, it drops prone and may still crawl up to `pinned_move_radius` to immediate cover (ADR 0014 §6).
- When `formation_over_cover == false`, stationary engaged soldiers may adjust up to `min(tactics.reposition_radius, 8.0 m)` around their slot to take cover while staying roughly anchored to their squad.

### 4. Synchronized volley fire (`FireDiscipline::Volley`, `formations/volley.rs`)

- Runs once per tick before `item_actions::select`, only for groups whose resolved or active `fire_discipline == Volley`. Zero work for `AtWill` groups.
- **Eligibility:** A soldier is *volley-ready* when it is combat-effective, `can_attack` is true, has a loaded round ready (`magazine::can_fire`), is off weapon cooldown, has either a valid direct target or an active group `AimTarget::BeatenZone` (ADR 0019), and is within **attenuated voice range** (ADR 0021) of the group's combat-effective, non-Pinned `acting_leader`.
- **Volley state machine per group:**
  1. `Holding`: eligible soldiers withhold `Action::Fire` (they may still reload, fix bayonets, or take medical actions). A volley window opens as soon as either:
     - `ready_count >= ceil(0.60 * eligible_present_count)` (provisional threshold `0.60`, minimum `2` shooters), OR
     - at least `1` soldier has been holding with a valid target for `VOLLEY_MAX_HOLD_SECONDS` (provisional `5.0 s`, preventing deadlock when half the squad is mid-reload).
  2. `WindowOpen { opened_tick, until_tick }`: lasts `VOLLEY_WINDOW_SECONDS` (provisional `0.40 s` = `8` ticks). Each ready soldier fires on `opened_tick + (unit.placement.id % 6)` (a deterministic `0–0.25 s` ripple), producing a concentrated burst that lands within one suppression-decay window and pushes targets over `pinned_above` (`40`).
  3. `Cooldown`: resets to `Holding` once the window closes.
- **No leader / out of voice range:**
  - If the `acting_leader` is dead, `Broken`, `Pinned`, or beyond attenuated voice range of a soldier:
    - Under `Initiative::High`: the soldier automatically reverts to `AtWill` fire.
    - Under `Initiative::Low`: the soldier fires independently only at degraded cadence (`1.5×` weapon cooldown) and only in self-defence against seen hostiles within `150 m` (representing uncoordinated individual fire once squad fire control breaks down).
- **Reload interaction:** Because `Lebel Mle 1886` reloads one cartridge at a time (`2.0 s`/round) while `Gewehr 98` loads 5-round clips (`4.5 s`), holding for a 60% squad volley synchronizes reloads differently between the two rifles — measured directly in Phase 22's post-volley platoon study.
- **Sustained cadence (amendment, 5 December 2026, owner request):** after a volley, the next window cannot open until the squad's sustained cycle has passed: the mean, over in-voice volley members, of bolt cycle plus reload time per round (`formations::volley::sustained_cycle_seconds`; Lebel 3.5 + 2.0 = 5.5 s, Gewehr 98 2.7 + 4.5 / 5 = 3.6 s). Volley fire is a disciplined rate of fire over a beaten zone, so overall rate of fire, not burst rate, decides it. A deep magazine no longer buys a fast opening run of volleys, and men reload between volleys, so a clip-loaded squad no longer falls silent all at once. Individual fire (`atWill`) is unchanged.

### 5. Wait-on-officer and low initiative (`Initiative::Low`)

- Under `Initiative::Low`, a follower soldier inside a group checks whether its group's `acting_leader` is combat-effective and within attenuated voice range (ADR 0021), **or** whether the group holds an active delivered Officer Mode order (ADR 0021):
  - **Leader present in voice range:** followers synchronize their major tactical posture (advance, hold, charge) with the leader's current state rather than opportunistically charging or investigating off on their own. Individual `fallback_hp`, `Pinned`, `Broken`, and `Melee` survival behaviors remain active.
  - **Leader dead, Broken, or out of attenuated voice range:** the follower **stalls in place** (`Behavior::Defending` / holding current ground, continuing self-defence fire if threatened) rather than initiating new advances, patrol movements, investigations, or bayonet charges.
  - **Acting-leader succession hesitation:** when a group's `acting_leader` changes due to a casualty or break, a `LEADER_SUCCESSION_STALL_SECONDS` delay (provisional `4.0 s`) elapses before the successor restores initiative to a `Low`-initiative squad.

### 6. Deployment and wheeling inertia (`deployment_inertia`)

- Each group tracks `active_formation`, `heading`, and `reorg_until_tick`.
- A reorganization period starts when:
  - `formation` changes (either via an Officer Mode `SetFormation` order or when a `Column` squad deploys on first contact into `Line`/`SkirmishLine` if configured), OR
  - Group heading wheels by more than `WHEEL_INERTIA_DEGREES` (`45°`) while in `Line` or `Column`.
- Provisional base durations (multiplied by `doctrine.deployment_inertia`; `0 s` when `formation == Loose` or `deployment_inertia == 0.0`):

| Transition | Base duration (`// Provisional`) |
| --- | ---: |
| `Column → Line` | `6.0 s` |
| `Column → SkirmishLine` | `5.0 s` |
| `Line ↔ SkirmishLine` | `3.0 s` |
| `Any → Column` | `4.0 s` |
| Heading wheel `> 45°` in `Line` / `Column` | `3.5 s` |

- **During reorganization (`tick < reorg_until_tick`):**
  - The leader's advance speed is capped at `REORG_SPEED_FACTOR` (`0.40×`) while followers move into their updated slots.
  - Synchronized `Volley` fire is paused until reorganization completes (individual self-defence fire remains allowed under `fire_while_moving` or when stationary in slot).

### 7. Catalog doctrine presets (`Catalog.doctrine_presets`)

`Catalog` gains `doctrine_presets: Vec<DoctrinePreset>` (`{ id, name, description, doctrine: DoctrineOverrides }`). Applying a preset in Skirmish (Phase 22) or Map Maker (Phase 24) writes its `DoctrineOverrides` directly into the target faction/group/unit overrides so portable scenarios remain self-contained and never break if presets evolve.

Initial curated presets (all provisional):

1. **1914 Close Order** (`1914-close-order`): `Line`, `formationOverCover: true`, `fireDiscipline: Volley`, `initiative: Low`, `deploymentInertia: 1.0`, `fireWhileMoving: false`, `chargeDistance: 70`, `bayonet: OnCharge`, `maxShootersPerTarget: 3`.
2. **1914 Skirmish Line** (`1914-skirmish-line`): `SkirmishLine`, `formationOverCover: false`, `fireDiscipline: AtWill`, `initiative: Low`, `deploymentInertia: 1.0`, `positionPreference: Cover`, `chargeDistance: 60`, `bayonet: OnCharge`, `maxShootersPerTarget: 3`.
3. **1914 Fire Base** (`1914-fire-base`): `Line`, `mission: Hold`, `engagementDistance: 400`, `fireDiscipline: Volley`, `formationOverCover: false`, `positionPreference: Cover`, `chargeDistance: 0`, `maxShootersPerTarget: 3`.
4. **1914 March Column** (`1914-march-column`): `Column`, `routePreference: Fastest`, `fireWhileMoving: false`, `initiative: Low`, `deploymentInertia: 1.0`, `chargeDistance: 0`.
5. **Loose Skirmish** (`loose-skirmish`): `Loose`, `formationOverCover: false`, `fireDiscipline: AtWill`, `initiative: High`, `positionPreference: Cover`, `routePreference: Protected`.

### 8. Wire contract and performance

- Compact binary stride stays **`COMPACT_UNIT_BYTES = 72`**. Group-level presentation cues (active formation, heading, leader ID, reorganizing flag, volley active flag) travel as a small optional `groups: Vec<GroupSnapshot>` array on `Snapshot` / compact-snapshot replies (one entry per group, e.g. 10 entries in *Bois-le-Comte*).
- Performance budget: slot computation is O(members) per group on decision cadence (not per-tick Dijkstra); `formations::step` must keep all ADR 0001 / ADR 0016 release benchmarks within budget (`npm run bench:rust:check`).

## Consequences

- Historical August 1914 tactics emerge from composable doctrine data rather than hardcoded nationality scripts.
- Players can run controlled comparisons (e.g., *1914 Close Order* vs. *Loose Skirmish*, or *Volley* vs. *At Will*) on the same scenario and seed and observe clear tactical trade-offs.
- `Loose` / ungrouped battles skip formation and volley work completely, preserving Phase 21a reference fingerprints.
- Officer Mode v1 (ADR 0021) inherits ready-made squad formations, volley control, and deployment inertia.

## Required tests (Sprint E Phase 22 checklist)

- `Line`, `SkirmishLine`, and `Column` arrange grouped followers into distinct geometric patterns anchored to the `acting_leader`, flow around obstacles, and pace leader speed to lagging followers.
- `formation_over_cover: true` keeps Steady/Shaken soldiers in formation slots under fire while `false` allows individual cover seeking; Pinned/Broken soldiers still break out.
- `FireDiscipline::Volley` produces concentrated multi-shooter bursts and sharper peak suppression compared to `AtWill` at lower sustained fire rate (same scenario and seed).
- `Initiative::Low` stalls followers when the `acting_leader` is killed or out of attenuated voice range, while `Initiative::High` keeps advancing.
- `Column → Line` deployment incurs `reorg_until_tick` inertia scaled by `deployment_inertia`, visibly delaying combat deployment compared to `deployment_inertia = 0.0`.
- `Loose` / default doctrine produces zero change against Phase 21a reference fingerprints; no-leak and viewer-invariance checks pass; `npm run bench:rust:check` passes.
- Post-volley Lebel vs. Gewehr 98 study recorded in `IMPROVEMENT_PLAN.md`.

## Open Questions

- Whether a `Column` marching under Vanilla Doctrine (`Patrol`) should automatically trigger a one-shot deployment into `SkirmishLine` or `Line` upon first enemy contact (with full `Column → Line` inertia), or hold `Column` unless switched by an Officer Mode order / Sprint F Plan B conditional. Proposed Phase 22 default: auto-deploy `Column → SkirmishLine` on direct sighting within engagement distance when under autonomous `Patrol` (paying full `5.0 s` inertia), while Officer Mode orders control formation explicitly.
- **Resolved (Phase 22):** Native 3D `trace_shot` testing showed that a two-rank `Line` (`> 8` followers) produced rear-into-front friendly-fire hits even with checkerboard half-step lateral staggering due to oblique target bearings and 20 MOA dispersion. Per the fallback above, `Line` defaults to a single firing rank (`1.5 m` lateral spacing).

## Amendment: a leader stays with his men under fire (17 December 2026, rule approved by the owner; numbers provisional)

**Context.** A 1914 battle review found the *Château-Bois* fire-base escouades walking their last 17 m to an ordered fire position at about 0.2 m/s, 110 m from the Germans, for about 80 s. The leader was in view but not under fire himself, so he moved crouched, slowed further by the pacing of §2. His men followed their slots and could not fire (`fireWhileMoving: false`), and lost half their number before arriving. A 1914 firing line that could not advance further without firing went down and opened fire. The owner's direction: the officer is not the fighter; he should stay with his men, above all when they are pinned.

**Decision.** `formations/halt.rs`. A group's combat-effective leader in any formation but Loose holds the squad where it is while either is true:

- a member of the group fell or broke within the last `HALT_AFTER_LOSS_SECONDS` = 10 s;
- at least `HALT_PINNED_SHARE` = one third of his combat-effective followers are pinned.

A decision that would move him on (Advancing, Searching, Investigating with a goal) becomes a hold: Engaging with an enemy in sight within his engagement distance, else Defending. His followers then stop on their slots and fire under the usual rules. Once neither condition holds he moves on, and an order step he was carrying out resumes where it was. Not affected: withdrawal, charges, routing, melee, the player moving the commander himself, and Close Order squads (`formationOverCover`), which march through their losses as that drill taught. A change asks the whole squad to decide at once. The rule reads only the state of the leader's own squad.

**Tests.** `formations/halt_tests.rs`. Each fails without its rule:

- a leader halts his squad when one of his men falls, stays put while the loss is fresh, and moves on after;
- a Close Order leader presses on when a man falls;
- a leader halts while a third of his men are pinned, and moves on once they recover.

**Consequences.** The 15 standard doctrine fingerprints are unchanged: the reference scenarios do not move in formation under fire. Measured with `report1914`: The *Château-Bois* fire base now goes down and fires short of its avenue: it reaches its Line base at 221.6 s instead of before 200 s, and German casualties rise (as authored 6.4 → 10.2; French 3:1 DE 8 → FR 5, DE 3). No charge reaches contact yet.

## Amendment: an officer goes with his squads, and a new leader keeps the squad's way (22 December 2026, both rules requested by the owner; numbers provisional)

**Context.** A check of the 1914 scenarios' orders (#152, #153) found two faults in how leaders move without orders. At *Château-Bois* the French lieutenant walked up the avenue on his own, some 60 m ahead of his four squads, and was the first Frenchman to fall in six battles of six. In the Vaux encounter he walked through his own firing line to get within pistol range. Separately, every soldier starts with a patrol waypoint picked from his unit ID, so a squad whose leader fell could turn round and make for the waypoint behind it.

**Decision.**

- **Officers** (`formations/escort.rs`). The leader of a command group, one with fewer men of its own than any squad directly under it, no longer patrols alone. On the Patrol mission, in any formation but Loose, he takes a slot `BEHIND_SQUAD_M` = 5 m behind the rearmost men of the nearest squad that is advancing, or of the nearest squad if all hold. If that squad is lost he joins another; with none left he stays where he is. The slot obeys the usual slot rules, so he charges only when the squad's leader does. Orders come first, including the player's to his own officer. (Since 30 December 2026 the player's own officer stands by instead when he has none, [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md).) An officer on Hold keeps his post, and a squad leader with a team attached still leads his own men.
- **New leaders** (`formations/succession.rs`). A squad in any formation but Loose keeps its patrol waypoint when its leader changes. Loose soldiers patrol as individuals and keep their own.

**Tests.** `formations/escort_tests.rs` and `formations/succession_tests.rs`; the tests of the new behaviour fail without its rule.

**Consequences.** The standard doctrine fingerprints are unchanged: those scenarios have no command groups. With the old scenarios otherwise untouched, the French won the Vaux encounter in 15 battles of 20 with the officer rule alone, 6 with the waypoint rule alone, and 6 with neither.

## Amendment: the 1914 attackers have orders to attack with (22 December 2026, requested by the owner; numbers provisional)

**Context.** Three built-in scenarios set a mission that their squads were never ordered to carry out (#154, #155, #156). In the Vaux encounter nobody had orders for the bridge, and no Frenchman came within 52 m of it. At *La Ferté* the section walked at two MG 08 across open wheat and nobody used the sunken lane; no rifleman got farther east than the St-Étienne on the crest. At *Château-Bois* the fire base and the assault crossed the fold together, uncovered.

**Decision.** Standing plans only (ADR 0024); no change to forces, ground, or doctrine except where noted.

- **Vaux.** Both sides get the same plan, mirrored. The leading half of the squads shakes out behind its own crest and charges the bridge from 34 m; the other half covers it from the crest for 90 s, then follows.
- **La Ferté** (`definitions/la_ferte_orders1914.rs`). The 1re and 2e escouades file down the lane, now in Column, and charge the northern MG 08 and the end of the terrace wall. The 3e and 4e and the St-Étienne wait for word that the 1re is over the crest, then open fire as it nears the lane's end. A halt anywhere in the lane is fatal: a halted squad spreads up the banks into view. *The mill hamlet* shares this ground and was unchanged then; the amendment of 26 December 2026 gives it these orders.
- **Château-Bois.** The fire base forms Line behind the fold, steps up to its crest, and fires on the walls. The assault waits for word that it is there, then charges from behind the fold; ordered to walk over it, the squads stopped on the crest at their first losses. After Plan B (pinned: suppress) they charge again.

**Consequences.** Seeds 1 to 20 each, before and after both amendments of this date. The distance is how near a Frenchman gets to an objective, the median of the 20 battles.

| Scenario | French victories | Nearest approach |
|---|---|---|
| Vaux encounter | 6 → 12 | 60 → 8 m; the bridge is in dispute in all 20 battles, before in none |
| La Ferté | 0 → 10 | 212 (the St-Étienne's crew) → 84 m |
| Château-Bois | 0 → 0 | 113 → 68 m |

*Château-Bois* remains a defeat: its fire base hits with about one round in 40, and the charge is shot down some 40 m beyond the fold. That is a question of fire effect and charges (#139), not of orders.

**Tests.** `definitions/scenarios_orders_tests.rs`. The `report1914` variants that set formations or their own plans clear the new orders first, and "no standing plans" controls were added for Vaux and La Ferté.

## Amendment: the line stays where the fallen leader had it (23 December 2026)

**Context.** A squad's line forms in front of its leader (§2). When he fell, the next man took over from his place in the line, so the line formed again in front of *him*. In *Bois-le-Comte* the German Gruppen moved 2.5 m for every leader lost and ended up on the open side of the wall they were holding: 51 of 308 hits on them (8 battles) struck men in front of it.

**Decision** (`formations/post.rs`). Once a squad that holds (on the Hold mission, or by a Hold order) has halted, its line forms on the spot where the leader who halted it stands. If he falls, the line stays there, and whoever takes over leads from his own place in the line. A leader who shifts to cover still takes the line with him, and a squad that marches again forms on its leader as before. All other squads are unchanged, those halted on an ordered advance included.

**Tests.** `formations/post_tests.rs`: the line stands still while three leaders fall (fails without the rule), and still follows a new leader who is ordered forward.

## Amendment: settled men stay put (23 December 2026, requested by the owner; numbers provisional)

**Context.** Men kept getting up from good cover, even dug in. In the first 200 s of *Bois-le-Comte* (3 battles) each German behind the wall set off about once a minute, nearly always from cover, and 99 of 306 times out of a finished pit. The squad's line was the main cause:

- A man who ducked and lost sight of the enemy walked a pace or two back to his exact place in the line.
- A halted squad turned to face each new contact of its leader, and any spot he stepped to. The ends of its line swept across the ground, and men were pulled out of cover once they were 8 m from their place: about 210° of turning a minute in the Vaux encounter.
- When a leader shifted to cover nearby, his whole squad got up and moved with him.

**Decision.**

- **A sheltered man stays** (`decisions/settled.rs`). A man in cover from his main known threat, or in a finished pit that faces it, keeps his spot while his place in the line is within 16 m, twice what a man in the open is allowed. He goes when his leader moves off.
- **A holding squad lets its leader shift** (`formations/mod.rs`). While a squad that holds is halted, its leader may move to cover nearby (within `reposition_radius`) without his men following. Any other squad follows its leader however short his move: attackers close in short bounds, and a trial in which men waited for a longer march left the French lead squad short of its charge in the Vaux encounter.
- **A halted squad keeps its front** (`formations/slots.rs`). It turns only when its threat lies more than 45° off its front, the angle that already counts as a wheel. This replaces §2's heading from any goal over 1 m away: only a march sets the heading now.
- **Unchanged:** Close Order (`formationOverCover`) keeps its ranks regardless. Orders, withdrawals and charges are decided first, as before.

**Consequences.** Moves by men who had sat still for 3 s, per man and minute, first 200 s, seeds 1 to 3:

| Side | Before | After | Out of a finished pit |
| --- | ---: | ---: | ---: |
| *Bois-le-Comte*, Germans | 0.98 | 0.15 | 99 → 0 |
| *Château-Bois*, Germans | 0.28 | 0.04 | 56 → 2 |
| Vaux encounter, French / Germans | 0.45 / 0.59 | 0.46 / 0.50 | 4 → 6 |

French–German wins: *Bois-le-Comte* 6–14 before, 1–13 after; Vaux 46–34, 10–11; *La Ferté* 24–6, 4–6.

**Tests.** `decisions/settled_tests.rs` and `formations/post_tests.rs`.

## Amendment: no stopping and starting (23 December 2026, #161 and #162, requested by the owner; numbers provisional)

**Context.** An audit of what every soldier did in 12 battles (the four 1914 scenarios, seeds 1 to 3) found that 61% of all moves were shorter than 1.5 m. On the march, a man made for where his place had been when he decided, reached it, and stood until he decided again. A man going to look for a lost enemy turned back whenever another man had used up that tick's route search, and set off again on the next.

**Decision.**

- **On the march he makes for where his place will be** (`formations/lead.rs`): the place moves on towards the leader's goal by as far as the leader walks in 1.25 of his longest wait between decisions. It never passes the leader's goal, and it is the true place when he halts. His catch-up pace still goes by the true place.
- **A man standing still sets off after a marching squad only for 1.2 m or more** (`decisions/settled.rs`). Once walking he keeps up as before.
- **Nobody gets up in a fight for next to nothing** (`decisions/reposition.rs`): another firing position must be better by at least 0.05 of the exposure scale from 0 to 1.
- **A man on his way to look sees it through** (`decisions/investigate.rs`), while his spot still shows him the place. A man on a post who could see the place by rising where he is stays and watches (ADR 0025 §2).

**Consequences.** The same 12 battles, with these rules and those of #159, #160, #163 and #164, against the version before them. Counts are over whole battles:

| | Before | After |
| --- | ---: | ---: |
| Moves shorter than 1.5 m, per 100 man-minutes in combat | 134 | 53 |
| Men who turned back from looking within seconds | 1,296 | 14 |
| Men who stood up where they had halted | 2,222 | 1,080 |
| Seconds spent digging while working the rifle | 16,778 | 0 |

- **Squads march faster**, as they no longer halt on the way. At *La Ferté* the flank reached the lane's end 11 s sooner and charged without its covering fire, so the covering escouades' timer goes from 60 s to 46 s and the St-Étienne opens 8 s sooner (`la_ferte_orders1914.rs`).
- **Defenders gain most**, since they no longer show themselves. French–German wins, 24 battles each: *La Ferté* 18–6 before, 14–10 after; *Bois-le-Comte* 7–17 before, 1–23 after (the seeds before and after are not all the same).

**Tests.** `formations/lead_tests.rs` and `decisions/settled_tests.rs`.

## Amendment: a man keeps his place in a lane (25 December 2026)

**Context.** In a corridor the followers were numbered left to right, as in Line, and the numbers then filled the files from the front. A man who drifted a few centimetres sideways was given a place several metres farther back or forward, so men in the *La Ferté* lane kept turning round to swap places.

**Decision.** In a corridor the foremost men take the front row, and within a row they stand left to right (`corridor::order_followers`). Other formations are ordered as before.

**Consequences.** Sharp reversals on the march down the lane fell from 273 to 43 (seed 1). The flank reaches the lane's end 6 s sooner, at 264 s, so the covering escouades' timer goes from 46 s to 40 s to keep their fire on time, and the St-Étienne opens 6 s sooner (`la_ferte_orders1914.rs`). With all the changes of this date, French–German wins over seeds 1 to 28 were 11–17 before and 10–18 after; with the old timer they were 5–23.

**Tests.** `formations/corridor.rs`, `a_man_keeps_his_row_whichever_side_he_walks_on`, and `formations/corridor_tests.rs`, `nobody_turns_back_while_the_squad_marches_down_a_lane` (fails without the rule).

## Amendment: at La Ferté every part starts on word, not on a clock (25 December 2026)

**Context.** The covering escouades and the St-Étienne counted seconds from the moment the 1re escouade crossed the crest. Each time a rule changed how fast men walk, the fire came too early or too late, and the timer had to be set again: 60 s, then 46 s, then 40 s.

**Decision** (`la_ferte_orders1914.rs`). Nobody waits on a timer. Word travels by runner and takes about a minute, so it is sent early:

- The 3e and 4e escouades wait at the edge of the wood, just behind the crest, and line the crest on word that the 1re has reached x = 200 m in the lane.
- The St-Étienne opens fire on word that the 2e, which follows the 1re, has reached x = 177 m.

The single-escouade variant of `report1914` tests something else and keeps the old timing in its own plan.

**Consequences.** The gun opens at 251 s (252 s before). French–German wins over seeds 1 to 28 are 8–20 (10–18 before), a difference within chance. When all the men walk from 10% slower to 10% faster, the time between the charge and the covering fire shifts by about 12 s, against 22 s with the timer (measured with the first signal at x = 203 m).

**Rejected.** Opening the gun when the 3e sets out gave the French 20–8, but the MG 08s hardly fired: 76 to 93 rounds in their first 80 s, against 181.

**Tests.** `definitions/scenarios_orders_tests.rs` and `la_ferte_mg_08s_fire_grazing_bursts_into_the_french_assault`, unchanged.

## Amendment: orders move a low-initiative squad, and a new preset replaces the old one (26 December 2026)

- The exemption in §5 for a squad holding a delivered order was never built: a man beyond his leader's voice stood still, so the end of a long line or column stayed behind when the squad was ordered to move. He now follows the order. Without an order he still waits. The pause after a leader falls holds either way.
- Of the 1914 battles this changes only *Vaux*, where both sides now bring their whole strength to the bridge. As written, 61 French against a full *Zug* of 73, the French went from 6 wins in 20 to 2 in 40.
- Numbers alone decide that. With equal numbers the west (French) end won 73 of 140 battles, over seven set-ups that varied the size of the squads and the nations. With 64, 67 and 70 Germans the French won 8, 4 and 4 of 20.
- By owner decision the last German *Gruppe* is removed from *Vaux*, which leaves 61 against 64: the French win 13 of 40. Four German squads still lead, as before.
- Applying a preset (§7) only wrote its settings over those already there, so whatever the new preset does not mention stayed from the old one: German drill followed by March Column left a column that still held its charge until the enemy was suppressed. What is left of the old preset now goes back to inheriting, and settings changed by hand stay.
- A scenario stores no preset name, so the old preset is recognised by its settings: the preset of which most is unchanged, if that is more than half of it (`lib/doctrine-presets.ts`). A hand-made setting that equals the old preset's cannot be told from it and goes too.

## Amendment: seeing the way through, close order, and the last grenades (26 December 2026)

- **To a firing position, too.** The rule that a man on his way to look sees it through now covers a man on his way to a firing position that will show him the enemy (`decisions/investigate.rs`). A *Protected* way there leads out of sight. He used to lose the enemy, step back to look, see him, and set out again, without end.
- **He has looked.** A man on the attack who sees the reported spot from where he stands is done looking and marches on. He used to be sent to look from that same place: he halted, went down, and with a report every second never got up again. More men reach such places now that they see the way through, so *The mill hamlet* showed it.
- **Close order needs an order.** `formationOverCover` has no effect in *Loose* (§3), but it still made those men walk upright under fire. Whether a man marches in close order is now decided by the formation his squad is in (`CombatState::close_order`).
- **The last grenades.** With the grenade policy *Only when the rifle is empty*, a man whose rifle is empty first throws what he has at an enemy in reach, then withdraws (`Battle::throws_before_leaving`). Before, he withdrew at once and threw nothing. A man who is badly hurt, or has been ordered back, goes at once.

**Tests.** `battle/decide_tests.rs`, `decisions/acceptance_tests.rs` and `morale/tests/approach.rs`, one for each; all fail without the change.

## Amendment: who leads, whom his word reaches, and slow deployment (26 December 2026, decided by the owner; numbers provisional)

- **A leader who is sent back hands over.** When his wound brings him to his fall-back line, the next man leads and the squad stays; before, it went back with him. He leads on only when every other man is as badly hurt (`command::lead_order`, used by formations, contact sharing, morale and orders alike). A leader who withdraws because his rifle is empty still takes his squad along.
- **The word passes from man to man.** A low-initiative man out of his leader's earshot stood still. He now follows as long as a chain of squadmates, each within a voice of the next, runs back to the leader (`formations/word.rs`). Where the chain breaks he still waits. Volley orders are not passed on.
- **Deployment inertia slows the men.** It only lengthened the time in which the *leader* walks slowly, so his men reached their places as fast as ever. While the squad re-forms, inertia above 1 now divides their pace too. At 1 nothing changes.
- **Presets that charge come near enough to do it.** A man stops at his approach distance, which these four presets left at the default 100 m, beyond their charge distance of 60 or 70 m. It is now 10 m inside it.
- The editor hides *Formation* for a soldier in a squad, *Deployment inertia* for one who follows, and *Mission* for one who keeps with his leader: they had no effect there. A soldier who already overrides one still sees it, so that it can be reset.

**Tests.** `command_tests.rs`, `formations/word_tests.rs`, `formations/shakeout_tests.rs` and `definitions/presets.rs`.

## Amendment: watching for an enemy who ducks, and reaching cover (26 December 2026; numbers provisional)

**Context.** In *The mill hamlet* the French shuffled about on their crest: over four moves per man and minute in contact, half of them under 1.5 m. Counting what set off each move over 12 battles showed two causes the amendments of 23 December had not covered.

**Decision** (`decisions/settled.rs`).

- **A halted man watches for 5 s** (`WATCH_SECONDS`) after he last saw an enemy or was hit before he goes to look for him or marches on. An enemy who drops out of sight has usually only ducked. Leaders used to set off for an objective 250 m away within a second, take their squads with them, and stop again when the enemy showed himself. The watch must stay well under the 10 s for which a contact is remembered: at 10 s nobody would ever go to look.
- **A man in formation reaches the cover he set out for.** When the enemy dropped out of sight on the way, he stopped in the open, and set out again when he saw him. He now goes on, as long as the spot lies within the distance from his place that a halted man is allowed.

**Consequences.** Seeds 1 to 6 of each 1914 battle, before and after, with the ending rule of the same date (ADR 0014). French / Germans, per man and minute:

| | Before | After |
| --- | ---: | ---: |
| *The mill hamlet*: moves begun in contact | 4.34 / 0.55 | 3.41 / 0.60 |
| *The mill hamlet*: getting up while halted | 1.05 / 0.38 | 0.68 / 0.45 |
| All five battles: moves begun in contact | 2.26 / 0.89 | 1.92 / 0.84 |
| All five battles: changes of mind | 0.23 / 0.26 | 0.21 / 0.35 |

Six battles are few for this: two sets of 20 hamlet battles with the same rules gave 3.21 and 4.17 moves. Over 40 hamlet battles the French went from 4.39 to 3.65 moves, and from getting up 0.91 times to 0.65.

French wins in 20 battles: *Bois-le-Comte* 1, now 0; *Château-Bois* 0, now 0; *Vaux* 11, now 8; *La Ferté* 4, now 7; *The mill hamlet* 7, now 4. Each difference is within chance.

**Rejected.**

- Letting a leader shift to cover without his men in every squad, not only in one that holds: at *Vaux* French charges fell from 21.6 to 4.4 a battle, as in the trial of 23 December.
- Freezing the places in the line of a halted squad in a fight: 16% fewer moves for the French, but about half as many changes of mind again.

**Tests.** `decisions/settled_tests.rs`, one for each; both fail without the rule.

## Amendment: the mill hamlet has an attack plan (26 December 2026, owner decision; numbers provisional)

**Context.** *The mill hamlet* had no French orders. The section shot from its own crest and bled away there. In a battle traced step by step its battery and its 75 silenced both German guns within about 90 s, and nobody used the opening.

**Decision** (`definitions/la_ferte_orders1914.rs`, `give_escouades`). The four escouades have the orders of *La Ferté*, which lies on the same ground. The 1re and 2e go down the sunken lane and charge the MG 08 and the end of the terrace wall. The 3e and 4e wait in the wood, then line the crest while the flank is still in the lane. The 75 fires at will from the start, and the battery as before.

**Consequences.** Before and after: French wins over 40 battles, the rest over 6 battles, French / Germans.

| | Before | After |
| --- | ---: | ---: |
| French wins | 10 of 40 | 32 of 40 |
| Moves begun in contact, per man and minute | 3.57 / 0.58 | 0.55 / 1.02 |
| Changes of mind, per man and minute | 0.36 / 0.98 | 0.20 / 1.25 |

*La Ferté* plays as before. Over 40 battles each on the same rules, the French win 2 at *Bois-le-Comte*, none at *Château-Bois*, 13 at Vaux and 15 at *La Ferté*. The owner left all four as they are: at *La Ferté*, which leaned French at 24–6 on 23 December, the turn came from defenders who keep to their cover.

**Rejected**, with French wins in 10 battles unless noted:

- Two escouades cross the valley to the cottages, or charge the wall's middle, once the guns are silent: 3 or 4. They stopped on the crest's forward slope and never reached the cottages.
- The crest escouades open fire from the start: 3.
- The crest escouades follow to the cottages: none.
- The crest escouades wait until the flank leaves the lane: 13 of 20, at a higher cost to the French.
- One escouade flanks and three cover it: 19 of 20, too sure a win.

**Tests.** `definitions/scenarios_orders_tests.rs`: `the_hamlets_flank_nears_its_assault_line_unhurt_behind_the_75`. `report1914` has a "no standing plans" control for the hamlet.

## Amendment: no waiting where the way bends (28 December 2026; numbers provisional)

**Context.** The rule of 23 December has a man on the march make for where his place will be by his next decision. Where the way bends, the spot he makes for is nearer than that. He reached it early and stood until his next turn to decide, while his leader walked on.

**Decision** (`FormationSystem::marches_on`, `formations/lead.rs`). A man who has come to where he was going while his leader is still on the move decides again at once.

**Consequences.** Before and after, on the same seeds:

| | Before | After |
| --- | ---: | ---: |
| Men who stopped and set off again on the march, 4 battles, *La Ferté* / hamlet | 1,542 / 1,646 | 652 / 655 |
| French wins of 40, *La Ferté* | 13 | 24 |
| French wins of 40, *The mill hamlet* | 34 | 32 |
| French wins of 40, Vaux | 15 | 18 |
| French wins of 40, *Bois-le-Comte* | 3 | 4 |
| French wins of 40, *Château-Bois* | 0 | 0 |

*La Ferté* turns on when the 3e and 4e escouades reach the crest. With the 1re's signal point moved by one or two metres, so that they set out up to about 2 s sooner or later, the French win this many of 40:

| Signal point moved by | Before | After |
| --- | ---: | ---: |
| nothing | 13 | 24 |
| 1.2 m, sooner | 21 | 25 |
| 2.4 m, sooner | 24 | 20 |
| 2.4 m, later | 17 | 22 |
| All four | 75 of 160 | 91 of 160 |

So 13 was the low end of a wide range, and most of the step from 13 to 24 is timing. The owner accepted *La Ferté* at about 20 to 25 of 40.

**Tests.** `formations/lead_tests.rs`, `nobody_waits_where_he_has_come_to_while_his_leader_walks_on` (fails without the rule).
