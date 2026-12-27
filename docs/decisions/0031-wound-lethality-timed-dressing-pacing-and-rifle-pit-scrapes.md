# ADR 0031: Wound Lethality, Timed Field Dressing, Pacing, and Rifle-Pit Scrapes

- **Status:** Accepted (phase H4 of [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md)). On 13 December 2026 the owner chose the numbers below: the plan's middle-ground trauma table, a 5 s field dressing, both pacing changes made in the engine rather than in scenario data, and rifle-pit scrapes in scope now (Checkpoint 5: a non-deforming cover overlay, so `SCOPE.md`'s "terrain deformation" exclusion is untouched). The owner approved the resulting outcome changes and the refreshed `fingerprints.json` at Checkpoint 3 the same day.
- **Amends:**
  - [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md) §3: the first-hit trauma table, and instant self-aid and buddy stabilization.
  - [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md) §6: Column → Line and Column → Skirmish Line transition times.
  - [ADR 0020](0020-objective-zones-and-territorial-victory.md): a floor on a zone's capture time.
- **Related:** [ADR 0007](0007-agent-workflow-and-human-checkpoints.md) (checkpoints), [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md) (traced shots), [ADR 0027](0027-fitted-cover-postures-and-ducking.md) (ducking).

## Context

These are deliberate realism-against-observability and pacing trade-offs, not historical bug fixes:

- **Soft first hits:** ADR 0023 softened a first rifle hit to the torso to `4% KIA / 14% WIA / 82% walking wounded`, so that walking wounded and medical care stayed visible in short fights. Rifle hits rarely put a man down.
- **Instant care:** bandaging his own wound or stabilizing a comrade took one tick, so it cost a soldier nothing.
- **Quick deployment:** a squad shook out of march column into line in 5–6 s. Marching into contact in column carried little risk.
- **Sprint-through captures:** objective zones authored with a few seconds' hold could be taken by running through them.
- **Unused spades:** every 1914 rifleman carried an entrenching tool that did nothing, though both armies' regulations taught digging a shallow pit on halting.

## Decision

### 1. Trauma table (`wounds/zones.rs`)

A first full-power rifle hit (55 damage) on a healthy soldier:

| Zone | KIA | WIA (incapacitated) | Walking wounded |
| --- | ---: | ---: | ---: |
| Torso | 12% | 38% | 50% |
| Head, unhelmeted (`head_armor_factor` 0) | 65% | 30% | 5% (graze) |
| Limb | 1% | 18% | 81% |

- **Kept from ADR 0023:** the sharp escalation on repeat torso hits and on hits to the already wounded, the severity scaling for pistols and other weak rounds, the helmet hook, and the bleeding rates.
- **Ratio:** first torso hits wound about three men for every one they kill (WIA:KIA 2–3.6 in the native test).
- **Status:** a provisional gameplay trade-off, not a historical constant.

### 2. Timed field dressing (`wounds/dressing.rs`)

- **Time:** a field dressing takes `WoundSpec::dressing_seconds`, 5 s for every 1914 soldier, whether he bandages his own wound or stabilizes an incapacitated, bleeding comrade within the 1.5 m buddy radius (ADR 0023 Q1).
- **No firing meanwhile:** while dressing he fires nothing, his aim is broken off, and he chooses no other action. A seated gunner who is dressing is not ready to fire the gun.
- **Effect only when finished:** the healing or stabilization, and the use of the dressing, happen when the time is up.
- **Interruptions:** he stops and keeps the dressing if he is hit again, goes down, breaks or routes, or comes into melee contact. A comrade's dressing also stops if the comrade stops bleeding or moves out of reach.
- **Cooldown:** the self-aid cooldown counts from the start of a dressing.
- **Hands free first (amendment, 24 December 2026):** he starts bandaging himself only once he has finished working the bolt or reloading. Before, he could start with a half-done reload, and an interrupted dressing then left the rifle loaded early.
- **No double treatment:** a patient already being treated is not claimed by a second rescuer.
- **Legacy units:** units without a `WoundSpec` (test dummies) still dress instantly.

### 3. Column shakeout (`formations/slots.rs`)

- **Duration:** a squad moving from `Column` into `Line` or `SkirmishLine` takes 12 s if it has 6 men or fewer and 18 s if it has 16 or more, linear in between.
- **Scaling:** this is multiplied by `deploymentInertia`, as every reorganization time is (ADR 0018 §6).
- **Other transitions** keep ADR 0018's times. They no longer depend on squad size.

### 4. Objective capture floor (`objectives/mod.rs`)

- **Floor:** a zone takes at least `MIN_CONSOLIDATION_SECONDS` (45 s) of uncontested control to capture, whatever shorter `holdSeconds` its scenario authors.
- **Longer holds are kept** as authored.
- **No scenario change:** scenario data and validation are unchanged.
- **Browser:** the floor reaches the browser as the generated `OBJECTIVE_RULES.minHoldSeconds`. Map Maker notes it beside a shorter authored hold.

