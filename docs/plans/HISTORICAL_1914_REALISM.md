# 1914 Historical Accuracy & Realism Plan — 2nd Hand Combat

Status: **Proposed planning document** (12 December 2026, authored on branch `feat/ui-float-display-and-plans`).

This plan audits the current August–September 1914 simulation against historical France-vs-Germany tactical reality and lays out a dependency-ordered, PR-sized roadmap (**H1–H9**) to raise historical accuracy and battlefield verisimilitude while keeping platoon-scale battles playable, readable, and doctrine-driven.

---

## Realism Philosophy & Non-Goals

- **High tactical verisimilitude:** Fix genuine historical inaccuracies (wrong default sidearms, anachronistic scenario gear, missing officer optics, overly fast MG setup and 1-tick bursts, straight-ray MG ranging misses, volley-default fire bases, inverted detachment OOBs) and close the biggest 1914 battlefield gaps (analytic ballistic drop, firmer first-hit trauma, subtle national training distinctions, enterable destructible buildings, hasty entrenching, 1914 field artillery, calibre-scaled terrain deformation & tree shredding, and destructible equipment) while keeping observable mechanics (walking wounded, medical stabilization, clear squad storytelling) intact.
- **Historical tactics stay data-driven:** National training differences remain subtle (~5–10%) so **doctrine remains the dominant variable** — with the same scenario and seed, changing doctrine must still produce an observable, understandable difference in outcome ([AGENTS.md](../../AGENTS.md) Rule 10).
- **Explicit non-goals for this plan (separate roadmap tracks):**
  - **British BEF 1914** (SMLE, Vickers MG, Webley, khaki drab) and later 1914 armies (Serbia, Austria-Hungary, Russia) remain their own post-realism faction expansion sprint per [ROADMAP.md](../sprints/ROADMAP.md) — cleanly inheriting every system built here.
  - **1915–1918 escalation** (steel helmets, hand-grenade recalibration, deep zig-zag trenches & barbed wire, gas, LMGs, SMGs, early armour) remains chronological.
  - **Kilometre-scale terrain** ([ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)) and **multi-day time compression** ([ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md)) remain deferred, though H3's analytic ballistic arc directly prepares for longer ranges.
  - **Zero new dependencies** (Human Checkpoint 1) and **no sprite-sheet / audio asset additions** unless explicitly approved (Human Checkpoint 6).

---

## Current 1914 Historical Accuracy Audit

### Already historically strong

- **Rifles, bayonets & blades** (`crates/sim-core/src/definitions/ww1/{items,arms}.rs`, [ADR 0017](../decisions/0017-officer-sidearms-blades-and-weapon-switching.md)): Lebel Mle 1886/93 (`4.24 kg`, `1303 mm`, 8-round tube loaded singly at `2.0 s`/round, `520 mm` cruciform Épée bayonet, 120 rounds) vs. Gewehr 98 (`4.09 kg`, `1250 mm`, 5-round stripper clip `4.5 s` + out-of-contact single-round top-up, `520 mm` Seitengewehr 98, 120 rounds); French Mle 1892 revolver (`840 g`, 6-round swing-out), sabre Mle 1882 (`850 mm`), German IOD 1889 (`820 mm`).
- **Heavy MG mechanical asymmetry** (`crates/sim-core/src/mounts/spec.rs`, [ADR 0022](../decisions/0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)): German MG 08 on *Schlitten 08* sled (`62 kg`, water-cooled, 250-round belt, `0.45 m` low muzzle, low jam rate, no overheat pause) vs. French St-Étienne Mle 1907 on tripod (`51 kg`, air-cooled, 24-round feed strips, `0.70 m` muzzle, rapid heating with `4.0 s` forced overheat pause, higher jam rate).
- **Uniform conspicuity & unhelmeted heads** (`ww1/mod.rs`, `wounds/mod.rs`): French *pantalon garance* / blue greatcoat (`1.25`, officer `1.30`) vs. German *Feldgrau* (`1.0`, officer `1.05`); `head_armor_factor: 0.0` (cloth kepis and leather *Pickelhauben*).
- **Deployable squad templates & friction** (`definitions/squads.rs`, `morale/noise.rs`, `orders/transport.rs`, `aim/timing.rs`): 15-man French *escouade* and 9-man German *Gruppe* paper templates; postures (`Standing`/`Kneeling`/`Crouched`/`Ducked`/`Prone`), voice attenuation up to 65% under combat noise, whistles (`×1.35` range for simple commands), runner delivery delays, and aiming-time spread curves.

### Genuine historical inaccuracies & realism gaps addressed here

