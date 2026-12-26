# ADR 0032: Regulation Doctrine, Charge Trigger, Entrenching on Hold, and National Specs

- **Status:** Accepted (phase H5 of [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md)). The owner approved the two new doctrine fields and the schema v9 bump on 12 December 2026 (Checkpoints 2 and 3). On 16 December 2026 the owner chose:
  - `entrenchOnHold` defaulting to `true`, so H4's digging is unchanged;
  - the observable "fire slackened and target down" rule for `chargeTrigger: enemySuppressed`;
  - the national spec distinctions below.
- **Amends:**
  - [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md) §5: the 1914 catalog's drill and morale values now differ slightly by nation.
  - [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md):
    - §1 gains two doctrine fields;
    - §7 gains two regulation presets;
    - the built-in 1914 scenarios no longer use `Volley`.
  - [ADR 0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §5: whether a soldier digs is now a doctrine choice.
- **Related:** [ADR 0007](0007-agent-workflow-and-human-checkpoints.md) (checkpoints), [ADR 0015](0015-melee-and-the-bayonet-charge.md) (charges and shock), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) (drill).

## Context

- **Missing assault rule:** the 1906 German *Exerzier-Reglement für die Infanterie* teaches an assault only once fire superiority is won. Doctrine could only say "charge inside `chargeDistance`".
- **Digging not chosen:** since ADR 0031, every 1914 soldier with a spade digs in when he halts. A doctrine could not tell him not to (the offensive spirit of the April 1914 French *Règlement de manœuvre*).
- **Volley defaults:** every built-in 1914 scenario still had fire bases firing synchronized volleys. Both regulations of 1914 taught fire at will for skirmish lines (*Schützenfeuer*, *feu à volonté*).
- **Identical nations:** French and German soldiers had identical drill and morale. The institutional differences between the armies (the German long-service NCO cadre; the French emphasis on the assault) did not show at all.

## Decision

### 1. `chargeTrigger` (`decisions/charge.rs`)