### 5. Rifle-pit scrapes (`earthworks/`)

- **Who digs:** a soldier with an entrenching tool who is holding where he stands on `Open`, `Brush`, or `Mud` ground.
  - **Holding** means one of: `Defending`; `Engaging`; `Pinned`; or `Searching` with `Mission::Hold`, with no movement goal.
  - **Not digging:** a man who is broken, in melee, dressing, or seated at a gun.
  - *Amendment (23 December 2026, [#159](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/159)):* nor does a man whose hands are busy: working the bolt, reloading, or fixing a bayonet (any action cooldown). Before, the pit grew through his firing cycle.
  - **When:** he digs only on ticks he takes no other action.
- **Time:** a scrape takes 30–45 s of work, spread by soldier ID (no RNG). The work stays with the map cell, so a half-dug scrape can be finished later.
- **Berm:** a finished scrape is a per-cell record of a low spoil berm.
  - **Facing:** toward his primary known threat when it was finished, else toward his side's front.
  - **Height:** 0.45 m.
  - **Position:** 0.6 m in front of the man in the cell.
  - **Facing the wrong way (amendment, 27 December 2026, [#254](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/254)):** a man in a finished scrape whose berm does not stand between him and his front digs it again like any other, in the same time. The old berm stands until he is done. Before, a cell took one scrape for good, so a captured one never covered its new owner.
- **Effect on shots:** only a round about to strike him tests the berm.
  - **Stopped:** a round from in front that is below the crest at the berm hits the ground there.
  - **Crest while he fires:** while he is up on his weapon rather than ducked (ADR 0027), the crest counts 0.15 m lower: his head and shoulders show over it.
  - **Not stopped:** a round from behind the berm.
- **He stays in it (amendment, 23 December 2026, `decisions/settled.rs`):** the choice of a better position knew nothing of the berm, so men left finished pits for walls nearby. A man whose berm faces his main known threat now stays while he can fire from there, and on the Hold mission he does not climb out to look for a lost contact.
- **Non-deforming:** the map, terrain cache, sight lines, and movement are untouched. Hence no schema change and no Checkpoint 5 change to `SCOPE.md`.
- **Cost:** a battle in which nobody carries a tool does no earthwork work at all.

### 6. Inspector readout (UI_IMPROVEMENTS U2 integration)

- **New field:** `UnitSnapshot` and the inspection reply gain an optional `fieldwork` (`FieldworkSnapshot`): what he is busy with (dressing his own wound, dressing a comrade, digging, or lying in a finished pit), the share done, and a dressing's seconds left.
- **Privacy:** like his morale and weapon, it is shown only for the viewer's own soldiers.
- **UI:** the live inspector shows it as a *Work* chip.

## Consequences

- **More decisive fire:** first hits drop men far more often; walking wounded become rarer and WIA more common.
  - **Fewer second hits:** men now go down on the first hit, so fewer take the escalating repeat hits. Some casualties therefore shift from KIA to WIA, and totals change little.
  - **Report:** recorded against the H3 baseline in the H4 report (`report1914 --seeds 20`).
- **Care has a price:** a wounded man or his rescuer is out of the fight for 5 s, and fire can break the dressing off.
- **Pacing:**
  - Squads caught in march column pay for it.
  - Objectives must be held for at least 45 s; the built-in scenarios' short holds now play at 45 s.
- **Cover for defenders:** defenders who hold on open ground dig in within the first minute. Grazing fire then strikes the berm unless it comes over the crest, from a flank or from behind.
- **Fingerprints:** generic `infantry` carries the wound model and an entrenching tool, so the doctrine suite's outcome fingerprints change. `fingerprints.json` was refreshed with Checkpoint 3 approval.
- **Doctrine test:** the fallback doctrine check now counts only seeds where a soldier was walking wounded below `fallbackHp`, since only such a man can fall back, and it also requires a clearly higher mean falling-back share (owner-approved test change).

## Verification

- **Native trauma test** (`wounds/care_tests.rs`): 20,000 seeded first hits per zone fall within ±1.5 points of the table.
- **Native dressing tests** (`wounds/care_tests.rs`):
  - self-aid finishes in exactly 5 s with fire held;
  - a fresh hit or routing interrupts it and keeps the dressing;
  - buddy stabilization takes the rescuer 5 s;
  - the inspector shows the seconds left.
- **Native shakeout tests** (`formations/shakeout_tests.rs`): 12 s for a 5-man squad, 18 s for 16 men, halved at inertia 0.5, linear in between; forming column is unchanged.
- **Native floor tests** (`objectives/floor_tests.rs`): a 5 s zone takes 45 s; a 60 s zone keeps 60 s.
- **Native scrape tests** (`earthworks/tests.rs`):
  - a holding rifleman scrapes open ground in 30–45 s;
  - there is no scrape without a tool or on road or woodland, while brush and mud dig;
  - against grazing fire, a man up in the pit takes fewer than half the hits he would in the open, one ducked takes at most 2%, and one shot from behind takes as many as in the open;
  - the inspector shows the share dug, then the pit.
- **Browser tests:** the live inspector shows a holding French rifleman *Digging in* with a rising share (`live-inspectors.spec.ts`), and Map Maker notes a hold below the floor (`map-maker.spec.ts`).
- **Reports:** `report:doctrine`, `report1914 --seeds 20`, and `bench:rust:check` are recorded at Checkpoint 3.

## Amendment: dressing on the march, and a wound on the same tick (25 December 2026, #221)

- A man walking past a bleeding comrade began to bandage him and walked out of reach, so the dressing was dropped. He now stops beside him until it is done, and then walks on. Falling back, charging, engaging or running away still takes him from the wounded man.
- A dressing now closes only the wounds it was put on. A hit on the tick it was finished used to be healed with the old wound; the new wound now bleeds.
- The extra water a man with dysentery loses is now a share of the normal drain (35% more). It was a fixed rate from before the normal drain was lowered on 11 December, and had become about 120 times that drain. ADR 0023 calls it mild.
- `report:conduct` before and after, six seeds: *Bois-le-Comte*, *Vaux*, *Château-Bois* and the mill hamlet are unchanged. At *La Ferté* all 4 dressings of comrades were finished, against 4 of 6 before.

## Amendment: a sick man keeps his dressing (26 December 2026)

A sick man's condition cannot rise above his ceiling (ADR 0023). He was still below full health there, so he used up one dressing after another that could do nothing for him. He now treats himself only while bleeding or below that ceiling (`wounds::select_self_medical`).

**Test.** `wounds/care_tests.rs`, `a_sick_man_at_his_best_keeps_his_dressing` (fails without the change).

## Amendment: his own wounds and his comrades' (26 December 2026, decided by the owner)

- **The HP threshold is gone.** Every wound bleeds until it is dressed, and a bleeding man is treated whatever his health, so *Use at or below HP* decided only when a man whose wound was already dressed used up a second dressing on it. It may return with wounds that do not get worse, such as bruises. A man now dresses his wound only while it bleeds, so that second dressing, and the health it gave back, are gone. This replaces the ceiling rule of the amendment above.
- **The policy is about his own wounds.** *Never* also kept a man from helping others. That is now a setting of its own, `aidComrades`, on by default. Turned off, it keeps a gunner at his gun.
- The policy `lowHealth` keeps its name in files. The editor calls it *At once, even in contact*, which is what it does.
- **The fall-back slider starts above 15 HP**, where a wounded man collapses anyway. Below that stands *Never*, stored as 0.

**Tests.** `wounds/care_tests.rs`, `whether_a_man_bandages_comrades_is_a_setting_of_its_own`; `definitions/presets.rs`.

## Amendment: seeing to the wounded (26 December 2026, decided by the owner)

**Context.** In 15 battles (three seeds of each 1914 battle) 539 men went down, 224 bandaged themselves, 159 bled to death and 2 were helped by a comrade. A man helped only within 1.5 m and only in a full lull. When a sound comrade was within 10 m of a bleeding man, he was in such a lull for 14% of the time. Walking farther under the same rule helped no more than 7. Prisoners never bandaged themselves at all.

**Decision.**

- **An idle man goes to a bleeding comrade within 10 m** (`battle/aid.rs`), if the way there is straight and clear. One helper goes to each wounded man: the nearest who is free.
- **He is free** (`wounds::aid::free_to_help`) when he stands halted, has not fired for 10 s, is not under fire, does not bleed himself, and knows of no enemy within 100 m. An enemy farther off does not keep him, seen or reported. A man hit by somebody he has not made out is not free.
- **These do not go:** group leaders, gun crews, men under orders, men whose squad is moving, rallied men who are still Shaken, and men with *Bandage wounded comrades* off. A man who has not been sent still helps within 1.5 m only in a lull, as before.
- **The enemy comes first.** Fire, an enemy near him or his squad moving off ends the walk.
- **The wounded man's own dressing is used first**, the helper's only if he has none. Every man carries one, so helping used to leave the helper without.
- **A prisoner bandages his own wound at once**, unless his policy is *Never*. The enemies around him are his guards.

**Results**, same seeds before and after:

| 15 battles, all sides | Before | After |
| --- | ---: | ---: |
| Went down | 539 | 513 |
| Helped by a comrade | 2 | 25 |
| Bled to death | 159 | 90 |
| Still bleeding when the battle ended | 154 | 195 |
| Seconds prisoners spent bleeding on their feet | 2266 | 164 |

The battles were also shorter (4698 s against 5676 s in all), so part of the fall in deaths is men still bleeding at the end. At *Vaux* nobody is helped: the men there are never out of the fight. French wins in 20 battles: *La Ferté* 6 → 4, *Vaux* 10 → 11, the mill hamlet 4 → 7, *Bois-le-Comte* 0 → 1, *Château-Bois* 0 → 0.

**Tests.** `wounds/aid_tests.rs`. `report:conduct` no longer counts a prisoner seeing to his wound as a broken man at fault.
