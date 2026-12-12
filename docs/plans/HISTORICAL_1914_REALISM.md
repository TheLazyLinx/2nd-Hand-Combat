# 1914 Historical Accuracy & Realism Plan — 2nd Hand Combat

Status: **Proposed planning document** (12 December 2026; merged via PR #43 and revised following technical and historical review).

This plan audits the current August–September 1914 France-vs-Germany infantry and heavy machine-gun simulation and lays out a standalone, PR-sized roadmap (**H1–H6**) within the existing infantry-combat scope.

**Separate scope-expansion proposal:** Enterable destructible buildings, 1914 off-map and direct-fire field artillery, calibre-scaled terrain deformation, tree shredding, and equipment destruction widen the baseline defined in [SCOPE.md](../../SCOPE.md) (`SCOPE.md:62`) and [ROADMAP.md](../sprints/ROADMAP.md). Those systems live in a separate proposal requiring an explicit Human Checkpoint 5 scope decision: [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md).

---

## Realism Philosophy, Scope & Attribution Policy

- **High tactical verisimilitude within current scope:** Fix verifiable historical inaccuracies (default German sidearm, 1916 scenario anachronism, single-tick MG bursts, fast MG setup, volley-default fire bases, inverted detachment OOBs), add analytic ballistic drop for grazing/plunging fire and long-range divergence, and surface explicit owner trade-offs where playability and lethality compete (wound probabilities, timed medical care, capture pacing).
- **Doctrine remains the primary variable:** Subtle national spec distinctions (~5–10%, marked **provisional**) never outweigh doctrine — with the same scenario and seed, changing doctrine must still produce an observable, understandable difference in outcome ([AGENTS.md](../../AGENTS.md) Rule 10).
- **Fix the engine, not the scenarios:** Built-in scenario win rates (such as Sprint G's 25–33% band for a 3:1 attack) are **diagnostic measurements to report**, never targets to manufacture by tweaking scenario dead-ground, budgets, or standing plans. When an outcome looks unrealistic, diagnose and fix the underlying behavior in `sim-core`.
- **Fixed per-phase balance baseline:** Every phase (H1–H6) runs `npm run report:doctrine` and `sim-bench report1914 --seeds 20` against a **fixed diagnostic baseline** before and after changes so each shift in casualties, WIA:KIA, or fingerprints is attributed to the exact phase that caused it rather than accumulating eight opaque updates.
- **Explicit non-goals for this document:**
  - Enterable buildings, field artillery, terrain deformation, and equipment destruction → [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md) (requires Checkpoint 5).
  - British BEF 1914 and later 1914 armies (Serbia, Austria-Hungary, Russia) → separate faction sprint per [ROADMAP.md](../sprints/ROADMAP.md).
  - 1915–1918 escalation (steel helmets, grenades, deep trenches/wire, gas, LMGs, SMGs, armour) and kilometre terrain ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)).
  - Zero new dependencies (Checkpoint 1) and zero unapproved asset additions (Checkpoint 6).

---

## Historical Sources & Calibration Policy

Every physical dimension, rate of fire, and organizational figure in this plan cites its source below; any value chosen for simulation pacing or readability is marked **`(provisional)`**, following [ADR 0017 §8](../decisions/0017-officer-sidearms-blades-and-weapon-switching.md).