| Area | Current State in Code | Historical 1914 Reality | Addressed In |
| --- | --- | --- | --- |
| **German sidearm** | `de-officer-1914` and `de-mg-crew-1914` default to Mauser C96 (`7.63 mm`); *Bois-le-Comte* uses 1916 C96 "Red 9" (`ww1/mod.rs`, `scenarios.rs`). | Standard 1914 issue was **Pistole 08 (Luger P08)** in `9 mm Parabellum` (ammo already in catalog); C96 was private-purchase; Red 9 is 1916. | **H1** |
| **Officer optics & NCOs** | Officers share `300 m` spotting with riflemen (ADR 0017 Open Question 1); squad leaders use base rifleman specs. | Officers and MG leaders carried **field binoculars** to spot targets and correct MG fall-of-shot; NCOs (*Unteroffiziere* / *caporaux*–*sergents*) differed in leadership steadiness and kit. | **H1, H5** |
| **Heavy MG crews & bursts** | 3-man pistol-only crews, `5–6 s` setup/pack, all 5–6 burst rounds fire on one 50 ms tick (`mounts/spec.rs`, `mounts/fire.rs`). | 5–6 man teams with carbine/rifle-armed ammo bearers; `20–30+ s` full setup/pack (sled quick-pivot stayed fast); bursts spanned ~0.5–0.7 s cyclic time. | **H1, H2** |
| **Ballistics & MG ranging** | Straight 3D hitscan rays (`ballistics/mod.rs`); Sprint G noted unranged MG bursts still cut through standing men; zero material/file penetration. | Gravity drop & drag gave *Balle D* (~701 m/s) and *S-Patrone* (~878 m/s) distinct trajectories; mis-ranged MGs physically overshot or struck dirt short; full-power rifle rounds pierced thin timber and tight close-order files. | **H3** |
| **Wounds & pacing** | First rifle torso hit is `4% KIA / 14% WIA / 82% LightlyWounded`; unhelmeted head `40% KIA` (`wounds/zones.rs`); instant 1-tick field dressing; carried entrenching tools unused. | Full-power torso/head hits dropped soldiers far more often; applying a field dressing took vulnerable seconds; halted 1914 riflemen scraped hasty prone rifle pits; deployment & capture took longer. | **H4** |
| **Doctrine & volleys** | *Bois-le-Comte* defaults both fire bases to `Volley`; identical French/German `drill`, `aim`, `morale`. | 1906 German & 1913 French manuals favored controlled independent fire (*Schützenfeuer* / *feu à volonté*); *Auftragstaktik* vs. *offensive à outrance* contrasted sharply. | **H5** |
| **Village buildings** | Houses are solid impassable `2.4 m` `Obstacle` blocks with no material or interior (`types/map.rs`). | Troops garrisoned farmhouses/châteaux, fired from windows, sheltered under roofs from shrapnel, and breached timber/brick/stone walls and collapsed roofs with HE. | **H6, H7** |
| **1914 field artillery** | Absent (`ROADMAP.md` deferred artillery to 1915). | French *Canon de 75* & German *7.7 cm FK 96 n.A.* caused 60–70% of 1914 casualties via both off-map shrapnel/HE barrages and direct-fire ridge guns. | **H7, H8** |
| **Destructible terrain & equipment** | Static `ArenaMap` surfaces/elevations; emplaced MGs are indestructible mounts waiting to be re-crewed (`mounts/`). | 75 mm / 77 mm HE knocked down walls, shredded woods into broken brush/mud, left shallow shell scars (not foxhole-deep craters), and permanently smashed MGs, field guns, and exposed caissons. | **H6, H7, H8** |
| **Scenario OOBs & `BAL-1`** | Built-in scenarios field 31–49 FR vs. 13–33 DE detachments (inverting the ~60 FR *section* vs. ~80 DE *Zug* ratio); Sprint G `BAL-1` remains open. | Full paper strengths: 15-man *escouades* / 61-man *section* vs. 9-man *Gruppen* / 73-man *Zug* + 5-man MG teams; artillery + flank tactics unlock 3:1 assaults. | **H9** |

---

## Governance, ADRs & Schema-Version Discipline

All six human-approval checkpoints in [AGENTS.md](../../AGENTS.md) and [ADR 0007](../decisions/0007-agent-workflow-and-human-checkpoints.md) remain strictly enforced during execution:

- **ADR supersession rule** ([docs/decisions/README.md](../decisions/README.md)): Never silently rewrite accepted ADRs (`0016`, `0017`, `0022`, `0023`, `0026`). Author new numbered ADRs (`0028+`) that explicitly supersede or amend prior decisions and cross-link both files.
- **Checkpoint 2 (`schemaVersion` batching):** Portable scenario JSON is currently schema v8. Keep additive catalog items and optional `#[serde(default)]` fields backward-compatible on v8 through **H1–H5** wherever possible. Batch structural terrain/scenario schema extensions into at most **two** (ideally **one** coordinated) schema bumps:
  - **v9 (H6):** `ObstacleMaterial`, building roof/overhead-shelter zones, wall durability, and (if serialized) initial hasty-entrenching state.
  - **v10 (H7–H8, or merged into v9 if H6–H8 ship in one sprint):** off-map artillery battery allotments, Skirmish fire-plan schedules, and direct-fire field gun mounts.
- **Checkpoint 3 (Doctrine meaning & outcome fingerprints):** Every phase that changes combat physics, unit specs, or doctrine defaults (H1–H9) requires explicit human approval before updating `crates/sim-bench/fingerprints.json`, accompanied by before/after `npm run report:doctrine` and `sim-bench report1914` tables.
- **Checkpoint 5 (Scope documents):** H7–H8 (moving 1914 field artillery and calibre-scaled runtime terrain deformation into active scope) and H4/H6 (hasty fieldworks & destructible buildings) must update [ROADMAP.md](../sprints/ROADMAP.md) and, with explicit human approval, update the `"artillery"` and `"terrain deformation"` boundary wording in [SCOPE.md](../../SCOPE.md).
- **Wire-type & boundary discipline:** Run `npm run gen:types` after any wire-type change in `crates/sim-core` (verified by `npm run check:types-sync`), keep files under ~400 lines (~500 lines for `mod.rs`), and run `npm run verify:fast` on every PR and `npm run verify` before merge.

---

## Phase Sequence Overview

