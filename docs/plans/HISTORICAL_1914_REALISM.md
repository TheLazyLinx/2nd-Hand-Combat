# 1914 Historical Accuracy & Realism Plan — 2nd Hand Combat

Status: **Accepted** (12 December 2026; merged via PR #43, revised following technical and historical review, and accepted by the owner the same day). Per-phase checkpoints below still apply.

This plan audits the current August–September 1914 France-vs-Germany infantry and heavy machine-gun simulation and lays out a standalone, PR-sized roadmap (**H1–H6**) within the existing infantry-combat scope.

**Separate scope-expansion proposal:** Enterable destructible buildings, 1914 off-map and direct-fire field artillery, calibre-scaled terrain deformation, tree shredding, and equipment destruction widen the baseline defined in [SCOPE.md](../../SCOPE.md) (`SCOPE.md:62`) and [ROADMAP.md](../sprints/ROADMAP.md). Those systems live in a separate proposal requiring an explicit Human Checkpoint 5 scope decision: [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md).

---

## Owner Decisions (12 December 2026)

Recorded after the second review of this plan. These decide direction; each implementation PR still records its own checkpoint approval with before/after reports.

1. **Larger maps:** The 384 × 256 m map limit (`definitions/maps.rs:157`) will be raised. H3's long-range effects depend on it; see the H3 prerequisite.
2. **Doctrine and schema:** H5 changes doctrine meaning (Checkpoint 3) and bumps portable scenarios to **schema v9** (Checkpoint 2) for the new doctrine fields.
3. **MG crews and templates:** 5-man heavy MG crews (H2) and full-strength `French section (61)` / `German Zug (73)` templates (H6) are approved. They replace the 11 December 2026 UI overhaul choices of a "gun + 3 crew" MG template and no half-platoon template.
4. **No save conversion before beta:** The schema v9 bump (H5) follows the pre-beta rule of remediation PR 4b: v8 documents are listed as unsupported (deletable, not opened) rather than converted. Once the owner declares beta, later bumps add in-memory migration.
5. **Fire at will in every 1914 scenario:** H5 moves all built-in volley defaults to `AtWill`, not only *Bois-le-Comte*: also the *Vaux-sur-Semois* rear squads and the *Château-Bois* support squad's standing plan.
6. **Plan accepted:** This plan and [UI_IMPROVEMENTS.md](UI_IMPROVEMENTS.md) are accepted; H1 and U1 start in parallel.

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

Every physical dimension, rate of fire, and organizational figure in this plan names its source below; any value chosen for simulation pacing or readability is marked **`(provisional)`**, following [ADR 0017 §8](../decisions/0017-officer-sidearms-blades-and-weapon-switching.md).

**Verification status (checked 12 December 2026 by web search, not by reading the primary texts):** *Confirmed* means the work exists and an independent source agrees with the figure cited from it; *Exists* means the work exists but the specific figure was not checked; *Unverified* means no supporting source was found. Before any figure goes into an ADR, check it against the cited work and record the page, article or table.

| Reference | Scope Used Here | Status |
| --- | --- | --- |
| **German *Exerzier-Reglement für die Infanterie*** (*Ex. R. f. d. I.*), 29 May 1906, with later amendment sheets (*Deckblätter*) | *Schützenlinie*, *Feuerkampf* fire superiority, controlled independent fire (*Schützenfeuer*), junior-leader *Selbständigkeit*, entrenching when halted, *Gruppe* & *Zug* organization | **Exists** (Bavarian War Archive holding "mit Deckblättern"; 1910 French translation). The earlier claim of "*Deckblätter* 1–99 through April 1913" is **unverified** and removed. |
| **French *Règlement de manœuvre d'infanterie du 20 avril 1914*** (digitized on Gallica) and ***Règlement sur le service des armées en campagne*** (December 1913) | *Feu à volonté*, fire direction delegable to *serre-files*, *escouade* & *section* organization | **Confirmed** to exist. Historians note it changed 1904 execution procedures as little as possible. *Escouade* strength of 1 + 14 is **unverified**. |
| **German MG units 1914:** *Maschinengewehr-Schießvorschrift*; Danish summary *German machine gun and hunter units, 1914* (chakoten.dk); IR 63 regimental weapons page (ir63.org) | MG 08 crew size and roles; crew sidearms | **Partly confirmed.** Crew: 4 per gun (common reference figure) or 5 (group leader, gunner, helper, 2 ammunition men, per the chakoten.dk summary). Crew sidearm: Pistole 08 (or Mauser M1914) per IR 63. **No source found for rifles or carbines issued to MG crews.** Goldsmith, *The Devil's Paintbrush*, is a history of Hiram Maxim's gun, not an organization source, and is removed from this row. |
| **French infantry MG section 1914:** section composition tables (mitrailleuse.fr; *Musée de l'Armée* object sheet) | St-Étienne Mle 1907 crew roles | **Confirmed:** per gun, *caporal chef de pièce*, *tireur*, *chargeur*, *aide-chargeur*; per two-gun section, also a *télémétreur* (rangefinder), an *armurier* and 4 *pourvoyeurs* held with the rear echelon. *Mousqueton* issue to MG crews is **unverified**. The previously cited *Instruction sur les sections de mitrailleuses (1914)* was not found. |
| **Mousqueton Berthier Mle 1892** (reference specifications) | `3.1 kg`, `945 mm`, 3-round Mannlicher *en-bloc* clip | **Confirmed.** |
| **German *Schießvorschrift für die Infanterie*** (Berlin, 1909) & French ammunition references | `7.92×57 mm S-Patrone` and `8×50 mmR Balle D` muzzle velocities | **Exists** (1909 *Schießvorschrift* confirmed). Velocities: *S-Patrone* `854–890 m/s` across sources (`878 m/s` is within the range); *Balle D* `700–730 m/s` (`701 m/s` is within the range). |
| **Walter, *The Luger Story*** | *Pistole 08* (`877 g`, `222 mm`, 8-round magazine, `9×19 mm`) | **Unverified** (book and figures not checked). *C96 "Red 9"*: 1916 Imperial German Army contract for 9 mm C96s, about 135,000–150,000 made — **confirmed**. |
| **MG cyclic rates** (reference specifications) | MG 08 and St-Étienne Mle 1907 | **Confirmed as ranges:** MG 08 `450–600 rpm` depending on lock and booster; St-Étienne hydraulically adjustable from about `8` to `600–650 rpm`. Any single simulated rate is a **(provisional)** choice within those ranges. |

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
| **Heavy MG crews & bursts** | 3-man pistol-only crews, `5–6 s` setup/pack (`mounts/spec.rs`), entire 5–6 round burst executes on one 50 ms tick (`mounts/fire.rs:217`). | 4–5 man gun crews (German crews armed with pistols; French per-gun crew of *chef de pièce*, *tireur*, *chargeur* and *aide-chargeur*, with *pourvoyeurs* in the section's rear echelon); setup took much longer than 5–6 s; MG 08 cyclic rate `450–600 rpm` by lock type. | **H1, H2** |
| **Ballistic drop** | Straight 3D hitscan rays (`ballistics/mod.rs`), zero gravity drop or velocity differentiation. | Flat grazing fire *did* hit standing men at 250 m even with ±50 m range error (~10–15 cm drop), so Sprint G's note reflects real danger space — drop is needed for beaten zones, prone/partial cover, plunging fire, pistol drop, and divergence at **600 m+**. | **H3** |
| **Wound trauma & pacing** *(owner trade-off)* | First torso hit `4% KIA / 14% WIA / 82% LightlyWounded` (`wounds/zones.rs:137`, intentionally soft for medical visibility); instant 1-tick field dressing; unused entrenching tools; short deployment/capture timers. | Explicit realism-vs-observability trade-offs for owner decision: firmer first-hit trauma, timed `4–6 s` field dressing, hasty prone scrapes with entrenching tools, and pacing calibration. | **H4** |
| **Doctrine & volleys** | *Bois-le-Comte* defaults both fire bases to `Volley`, as do the *Vaux-sur-Semois* rear squads and the *Château-Bois* support squad's standing plan; identical French/German specs. | Both 1906 German and 1914 French manuals prescribed controlled independent fire (*Schützenfeuer* / *feu à volonté*); presets should reflect those actual manuals rather than national stereotypes. | **H5** |
| **Scenario OOBs & `BAL-1`** | Built-in scenarios field 31–49 FR vs. 13–33 DE detachments; Sprint G `BAL-1` open. | Full paper strengths: 15-man *escouades* / 61-man *section* vs. 9-man *Gruppen* / 73-man *Zug* + 5-man MG crews; measure `BAL-1` honestly and fix engine behavior where needed. | **H6** |

---

## Governance, ADRs & Schema Discipline

All six human-approval checkpoints in [AGENTS.md](../../AGENTS.md) and [ADR 0007](../decisions/0007-agent-workflow-and-human-checkpoints.md) remain strictly enforced:

- **ADR supersession rule** ([docs/decisions/README.md](../decisions/README.md)): Never silently rewrite accepted ADRs (`0016`, `0017`, `0022`, `0023`, `0026`). Author new numbered ADRs (`0028+`) that supersede or amend prior decisions and cross-link both files.
- **Checkpoint 2 (`schemaVersion` precedent):** Scenario types do not use `deny_unknown_fields`, so older builds silently drop unknown fields; per the v7 → v8 precedent, **no new scenario JSON fields are added silently on v8**. **H5 bumps portable scenarios to schema v9** (owner-approved 12 December 2026) for its new doctrine fields. Before beta there is no v8 → v9 conversion: saved v8 documents become unsupported (Owner Decision 4), and the new fields' Rust defaults preserve today's behavior for any scenario that omits them. H1–H4 and H6 add only catalog IDs and simulation behavior. If the map-size increase (H3 prerequisite) needs a schema change, it joins the same v9 bump rather than adding a separate one. Terrain material tags (`ObstacleMaterial`) and building/artillery scenario fields take the next bump (**schema v10**) in [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md).
- **Checkpoint 3 (Doctrine meaning & outcome fingerprints):** Every phase changing simulation physics, specs, or defaults logs before/after `npm run report:doctrine` and fixed-baseline `sim-bench report1914 --seeds 20` tables and obtains explicit owner approval before updating `crates/sim-bench/fingerprints.json`.
- **Wire-type & hygiene discipline:** Run `npm run gen:types` after any wire-type change (verified by `npm run check:types-sync`), keep files under ~400 lines (~500 lines for `mod.rs`), run `npm run verify:fast` per change and `npm run verify` before merge.

---

## Phase Sequence Overview

| Phase | Focus | New ADR / Schema | Checkpoints | Key Deliverable |
| --- | --- | --- | --- | --- |
| **H1** | Sidearms, carbine, officer binoculars & NCO roles | ADR 0028 (amends 0017) / v8 | CP 3 | Luger P08, Berthier Mle 1892, binoculars via `after_burst`, NCO specs |
| **H2** | Heavy MG 5-man crews, realistic setup & cyclic bursts | ADR 0029 (amends 0022) / v8 | CP 3 | 5-man MG crews (owner-approved), 20–30 s setup, fractional-accumulator bursts |
| **H3** | Analytic ballistic drop & grazing/plunging arcs | ADR 0030 (amends 0009, 0026) / v8 | CP 3 | Drag-model arc checked against range tables; long-range divergence once maps are enlarged |
| **H4** | Wound trauma trade-off, timed dressing & pacing | ADR 0031 (amends 0023) / v8 | CP 3, CP 5* | Owner-signed trauma table, 4–6 s field dressing, hasty rifle-pit scrapes, deployment/capture pacing |
| **H5** | Regulation-based 1914 doctrine, new doctrine fields & `AtWill` defaults | ADR 0032 (amends 0016, 0018) / **v9** | CP 2, CP 3 | Conditional charge & entrench-on-hold doctrine fields, `AtWill` in all 1914 scenarios, 1906/1914 manual presets |
| **H6** | Full-strength 1914 OOBs, scaling gate & engine `BAL-1` | Calibration pass / v8 | CP 3 | Full 15/9-man squads & *sections*/*Züge*, `sim-bench` budget gate, engine-first `BAL-1` diagnostics |

*\*CP 5 check in H4 only if the hasty-scrape cover overlay requires clarifying `SCOPE.md:62`'s "terrain deformation" note.*

---

## Phase H1 — 1914 Sidearms, Carbines, Officer Binoculars & NCO Roles

### Scope

- **Pistole 08 (Luger P08) (`p08-luger`):** Add to `crates/sim-core/src/definitions/ww1/{items,arms,mod}.rs` reusing existing `9mm-parabellum` (`877 g`, `222 mm`, 8-round detachable box magazine, ~350 m/s muzzle velocity; Walter). Make `p08-luger` (with 24–32 rounds) the default sidearm for `de-officer-1914` and `de-mg-crew-1914`.
- **Mauser C96 & 1916 Red 9 cleanup:** Keep `c96` (`7.63 mm`) in the catalog as optional private-purchase gear. Replace the 1916 `c96-red9` override in *Bois-le-Comte* (`scenarios.rs:338`) with `p08-luger`, retaining `c96-red9` in the catalog only for custom-scenario compatibility.
- **Period carbines in the 1914 catalog:**
  - **Mousqueton Berthier Mle 1892** (`berthier-1892`): `3.05 kg`, `945 mm`, `8mm-lebel`, 3-round Mannlicher en-bloc clip (~3.0 s reload, provisional; mass, length and clip confirmed) — period carbine of French artillerymen and specialist troops. Its issue to MG crews is **unverified**, so H2 marks that loadout provisional.
  - **Karabiner 98AZ — not added.** No source found arms 1914 German MG crews with carbines (they carried pistols), so no German spec in this plan would carry it. Add it when a mounted, pioneer or artillery spec needs it, rather than adding an unused catalog item now.
- **Field binoculars (`binoculars-1914`):** Add an optics catalog item carried by `fr-officer-1914` and `de-officer-1914` (resolving ADR 0017 Open Question 1):
  - Extends effective spotting range (`300 m → 450 m`, provisional) **only while stationary, unpinned, and not firing or in melee**.
  - **Organic MG strike observation (no flat multiplier):** Extend `mounts/fire.rs:277–287` so that when a stationary, unpinned friendly observer carrying `binoculars-1914` within voice/whistle range of the emplaced gun has line of sight to the burst's `strike` point (using the observer's higher eye height and extended binocular range), `strike_seen` evaluates `true`. The existing `mount.lay.after_burst(strike_seen, ...)` state machine handles ranging convergence with zero arbitrary bonus factors.
- **Distinct NCO unit specs (`fr-nco-1914`, `de-nco-1914`):** Add *Caporal / Sergent* (French) and *Unteroffizier* (German) specs carrying period infantry weapons, with `discipline` midway between private and officer (provisional), replacing plain riflemen in squad-leader slots.

### Governance & Verification

- **ADR 0028** amending ADR 0017.
- Native Rust tests: P08 reload/ballistics, Berthier 3-round en-bloc reload, stationary/unpinned binocular spotting gate, observer-enabled `strike_seen` ranging convergence on an obstructed low-sled MG, and `c96-red9` custom-scenario compatibility.
- Log before/after `report` and fixed-baseline `report1914 --seeds 20`; obtain Checkpoint 3 approval before updating `fingerprints.json`.

---

## Phase H2 — Heavy MG 5-Man Crews, Setup Pacing & Cyclic Fractional-Accumulator Bursts

### Scope

- **5-man 1914 MG crews (`definitions/mg_teams1914.rs`, `definitions/squads.rs`; owner-approved 12 December 2026, replacing the 11 December "gun + 3 crew" template):** Expand both teams from 3 men to **5**, following the sourced 1914 roles:
  - **German MG 08 team:** group leader (*Gewehrführer*), gunner, helper and 2 ammunition men (chakoten.dk summary), **all armed with `p08-luger`** (IR 63: MG crews carried the Pistole 08 or Mauser M1914). Gunner and helper hold `HeavyMg` proficiency; the leader observes fall of shot (binoculars, H1). Ammunition men carry bulk `792-mauser` belts.
  - **French St-Étienne team:** *caporal chef de pièce*, *tireur*, *chargeur*, *aide-chargeur*, and 1 *pourvoyeur* (the per-gun crew of 4 plus a share of the section's 4 rear-echelon *pourvoyeurs*). *Tireur*, *chargeur* and *aide-chargeur* hold `HeavyMg` proficiency. Sidearms: `m1892-revolver` for *chef de pièce*, *tireur* and *chargeur*. The **`berthier-1892` for *aide-chargeur* and *pourvoyeur* is provisional** until a source confirms *mousqueton* issue to MG crews.
  - With pistol-armed German crews, close protection of the MG 08 comes from the infantry it supports, as in 1914. Do not give crews rifles to make the gun self-defending.
  - Crewmen step into gunner/loader slots on casualties, preserving ADR 0022 proficiency rules.
- **Setup & pack pacing (`mounts/spec.rs`, provisional calibration):**
  - Raise full `setup_seconds` / `pack_seconds` from `5–6 s` to **`20–25 s` (St-Étienne tripod)** and **`25–30 s` (MG 08 *Schlitten* sled)** so uprooting a 51–62 kg mount is a deliberate tactical commitment.
  - Keep fast **`3.5–4.0 s` sector pivot** and short crewed sled drags (`drag_speed_crew`).
- **Deterministic fractional-accumulator cyclic bursts (`mounts/fire.rs`, `mounts/mod.rs`):**
  - Replace the single-tick burst loop (`mounts/fire.rs:217`) with a deterministic per-mount burst state using a **fractional round accumulator** at `STEP = 0.05 s` (`20 Hz`):
    - **MG 08:** `480 rpm` (`0.40` rounds/tick, **provisional**), within the sourced `450–600 rpm` range. The accumulator means any rate can be chosen, not only those that divide the 50 ms tick.
    - **St-Étienne Mle 1907:** `400 rpm` (`0.333...` rounds/tick, **provisional**). The gun's rate was hydraulically adjustable from about `8` to `600–650 rpm`, so this is a chosen service setting, not a fixed property. A later phase may expose it as a per-mount setting.
  - Re-checks target state, friendly-fire reticence, jam rolls, and remaining feed rounds as each round fires, halting mid-burst if the gun jams, empties, or loses its gunner.

### Governance & Verification

- **ADR 0029** amending ADR 0022.
- Native Rust tests: 5-man crew takeover order on casualties, P08-only German vs. revolver/Berthier French crew loadouts, 20–30 s setup/pack vs. fast pivot, fractional accumulator shot cadence over 10+ bursts (verifying exact `480 rpm` / `400 rpm` averages and mid-burst halt on jam/empty).
- Log before/after fixed-baseline `report1914 --seeds 20` and `report`.

---

## Phase H3 — Analytic Ballistic Drop & Grazing/Plunging Fire

### Prerequisite — larger maps (owner-approved 12 December 2026)

Maps are capped at 384 × 256 m (`definitions/maps.rs:157`), so the longest line of fire is about 460 m. Effect 1 below needs lines of 600–800 m and only appears once the cap is raised. The increase gets its own ADR (amending the map limits under [ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md)), which sets:

- the new maximum dimensions, enough for at least an 800 m line of fire;
- grid memory and the cost of pathfinding, visibility and Map Maker analysis at that size, gated by `npm run bench:rust:check`;
- renderer cost and camera fit at that size;
- whether a schema change is needed. If so, it joins H5's v9 bump.

H3's effects 2–4 apply on current maps and can ship before the increase. Effect 1's code ships with H3, but its scenario-level verification waits for the larger maps.

### Scope

- **Physics grounding (flat danger space vs. long-range drop):**
  - For a flat rifle trajectory with sights set to range $R$, vertical displacement at distance $x$ is approximately $\Delta z \approx \frac{g \cdot x \cdot (R - x)}{2 \bar{v}^2}$. At $x = 250\text{ m}$ with $R - x = \pm 50\text{ m}$:
    - `7.92 mm S-Patrone` ($\bar{v} \approx 800\text{ m/s}$): $\Delta z \approx \pm 10\text{ cm}$.
    - `8 mm Balle D` ($\bar{v} \approx 650\text{ m/s}$): $\Delta z \approx \pm 15\text{ cm}$.
  - A standing soldier at `250 m` **remains inside the danger space** even with a `±50 m` ranging error — Sprint G's observation (`SPRINT_G.md:446`) is authentic 1914 grazing-fire physics, not a bug.
  - Analytic ballistic drop therefore targets four real physical effects:
    1. **Long-range divergence (`600 m+`, needs the larger maps):** The drag-free formula above understates this. With average velocities near 620–680 m/s it gives only `~0.3–0.7 m` for a `±50–70 m` error at `600–800 m`. Real bullets slow down, so their descent angle steepens with range and the true shift is larger. The shift is roughly the range error times the tangent of the descent angle, so the size of this effect must come from the implemented drag model, checked against period range tables. Do not quote it from this formula.
       - **The danger space is asymmetric.** Rounds are aimed at centre of mass (~1.0–1.2 m on a standing man). A round that lands 1 m high clears his head, but one that lands 1 m low still hits his legs. Overshooting therefore misses at much smaller range errors than undershooting, and a short round "strikes the ground" only once its drop exceeds the aim height.
    2. **Beaten-zone ground strikes & prone/partial cover:** At `200–400 m`, `±10–25 cm` drop visibly alters hits on prone soldiers (`0.40 m` profile), crouching men behind low walls, and grazing beaten-zone ground impacts.
    3. **Plunging fire & cartridge contrast:** *S-Patrone* (~878 m/s muzzle) flies flatter with deeper danger space than *Balle D* (~701 m/s muzzle); descending arcs at longer range or from crests strike behind low cover more steeply than straight rays.
    4. **Pistol trajectory realism:** Low-velocity sidearms (~225–350 m/s) drop sharply past `50–100 m`.
- **Implementation (`ballistics/mod.rs`, `ballistics/hits.rs`):**
  - Evaluate an analytic parabolic + simplified drag height function $z(s)$ along the existing allocation-free grid break points and `SpatialGrid::query_segment` pass — **zero per-tick flying projectiles and zero per-shot heap allocations**.
  - **Deferred cleanly (no scope/schema creep):** Close-file over-penetration is omitted (rare in 1914 extended lines and disproportionate in ray-continuation complexity); `ObstacleMaterial` soft-cover attenuation is deferred to the explicit **schema v10** bump in [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md) to honor v7 → v8 schema precedent.

### Governance & Verification

- **ADR 0030** amending ADR 0009 and ADR 0026.
- Native Rust ballistic verification suite:
  - **Trajectory function against range tables:** for *S-Patrone* and *Balle D*, the computed sight elevation, drop and time of flight at 200 / 400 / 600 / 800 m match the period range tables within a stated tolerance. The tables come from the *Schießvorschrift* (1909) and French ammunition references. Record the table source and page in ADR 0030. Test the function directly; this does not need a large map.
  - At `250 m`, confirm ±50 m MG ranging error stays within realistic ~10–15 cm vertical shift (verifying grazing danger space rather than breaking physics).
  - **Asymmetry:** at a range where the model's shift for a given error exceeds the target's head clearance but not its aim height, a long error misses over the head while the same short error still hits the legs.
  - Confirm *S-Patrone* produces a flatter mid-range arc than *Balle D*, and pistol rounds drop rapidly beyond `75 m`.
  - **After the map-size increase:** a scenario-level `sim-bench` check that an unranged MG at `650–800 m` loses most hits on standing infantry while ranged-in bursts keep them. Its thresholds are derived from the range-table-checked model, not set in advance.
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

- **Retire `Volley` as the default in every built-in 1914 scenario (Owner Decision 5):**
  - Switch from `FireDiscipline::Volley` to controlled `FireDiscipline::AtWill` (`FireTempo::Aimed`, `max_shooters_per_target: 3`), reflecting both the 1906 German *Exerzier-Reglement* (*Schützenfeuer*) and the April 1914 French *Règlement de manœuvre* (*feu à volonté*):
    - *Bois-le-Comte* (`scenarios.rs`): both German defending *Gruppen* and the French north fire-base *escouades*.
    - *Vaux-sur-Semois* (`encounter1914.rs`): the French rear support *escouade* and the German rear *Gruppe*.
    - *Château-Bois* (`chateau_bois1914.rs`): the support *escouade*'s standing-plan `SetFireDiscipline` step.
  - Keep `FireDiscipline::Volley` fully selectable in the Doctrine Editor and presets (`1914 Close Order`, `1914 Fire Base (Volley)`) for direct comparison.
- **New doctrine fields (doctrine meaning change, Checkpoint 3; schema v9, Checkpoint 2; owner-approved 12 December 2026):** Today's doctrine cannot express two behaviors the 1914 regulations describe. ADR 0032 adds them to `Doctrine` / `DoctrineOverrides` (`types/doctrine.rs`) with defaults that reproduce current behavior exactly:
  - **`charge_trigger`** (`distance` | `enemySuppressed`; default `distance`, names provisional). `distance` keeps today's rule: charge inside `charge_distance`. `enemySuppressed` also requires that the squad's known targets near the charge path are pinned or suppressed above a threshold, modeling the *Ex. R.*'s assault only after fire superiority is won. The threshold is set in ADR 0032 (provisional) and measured in the doctrine report.
  - **`entrench_on_hold`** (`bool`; default `false`). When the squad holds a position and the H4 hasty-scrape rules allow it, soldiers carrying an entrenching tool dig in. **Depends on H4**; if H4's scrape is deferred, this field is deferred with it.
  - **Already expressible, no new field:** *Selbständigkeit* (acting without waiting for the officer when out of his voice) is `Initiative::High`, and officer-controlled movement is `Initiative::Low` (ADR 0018 §1). Fire-and-movement between squads (one fires while another bounds) is an Officer Mode plan using `OnGroupStepCompleted` steps (ADR 0024), not a single squad's doctrine; ship it as a standing-plan example in a built-in scenario, not as a preset.
  - **Schema v9:** both fields are portable doctrine data, so they ship with the v8 → v9 bump. There is no conversion before beta (Owner Decision 4): stored v8 saves are listed as unsupported and can be deleted. In Rust, an omitted field defaults to `charge_trigger: distance` and `entrench_on_hold: false`, so built-in and newly authored scenarios that leave them out play as today. Add `tests/browser/schema-v9.spec.ts` mirroring `schema-v8.spec.ts` (a stored v8 save is listed as unsupported without hiding current saves), plus Rust schema tests, and regenerate wire types (`npm run gen:types`).
  - **Doctrine Editor:** the new fields join U6's **Engagement & Movement** (`charge_trigger`) and **Supplies & Medical** (`entrench_on_hold`, renamed **Supplies, Medical & Fieldworks**) groups.
- **Regulation-grounded 1914 presets (`definitions/presets.rs`):**
  - Avoid national stereotypes (both armies executed costly dense-line attacks in August 1914, and `"Auftragstaktik"` is a later historiographical term rather than a 1914 platoon manual title). Ground presets in the actual regulations, using only existing fields plus the two above:
    - **`1906 German Infantry Drill (Ex. R. f. d. I.)`**: `SkirmishLine`, `FireDiscipline::AtWill`, `FireTempo::Aimed` (*Feuerkampf* fire superiority), `Initiative::High` (*Selbständigkeit*), `entrench_on_hold: true`, `charge_trigger: enemySuppressed`.
    - **`1914 French Infantry Drill (Règlement, 20 Apr 1914)`**: `SkirmishLine`, `FireDiscipline::AtWill`, `Initiative::Low` (officer-controlled advance), `BayonetPolicy::OnCharge`, `charge_trigger: distance`. Keep the existing **`1914 Close Order`** preset for testing rigid dense-line assaults directly.
- **Subtle, provisional unit-spec distinctions (`definitions/ww1/mod.rs`):**
  - Keep any national stat variation strictly within **~5–10% (`provisional`)** and grounded in documented 1914 institutional structure (removing any misattribution to France's *Loi des trois ans*, which was a conscription-duration manpower law, not a combat drill regulation):
    - **German career NCO cadre (`de-nco-1914`, `de-infantry-1914`):** modest edge in suppression-resistant bolt cycling (`drill: 0.88` vs. `0.83`, provisional) and acting-leader handover steadiness.
    - **French assault cohesion (`fr-infantry-1914`):** modest edge in close-assault steadiness during bayonet charges, complementing the Lebel + Épée's physical reach advantage.

### Governance & Verification

- **ADR 0032** amending ADR 0016 and ADR 0018, recording the two new doctrine fields, their defaults, and the v8 → v9 migration.
- **Checkpoint 2 (schema v9)** and **Checkpoint 3 (doctrine meaning + fingerprints)** recorded in the PR, with before/after `npm run report:doctrine`.
- **New-field behavior tests (Rule 10):** with the same scenario and seed, `charge_trigger: enemySuppressed` delays or withholds a charge that `distance` launches against an unsuppressed defender. `entrench_on_hold: true` produces scrapes that `false` does not. With both fields at their defaults, standard doctrine fingerprints are unchanged, so any drift comes from the preset and scenario changes alone.
- **Doctrine-dominance test (Rule 10):** Cross `[FR specs, DE specs] × [1906 German Drill, 1914 French Drill, 1914 Close Order]` on identical terrain & seeds via `sim-bench report1914`, proving doctrine choice shifts casualties and win rates substantially more than the ~5–10% spec differences. Log fixed-baseline `report1914 --seeds 20`.

---

## Phase H6 — Full-Strength 1914 Scenario OOBs, Performance Gate & Engine-First `BAL-1` Diagnostics

### Scope

- **Rescale built-in 1914 scenarios to August–September 1914 paper strengths:**
  - Use full **15-man French *escouades*** (`1 fr-nco-1914 + 14 fr-infantry-1914`), full **9-man German *Gruppen*** (`1 de-nco-1914 + 8 de-infantry-1914`), full **5-man MG crews** (H2), and officers with P08 / Mle 1892 + binoculars (H1):
    - ***Bois-le-Comte, 22 August 1914*:** Full French *section* (officer + 4 × 15 = **61 men**) vs. German defending *Halbzug* (officer + 3 × 9 = **28 men**, `AtWill` fire).
    - ***August 1914 Encounter*:** Full French *section* (**61 men**, 4 × 15) vs. full German *Zug* (**73 men**, officer + 8 × 9) — matching the historical paper ratio between a French *section* and a German *Zug*.
    - ***La Ferté Ridge, September 1914*:** Full French *section* (**61 men**) + 5-man St-Étienne Mle 1907 vs. German *Halbzug* (**28–37 men**) + two 5-man MG 08 teams.
    - ***Château-Bois Counterattack, September 1914*:** Full French *section* (**61 men**, standing plans) vs. German *Halbzug* (**28–37 men**) + 5-man MG 08.
  - Add full-strength 1914 OOB templates to the Skirmish / Map Maker squad palette (`French section (61)`, `German Zug (73)`, `5-man MG 08 section`, `5-man St-Étienne section`). Owner-approved 12 December 2026; these replace the 11 December choices of a "gun + 3 crew" MG template and no multi-squad template. Like the existing templates, they live in the Rust catalog (`squadTemplates`) and the TypeScript screens instantiate them.
- **Performance & frame-budget gate (hard prerequisite):**
  - Profile 130–180 unit battles on `384 × 256 m` maps using `npm run bench:rust:check` and Playwright `@stress` suites before locking full paper strengths. Optimize hot simulation paths first if any ADR 0001 budget is exceeded.
- **Engine-first `BAL-1` diagnostic pass (no scenario rigging):**
  - Run `sim-bench report1914 --seeds 30` across all four 1914 scenarios and report attacker win rates, WIA:KIA ratios, reload cycles, and suppression behavior alongside Sprint G's **25–33% reference band as a diagnostic measurement**.
  - **Do not edit scenario dead-ground, budgets, or standing plans to manufacture a target win rate.** If infantry assaults fail or succeed unrealistically (for example, broken flanking pathing, over-eager standing fire, or stalled rushes), diagnose and fix the underlying behavior in `sim-core` — and document cleanly where an infantry-only assault against interlocking MG 08s historically failed without field artillery (motivating the separate Checkpoint 5 decision on [1914_COMBINED_ARMS_AND_DESTRUCTION.md](1914_COMBINED_ARMS_AND_DESTRUCTION.md)).

### Governance & Verification

- **Checkpoint 3** approval with full per-phase and cumulative `report` + `report1914 --seeds 30` summaries before refreshing `crates/sim-bench/fingerprints.json`.
- Full verification gate: `npm run verify` + `npm run bench:rust:check`.

### Outcome (17 December 2026)

- **Strengths as built** (owner decision of 16 December 2026: 37 Germans in 4 *Gruppen* where the plan allowed 28–37):

  | Scenario | France | Germany |
  | --- | --- | --- |
  | *Bois-le-Comte* | 61 (officer + 4 × 15) | 28 (*Halbzug*: officer + 3 × 9) |
  | *Vaux-sur-Semois* (Encounter) | 61 | 73 (*Zug*: officer + 8 × 9) |
  | *La Ferté Ridge* | 66 (61 + St-Étienne team) | 47 (37 + two MG 08 teams) |
  | *Château-Bois* | 61, 4 standing plans | 42 (37 + one MG 08 team) |

  Only positions, squad sizes and the IDs that moved changed; the plans, objectives and doctrine are as in H5. The fourth *escouade* at *Château-Bois* takes a second support plan.
- **Templates:** *French section (61)* and *German Zug (73)* deploy whole as command trees: an officer's group over one numbered child group per squad. The catalog carries each squad as a non-recursive `SubSquad` (a recursive `SquadTemplate` overflowed `ts-rs`). Squads stand in rows at most 160 m wide (6 m gaps, at most 4 per row), each row behind the last, with the officer behind them. Each drill formation lays out every squad in it.
- **Performance gate:** at 134 men, `1914-vaux-loose` first failed its 50 ms worst-step exception (77.4 ms). The spikes were one wide investigation search (PERF-1) that ran to exhaustion: an enemy gone to ground behind his own crest cannot be seen from any of the ~20,000 cells within 60 s, and each cell's sight line walked about 150 m before reaching the crest in front of the enemy. That check now walks each sight line from the enemy's end (`map/ray_walk.rs`, `map/spans.rs`), over the very same chunk spans and sample points, so it finds exactly the same lines blocked (tested on every 1914 map, through chunk corners). The worst step fell to 43.0 ms (p99 31.7, mean 12.8 ms; before H6, at 62 men: 45.1 / 37.6). Doctrine fingerprints are unchanged.
- **`BAL-1` diagnostics** (`report1914 --seeds 30`, per scenario, 16 threads; against the pre-H6 run at the old strengths). Measured only: no scenario data was changed to move a result. The report harness's 3:1 copies now close up when 8 m rounds would leave the map (they did against 47 Germans); where 8 m fits, the copies are placed as before.

  | 3:1 attack (French wins of 30) | Before H6 | H6 |
  | --- | --- | --- |
  | *La Ferté*, escouades copied, as authored | 22 (76 v 23) | **10** (141 v 47) |
  | *La Ferté*, all reinforcements flank through the sunken lane | 0 | **0** |
  | *Château-Bois*, escouades copied with their plans | 0 (81 v 24) | **5** (136 v 42) |
  | *Château-Bois*, fire and manoeuvre (timed) | 0 | **0** |
  | *Château-Bois*, fire and manoeuvre on arrival | 1 | **0** |

  Other rows: *Bois-le-Comte* (61 v 28) 1/30 French (was 0/30 at 49 v 33); *Vaux* 14 French / 14 German / 2 draws (was 16 / 10 / 4); *La Ferté* as authored 1/30, now routed in a mean 129 s (was 559 s); *Château-Bois* as authored 0/30. Without the MG 08s *La Ferté* goes 30/30 to the French (1/30 with them): the infantry-only assault against interlocking MG 08s fails as it historically did without artillery (Checkpoint 5).

  Findings, for the engine follow-up:
  1. **No charge ever reaches contact.** Melee strikes are 0.0 in every variant, before H6 as well as after. In the *La Ferté* 3:1 flank, 79 Frenchmen charge per battle on average, none reach melee, and 44 flee. Every competent-tactics variant (flank, fire and manoeuvre) ends in that charge, so these variants do worse than copying the escouades frontally. That is the core of `BAL-1`. From the code: a charge runs at the *remembered* position of the nearest known enemy (`decisions/charge.rs`) and is dropped beyond `charge_lose_target_factor`. Only Steady men start one. Which of these ends the charges (casualties, morale shock on the way in, a stale or lost target) is not yet measured.
  2. **Fire bases barely suppress.** Defenders stay Steady for 92% (*Bois-le-Comte*), 98% (*La Ferté*) and 99.9% (*Château-Bois*) of their soldier-seconds, and spend under 0.5% Pinned, even under a 61-man fire base. Meanwhile the attackers break.
  3. **Fire spreading is a large, unexplained lever.** Turning it off on both sides at *Bois-le-Comte* moves the French from 1/30 to 22/30. Measured on both sides only, so which side carries the swing is unknown.
  4. **WIA:KIA falls with battle length.** It is 1.2–2.3 in battles under about 250 s, but 0.5–0.7 in battles of 450–1800 s (*Château-Bois* as authored 0.50, *Vaux* 0.62), against ADR 0031's 2–3.6 at first hit. The incapacitated men who fail self-aid bleed to zero (`wounds/fitness.rs`), and nobody recovers them while the fight goes on. Defenders behind cover also show mostly head (*Bois-le-Comte* Germans 0.51).
  5. **Not measured:** `report1914` does not count reload cycles.

  Proposed follow-up (each changes outcomes and fingerprints, so each needs Checkpoint 3; none is implemented):
  - (a) record how each charge ends and fix the cause;
  - (b) review how near misses suppress men behind cover;
  - (c) run one-sided fire-spreading variants;
  - (d) owner decision on recovering wounded during long fights (buddy aid or collection), or accept the bleed-out as H4's trade-off;
  - (e) add a reload-cycle count to `report1914`.

  Step timings in these runs were taken on 16 threads and read high (worst steps of 82–1034 ms; the pre-H6 run showed 120–906 ms). The budget is judged by `npm run bench:rust:check`, which runs alone.

### `BAL-1` follow-up: the aim hold (17 December 2026, branch `feature/bal1-charge-contact`; Checkpoint 3 approved the same day)

Proposal (a) is now measured. `report1914` prints how each side's charges ended (`report1914_charges`): contact, hit, broke, pinned, or dropped, with how far from the enemy they started, how close they came, and where dropped charges stopped.

- **Charges.** No charge reaches contact. In the *La Ferté* 3:1 flank, about 100 men charge per battle (8 seeds). Roughly 29 are hit, 28 break and 30 are pinned before contact, and 14 drop the charge. They start about 43 m from the nearest enemy and get no closer than about 35 m. A temporary probe followed them: they launch from the bottom of the 3 m sunken lane, climb the hedged bank at about 0.55 m/s, and come over the lip 34 m from the Germans. There they are suppressed from 0 to 99, pinned, and shot.
- **Charge mechanics are not the limit.** These four experiments, all reverted, each left contact at 0:
  - no attacker shock test;
  - a rate-limited shock test without the walk while fixing bayonets;
  - doctrine charges only without an order;
  - all of these together, with a stricter start rule.

  The charge fails because the defender is never suppressed. The owner chose to fix the suppression first and then re-measure.
- **Why the defender is not suppressed.** A probe of French fire (4 seeds per scenario, 600 s cap) showed the fire base hardly firing. The wall rule for impacts withholds little. The cause is aim churn: a defender ducks behind his cover between shots (ADR 0027), and an attacker whose man ducked started a new line-up on another. In *Bois-le-Comte* the French changed target 1,723 times because the old one had ducked, and fired 377 rounds.
- **Fix: holding the aim.** See ADR 0026, *Amendment: holding the aim*. With the hold off and on (same probe), French rounds a man a minute:
  - *Bois-le-Comte*: 1.36 → 2.74, with target changes after a duck falling from 1,723 to 302 and shots rising from 377 to 757;
  - *La Ferté*: 0.46 → 1.08;
  - *Château-Bois*: 0.08 → 0.06. There the French spend 58% of their time with an enemy in sight digging.
- **What the fix does not yet do.** German defenders are still barely suppressed: at most 1.5% of their time is Pinned in any of the three, before or after. With the churn gone, the remaining limit is calibration. A mean aim-to-shot of about 7 s and cover decay of 12 a second (ADR 0014) leave a defender only a few rounds a minute, far too few to pin him. Changing those numbers is an owner decision.

`report1914 --seeds 8`, hold off (equal to before) → hold on:

| Scenario, variant | Outcome | FR / DE casualties | Charges: n, contact, hit, broke, pinned |
| --- | --- | --- | --- |
| *Bois-le-Comte* as authored | DE 7, FR 1 → **FR 7**, DE 1 | 38.6 / 12.9 → 28.0 / 22.6 | none |
| *Bois-le-Comte* Loose Skirmish | DE 6, FR 2 → **FR 7**, DE 1 | 40.9 / 16.6 → 30.4 / 22.8 | none |
| *Bois-le-Comte* no fire base | DE 8 → DE 8 | 31.2 / 1.5 → 32.6 / 2.4 | none |
| *Bois-le-Comte* FR / DE specs, 1914 Close Order | DE 8 / DE 8 → DE 6 / DE 7 | | none |
| *Vaux* as authored | DE 5, FR 2, draw 1 → DE 3, FR 5 | 38.9 / 41.6 → 34.0 / 41.0 | DE 11.0, 0, 0.6, 0, 7.6 → DE 0.1, 0, … |
| *Vaux* both sides Volley | FR 6, DE 2 → DE 4, FR 4 | 23.9 / 36.9 → 34.4 / 43.4 | DE 57.1, 0, 3.4, 0, 30.5 → DE 8.8, 0, 0.2, 0, 5.5 |
| *La Ferté* as authored | DE 8 → DE 7, FR 1 | 48.4 / 4.9 → 47.1 / 12.1 | none |
| *La Ferté* no MG 08 | FR 8 → FR 7, DE 1 | 8.0 / 45.6 → 30.5 / 40.9 | none |
| *La Ferté* flank | DE 8 → DE 8 | 17.6 / 1.8 → 17.6 / 1.5 | FR 17.0, 0, 6.0, 2.2, 4.5 → FR 16.5, 0, 6.1, 2.2, 5.0 |
| *La Ferté* 3:1 as authored | FR 4, DE 4 → FR 5, DE 3 | 111.9 / 31.9 → 83.0 / 35.8 | none |
| *La Ferté* 3:1 flank | DE 8 → DE 8 | 51.6 / 7.8 → 52.6 / 9.1 | FR 100.2, 0, 28.8, 27.6, 30.1 → FR 108.8, 0, 29.2, 38.9, 27.0 |
| *Château-Bois* as authored | DE 8 → DE 8 | 40.1 / 4.8 → 41.2 / 6.4 | none |
| *Château-Bois* doctrine only | DE 6, FR 2 → DE 8 | 48.1 / 16.8 → 49.1 / 13.2 | none |
| *Château-Bois* 3:1 | DE 5, FR 3 → DE 8 | 65.6 / 13.8 → 78.0 / 10.0 | FR 4.2, 0, 0, 0.8, 0 → none |

Reading:

- Aimed fire at will now decides *Bois-le-Comte*: the French fire base beats the Halbzug. Doctrine still matters: with no fire base, or in 1914 Close Order, the Germans still win.
- German riflemen also hold their aim. In *Vaux* they now outshoot the French rather than charge (German charges per battle 11 → 0.1 as authored, 57 → 9 in Volley), and in *La Ferté* without the MG 08s the French win at a higher cost.
- The charge result is unchanged: 0 contact. The flank still comes over the lip 30–40 m from Germans who are not suppressed.
- Two standard doctrine fingerprints change, `position_cover` and `position_balanced`, the fights by a low wall. The man in cover takes more damage: 69.8 → 85.9 taken, and his win rate falls from 80% to 60%. The other 13 are unchanged, and every doctrine-suite behaviour test still passes.

Open, for the owner:

- (f) ~~accept the aim hold and refresh the two fingerprints~~ approved by the owner on 17 December 2026; `position_cover` and `position_balanced` refreshed;
- (g) ~~the remaining suppression gap is calibration (rate of aimed fire, suppression per near miss, decay in cover), not a bug: decide whether to revisit ADR 0014 or ADR 0026 numbers~~ deferred by the owner on 17 December 2026: the scenarios have few machine guns and no artillery or direct-fire guns, so weak rifle-only suppression is acceptable for now;
- (h) ~~the *Château-Bois* French dig rather than fire~~ a misreading: digging only fills ticks with no action, mostly while the man works his bolt, so it never costs a shot (see the next section);
- (i) a rifleman's aim is not cleared when his man is gone and he has no other target. Friends then count him as still aiming at that man for fire spreading. This was already so before the hold.

### `BAL-1` follow-up: why attackers have no shot, and a covering-fire prototype (17 December 2026)

**Why the French have no shot.** A temporary probe (4 seeds, 600 s cap, since removed) recorded, for every French soldier with an enemy in his own sight, why his fire proposal did or did not shoot:

| Share of time with an enemy in sight | *Bois-le-Comte* | *La Ferté* | *Château-Bois* | Valid reason? |
| --- | --- | --- | --- | --- |
| Lining up, aiming, holding, or firing | 52% | 36% | 6% | — |
| Working the bolt or reloading | 18% | 8% | 7% | Yes |
| Moving, under `fireWhileMoving: false` | 17% | 41% | 72% | Mostly; see below |
| Broken | 11% | 2% | 5% | Yes |
| Enemy seen but no line to hit him | 0% | 11% | 1% | Partly: a 1914 line fired at the enemy's cover |

- *Bois-le-Comte*: the fire base (groups 2 and 3) is lining up, aiming or firing 73% of that time, and working the bolt for nearly all the rest. The movers are the assault escouades walking up in Skirmish Line. That is sound.
- Most moving time is men following their leader's formation slot while the leader moves (*Bois-le-Comte* 81%, *La Ferté* 47%, *Château-Bois* 80%). In *La Ferté* 36% is men moving to cover within 8 m of their slot.
- *Château-Bois* is not sound. The fire-base escouades walk up for 150 s without seeing anyone, spot the Germans about 110 m off, then cover their last 17 m to the ordered fire position at about 0.2 m/s. The leader is in view but not under fire himself, so he moves crouched, slowed further by his lagging men. His men cannot fire while they follow him, and they are shot apart before they arrive. A 1914 line under effective fire went down and opened fire where it was. The leader's way of moving reacts only to his own suppression, not to his men falling around him.
- Digging advances on any tick with no action, mostly while the man works his bolt. It never costs a shot, but scrapes are dug while the man also fires.
- German riflemen see the French beyond the G98's 400 m `range` 11–12% of their time and do not fire. 1914 German doctrine opened fire well beyond that against visible targets: a calibration question.

**Covering-fire prototype (reverted).** `fireAtSuspected` already fires at an enemy's remembered position, but only at the shooter's primary contact, at most 6 s old. Two `report1914 --seeds 8` experiments:

1. Turning the existing rule on for the French (a bench variant, engine unchanged) changes nothing: *Bois-le-Comte* FR 7, DE 1; *La Ferté* DE 7, FR 1; *La Ferté* 3:1 flank 104 charges, 0 contact; *Château-Bois* DE 8.
2. Widening the rule into covering fire: any unexpired remembered enemy, own sighting or a friend's report, nearest first and spread by `maxShootersPerTarget`. With the French using it, their fire rate does not move: 2.74 → 2.75 rounds a man a minute in *Bois-le-Comte*, 0.31 → 0.33 in *La Ferté*, 0.12 → 0.11 in *Château-Bois*. German defenders are never pinned more than 1% of the time. The *La Ferté* 3:1 flank still makes 0 contact (92 charges: 29 hit, 28 broke, 27 pinned). The German defenders, who already use `fireAtSuspected` in *La Ferté* and *Château-Bois*, gain from it instead. As authored, *La Ferté* goes DE 7, FR 1 → DE 8; German casualties fall from 12.1 to 8.5; French fire drops from 1.08 to 0.31 rounds a man a minute.

Reading: covering fire helps a side that is halted and has nothing to shoot at. The French are mostly moving, or already firing at men they can see, so it gives them almost nothing. The attacker's limit is movement and calibration, not target choice. Why French covering fire did not rise in *La Ferté*, where 11% of their time had no line to hit, was not checked; friendly-fire withholding over the French advancing in front is a likely cause. The patch was reverted, leaving the tree at the accepted aim hold.

Open, for the owner:

- (j) ~~a fire base under effective fire short of its ordered position keeps walking to it without firing~~ the owner approved the rule: a leader stays with his men (see the next section);
- (k) ~~German riflemen hold fire beyond the 400 m `range`~~ kept, after a light spot check: a British wartime musketry manual (*Musketry (.303 and .22 cartridges)*) notes that "the Germans consider it unnecessary to teach men to fire at distances beyond 400 metres". Holding fire at long range is the doctrine, which saves ammunition, not a calibration error;
- (l) covering fire as prototyped is not worth adopting for the attackers; for defenders it makes `fireAtSuspected` much stronger.

### `BAL-1` follow-up: a leader stays with his men under fire (17 December 2026)

See ADR 0018, *Amendment: a leader stays with his men under fire*. A squad leader in formation holds the squad where it is for 10 s after one of his men falls or breaks, and while a third of his men are pinned. His men then stop and fire. Close Order squads press on. All 15 standard doctrine fingerprints are unchanged.

`report1914 --seeds 8`, aim hold (before) → with the halt:

| Scenario, variant | Outcome | FR / DE casualties |
| --- | --- | --- |
| *Bois-le-Comte* as authored | FR 7, DE 1 → FR 5, DE 3 | 28.0 / 22.6 → 26.5 / 20.0 |
| *Bois-le-Comte* no fire spreading | FR 8 → FR 8 | 21.2 / 23.8 → 16.5 / 23.8 |
| *Bois-le-Comte* no fire base | DE 8 → DE 8 | 32.6 / 2.4 → 34.4 / 7.4 |
| *Bois-le-Comte* Loose Skirmish, French Close Order | unchanged (FR 7, DE 1) | unchanged |
| *Vaux* as authored | FR 5, DE 3 → DE 5, FR 3 | 34.0 / 41.0 → 36.9 / 35.5 |
| *Vaux* both sides Volley | FR 4, DE 4 → FR 5, DE 2, draw 1 | 34.4 / 43.4 → 31.1 / 40.9 |
| *La Ferté* as authored | DE 7, FR 1 → DE 8 | 47.1 / 12.1 → 47.0 / 10.9 |
| *La Ferté* 3:1 as authored | FR 5, DE 3 → FR 6, DE 2 | 83.0 / 35.8 → 77.4 / 39.2 |
| *La Ferté* 3:1 flank | DE 8 → DE 8; 108.8 → 107.5 charges, 0 contact | 52.6 / 9.1 → 54.0 / 8.2 |
| *Château-Bois* as authored | DE 8 → DE 8 | 41.2 / 6.4 → 42.0 / 10.2 |
| *Château-Bois* Plan A only | DE 8 → DE 8 | 44.8 / 6.9 → 50.2 / 12.6 |
| *Château-Bois* 3:1 | DE 8 → **FR 5**, DE 3 | 78.0 / 10.0 → 56.0 / 16.6 |
| *Château-Bois* 3:1, fire and manoeuvre on arrival | DE 8 → FR 1, DE 7 | 79.4 / 7.9 → 80.0 / 12.4 |
| *Bois-le-Comte* FR specs, 1914 French Drill | FR 7, DE 1 → FR 5, DE 3 | 28.6 / 23.1 → 26.5 / 20.1 |
| *Bois-le-Comte* DE specs, 1906 German Drill | FR 7, DE 1 → FR 6, DE 2 | 30.5 / 21.6 → 24.2 / 22.1 |

Reading:

- *Château-Bois*, the case the rule was made for: the fire base goes down and fires short of the avenue and reaches its Line base about 20–30 s later (221.6 s, seed 1). German losses rise by half to nearly double in every variant. The French at 3:1 now win 5 of 8.
- Elsewhere the changes are within a few of 8 seeds. In *Bois-le-Comte* and *Vaux* as authored the French do somewhat worse: their assault escouades now halt when they take losses.
- Charges still never reach contact.
- `definitions::scenarios_sprint_f_tests::chateau_bois_starts_in_fog_and_squads_carry_out_their_standing_plans` required the 3e escouade to form its Line base within 200 s; it now does so at 221.6 s. The owner approved raising the bound to 300 s (ADR 0007, 17 December 2026).

### `BAL-1` follow-up: 20-seed before/after tables (18 December 2026)

`report1914 --seeds 20 --scenario all` on `main` (f3ef498, before the aim hold and the halt) and on this branch (fefecee, both rules). `npm run report:doctrine` differs only in the two fingerprints approved with the aim hold (`position_cover`, `position_balanced`). ⚑ marks a variant whose winner changed.

**Bois-le-Comte, 22 August 1914**

| Variant | main (f3ef498) | branch | French casualties | German casualties |
| --- | --- | --- | ---: | ---: |
| as authored (fire base at will + Skirmish Line assault) | FR 1 / DE 19 | FR 15 / DE 5 ⚑ | 38.9 → 24.6 | 10.9 → 21.7 |
| Loose Skirmish control (no 1914 formations or volley) | FR 4 / DE 16 | FR 19 / DE 1 ⚑ | 41.1 → 30.6 | 15.9 → 23.6 |
| French Close Order assault (Line + formation over cover) | FR 2 / DE 18 | FR 18 / DE 2 ⚑ | 43.2 → 29.9 | 15.9 → 23.6 |
| no fire spreading (both sides) | FR 16 / DE 4 | FR 19 / DE 1 | 29.8 → 17.4 | 22.9 → 23.6 |
| no fire base (all French advance firing) | FR 0 / DE 20 | FR 2 / DE 18 | 32.0 → 34.0 | 1.1 → 9.0 |

**Vaux-sur-Semois, 22 August 1914 (Encounter)**

| Variant | main (f3ef498) | branch | French casualties | German casualties |
| --- | --- | --- | ---: | ---: |
| as authored (Column -> SkirmishLine, Low initiative) | FR 10 / DE 9 / draw 1 | FR 8 / DE 10 / draw 2 ⚑ | 34.5 → 35.8 | 43.0 → 38.9 |
| Loose Skirmish control (High initiative, no inertia) | FR 3 / DE 3 / draw 14 | FR 1 / DE 5 / draw 14 | 9.1 → 9.6 | 13.9 → 13.2 |
| French Loose vs German 1914 Column/Volley | FR 0 / DE 20 | FR 0 / DE 20 | 22.6 → 26.1 | 10.2 → 10.2 |
| both sides Synchronized Volley | FR 13 / DE 7 | FR 11 / DE 8 / draw 1 | 28.1 → 32.0 | 39.3 → 38.8 |
| map mirrored north-south (flank balance check, BAL-3) | FR 8 / DE 11 / draw 1 | FR 9 / DE 11 | 34.7 → 36.2 | 40.9 → 40.8 |

**La Ferté Ridge, September 1914**

| Variant | main (f3ef498) | branch | French casualties | German casualties |
| --- | --- | --- | ---: | ---: |
| as authored (two MG 08 vs Skirmish Line + St-Étienne support) | FR 0 / DE 20 | FR 1 / DE 19 | 48.9 → 46.6 | 4.5 → 13.1 |
| no MG 08 (German riflemen and crews only) | FR 20 / DE 0 | FR 15 / DE 5 | 7.0 → 35.2 | 46.0 → 40.0 |
| no St-Étienne support | FR 0 / DE 20 | FR 0 / DE 20 | 44.8 → 42.3 | 2.2 → 5.8 |
| French Close Order assault (Line + Volley) | FR 2 / DE 18 | FR 3 / DE 17 | 55.7 → 55.4 | 13.2 → 23.2 |
| 1re escouade flanks through the sunken lane; the others hold the crest | FR 0 / DE 20 | FR 0 / DE 20 | 17.2 → 17.1 | 1.6 → 1.3 |
| French 3:1 (rifle escouades copied; as authored) | FR 7 / DE 13 | FR 17 / DE 3 ⚑ | 110.0 → 76.3 | 25.9 → 40.9 |
| French 3:1, all reinforcements join the sunken-lane flank; the St-Étienne covers the charge | FR 0 / DE 20 | FR 0 / DE 20 | 51.4 → 53.8 | 7.7 → 8.9 |

**Château-Bois Counterattack, September 1914**

| Variant | main (f3ef498) | branch | French casualties | German casualties |
| --- | --- | --- | ---: | ---: |
| as authored (standing plans with Plan B / Plan C) | FR 0 / DE 20 | FR 0 / DE 20 | 39.9 → 41.5 | 5.7 → 10.2 |
| Plan A only (no contingencies) | FR 0 / DE 20 | FR 1 / DE 19 | 43.4 → 50.0 | 5.7 → 12.7 |
| no standing plans (doctrine only) | FR 5 / DE 15 | FR 1 / DE 19 | 47.7 → 50.5 | 18.6 → 15.7 |
| no MG 08 in the park | FR 0 / DE 20 | FR 0 / DE 20 | 39.8 → 40.4 | 5.2 → 10.0 |
| French 3:1 (escouades copied with their standing plans) | FR 4 / DE 16 | FR 13 / DE 7 ⚑ | 70.2 → 57.9 | 13.5 → 16.8 |
| fire and manoeuvre (base of fire and assault escouades swap on a timed bound) | FR 0 / DE 20 | FR 0 / DE 20 | 39.3 → 40.0 | 5.2 → 7.8 |
| French 3:1, fire and manoeuvre (copies keep their escouade's role) | FR 0 / DE 20 | FR 2 / DE 18 | 73.8 → 72.3 | 8.4 → 10.7 |
| fire and manoeuvre on arrival (each bound waits for word the other element is in place) | FR 0 / DE 20 | FR 0 / DE 20 | 37.6 → 39.9 | 5.2 → 8.3 |
| French 3:1, fire and manoeuvre on arrival (copies keep their escouade's role) | FR 0 / DE 20 | FR 3 / DE 17 | 79.3 → 78.2 | 8.8 → 13.1 |

**Doctrine vs national specs (Bois-le-Comte attack, ADR 0032)**

| Variant | main (f3ef498) | branch | French casualties | German casualties |
| --- | --- | --- | ---: | ---: |
| FR specs, 1906 German Drill | FR 1 / DE 19 | FR 17 / DE 3 ⚑ | 39.9 → 25.7 | 11.2 → 22.4 |
| FR specs, 1914 French Drill | FR 1 / DE 19 | FR 16 / DE 4 ⚑ | 38.1 → 24.9 | 9.7 → 21.9 |
| FR specs, 1914 Close Order | FR 0 / DE 20 | FR 3 / DE 17 | 44.4 → 42.0 | 10.9 → 14.6 |
| DE specs, 1906 German Drill | FR 1 / DE 19 | FR 17 / DE 3 ⚑ | 37.5 → 23.7 | 9.2 → 23.4 |
| DE specs, 1914 French Drill | FR 0 / DE 20 | FR 19 / DE 1 ⚑ | 39.9 → 23.1 | 10.0 → 23.5 |
| DE specs, 1914 Close Order | FR 0 / DE 20 | FR 3 / DE 17 | 43.5 → 42.9 | 10.8 → 16.1 |

Reading:

- The 20-seed results agree with the 8-seed tables above; no winner moves against them.
- The aim hold decides *Bois-le-Comte*: the French fire base now wins 15 of 20 as authored (was 1), at lower French and higher German losses. Under the 1914 Close Order doctrine (the ADR 0032 national-spec variants) the Germans still win 17 of 20, with either side's specs.
- The halt carries both 3:1 variants: *Château-Bois* 4 → 13 French wins, *La Ferté* 7 → 17.
- *Château-Bois* with no standing plans goes 5 → 1 French wins, the one notable regression. German losses rise in every other *Château-Bois* variant.
- *La Ferté* without the MG 08s: French wins 20 → 15 at much higher French losses (7.0 → 35.2), because German riflemen now hold their aim.
- Charges (tracked only on this branch): 0 contact in every variant. The scripted fire-and-manoeuvre variants still lose 17–20 of 20.

Open, for the owner:

- (m) section fire and movement: not yet. In a 3:1 fight one or two escouades should pin the enemy while one bounds, by leapfrogging or by taking and holding points short of contact. Today this exists only as scripted standing plans in the *Château-Bois* bench variants, and `reinforce_three_to_one` copies each escouade with its own plan, so the extra escouades double existing roles rather than add a base of fire. An engine-level section leader who assigns fire and bound roles would need its own ADR and owner decisions on bound length, role choice and when to assault. The reverted covering-fire prototype (item (l)) may be useful to a halted base of fire then.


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

1. **Author or cite the numbered ADR (`0028+`)** and obtain human approval for any triggered Checkpoint (CP 3 doctrine/fingerprint update; CP 2 for H5's schema v9 bump; CP 5 if H4 hasty scrapes touch `SCOPE.md`).
2. **Run native Rust checks & type sync:** `npm run test:rust`, `npm run lint:rust`, `npm run fmt:check`, `npm run gen:types`, `npm run check:types-sync`.
3. **Record the fixed-baseline simulation diff:**
   - `npm run report:doctrine`
   - `node scripts/tool.mjs cargo run --release -p sim-bench -- report1914 --seeds 20`
   - `npm run bench:rust:check`
4. **Run browser integration & repo checks:** `npm run verify:fast` on every PR and `npm run verify` before merging.