| Reference | Scope Used Here |
| --- | --- |
| **German *Exerzier-Reglement für die Infanterie* (*Ex. R. f. d. I.*)**, 29 May 1906 (reprinted with *Deckblätter* 1–99 through April 1913) | *Schützenlinie*, *Feuerkampf* fire superiority, controlled independent fire (*Schützenfeuer*), junior-leader *Selbständigkeit*, entrenching when halted, *Gruppe* (1 *Unteroffizier* + 8) & *Zug* organization |
| **French *Règlement de manœuvre de l'infanterie***, 20 April 1914, and ***Règlement sur le service des armées en campagne***, December 1913 | *Feu à volonté*, fire-and-movement operational articles vs. offensive preface, *escouade* (1 *caporal* + 14) & *section* organization |
| **German *Maschinengewehr-Schießvorschrift*** & **Imperial German *MG-Kompanie* tables (1914)**; Goldsmith, *The Devil's Paintbrush* (1989) | MG 08 cyclic rate (`450–500 rpm`), 4–6 man *MG-Trupp*, *Pistole 08* for officers/gun handlers, *Gewehr 98* for supporting foot crewmen, *Karabiner 98AZ* (1914 designation; `Kar 98a` is 1923) for mounted/train troops |
| **French *Instruction sur les sections de mitrailleuses* (1914)**; Huon, *Les Armes françaises de 1914–1918*; **ADR 0017 §8** | St-Étienne Mle 1907 crew roles (*chef de pièce*, *tireur*, *chargeur*, *pourvoyeurs*), *Mousqueton Berthier Mle 1892* (3-round Mannlicher clip, `3.05 kg`, `945 mm`), *Mle 1892* revolver, rifle dimensions & masses |
| **German *Schießvorschrift für die Infanterie* (1909)** & **French *Instruction sur l'armement et les munitions*** | `7.92×57 mm S-Patrone` (~878 m/s muzzle, ~800 m/s average to 250 m) and `8×50 mmR Balle D` (~701 m/s muzzle, ~650 m/s average to 250 m) flat-trajectory danger spaces |
| **Walter, *The Luger Story* / *Rifles of the World*** | *Pistole 08* (`877 g`, `222 mm`, 8-round detachable magazine, `9×19 mm Parabellum`, ~350 m/s); *Mauser C96* private-purchase status; 1916 *C96 "Red 9"* wartime contract |

---

## Current 1914 Audit

### Already historically strong

- **Rifles, bayonets & blades** (`crates/sim-core/src/definitions/ww1/{items,arms}.rs`, ADR 0017 §8): Lebel Mle 1886/93 (`4.24 kg`, `1303 mm`, 8-round tube loaded singly, `520 mm` Épée bayonet, 120 rounds) vs. Gewehr 98 (`4.09 kg`, `1250 mm`, 5-round stripper clip + out-of-contact top-up, `520 mm` Seitengewehr 98, 120 rounds); French Mle 1892 revolver (`840 g`), sabre Mle 1882 (`850 mm`), German IOD 1889 (`820 mm`).
- **Heavy MG mechanical asymmetry** (`mounts/spec.rs`, [ADR 0022](../decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)): MG 08 on *Schlitten 08* sled (`62 kg`, water-cooled, 250-round belt, `0.45 m` muzzle, low jam rate) vs. St-Étienne Mle 1907 on tripod (`51 kg`, air-cooled, 24-round strips, `0.70 m` muzzle, rapid heat & forced overheat pause, higher jam rate).
- **Conspicuity, unhelmeted heads & friction** (`ww1/mod.rs`, `wounds/mod.rs`, `morale/noise.rs`, `orders/transport.rs`, `aim/timing.rs`): French `1.25` (officer `1.30`) vs. German *Feldgrau* `1.0` (`1.05`); `head_armor_factor: 0.0`; postures, voice attenuation up to 65% under fire, whistles (`×1.35`), runner delays, aiming-time spread curves, and 15-man / 9-man deployable squad templates.

### Verifiable inaccuracies & realism gaps addressed in H1–H6