| Phase | Focus | New ADR / Schema | Checkpoints | Key Deliverable |
| --- | --- | --- | --- | --- |
| **H1** | Sidearms, carbines, officer binoculars & NCO roles | ADR 0028 (amends 0017) / v8 | CP 3 | Luger P08, Berthier Mle 1892, Kar 98AZ, binoculars item & MG spot boost, NCO specs |
| **H2** | Heavy MG 5-man crews, realistic setup & tick-spread bursts | ADR 0029 (amends 0022) / v8 | CP 3 | 5-man MG sections w/ carbine ammo bearers, 20–30 s setup/pack, cyclic tick bursts |
| **H3** | Analytic ballistic drop, soft-cover & file over-penetration | ADR 0030 (amends 0009, 0026) / v8* | CP 3 | Velocity-based parabolic arc (fixes MG ranging), material attenuation, file penetration |
| **H4** | Wound lethality, timed field dressing, inertia & hasty scrapes | ADR 0031 (amends 0023) / v8 | CP 3, CP 5* | Firmer trauma table, 4–6 s field dressing, longer deployment/capture, hasty rifle pits |
| **H5** | 1914 national doctrine, subtle unit asymmetry & volley defaults | ADR 0032 (amends 0016, 0018) / v8 | CP 3 | Subtle FR/DE training/NCO spec differences, `AtWill` *Bois-le-Comte*, national presets |
| **H6** | Physical grid-native enterable buildings & destructible cover | ADR 0033 / **v9** | CP 2, CP 3, CP 5 | Hollow 1 m rooms, doors, 1.15 m window sills, overhead roofs, wall/roof durability, sparse terrain-delta hook |
| **H7** | 1914 Field Artillery Pt. 1 — Off-map 75/77, terrain & equipment destruction | ADR 0034 / **v10** (or v9) | CP 2, CP 3, CP 5 | Shrapnel & HE batteries, wall breaching, tree shredding, calibre-scaled terrain deformation, smashing MGs/gear |
| **H8** | 1914 Field Artillery Pt. 2 — Direct-fire on-map field guns | Extends ADR 0034 / same | CP 3 | Crew-served *Canon de 75* & *7.7 cm FK 96* on `mounts/`, gun shields, destructible carriages & caissons |
| **H9** | Full-strength 1914 OOBs, scaling gate & `BAL-1` calibration | Calibration pass / same | CP 3 | Full 15/9-man squads & full *sections*/*Züge*, `sim-bench` budget gate, `BAL-1` closed |

*\*H3 keeps `ObstacleMaterial` optional (`#[serde(default)]` defaulting to `Stone`) so v8 scenarios load cleanly until H6 bumps schema v9; CP 5 applies where hasty scrapes / wall breaching / artillery intersect `SCOPE.md` wording.*

---

## Phase H1 — 1914 Sidearms, Carbines, Officer Binoculars & NCO Roles

### Scope

- **Pistole 08 (Luger P08) (`p08-luger`):** Add to `crates/sim-core/src/definitions/ww1/{items,arms,mod}.rs` using existing `9mm-parabellum` ammo (`877 g`, `222 mm`, 8-round detachable magazine, ~350 m/s, faster magazine reload than C96 stripper clip). Make P08 (with 24–32 rounds) the default sidearm for `de-officer-1914` and `de-mg-crew-1914`.
- **Mauser C96 & 1916 Red 9 cleanup:** Keep `c96` (`7.63 mm`) in the catalog as optional private-purchase gear. Replace the 1916 `c96-red9` loadout override in *Bois-le-Comte* (`scenarios.rs`) with a standard P08, keeping `c96-red9` in the catalog strictly for custom-scenario backward compatibility.
- **Period carbines for MG ammo bearers & specialists:**
  - **Mousqueton Berthier Mle 1892** (`berthier-1892`): `3.05 kg`, `945 mm`, `8mm-lebel`, 3-round Mannlicher en-bloc clip (`~3.0 s` reload), higher mobility/shorter reach than Lebel.
  - **Karabiner 98AZ** (`kar-98a`): `3.60 kg`, `1090 mm`, `792-mauser`, 5-round stripper clip (`~4.2 s` reload), lighter/handier than Gewehr 98.
- **Field binoculars (`binoculars-1914`):** Add an optics/utility catalog item carried by `fr-officer-1914` and `de-officer-1914` (resolving ADR 0017 Open Question 1):
  - Extends effective spotting range (`300 m → 450 m`) **only while stationary, unpinned, and not firing/in melee**.
  - When a spotting officer/observer carrying binoculars has line of sight to an MG's target within voice/whistle range of a friendly emplaced MG, halves the gun's initial ranging error and doubles ranging convergence per burst (modeling the historical *Gewehrführer* / *chef de section* spotting fall-of-shot).
- **Distinct NCO unit specs (`fr-nco-1914`, `de-nco-1914`):** Add *Caporal / Sergent* (French) and *Unteroffizier* (German) specs carrying period infantry weapons plus distinct steadiness (`discipline` between private and officer) and slightly better voice/command presence than privates, replacing generic riflemen in squad-leader slots.

### Governance & Verification

- **ADR 0028** amending ADR 0017 (sidearm standard, Red 9 retirement from built-in 1914 scenario, binoculars contract, carbines, NCOs).
- Native Rust unit tests: P08 reload/damage/range, Berthier 3-round en-bloc vs. Kar 98AZ 5-round clip, binoculars spotting bonus (stationary/unpinned gate, lost while moving/pinned), binocular-assisted MG ranging speedup, and `c96-red9` custom-scenario compatibility.
- Run `npm run gen:types`, `npm run report:doctrine`, `sim-bench report1914`, and Checkpoint 3 fingerprint approval before updating `fingerprints.json`.

---

## Phase H2 — Heavy MG Full Crew Realism & Tick-Spread Bursts

### Scope

- **5-man 1914 MG crews (`definitions/mg_teams1914.rs`, `definitions/squads.rs`):** Expand both French St-Étienne Mle 1907 and German MG 08 teams from 3 pistol-only men to **5-man crews**:
  - **Gunner & Loader (2 men):** `HeavyMg` proficiency, armed with `p08-luger` (DE) or `m1892-revolver` (FR) plus spare belt/strip reserve.
  - **Ammo Bearers / Close Protection (3 men):** armed with `kar-98a` (DE) or `berthier-1892` (FR), carrying bulk `792-mauser` belts or `8mm-lebel` strips, defending the gun's flanks with carbine fire when idle and automatically stepping up to feed/crew the mount if gunner or loader falls (respecting ADR 0022 untrained penalties if non-proficient replacements step in, or giving 1 assistant `HeavyMg` proficiency).
- **Realistic setup & pack pacing (`mounts/spec.rs`):**
  - Raise full `setup_seconds` / `pack_seconds` from `5–6 s` to **`20–25 s` (St-Étienne tripod)** and **`25–30 s` (MG 08 *Schlitten* sled)**, making uprooting and re-emplacing a 51–62 kg heavy gun a real tactical commitment.
  - Retain snappy **`3.5–4.0 s` traverse-sector pivot** and short crewed sled drags (`drag_speed_crew`) so the MG 08 sled's historical short-bound tactical mobility stays distinct from full pack/unpack.
- **Cyclic tick-spread bursts (`mounts/fire.rs`, `mounts/mod.rs`):**
  - Replace the single-tick 5–6 round burst discharge with a deterministic burst state machine firing **1 round every 2 ticks (`0.10 s`, ~600 rpm on MG 08)** or **every 2–3 ticks (`0.10–0.15 s`, ~400–450 rpm on St-Étienne)** across the burst duration.
  - Re-evaluates target state, friendly-fire reticence, and ammo/jam checks round-by-round so bursts cease or walk cleanly across moving targets instead of firing 6 rounds on an identical snapshot.

### Governance & Verification

- **ADR 0029** amending ADR 0022 (5-man crew composition, 20–30 s setup/pack, cyclic burst state machine).
- Native Rust tests: 5-man ammo bearer close defense and casualty takeover, 20–30 s setup/pack timers vs. fast pivot, cyclic burst tick spacing (verifying shots land on distinct ticks and stop immediately on jam or empty feed).
- Real-browser smoke check on *La Ferté Ridge* confirming visual tracers ripple across ticks and `LiveGunStatus` (UI Phase U2) displays all 5 crewmen accurately.

---

## Phase H3 — Analytic Ballistic Drop, Grazing/Plunging Fire & Cover/File Penetration

### Scope

- **Analytic ballistic-drop tracer (`ballistics/mod.rs`, `ballistics/hits.rs`):**
  - Replace straight-line height interpolation `z(s) = z0 + dz * (s / s_max)` with an **analytic parabolic + simplified drag drop curve** evaluated along the existing allocation-free grid break points and spatial-grid segments — **zero per-tick flying projectiles and zero per-shot heap allocations**.
  - Parameterize each weapon/cartridge with historical 1914 muzzle velocity and ballistic drag coefficient:
    - **Gewehr 98 / MG 08 (`7.92 mm S-Patrone`):** `~878 m/s` (flatter point-blank trajectory, longer danger space).
    - **Lebel / St-Étienne (`8 mm Balle D`):** `~701 m/s` (steeper mid-range arc, slightly higher drop).
    - **Carbines (`berthier-1892`, `kar-98a`):** slightly lower barrel velocity (~630–820 m/s).
    - **Pistols (`p08-luger`, `c96`, `m1892-revolver`):** `~225–425 m/s` (rapid drop beyond 50–100 m).
  - **Physically resolves the Sprint G MG ranging limitation (`SPRINT_G.md` line 446):** setting sights for `target_range + ranging_error` launches the round at the corresponding elevation angle so a `+40 m` overshoot physically sails *over* standing infantry and a `-40 m` undershoot strikes the dirt *short*, making ranged-in ground and binocular-assisted ranging genuinely decisive.
  - **Grazing vs. plunging fire:** flat trajectories create deep ground-level danger zones against standing men while allowing prone soldiers in folds/dips to stay beneath the cone; descending arcs at longer range or from ridges strike behind low walls more steeply.
- **Soft-cover material attenuation (`ObstacleMaterial`):**
  - Add optional `material: ObstacleMaterial` (`Stone`, `Brick`, `Timber`, `Earth`, `#[serde(default = "ObstacleMaterial::stone")]` so v8 JSON remains valid) to `Obstacle`.
  - Full-power rifle/MG rounds stop cold in `Stone` and `Earth`, lose velocity/damage and carry a deterministic thickness-scaled pass-through chance through thin `Timber` (fences, barns) or light `Brick`, while pistol rounds stop in all solid cover.
- **Close-file over-penetration:**
  - When a full-power rifle or MG round strikes a standing/kneeling soldier at short-to-medium range (`< 300 m`), retain a deterministic residual-energy continuation segment (attenuated damage & widened exit deflection) that can strike a tightly packed soldier directly behind in close-order `Line` or `Column` — historically punishing shoulder-to-shoulder formations without punishing dispersed skirmish lines.

### Governance & Verification

- **ADR 0030** amending ADR 0009 and ADR 0026 (analytic ballistic curve, cartridge velocity specs, material attenuation, close-file over-penetration).
- Native Rust ballistic verification suite:
  - Unranged MG `+50 m` / `-50 m` error misses a standing target at `250 m` (overshoot / ground strike short) while ranged-in bursts hit.
  - *S-Patrone* exhibits flatter trajectory and longer point-blank danger space than *Balle D* at 250–350 m.
  - Thin `Timber` fence attenuates rifle rounds rather than stopping 100%, while `Stone` wall stops 100%; tight `Column` suffers occasional through-and-through double hits that `SkirmishLine` avoids.
- Performance check (`npm run bench:rust:check`): analytic curve evaluation must stay within existing `sim-bench` frame budgets (zero heap allocations per shot).

---

## Phase H4 — Wound Lethality Calibration, Timed Medical Care & Tactical Pacing

### Scope

- **Firmer ADR 0023 wound lethality (`wounds/zones.rs`):**
  - Recalibrate reference 1914 rifle (`55` dmg) first-hit trauma probabilities for high verisimilitude while keeping walking wounded and buddy stabilization clearly observable:
    - **Torso (first hit):** `12% KIA / 38% WIA / 50% LightlyWounded` (up from `4% / 14% / 82%`).
    - **Head (unhelmeted, `head_armor_factor: 0.0`):** `65% KIA / 30% WIA / 5% graze` (up from `40% / 45% / 15%`).
    - **Limb (first hit):** `1% KIA / 18% WIA / 81% LightlyWounded` (limb hits remain the primary source of walking wounded).
    - Retain sharp escalation on second torso hits and hits on already-wounded soldiers; retain proportional severity scaling for pistols (`p08-luger`, `m1892-revolver`) and future shrapnel balls.
- **Timed field-dressing action (`wounds/mod.rs`, `unit/mod.rs`):**
  - Replace instant 1-tick self-aid and buddy stabilization with a **`4–6 s` committed medical action** (interrupted if the soldier must flee, enters melee, or takes a fresh hit; pauses firing while bandaging; exposes the helper's posture unless kneeling/prone behind cover).
- **Tactical pacing & hasty entrenching:**
  - **Deployment inertia (`formations/`):** Increase column-to-line deployment transition time so getting caught in `Column` under fire carries authentic 1914 disruption (~12–18 s full shakeout depending on squad size and `deployment_inertia`).
  - **Objective capture pacing (`objectives/`):** Scale capture durations moderately upward (~45–60 s contested/uncontested consolidation) so objectives cannot be flipped by a brief passing sprint.
  - **Hasty entrenching / rifle-pit scraping (`terrain/` + `unit/`):** Soldiers carrying `ITEM_ENTRENCHING_TOOL` who hold position on diggable surfaces (`Open`, `Brush`, `Mud` — not `Road` or interior floors) when ordered/doctrinally allowed spend **`30–45 s`** digging a per-cell **hasty scrape** (non-deforming low earth-berm cover overlay granting ~0.45 m directional/prone grazing protection and partial shrapnel shelter — distinct from 1915 deep trenches and wire).

### Governance & Verification

- **ADR 0031** amending ADR 0023 (firmer trauma table, timed field dressing, hasty rifle-pit cover model).
- **Checkpoint 5 check:** Confirm with owner that a lightweight per-cell hasty-scrape cover overlay does not violate `SCOPE.md`'s deferral of full terrain deformation, or record the clarification.
- Native Rust tests: trauma distribution statistics over seeded samples (verifying ~2–3× WIA:KIA overall and high unhelmeted head lethality), timed dressing interruption & completion, hasty scrape digging only with entrenching tool on diggable surfaces, and measurable reduction in prone casualties from grazing fire once dug in.

---

## Phase H5 — 1914 Tactical Doctrine, National Asymmetry & Volley Defaults

### Scope

- **Subtle historically grounded national spec distinctions (`definitions/ww1/mod.rs`):**
  - Keep differences deliberately small (**~5–10%**) and grounded in 1914 active-army regulations rather than national stereotypes:
    - **German line infantry & *Unteroffiziere* (1906 *Exerzier-Reglement*, professional NCO cadre):** slightly steadier bolt-work under fire (`drill: 0.88` vs. French `0.83`), slightly faster acting-leader handover / NCO command resilience (`de-nco-1914` voice & steadiness).
    - **French line infantry (1913 *Loi des trois ans*, *Règlement de 1913*):** slightly stronger bayonet-assault resolve (modest suppression/morale steadiness while charging inside `70 m` and slight close-combat bayonet bonus, complementing the Lebel + Épée's physical reach advantage).
  - Verify via doctrine-swap experiments that swapping French and German doctrines reverses tactical behavior far more than the ~5–10% unit spec differences.
- **Retire `Volley` as the default in *Bois-le-Comte* (`scenarios.rs`):**
  - Switch both German defending *Gruppen* and French north fire-base *escouades* in *Bois-le-Comte* from `FireDiscipline::Volley` to controlled `FireDiscipline::AtWill` (with `FireTempo::Aimed` and `max_shooters_per_target: 3`), reflecting 1906 German *Schützenfeuer* and 1913 French *feu à volonté*.
  - Keep `FireDiscipline::Volley` fully supported in the simulation, Doctrine Editor, and `1914 Close Order` / `1914 Fire Base (Volley)` presets so players can directly compare obsolete volley drill against controlled independent fire.
- **Curated national 1914 doctrine presets (`definitions/presets.rs`):**
  - Add **`1914 French Assault (Offensive à Outrance)`**: `SkirmishLine` / aggressive forward `Patrol`, earlier `charge_distance: 75 m`, `Initiative::Low` (officer-led), `BayonetPolicy::OnCharge`, `FireTempo::Snap`–`Aimed`.
  - Add **`1914 German Auftragstaktik`**: disciplined `SkirmishLine`, `PositionPreference::Cover`, `RoutePreference::Protected`, higher `Initiative` (`High` or NCO-autonomous), fire-superiority `FireTempo::Aimed`, patient `charge_distance: 45 m` (only closing after enemy suppression), hasty-scrape preference on `Hold`.

### Governance & Verification

- **ADR 0032** amending ADR 0016 and ADR 0018 (subtle national spec calibration, `AtWill` 1914 fire-base default, national presets).
- **Doctrine-dominance proof test (Rule 10):** Run `sim-bench report1914` crossing `[FR specs, DE specs] × [French Assault, German Auftragstaktik, 1914 Close Order]` on identical terrain & seeds, demonstrating that doctrine choice shifts casualty ratios and outcomes dramatically more than unit spec differences.

---

## Phase H6 — Physical Grid-Native Enterable Buildings & Destructible Cover

### Scope

- **Grid-native hollow buildings (`types/map.rs`, `map/`, `ballistics/`):**
  - Replace solid impassable house rectangles in 1914 maps with hollow 1 m-cell perimeters composed of:
    - **Solid walls** (`2.4 m`, `Stone` / `Brick` / `Timber` material).
    - **Doorway gaps** (`0 m`, traversable, optional wooden door obstruction).
    - **Window / firing-aperture cells** (`~1.15 m` parapet sill allowing kneeling/standing defenders to fire outward while exposing only upper torso/head, with overhead wall lintel).
    - **Overhead roof zones** (`RoofZone` rectangle with material/strength covering interior floor cells): blocks descending plunging bullets and **shrapnel airburst cones** from above while allowing interior movement and window fire; collapsed by sufficient HE hits.
- **Wall & roof durability, HE breaching & sparse terrain-delta hook:**
  - Each wall cell carries structural integrity determined by `ObstacleMaterial` (`Timber` < `Brick` < `Stone`). Small arms never breach masonry; HE shells (H7–H8) damage and breach wall cells into low rubble (`~0.6–0.8 m` traversable low cover), updating LOS, cover, and pathfinding dynamically.
  - Each `RoofZone` carries material durability; sufficient HE impacts collapse the roof, removing overhead shrapnel protection and inflicting blast/debris suppression and injury on occupants inside.
  - Introduce a compact, deterministic **`TerrainDelta` snapshot event stream** (wall breaches, roof collapses, and—in H7—surface/vegetation degradation and elevation craters) so PixiJS redraws modified tiles incrementally without re-sending the 384 × 256 grid per tick.
- **Interior-aware AI, pathfinding & cover scoring (`pathfinding/`, `decisions/`):**
  - Teach tactical cover scoring to recognize window sills as high-value firing cover facing known threats, avoid bunching entire squads onto one doorway tile, and route flanking troops through doors/breaches.
- **Map Maker & scenario upgrades:**
  - Add Map Maker material selector (`Stone` / `Brick` / `Timber` / `Earth`), window-sill height preset, Roof Zone brush, and a quick "1914 Farmhouse / Building Stamp" helper (slotting into UI Phase U7's grouped Map Maker tools).
  - Convert the solid house/barn/château rectangles in *Bois-le-Comte*, *August 1914 Encounter*, and *Château-Bois Counterattack* into enterable 1914 stone/brick/timber buildings.

### Governance & Verification

- **ADR 0033** (grid-native enterable buildings, roof overhead cover, material durability & HE breaching).
- **Checkpoint 2 (`schemaVersion` bump v8 → v9):** Add migration/loader support keeping v8 custom scenarios readable (defaulting missing materials to `Stone` and zero roof zones); add `tests/browser/schema-v9.spec.ts` mirroring `schema-v8.spec.ts`.
- Native Rust tests: soldiers pathing through doorways into interiors, firing out window sills with fitted posture (ADR 0027), roof zones blocking overhead shrapnel/plunging trajectories, and HE breach turning a `2.4 m` wall cell into low rubble and updating LOS/pathing.
- Real-browser test: Map Maker building stamp + save/reload round-trip + live garrisoned village firefight in *Château-Bois*.

---

## Phase H7 — 1914 Field Artillery Part 1: Off-Map Batteries, Destructible Terrain & Equipment Destruction

### Scope

- **Historical 1914 field battery catalog (`crates/sim-core/src/artillery/`):**
  - **French *Canon de 75 Mle 1897* battery (4 guns):** rapid hydropneumatic burst rate (*rafale*, ~12–15 rpm/gun in short fire missions), 75 mm **shrapnel time-fuze airburst** (primary 1914 French munition — directional forward ellipse of ~290 lead balls devastating standing men in the open, defeated by H6 roofs and sharply reduced by prone posture & H4 hasty scrapes) and **75 mm HE percussion** (blast suppression, masonry/timber breaching, tree shredding, equipment destruction).
  - **German *7.7 cm FK 96 n.A.* battery (4–6 guns):** slightly lower burst rate (~8–10 rpm/gun), 7.7 cm **shrapnel & universal *Einheitsgeschoss* / HE**, strong institutional integration with German forward observers and field telephones.
- **Calibre-scaled destructible terrain & vegetation shredding (`terrain/`, `map/`):**
  - **Physical calibre scaling:** Every HE shell spec carries crater depth/radius and blast yield so **75 mm / 77 mm field-gun HE leaves realistic shallow shell scars (`~0.20–0.35 m` deep, `~1–1.5 m` wide) — explicitly NOT deep enough to double as a foxhole** — while the exact same deformation pipeline scales cleanly when 1915+ heavy howitzers (`105 mm` / `150 mm` / `210 mm`) arrive later and carve deep defensive shell craters.
  - **Surface & vegetation degradation:** HE percussion impacts physically chew up surfaces and shred cover along the blast footprint:
    - `Woodland` → shredded `Brush` (splintered trees; secondary wood-splinter hazard + reduced concealment and vegetation stop chance) → churned `Mud` under sustained fire.
    - `Brush` → churned `Mud`; `Open` → cratered/churned `Mud` (slower footing); `Road` → damaged road / churned earth (loss of road movement bonus).
  - **Live simulation updates:** Terrain changes update runtime elevations, surface movement/spotting multipliers, ballistics LOS, and pathfinding incrementally, emitting sparse `TerrainDelta` events (from H6) to the renderer.
- **Destructible buildings & equipment (`mounts/`, `inventory/`):**
  - **Building destruction:** HE impacts knock down `Timber`, `Brick`, and `Stone` walls (turning breached segments into low rubble) and collapse `RoofZone` overhead cover per H6 durability thresholds.
  - **Equipment & emplaced-weapon destruction:** Add structural integrity (`MountCondition`: `Intact` / `Damaged` / `Destroyed`) to emplaced heavy MGs (`MG 08`, `St-Étienne Mle 1907`) and future field guns (H8). Close HE bursts or direct shell hits can **permanently smash a gun, tripod/sled, or shield** (un-crewing and marking it wrecked so it cannot be re-crewed) and destroy exposed ammo caches / dropped ground equipment in the blast radius.
- **Realistic fire-mission physics & friction (zero instant magic strikes):**
  - **Ranging & bracketing:** Unregistered targets start with 1–2 single-gun ranging rounds (visible smoke/dust impact) with authentic dispersion error; an observer with LOS (accelerated by H1 binoculars) corrects onto target before Fire For Effect. Pre-registered TRPs / pre-battle barrages skip ranging.
  - **Command delay:** Requests travel through the same `orders/transport.rs` seam — **field telephone** (fast ~15–25 s battery response if HQ/FO is stationary & linked) or **runner** (longer delay if advancing or wire severed) — plus shell flight time (~8–15 s) and audible incoming-whistle warning (~1.5 s triggering automatic ducking/prone reflex per ADR 0027!).
  - **Ammo & fatigue limits:** Finite per-battle shell allotment per battery (e.g., 1–3 brief fire missions in a platoon engagement) so artillery shapes the battle rather than erasing the map.
- **Two-mode playability:**
  - **Skirmish Mode:** Pre-battle artillery schedule (preparatory barrage at `t = 0`, timed lift before assault, or doctrine-triggered defensive barrage on a registered approach/objective).
  - **Officer Mode:** Commander or attached Forward Observer calls fire missions on spotted map points via the right dock (integrating with UI Phase U5), choosing Shrapnel vs. HE and target area, subject to LOS, command delay, and shell budget.

### Governance & Verification

- **ADR 0034** (1914 field artillery architecture: off-map batteries, shrapnel cone vs. overhead/prone cover, calibre-scaled terrain deformation & tree shredding, building destruction, destructible mounts/equipment, observer delay).
- **Checkpoint 5:** Update [ROADMAP.md](../sprints/ROADMAP.md) to reflect August–September 1914 field artillery and destructible terrain/equipment, and obtain explicit owner approval to update the `"artillery"` and `"terrain deformation"` MVP-boundary wording in [SCOPE.md](../../SCOPE.md).
- **Checkpoint 2 (`schemaVersion` bump v9 → v10, or batched into v9 if H6–H8 ship together):** Battery definitions, shell allotments, and pre-battle fire schedules in scenario JSON.
- Native Rust tests:
  - Shrapnel cone casualties drop sharply for prone/scraped troops and zero out under intact H6 roofs.
  - 75 mm / 77 mm HE knocks down `Timber`/`Brick`/`Stone` walls into rubble, collapses roofs, shreds `Woodland` → `Brush` → `Mud`, and depresses ground only shallowly (`< 0.35 m`, verified not to grant full foxhole cover), while a parameterized heavy-calibre test fixture proves deeper crater scaling.
  - Direct/close HE permanently destroys an emplaced MG mount (preventing re-crewing) and ruins exposed ground gear.
  - Off-map fire respects observer LOS, ranging convergence, shell budget, and incoming-round duck reflex.

---

## Phase H8 — 1914 Field Artillery Part 2: Direct-Fire On-Map Field Guns

### Scope

- **Extend `crates/sim-core/src/mounts/` for crew-served 1914 field guns:**
  - **`canon-de-75` (French 75 mm Mle 1897):** ~1140 kg emplaced, 5-man gun crew (gunner, breechman, fuse-setter, loader, chief of piece — armed with Mle 1892 revolvers / Berthier carbines), **frontal steel gun shield** (stops rifle/MG fire & frontal shrapnel balls for seated crew inside a narrow frontal cone, vulnerable to flank/rear fire and counter-battery HE), narrow `±3°` on-carriage traverse (requiring slow crewed trail-shift `~12–15 s` for larger turns), fast `4–5 s` cyclic direct-fire reload, direct-fire canister/zero-fuse shrapnel & HE, adjacent caisson ammo reserve.
  - **`fk-96-na` (German 7.7 cm FK 96 n.A.):** ~945 kg emplaced, 5-man crew (P08 / Kar 98AZ), frontal gun shield, `±3.5°` traverse, slightly slower reload (`~6–7 s`), shrapnel & HE direct fire, slightly faster crewed manhandling/unlimbering.
- **Tactical vulnerability, equipment destruction & authenticity:**
  - Enormous muzzle blast & acoustic noise (`noise.rs`) immediately reveals direct-fire guns on firing (making 1914 open-ridge gun batteries thrillingly lethal yet dangerously exposed to flank rifle/MG fire and enemy counter-battery fire, just as in August 1914!).
  - Direct-fire 75 mm / 77 mm HE uses the exact same H7 terrain-deformation, tree-shredding, wall-breaching, and equipment-destruction pipeline — enabling dramatic **direct-fire wall knocking** against garrisoned farmhouses/châteaux and **counter-battery gun smashing** (including volatile ammo-caisson detonation when hit directly by HE).
  - Uses the existing `EmplacedWeaponSnapshot` pipeline (with a `MountKind::HeavyMg | FieldGun` discriminator, shield-facing metadata, and `MountCondition`) so `LiveGunStatus` (UI Phase U2) inspects intact, damaged, and wrecked guns cleanly.

### Governance & Verification

- Extends **ADR 0034** (direct-fire field gun mount contract, gun-shield ballistic cone, trail-shift handling).
- Native Rust tests: frontal gun shield blocks frontal rifle/MG hits while flank shots drop crew; narrow on-carriage traverse forces trail shift on wide target switches; direct-fire shrapnel vs. HE wall breaching & tree shredding; counter-battery HE permanently wrecks a gun mount and detonates/ruins an exposed caisson; immediate gunfire reveal & acoustic attenuation around the battery.
- Real-browser test verifying clicking an emplaced 75 mm / 77 mm gun opens `LiveGunStatus` with shell count, shield facing, crew roster, and fog-of-war redaction.

---

## Phase H9 — Full-Strength 1914 Scenario OOBs, Performance Gate & `BAL-1` Recalibration

### Scope

- **Rescale the 4 built-in 1914 scenarios to August–September 1914 paper strengths:**
  - Use full **15-man French *escouades*** (1 `fr-nco-1914` + 14 `fr-infantry-1914`), full **9-man German *Gruppen*** (1 `de-nco-1914` + 8 `de-infantry-1914`), full **5-man MG crews** (H2), and officers with P08/Mle 1892 + binoculars (H1):
    - ***Bois-le-Comte, 22 August 1914*:** Full French *section* (officer + 4 × 15 = **61 men**, assault doctrine) vs. German defending *Halbzug* (officer + 3 × 9 = **28 men** in enterable village houses & stone breastworks, controlled `AtWill` fire) — authentic paper-strength squads preserving the ~2.2–3:1 local assault test.
    - ***August 1914 Encounter*:** Full French *section* (**61 men**, 4 × 15 in road columns) vs. full German *Zug* (**73 men**, officer + 8 × 9 in vanguard columns) — true 1914 paper-strength meeting engagement showcasing the larger German platoon vs. tighter French *escouades* around an enterable crossroads hamlet.
    - ***La Ferté Ridge, September 1914*:** Full French *section* (**61 men**) + 5-man St-Étienne Mle 1907 + limited off-map *Canon de 75* preparatory fire mission (H7) attacking a German *Halbzug* (**28–37 men**) + two 5-man MG 08 teams on the terraced ridge.
    - ***Château-Bois Counterattack, September 1914*:** Full French *section* (**61 men**, standing plans with Plan B/C contingencies) vs. German *Halbzug* (**28–37 men**) + 5-man MG 08 garrisoning the enterable château and home farm (H6).
  - Add full-strength 1914 OOB templates to the Skirmish / Map Maker squad palette (`French section (61)`, `German Zug (73)`, `5-man MG 08 section`, `5-man St-Étienne section`).
- **New combined-arms 1914 showcase scenario:** Add a Marne-period ridge battery scenario showcasing **direct-fire French 75 mm guns (H8)** supporting a *section* against advancing German *Züge*, MG 08s, and off-map 77 mm counter-battery fire.
- **Performance & frame-budget gate:**
  - Profile 130–180 unit battles on `384 × 256 m` maps using `npm run bench:rust:check` and browser stress benchmarks (`tests/browser/`). If any hot path regresses past ADR 0001 budgets, optimize simulation loops (e.g., spatial/visibility caching or decision staggering) *before* locking full-strength OOB counts — never degrade smoothness.
- **Close Sprint G's open `BAL-1` pass & refresh baselines:**
  - Run multi-seed `sim-bench report1914 --seeds 30` across all built-in 1914 scenarios, tuning terrain dead-ground, fire-mission budgets, and default standing plans so a well-led 3:1 French assault wins **25–33%** on *La Ferté* and *Château-Bois*, frontal close-order charges into unsuppressed MG 08s fail decisively, and coordinated flank + artillery/smoke/fire-base tactics succeed.
  - Produce full before/after doctrine report (`npm run report:doctrine`) and obtain Checkpoint 3 approval to update `crates/sim-bench/fingerprints.json`.

### Governance & Verification

- **Checkpoint 3** approval with full `report` and `report1914` before/after summary tables and `fingerprints.json` update.
- Full verification gate: `npm run verify` + `npm run bench:rust:check` + multi-seed `sim-bench report1914 --seeds 30`.

---

## Synergy with `docs/plans/UI_IMPROVEMENTS.md`

The UI Improvements plan (`U1–U7`) is designed to surface H1–H9 cleanly with minimal rework:

| Realism Phase | UI Phase That Surfaces It | Integration Point |
| --- | --- | --- |
| **H1** (P08, carbines, binoculars, NCOs) | **U2, U3, U4** | `LiveUnitStatus` weapon/optics chip, NCO icon in `Icon.svelte` & `SymbolKey`, roster role badges |
| **H2** (5-man MG crews, setup, bursts) | **U2, U3** | `LiveGunStatus` 5-crew clickable list & setup/pack progress; tick-spread burst tracers |
| **H4** (wounds, timed dressing, scrapes) | **U2, U3** | `LiveUnitStatus` medical/entrenching action chip & AAR casualty breakdown (`WIA`/`KIA`) |
| **H5** (national presets, `AtWill`) | **U6** | Doctrine Editor top preset bar + preview + Skirmish Faction Doctrine tab |
| **H6** (enterable buildings & materials) | **U4, U7** | Map Layers roof toggle (`LayersPopover`); Map Maker grouped material/building stamp tools |
| **H7–H8** (artillery, destruction & direct-fire guns) | **U2, U4, U5, U7** | Officer Mode right dock Fire Mission controls; `LiveGunStatus` inspects intact/wrecked MGs & 75/77 guns; PixiJS renders sparse `TerrainDelta` rubble, shredded woods & shell scars |
| **H9** (61–73 man full-strength OOBs) | **U3, U5** | Collapsible squad rosters (>12 units auto-collapsed) keep 130–180 unit battles clutter-free |

---

## Verification & Pre-Implementation Checklist

For every implementation PR in H1–H9:

1. **Author or cite the numbered ADR (`0028+`)** and obtain explicit human approval for any triggered Checkpoint (CP 2 schema bump, CP 3 doctrine/fingerprint update, CP 5 `SCOPE.md` clarification).
2. **Run native Rust tests & type sync:** `npm run test:rust`, `npm run lint:rust`, `npm run fmt:check`, `npm run gen:types`, `npm run check:types-sync`.
3. **Run quantitative simulation checks:**
   - `npm run report:doctrine` (before/after doctrine sensitivity & fingerprint delta).
   - `node scripts/tool.mjs cargo run --release -p sim-bench -- report1914 --seeds 20` (1914 scenario outcomes, casualty ratios, WIA:KIA, reload/MG/artillery behavior).
   - `npm run bench:rust:check` (frame-budget & Map Maker analysis timing gates).
4. **Run browser integration & repo checks:** `npm run verify:fast` on every PR and `npm run verify` before merging.