- **Values:** `distance` (default, the rule until now) or `enemySuppressed`.
- **`enemySuppressed`:** a Steady soldier inside `chargeDistance` starts a charge only when he sees fire superiority won. That means:
  - **fire slackened:** his own suppression is below `CHARGE_SUPPRESSION_MAX` (25, about one near miss's worth);
  - **a fresh sighting:** the nearest enemy he knows of is one he sees now, not a report and not an old sighting (within `sight_far_refresh_ticks`);
  - **that enemy is down:** he shows less than `DOWN_BODY_HEIGHT_M` (0.6 m) of body, which means prone, or ducked to prone height behind cover. A kneeling man shows 1.25 m.
- **No unseen leaks:** the rule reads only the soldier's own morale and threat memory, never an enemy's internal state.
- **Once started:** a charge, once begun, continues as before.
- **Status:** the numbers are provisional.

### 2. `entrenchOnHold` (`earthworks/mod.rs`)

- **Values:** `true` (default) or `false`.
- **Effect:** with `false`, a soldier never digs a rifle pit, whatever ADR 0031 §5 would allow.
- **Why `true` is the default:** the plan proposed `false` before H4 shipped digging for every tool carrier. The default keeps ADR 0031's behaviour, so built-in and authored scenarios that leave the field out play as before.
- **Cost:** a battle in which no tool carrier may entrench does no earthwork work at all.

### 3. Regulation presets (`definitions/presets.rs`)

| Preset | Formation | Fire | Initiative | Charge | Bayonet | Entrench |
| --- | --- | --- | --- | --- | --- | --- |
| *1906 German Infantry Drill (Ex. R. f. d. I.)* | Skirmish line, cover | At will, Aimed, 3 per target | High (*Selbständigkeit*) | 60 m, `enemySuppressed` | On charge | Yes |
| *1914 French Infantry Drill (Règlement, 20 Apr 1914)* | Skirmish line | At will, Aimed, 3 per target | Low (officer-led advance) | 70 m, `distance` | On charge | No |

- **Kept presets:** *1914 Close Order* and the volley fire base (renamed *1914 Fire Base (Volley)*, same ID) stay for comparison.
- **No national stereotypes:** both armies made costly dense attacks in August 1914, and *Auftragstaktik* is a later term. The presets follow the regulations' texts only.
- **Fire and manoeuvre:** fire and movement between squads stays an Officer Mode plan (ADR 0024 §2a), as in *Château-Bois*, not a preset.

### 4. Built-in scenarios fire at will

- ***Bois-le-Comte*:** the German *Zug* and the two French fire-base *escouades* fire at will (`Aimed`, at most 3 shooters per target) instead of in volleys.
- ***Vaux-sur-Semois*:** the rear *escouade* and the rear *Gruppe* drop their volley override and keep their vanguard's controlled fire at will.
- ***Château-Bois*:** the support *escouade*'s standing plan orders fire at will.
- **Volley stays available:** in the editor and in its presets.

### 5. National spec distinctions (`definitions/ww1/`)

These are kept within about 5–10% and drawn from institutional structure, not national character. All are provisional.

| | French | German |
| --- | --- | --- |
| Drill (bolt under suppression, volley discipline, ADR 0026 §5) | 0.83 | 0.88 |
| Morale lost when a squad's leader falls (`leader_loss_shock`) | 10 | 9 (riflemen, NCOs, MG leaders) |
| Go-on chance of a charging rifleman when a comrade falls (`charge_steadiness`, new `MoraleSpec` field) | +0.10 | 0 |

- **German cadre:** the 10% steadier handover models the long-service NCO cadre taking over a squad.
- **French assault:** the charge steadiness models assault cohesion, alongside the Lebel's longer reach with the bayonet.
- **Other units:** officers' and NCOs' morale specs are otherwise unchanged. Generic `infantry` and the test specs are unchanged.

### 6. Schema v9

- **Portable fields:** both fields are portable doctrine data in schema v9.
- **No conversion:** before beta, stored v8 saves are listed as unsupported and can be deleted (owner decision, 10 December 2026).
- **Omitted fields:** in Rust they default to `distance` and `true`.

### 7. Doctrine dominance (`sim-bench report1914`)

- **The cross:** a *Bois-le-Comte* section runs the French attack under each of the three presets (1906 German drill, 1914 French drill, Close Order). Each runs with French and with German unit definitions, on the same terrain and seeds.
- **Caution:** the German-definition rows also change rifle, uniform conspicuity, and kit. They bound the national difference from above rather than isolate §5's deltas.

## Consequences

- **Doctrine suite unchanged:** with both fields at their defaults, the doctrine suite's outcome fingerprints are unchanged. Generic `infantry` has neither national spec.
- **1914 outcomes change:** the built-in 1914 scenarios change through §4 and §5, as recorded in the H5 `report1914 --seeds 20` against the H4 baseline. Results at acceptance (20 seeds, means):
  - *Bois-le-Comte as authored* (fire base now at will): the attack still fails by rout. It is shorter (82 → 70 s), with French losses unchanged at 33.8 and German losses 6.7 → 6.5.
  - *Vaux-sur-Semoy as authored*: the meeting engagement stays balanced but grinds longer (700 → 1037 s). France wins by rout 12 → 8 times, Germany 6 → 8, timeouts 2 → 4.
  - *La Ferté Ridge* and *Château-Bois*: the German defence holds as before (as authored: German wins 19 → 19; Château-Bois 20 → 20). Casualties move by at most about 1.5 a side.
  - *§7 cross*: Germany wins all 20 seeds in all six rows, so doctrine shows up in cost and tempo, not in the result. Close Order costs about 20 s more and about 5 more French casualties (34–35 → 39) than either skirmish drill, whichever unit definitions are used. Swapping French for German unit definitions moves either side's casualties by at most 1.5. No row charges, because the French attack breaks before it reaches charge distance.
- **Fire superiority waits:** a squad under `enemySuppressed` holds its charge while the enemy it faces still stands to meet it or keeps it under fire. It may therefore not charge at all against a steady, unsuppressed defender.
- **Doctrine Editor:** the editor (UI plan U6) shows `chargeTrigger` under *Engagement & Movement* and `entrenchOnHold` under *Supplies, Medical & Fieldworks*.

## Verification

- **Native charge tests** (`decisions/charge_tests.rs`), same scenario and seed throughout:
  - `distance` charges a standing defender that `enemySuppressed` does not;
  - `enemySuppressed` charges a prone defender;
  - it waits while its own suppression is held above the threshold, which `distance` ignores.
- **Native entrench test** (`earthworks/doctrine_tests.rs`): `true` and the default dig a scrape; `false` never starts one.
- **Native schema tests** (`types/schema_tests.rs`):
  - v8 JSON loads with the v9 defaults;
  - v9 fields inherit faction → group → soldier, validate, and round-trip;
  - bad values are refused.
- **Contract:** `ChargeTrigger` is checked against the generated TypeScript (`types/ts_export_tests.rs`).
- **Browser tests:**
  - `schema-v9.spec.ts`: Map Maker authoring, export, the library, and the Worker start command; a stored v8 save listed as unsupported;
  - `doctrine-editor.spec.ts`: the U6 editor, and a faction preset in Skirmish inherited by its squads.
- **Reports:** `report:doctrine` (unchanged fingerprints), `report1914 --seeds 20` including §7, and `bench:rust:check`.

## Amendment: waiting to charge, and settings that say what they do (26 December 2026, decided by the owner)

- **Men who wait for fire superiority stay down.** With `enemySuppressed` a man within charge distance stood up at once, and stood there until the enemy went down. He now keeps the posture he fires from, or his way of moving under fire, until the charge can start (`posture::within_reach`). Within 25 m everyone is still on his feet.
- **`balanced` is removed** from the position preference. It scored a place by how much of a man the enemy sees there, `cover` by how much he can hit; that differs only behind a wall between muzzle and eye height, and in the standard scenarios the two gave the same results. Older files that say `balanced` are read as `cover`. The standard scenario `position_balanced` goes with it.
- **Labels.** `entrenchOnHold` reads *Dig in when halted*, since halted attackers dig in too. The editor says that machine guns ignore *Spread fire after* and *Fire at suspected contacts*.

**Test.** `morale/tests/posture.rs`, `a_man_waiting_for_fire_superiority_to_charge_stays_down`.