| Area | Current State in Code | Assessment / Historical Basis | Phase |
| --- | --- | --- | --- |
| **German sidearm & Red 9** | `de-officer-1914` and `de-mg-crew-1914` default to Mauser C96 (`ww1/mod.rs`); *Bois-le-Comte* uses 1916 C96 "Red 9" (`scenarios.rs:338`). | Standard 1914 issue was **Pistole 08 (Luger P08)** in `9 mm Parabellum` (ammo already in catalog); C96 was private-purchase; Red 9 is 1916. | **H1** |
| **Officer optics & NCOs** | Officers share `300 m` spotting with riflemen (ADR 0017 Open Question 1); squad leaders use plain rifleman specs. | Officers and MG leaders used **field binoculars** to spot targets and observe burst fall-of-shot (`mounts/fire.rs:277` already supports observed-strike correction); NCOs formed a distinct command tier. | **H1, H5** |
| **Heavy MG crews & bursts** | 3-man pistol-only crews, `5–6 s` setup/pack (`mounts/spec.rs`), entire 5–6 round burst executes on one 50 ms tick (`mounts/fire.rs:217`). | 5–6 man crews (supporting men armed with Gewehr 98 on German teams, Mousqueton Berthier Mle 1892 on French teams); setup took much longer than 5–6 s; MG 08 cyclic rate was `450–500 rpm`. | **H1, H2** |
| **Ballistic drop** | Straight 3D hitscan rays (`ballistics/mod.rs`), zero gravity drop or velocity differentiation. | Flat grazing fire *did* hit standing men at 250 m even with ±50 m range error (~10–15 cm drop), so Sprint G's note reflects real danger space — drop is needed for beaten zones, prone/partial cover, plunging fire, pistol drop, and divergence at **600 m+**. | **H3** |
| **Wound trauma & pacing** *(owner trade-off)* | First torso hit `4% KIA / 14% WIA / 82% LightlyWounded` (`wounds/zones.rs:137`, intentionally soft for medical visibility); instant 1-tick field dressing; unused entrenching tools; short deployment/capture timers. | Explicit realism-vs-observability trade-offs for owner decision: firmer first-hit trauma, timed `4–6 s` field dressing, hasty prone scrapes with entrenching tools, and pacing calibration. | **H4** |
| **Doctrine & volleys** | *Bois-le-Comte* defaults both fire bases to `Volley`; identical French/German specs. | Both 1906 German and 1914 French manuals prescribed controlled independent fire (*Schützenfeuer* / *feu à volonté*); presets should reflect those actual manuals rather than national stereotypes. | **H5** |
| **Scenario OOBs & `BAL-1`** | Built-in scenarios field 31–49 FR vs. 13–33 DE detachments; Sprint G `BAL-1` open. | Full paper strengths: 15-man *escouades* / 61-man *section* vs. 9-man *Gruppen* / 73-man *Zug* + 5-man MG crews; measure `BAL-1` honestly and fix engine behavior where needed. | **H6** |

---

## Governance, ADRs & Schema Discipline

All six human-approval checkpoints in [AGENTS.md](../../AGENTS.md) and [ADR 0007](../decisions/0007-agent-workflow-and-human-checkpoints.md) remain strictly enforced:

- **ADR supersession rule** ([docs/decisions/README.md](../decisions/README.md)): Never silently rewrite accepted ADRs (`0016`, `0017`, `0022`, `0023`, `0026`). Author new numbered ADRs (`0028+`) that supersede or amend prior decisions and cross-link both files.
- **Checkpoint 2 (`schemaVersion` precedent):** Scenario types do not use `deny_unknown_fields`, so older builds silently drop unknown fields; per the v7 → v8 precedent, **no new scenario JSON fields are added silently on v8**. Phases **H1–H6** add only catalog IDs and simulation behavior, keeping portable scenarios strictly on **schema v8**. Terrain material tags (`ObstacleMaterial`) and building/artillery scenario fields wait for the explicit **schema v9** bump in [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md).
- **Checkpoint 3 (Doctrine meaning & outcome fingerprints):** Every phase changing simulation physics, specs, or defaults logs before/after `npm run report:doctrine` and fixed-baseline `sim-bench report1914 --seeds 20` tables and obtains explicit owner approval before updating `crates/sim-bench/fingerprints.json`.
- **Wire-type & hygiene discipline:** Run `npm run gen:types` after any wire-type change (verified by `npm run check:types-sync`), keep files under ~400 lines (~500 lines for `mod.rs`), run `npm run verify:fast` per change and `npm run verify` before merge.

---

## Phase Sequence Overview

| Phase | Focus | New ADR / Schema | Checkpoints | Key Deliverable |
| --- | --- | --- | --- | --- |
| **H1** | Sidearms, carbines, officer binoculars & NCO roles | ADR 0028 (amends 0017) / v8 | CP 3 | Luger P08, Berthier Mle 1892, Kar 98AZ, binoculars via `after_burst`, NCO specs |
| **H2** | Heavy MG 5-man crews, realistic setup & cyclic bursts | ADR 0029 (amends 0022) / v8 | CP 3 | 5-man MG crews (Gewehr 98 / Berthier), 20–30 s setup, fractional-accumulator bursts (`450–500 rpm`) |
| **H3** | Analytic ballistic drop & grazing/plunging arcs | ADR 0030 (amends 0009, 0026) / v8 | CP 3 | Velocity-based parabolic arc (*S-Patrone* vs. *Balle D*), grazing/plunging fire, 600 m+ range divergence |
| **H4** | Wound trauma trade-off, timed dressing & pacing | ADR 0031 (amends 0023) / v8 | CP 3, CP 5* | Owner-signed trauma table, 4–6 s field dressing, hasty rifle-pit scrapes, deployment/capture pacing |
| **H5** | Regulation-based 1914 doctrine & `AtWill` defaults | ADR 0032 (amends 0016, 0018) / v8 | CP 3 | `AtWill` *Bois-le-Comte*, 1906/1914 manual presets, subtle provisional spec distinctions |
| **H6** | Full-strength 1914 OOBs, scaling gate & engine `BAL-1` | Calibration pass / v8 | CP 3 | Full 15/9-man squads & *sections*/*Züge*, `sim-bench` budget gate, engine-first `BAL-1` diagnostics |

*\*CP 5 check in H4 only if the hasty-scrape cover overlay requires clarifying `SCOPE.md:62`'s "terrain deformation" note.*

---

## Phase H1 — 1914 Sidearms, Carbines, Officer Binoculars & NCO Roles

### Scope

- **Pistole 08 (Luger P08) (`p08-luger`):** Add to `crates/sim-core/src/definitions/ww1/{items,arms,mod}.rs` reusing existing `9mm-parabellum` (`877 g`, `222 mm`, 8-round detachable box magazine, ~350 m/s muzzle velocity; Walter). Make `p08-luger` (with 24–32 rounds) the default sidearm for `de-officer-1914` and `de-mg-crew-1914`.
- **Mauser C96 & 1916 Red 9 cleanup:** Keep `c96` (`7.63 mm`) in the catalog as optional private-purchase gear. Replace the 1916 `c96-red9` override in *Bois-le-Comte* (`scenarios.rs:338`) with `p08-luger`, retaining `c96-red9` in the catalog only for custom-scenario compatibility.
- **Period carbines in the 1914 catalog:**
  - **Mousqueton Berthier Mle 1892** (`berthier-1892`): `3.05 kg`, `945 mm`, `8mm-lebel`, 3-round Mannlicher en-bloc clip (~3.0 s reload, provisional; physical specs per Huon) — standard long arm for French MG *pourvoyeurs* and artillerymen.
  - **Karabiner 98AZ** (`kar-98az`, 1914 designation; `Kar 98a` was the 1923 Reichswehr redesignation): `3.60 kg`, `1090 mm`, `792-mauser`, 5-round stripper clip (~4.2 s reload, provisional) — available in catalog for mounted/train/specialist troops.
- **Field binoculars (`binoculars-1914`):** Add an optics catalog item carried by `fr-officer-1914` and `de-officer-1914` (resolving ADR 0017 Open Question 1):
  - Extends effective spotting range (`300 m → 450 m`, provisional) **only while stationary, unpinned, and not firing or in melee**.
  - **Organic MG strike observation (no flat multiplier):** Extend `mounts/fire.rs:277–287` so that when a stationary, unpinned friendly observer carrying `binoculars-1914` within voice/whistle range of the emplaced gun has line of sight to the burst's `strike` point (using the observer's higher eye height and extended binocular range), `strike_seen` evaluates `true`. The existing `mount.lay.after_burst(strike_seen, ...)` state machine handles ranging convergence with zero arbitrary bonus factors.
- **Distinct NCO unit specs (`fr-nco-1914`, `de-nco-1914`):** Add *Caporal / Sergent* (French) and *Unteroffizier* (German) specs carrying period infantry weapons, with `discipline` midway between private and officer (provisional), replacing plain riflemen in squad-leader slots.

### Governance & Verification

- **ADR 0028** amending ADR 0017.
- Native Rust tests: P08 reload/ballistics, Berthier 3-round en-bloc vs. Kar 98AZ 5-round clip, stationary/unpinned binocular spotting gate, observer-enabled `strike_seen` ranging convergence on an obstructed low-sled MG, and `c96-red9` custom-scenario compatibility.
- Log before/after `report` and fixed-baseline `report1914 --seeds 20`; obtain Checkpoint 3 approval before updating `fingerprints.json`.

---

## Phase H2 — Heavy MG 5-Man Crews, Setup Pacing & Cyclic Fractional-Accumulator Bursts

### Scope

- **5-man 1914 MG crews (`definitions/mg_teams1914.rs`, `definitions/squads.rs`):** Expand both French St-Étienne Mle 1907 and German MG 08 teams from 3 pistol-only men to **5-man crews** matching 1914 *MG-Trupp* / *pièce de mitrailleuse* roles:
  - **Gunner & Loader (2 men):** `HeavyMg` proficiency, armed with `p08-luger` (DE) or `m1892-revolver` (FR) plus spare belt/strip reserve.
  - **Ammo Bearers / Close Protection (3 men):**
    - **German MG 08 team:** armed with standard **Gewehr 98** (`gewehr-98`) + bulk `792-mauser` belts (reflecting 1914 *MG-Kompanie* foot crew armament rather than issuing cavalry/driver carbines to dismounted ammo bearers).
    - **French St-Étienne team:** armed with **Mousqueton Berthier Mle 1892** (`berthier-1892`) + bulk `8mm-lebel` strips (matching French *pourvoyeur* issue).
  - Ammo bearers defend flanks with small arms while idle and step into gunner/loader slots on casualties (preserving ADR 0022 proficiency rules).
- **Setup & pack pacing (`mounts/spec.rs`, provisional calibration):**
  - Raise full `setup_seconds` / `pack_seconds` from `5–6 s` to **`20–25 s` (St-Étienne tripod)** and **`25–30 s` (MG 08 *Schlitten* sled)** so uprooting a 51–62 kg mount is a deliberate tactical commitment.
  - Keep fast **`3.5–4.0 s` sector pivot** and short crewed sled drags (`drag_speed_crew`).
- **Deterministic fractional-accumulator cyclic bursts (`mounts/fire.rs`, `mounts/mod.rs`):**
  - Replace the single-tick burst loop (`mounts/fire.rs:217`) with a deterministic per-mount burst state using a **fractional round accumulator** at `STEP = 0.05 s` (`20 Hz`):
    - **MG 08:** `480 rpm` (`0.40` rounds/tick; authentic `450–500 rpm` cyclic rate per Goldsmith / *MG-Schießvorschrift*, instead of the 600 rpm artifact of firing every 2 ticks).
    - **St-Étienne Mle 1907:** `400 rpm` (`0.333...` rounds/tick; within its ~375–450 rpm service cadence).
  - Re-checks target state, friendly-fire reticence, jam rolls, and remaining feed rounds as each round fires, halting mid-burst if the gun jams, empties, or loses its gunner.

### Governance & Verification

- **ADR 0029** amending ADR 0022.
- Native Rust tests: 5-man ammo-bearer defense & takeover, Gewehr 98 vs. Berthier crew loadouts, 20–30 s setup/pack vs. fast pivot, fractional accumulator shot cadence over 10+ bursts (verifying exact `480 rpm` / `400 rpm` averages and mid-burst halt on jam/empty).
- Log before/after fixed-baseline `report1914 --seeds 20` and `report`.

---

## Phase H3 — Analytic Ballistic Drop & Grazing/Plunging Fire

### Scope

- **Physics grounding (flat danger space vs. long-range drop):**
  - For a flat rifle trajectory with sights set to range $R$, vertical displacement at distance $x$ is approximately $\Delta z \approx \frac{g \cdot x \cdot (R - x)}{2 \bar{v}^2}$. At $x = 250\text{ m}$ with $R - x = \pm 50\text{ m}$:
    - `7.92 mm S-Patrone` ($\bar{v} \approx 800\text{ m/s}$): $\Delta z \approx \pm 10\text{ cm}$.
    - `8 mm Balle D` ($\bar{v} \approx 650\text{ m/s}$): $\Delta z \approx \pm 15\text{ cm}$.
  - A standing soldier at `250 m` **remains inside the danger space** even with a `±50 m` ranging error — Sprint G's observation (`SPRINT_G.md:446`) is authentic 1914 grazing-fire physics, not a bug.
  - Analytic ballistic drop therefore targets four real physical effects:
    1. **Long-range divergence (`600 m+`):** At `600–800 m`, a `±50–70 m` ranging error shifts height by `~0.75–1.2 m`, physically overshooting or falling short of standing infantry and making ranged-in ground decisive on long lanes and future kilometre maps (ADR 0012).
    2. **Beaten-zone ground strikes & prone/partial cover:** At `200–400 m`, `±10–25 cm` drop visibly alters hits on prone soldiers (`0.40 m` profile), crouching men behind low walls, and grazing beaten-zone ground impacts.
    3. **Plunging fire & cartridge contrast:** *S-Patrone* (~878 m/s muzzle) flies flatter with deeper danger space than *Balle D* (~701 m/s muzzle); descending arcs at longer range or from crests strike behind low cover more steeply than straight rays.
    4. **Pistol trajectory realism:** Low-velocity sidearms (~225–350 m/s) drop sharply past `50–100 m`.
- **Implementation (`ballistics/mod.rs`, `ballistics/hits.rs`):**
  - Evaluate an analytic parabolic + simplified drag height function $z(s)$ along the existing allocation-free grid break points and `SpatialGrid::query_segment` pass — **zero per-tick flying projectiles and zero per-shot heap allocations**.
  - **Deferred cleanly (no scope/schema creep):** Close-file over-penetration is omitted (rare in 1914 extended lines and disproportionate in ray-continuation complexity); `ObstacleMaterial` soft-cover attenuation is deferred to the explicit **schema v9** bump in [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md) to honor v7 → v8 schema precedent.

### Governance & Verification

- **ADR 0030** amending ADR 0009 and ADR 0026.
- Native Rust ballistic verification suite:
  - At `250 m`, confirm ±50 m MG ranging error stays within realistic ~10–15 cm vertical shift (verifying grazing danger space rather than breaking physics).
  - At `650–800 m`, confirm ±60–80 m MG ranging error physically overshoots or strikes ground short of a standing target while ranged-in bursts hit.
  - Confirm *S-Patrone* produces a flatter mid-range arc than *Balle D*, and pistol rounds drop rapidly beyond `75 m`.
- Performance gate: `npm run bench:rust:check` stays within ADR 0001 budgets. Log fixed-baseline `report1914 --seeds 20`.

---

## Phase H4 — Wound Lethality, Timed Medical Care & Pacing (Explicit Owner Trade-Offs)

### Scope

Unlike H1–H3, the numeric settings in H4 are **deliberate verisimilitude-vs-observability and pacing trade-offs** rather than historical bug fixes (`wounds/zones.rs:128` intentionally softened first torso hits to keep walking wounded and medical care visible in short engagements). Owner sign-off on the exact table is required before coding ADR 0031:

- **Wound lethality table (`wounds/zones.rs`, provisional gameplay trade-off):**
  - **Proposed middle ground:** First full-power rifle (`55` dmg) **Torso** hit: `12% KIA / 38% WIA / 50% LightlyWounded` (compared with current `4% / 14% / 82%`, still keeping half of initial torso hits as observable walking wounded while making first hits drop men noticeably more often); unhelmeted **Head** hit (`head_armor_factor: 0.0`): `65% KIA / 30% WIA / 5% graze` (up from `40% / 45% / 15%`); **Limb** hit: `1% KIA / 18% WIA / 81% LightlyWounded`.
  - Retain sharp escalation on repeat torso hits / hits on wounded soldiers and proportional severity scaling for pistols.
- **Timed field-dressing action (`wounds/mod.rs`, `unit/mod.rs`):**
  - Replace instant 1-tick self-aid and buddy stabilization with a **`4–6 s` (provisional) committed action** (pauses firing while bandaging; interrupted by routing, melee contact, or fresh hits).
- **Tactical pacing & hasty rifle-pit scrapes:**
  - **Deployment inertia (`formations/`):** Extend column-to-line shakeout (~12–18 s depending on squad size and `deployment_inertia`, provisional) so marching in `Column` into contact carries clear disruption.
  - **Objective capture pacing (`objectives/`):** Gameplay pacing adjustment (~45–60 s consolidation, provisional) so objectives require sustained control rather than a brief sprint-through.
  - **Hasty entrenching / rifle-pit scrapes (`terrain/`, `unit/`):** Soldiers carrying `ITEM_ENTRENCHING_TOOL` holding on diggable ground (`Open`, `Brush`, `Mud`) can spend **`30–45 s` (provisional)** preparing a lightweight, non-deforming per-cell prone-cover overlay (~0.45 m low berm protection against flat grazing fire — distinct from 1915 deep trenches and wire, and matching 1906 German / 1914 French entrenching-tool use on halting).

### Governance & Verification

- **ADR 0031** amending ADR 0023 (recording the owner-approved trauma trade-off, timed medical care, and hasty-scrape cover overlay).
- **Checkpoint 5 check:** Confirm with the owner that a non-deforming per-cell hasty-scrape cover overlay sits cleanly within current scope (otherwise defer alongside full terrain deformation).
- Native Rust tests: seeded trauma distribution checks (verifying ~2–3× WIA:KIA and unhelmeted head lethality), timed dressing interruption/completion, hasty-scrape eligibility (tool + diggable surface) and grazing-fire casualty reduction. Log fixed-baseline `report1914 --seeds 20`.

---

## Phase H5 — Regulation-Grounded 1914 Doctrine, Volley Defaults & Subtle Spec Asymmetry

### Scope

- **Retire `Volley` as the default in *Bois-le-Comte* (`scenarios.rs`):**
  - Switch both German defending *Gruppen* and French north fire-base *escouades* in *Bois-le-Comte* from `FireDiscipline::Volley` to controlled `FireDiscipline::AtWill` (`FireTempo::Aimed`, `max_shooters_per_target: 3`), reflecting both the 1906 German *Exerzier-Reglement* (*Schützenfeuer*) and the April 1914 French *Règlement de manœuvre* (*feu à volonté*).
  - Keep `FireDiscipline::Volley` fully selectable in the Doctrine Editor and presets (`1914 Close Order`, `1914 Fire Base (Volley)`) for direct comparison.
- **Regulation-grounded 1914 presets (`definitions/presets.rs`):**
  - Avoid national stereotypes (both armies executed costly dense-line attacks in August 1914, and `"Auftragstaktik"` is a later historiographical term rather than a 1914 platoon manual title). Ground presets in the actual regulations:
    - **`1906/1913 German Infantry Drill (Ex. R. f. d. I.)`**: `SkirmishLine`, `FireDiscipline::AtWill`, `FireTempo::Aimed` (*Feuerkampf* fire superiority), higher NCO initiative (*Selbständigkeit* when out of officer voice), hasty scrape on `Hold`, bayonet charge once enemy fire is suppressed.
    - **`1914 French Infantry Drill (Règlement, Apr 1914)`**: fire-and-movement pairing (fire-base `Line`/`SkirmishLine` + assault elements advancing in bounds under officer control, `FireDiscipline::AtWill`, `BayonetPolicy::OnCharge`), alongside the existing **`1914 Close Order`** preset for testing rigid dense-line assaults directly.
- **Subtle, provisional unit-spec distinctions (`definitions/ww1/mod.rs`):**
  - Keep any national stat variation strictly within **~5–10% (`provisional`)** and grounded in documented 1914 institutional structure (removing any misattribution to France's *Loi des trois ans*, which was a conscription-duration manpower law, not a combat drill regulation):
    - **German career NCO cadre (`de-nco-1914`, `de-infantry-1914`):** modest edge in suppression-resistant bolt cycling (`drill: 0.88` vs. `0.83`, provisional) and acting-leader handover steadiness.
    - **French assault cohesion (`fr-infantry-1914`):** modest edge in close-assault steadiness during bayonet charges, complementing the Lebel + Épée's physical reach advantage.

### Governance & Verification

- **ADR 0032** amending ADR 0016 and ADR 0018.
- **Doctrine-dominance test (Rule 10):** Cross `[FR specs, DE specs] × [1906/1913 German Drill, 1914 French Drill, 1914 Close Order]` on identical terrain & seeds via `sim-bench report1914`, proving doctrine choice shifts casualties and win rates substantially more than the ~5–10% spec differences. Log fixed-baseline `report1914 --seeds 20`.

---

## Phase H6 — Full-Strength 1914 Scenario OOBs, Performance Gate & Engine-First `BAL-1` Diagnostics

### Scope

- **Rescale built-in 1914 scenarios to August–September 1914 paper strengths:**
  - Use full **15-man French *escouades*** (`1 fr-nco-1914 + 14 fr-infantry-1914`), full **9-man German *Gruppen*** (`1 de-nco-1914 + 8 de-infantry-1914`), full **5-man MG crews** (H2), and officers with P08 / Mle 1892 + binoculars (H1):
    - ***Bois-le-Comte, 22 August 1914*:** Full French *section* (officer + 4 × 15 = **61 men**) vs. German defending *Halbzug* (officer + 3 × 9 = **28 men**, `AtWill` fire).
    - ***August 1914 Encounter*:** Full French *section* (**61 men**, 4 × 15) vs. full German *Zug* (**73 men**, officer + 8 × 9) — matching the historical paper ratio between a French *section* and a German *Zug*.
    - ***La Ferté Ridge, September 1914*:** Full French *section* (**61 men**) + 5-man St-Étienne Mle 1907 vs. German *Halbzug* (**28–37 men**) + two 5-man MG 08 teams.
    - ***Château-Bois Counterattack, September 1914*:** Full French *section* (**61 men**, standing plans) vs. German *Halbzug* (**28–37 men**) + 5-man MG 08.
  - Add full-strength 1914 OOB templates to the Skirmish / Map Maker squad palette (`French section (61)`, `German Zug (73)`, `5-man MG 08 section`, `5-man St-Étienne section`).
- **Performance & frame-budget gate (hard prerequisite):**
  - Profile 130–180 unit battles on `384 × 256 m` maps using `npm run bench:rust:check` and Playwright `@stress` suites before locking full paper strengths. Optimize hot simulation paths first if any ADR 0001 budget is exceeded.
- **Engine-first `BAL-1` diagnostic pass (no scenario rigging):**
  - Run `sim-bench report1914 --seeds 30` across all four 1914 scenarios and report attacker win rates, WIA:KIA ratios, reload cycles, and suppression behavior alongside Sprint G's **25–33% reference band as a diagnostic measurement**.
  - **Do not edit scenario dead-ground, budgets, or standing plans to manufacture a target win rate.** If infantry assaults fail or succeed unrealistically (for example, broken flanking pathing, over-eager standing fire, or stalled rushes), diagnose and fix the underlying behavior in `sim-core` — and document cleanly where an infantry-only assault against interlocking MG 08s historically failed without field artillery (motivating the separate Checkpoint 5 decision on [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md)).

### Governance & Verification

- **Checkpoint 3** approval with full per-phase and cumulative `report` + `report1914 --seeds 30` summaries before refreshing `crates/sim-bench/fingerprints.json`.
- Full verification gate: `npm run verify` + `npm run bench:rust:check`.

---

## Synergy with `docs/plans/UI_IMPROVEMENTS.md`

| Realism Phase | UI Phase | Integration Point |
| --- | --- | --- |
| **H1** (P08, carbines, binoculars, NCOs) | **U2, U3, U4** | `LiveUnitStatus` weapon/optics chip, NCO icon in `Icon.svelte` & `SymbolKey`, roster role badges |
| **H2** (5-man MG crews, setup, cyclic bursts) | **U2, U3** | `LiveGunStatus` 5-crew clickable list & setup/pack progress; tick-spread burst tracers |
| **H4** (wounds, timed dressing, scrapes) | **U2, U3** | `LiveUnitStatus` medical/scrape action chip & AAR casualty breakdown (`WIA`/`KIA`) |
| **H5** (1906/1914 manual presets, `AtWill`) | **U6** | Doctrine Editor top preset bar + preview + Skirmish Faction Doctrine tab |
| **H6** (61–73 man full-strength OOBs) | **U3, U5** | Collapsible squad rosters (`AUTO_COLLAPSE_UNIT_THRESHOLD`) keep 130–180 unit battles readable |

---

## Per-PR Verification Checklist

For every implementation PR in H1–H6:

1. **Author or cite the numbered ADR (`0028+`)** and obtain human approval for any triggered Checkpoint (CP 3 doctrine/fingerprint update; CP 5 if H4 hasty scrapes touch `SCOPE.md`).
2. **Run native Rust checks & type sync:** `npm run test:rust`, `npm run lint:rust`, `npm run fmt:check`, `npm run gen:types`, `npm run check:types-sync`.
3. **Record the fixed-baseline simulation diff:**
   - `npm run report:doctrine`
   - `node scripts/tool.mjs cargo run --release -p sim-bench -- report1914 --seeds 20`
   - `npm run bench:rust:check`
4. **Run browser integration & repo checks:** `npm run verify:fast` on every PR and `npm run verify` before merging.
