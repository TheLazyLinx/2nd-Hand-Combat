# 1914 Combined Arms & Destructible Battlefield — Scope Expansion Proposal

Status: **Proposed scope expansion — requires Human Checkpoint 5 approval** (12 December 2026).

This document separates the multi-sprint systems that widen the current project baseline — **enterable destructible buildings, 1914 off-map and direct-fire field artillery, calibre-scaled terrain deformation, vegetation shredding, and equipment destruction** (**C1–C3**) — from the standalone infantry and heavy-MG realism work in [HISTORICAL_1914_REALISM.md](HISTORICAL_1914_REALISM.md) (**H1–H6**).

---

## Scope Gate (Human Checkpoint 5 Required Before Any Implementation)

Executing **C1–C3** changes two documented boundaries and therefore **must not start** until the project owner explicitly approves:

1. **[SCOPE.md](../../SCOPE.md) (`SCOPE.md:62`):** Lists both `"artillery"` and `"terrain deformation"` outside the initial MVP baseline. Moving 1914 field guns and calibre-scaled runtime terrain deformation into active production scope requires an approved update to `SCOPE.md`.
2. **[ROADMAP.md](../sprints/ROADMAP.md) (`ROADMAP.md:29, 59`):** Currently defers indirect fire / artillery to the 1915–1918 escalation horizon. This proposal recommends introducing **1914 direct and off-map light field artillery** (*Canon de 75 Mle 1897* and *7.7 cm FK 96 n.A.*) in the 1914 era while keeping 1915+ heavy siege howitzers, creeping barrages, and gas shells in later eras.
3. **Why consider moving field artillery up to 1914:** Field guns were already a primary tactical arm in August 1914, firing over open sights from ridges and masked shrapnel/HE in support of assaults on machine-gun positions and villages. How large a share of 1914 casualties they caused is **contested**, and the sources found disagree:
   - **Whole war:** the French army estimated artillery caused about 67% of its casualties; another account gives 60% shell, 34% bullet, 6% other for French wounded (Stevenson, *The field artillery revolution*, LSE).
   - **Mobile warfare:** *1914-1918-Online* (Storz, "Artillery") states that in mobile warfare most soldiers were killed or wounded by infantry fire, while artillery caused about 75% of known casualties in trench warfare.
   - **1914 specifically:** A. F. Brooke, "Evolution in the Great War" (*Royal Artillery Journal*, 1924–26), citing French statistics, gives 75% shell and grenade, 23% bullet, 2% other. This was found only as a secondary forum transcription and is **unverified** against the article.

   The earlier figure of "~45–55% each" had no traceable source and is removed. Either reading supports some 1914 artillery, but the case should rest on its tactical role, not a casualty percentage, until Brooke's article or the French medical returns are checked directly.

---

## Governance, ADRs & Schema-Version Discipline

- **Strict schema-bump precedent (Checkpoint 2):** Following the v7 → v8 precedent (where `schemaVersion` was bumped even though new fields carried defaults, because scenario types do not use `deny_unknown_fields` and older builds silently drop unknown fields), every new scenario field introduced in **C1–C3** ships behind an explicit `schemaVersion` bump:
  - **Schema v9 is taken** by [HISTORICAL_1914_REALISM.md](HISTORICAL_1914_REALISM.md) H5 (new doctrine fields, owner-approved 12 December 2026).
  - **Schema v10 (C1):** `ObstacleMaterial` (`Stone`, `Brick`, `Timber`, `Earth`), `RoofZone` overhead cover zones, and building durability metadata. Omitted materials default to `Stone` and omitted roof zones to none in Rust. Before beta, saved v9 documents become unsupported rather than converted (owner decision of 12 December 2026, recorded in [HISTORICAL_1914_REALISM.md](HISTORICAL_1914_REALISM.md)); after beta, the bump adds an in-memory v9 migration.
  - **Schema v11 (C2–C3, or batched into v10 if C1–C3 ship in one sprint):** Off-map battery definitions, shell allotments, pre-battle fire schedules, and direct-fire field gun mounts.
- **ADR supersession:** Author numbered ADRs (`ADR 0033` for C1; `ADR 0034` for C2–C3) rather than modifying accepted ADRs.
- **Continuous fixed balance baseline (Checkpoint 3):** Record before/after `npm run report:doctrine`, fixed-baseline `sim-bench report1914 --seeds 20`, and `npm run bench:rust:check` on every phase before requesting fingerprint updates.
- **Zero new dependencies (Checkpoint 1)** and **no external art/audio assets without approval (Checkpoint 6)**.

---

## Historical Sources & Calibration Policy

Physical gun weights, calibres, traverse limits, and shell types come from the references below; battlefield pacing values, blast radii, and structural HP thresholds are marked **`(provisional)`**.

**Verification status (checked 12 December 2026 by web search, not by reading the primary texts):** *Confirmed* means an independent source agrees; *Exists* means the work exists but the figure was not checked; *Unverified* means no supporting source was found. Record page references in ADR 0033/0034 before using any figure.

| Reference | Scope Used Here | Status |
| --- | --- | --- |
| **French *Règlement de manœuvre de l'artillerie de campagne*** (1910/1913); Touzin & Vauvillier, *Les Canons de la Victoire 1914–1918*, vol. 1 (Histoire & Collections, 2006) | *Canon de 75 Mle 1897*: `~1140 kg` in action, hydropneumatic recoil, `6°` total on-carriage traverse (`±3°`), steel shield, time-fuze shrapnel & percussion HE, direct & masked fire | **Confirmed:** weight in action `~1140 kg`, traverse `6°`. **Corrected rate of fire:** `15–30 rpm` in a short burst, about `3–4 rpm` sustained (barrel heating); the earlier `~12–15 rpm` *rafale* understated the burst. **Unverified:** shrapnel ball count (earlier "~290"). Hogg & Thurston, *British Artillery Weapons & Ammunition 1914–1918*, covers British guns only and is removed as a source for the 75. |
| **German *Exerzier-Reglement für die Feldartillerie*** (1907); Jäger, *German Artillery of World War One* (Crowood, 2001) | *7.7 cm FK 96 n.A.*: weight in action, traverse, rate of fire, steel shield, ammunition types | **Jäger confirmed to exist.** **Corrected:** weight in action `925–1020 kg` by source (the earlier `~945 kg` matched neither; use a range-table source); traverse `7°15'` total (`~±3.6°`); rate `~10 rpm`. **Unverified:** standard 1914 field use of the *Einheitsgeschoss* (universal shell). A 1916 British intelligence list describes it as chiefly anti-aircraft, so C2/C3 use *Schrapnell* and HE shell only until a source confirms it. |
| **Strachan, *The First World War, Vol. I: To Arms* (2001)** & **House, *Combined Arms Warfare in the Twentieth Century* (2001)** | August–September 1914 combined-arms role of light field guns vs. 1915+ heavy howitzers | **Exists** (not checked for specific figures). The casualty-share question is covered in Scope Gate item 3 above with its own sources. |
| **US War Department / British *Field Service Pocket Book* (1914) & *Schießvorschrift*** | Light 75–77 mm HE shallow surface craters vs. heavy 150 mm+ howitzer shell holes; penetration of rifle rounds through thin timber vs. brick/stone masonry | **Unverified.** |

---

## Phase Sequence Overview

| Phase | Focus | New ADR / Schema | Checkpoints | Key Deliverable |
| --- | --- | --- | --- | --- |
| **C1** | `ObstacleMaterial`, grid-native enterable buildings & `TerrainDelta` | ADR 0033 / **v10** | CP 2, CP 3, CP 5 | Soft-cover attenuation, hollow 1 m rooms, doors, 1.15 m window sills, `RoofZone`, durability, sparse deltas |
| **C2** | Off-map 75/77 batteries, terrain deformation & equipment destruction | ADR 0034 / **v11** (or v10) | CP 2, CP 3, CP 5 | Shrapnel & HE missions, wall/roof collapse, tree shredding, shallow 75/77 mm cratering, destructible MGs/gear |
| **C3** | Direct-fire on-map field guns & combined-arms showcase | Extends ADR 0034 / same | CP 3 | Crew-served *Canon de 75* & *7.7 cm FK 96 n.A.* on `mounts/`, gun shields, caissons, ridge battery scenario |

---

## Phase C1 — `ObstacleMaterial`, Grid-Native Enterable Buildings & `TerrainDelta` Stream

### Scope

- **Obstacle material model & soft-cover ballistic attenuation (`types/map.rs`, `ballistics/`):**
  - Add `ObstacleMaterial` (`Stone`, `Brick`, `Timber`, `Earth`) on `Obstacle` under the explicit **schema v10** bump (omitted materials default to `Stone`; v9 saves follow the pre-beta unsupported rule above).
  - Full-power rifle/MG rounds stop in `Stone` and `Earth`, lose energy with thickness-scaled pass-through probability through thin `Timber` (fences, barns) or light `Brick` (provisional attenuation table), while pistol rounds stop in all solid cover.
- **Physical grid-native hollow buildings (`map/`, `ballistics/`, `pathfinding/`):**
  - Replace solid impassable `2.4 m` house blocks with hollow 1 m-cell perimeters composed of:
    - **Solid walls** (`2.4 m`, `Stone` / `Brick` / `Timber`).
    - **Doorway gaps** (`0 m`, traversable).
    - **Window / firing-aperture cells** (`~1.15 m` parapet sill allowing kneeling/standing defenders to fire outward while exposing only upper torso/head, paired with overhead lintel).
    - **Overhead roof zones (`RoofZone`):** rectangle with material durability covering interior floor cells; blocks descending plunging bullets and overhead shrapnel airburst cones while permitting interior movement and window fire.
- **Wall & roof durability + sparse `TerrainDelta` snapshot stream:**
  - Each wall cell and `RoofZone` holds structural durability (`Timber` < `Brick` < `Stone`, provisional). Small arms do not breach masonry; HE blasts (C2–C3) breach walls into low traversable rubble (`~0.6–0.8 m` low cover) and collapse roofs (stripping overhead shrapnel cover and applying blast/debris suppression and injury to occupants).
  - Emit a compact, deterministic **`TerrainDelta`** event stream in simulation snapshots so PixiJS redraws modified walls, collapsed roofs, and (in C2) cratered/shredded terrain cells incrementally without re-sending the 384 × 256 grid per tick.
- **Interior-aware AI, Map Maker & built-in maps:**
  - Update cover scoring to value window sills facing threats, prevent squad doorway bottlenecks, and route flanking units through doors and breaches.
  - Add Map Maker material picker, window-sill height preset, `RoofZone` brush, and a 1914 farmhouse/building stamp (slotting into UI Phase U7).
  - Convert solid house/barn/château blocks in *Bois-le-Comte*, *August 1914 Encounter*, and *Château-Bois Counterattack* into enterable 1914 buildings.

### Governance & Verification

- **ADR 0033** + **Checkpoint 2 (`schemaVersion` v9 → v10)** + `tests/browser/schema-v10.spec.ts`.
- Native Rust tests: soft-cover `Timber` vs. `Stone` ballistics, doorway pathing, window-sill fitted fire postures (ADR 0027), `RoofZone` overhead shrapnel/plunging blocking, wall-to-rubble breach updating LOS/pathing, and compact `TerrainDelta` emission.
- Real-browser test: Map Maker building stamp save/reload round-trip and live village firefight in *Château-Bois*.

---

## Phase C2 — Off-Map 1914 Field Artillery, Destructible Terrain & Equipment Destruction

### Scope

- **Off-map 1914 light field battery catalog (`crates/sim-core/src/artillery/`):**
  - **French *Canon de 75 Mle 1897* battery (4 guns):** rapid *rafale* burst (`15–30 rpm/gun` for a few rounds, `~3–4 rpm` sustained), 75 mm **shrapnel time-fuze airburst** (directional forward ellipse of lead balls defeated by intact C1 roofs and mitigated by prone posture & H4 hasty scrapes) and **75 mm HE percussion** (blast suppression, wall/roof breaching, tree shredding, equipment destruction).
  - **German *7.7 cm FK 96 n.A.* battery (4–6 guns):** `~10 rpm/gun`, 7.7 cm **shrapnel & HE shell** (*Einheitsgeschoss* unverified for 1914 field use), strong forward-observer and field-telephone responsiveness.
- **Calibre-scaled terrain deformation & vegetation shredding (`terrain/`, `map/`):**
  - Parameterize crater depth, crater radius, and surface degradation by shell explosive yield so the same engine mechanism scales cleanly from 1914 light field guns to future 1915+ heavy howitzers:
    - **75 mm / 77 mm HE (`provisional` calibration):** creates **shallow shell scars (`~0.20–0.35 m` depression, `~1–1.5 m` radius) — explicitly too shallow to double as a foxhole** — while future 105–210 mm howitzers produce deeper craters automatically from the same parameters.
    - **Surface & tree shredding:** HE percussion impacts degrade surfaces along the blast footprint: `Woodland` → shredded `Brush` (splinter hazard, reduced concealment & vegetation stop chance) → churned `Mud` under repeated fire; `Brush` → `Mud`; `Open` → churned `Mud`; `Road` → damaged road (reduced movement bonus).
    - Live updates propagate into elevations, surface multipliers, ballistics LOS, and pathfinding incrementally via C1's `TerrainDelta` stream.
- **Building & equipment destruction (`mounts/`, `inventory/`):**
  - **Buildings:** HE percussion knocks down `Timber`/`Brick`/`Stone` walls into rubble and collapses `RoofZone` cover per C1 durability thresholds.
  - **Emplaced weapons & supplies:** Add `MountCondition` (`Intact`, `Damaged`, `Destroyed`) to heavy MGs (`MG 08`, `St-Étienne Mle 1907`) and direct-fire field guns (C3). Close/direct HE impacts can **permanently smash a gun, tripod/sled, or shield** (un-crewing it and preventing re-crewing) and destroy exposed ammo caches or dropped ground equipment within the blast radius.
- **Fire-mission realism & two-mode control:**
  - **Ranging & delay:** Unregistered targets start with 1–2 single-gun ranging shots corrected by an observer with LOS (benefiting from H1 binoculars); requests travel via the `orders/transport.rs` seam (**field telephone** ~15–25 s when stationary & linked, or **runner** if advancing/cut; provisional), plus shell flight time (~8–15 s) and incoming-round warning (~1.5 s triggering ADR 0027 ducking). Finite per-battle shell allotments bound artillery impact.
  - **Skirmish Mode:** Pre-battle artillery schedule (preparatory barrage, timed lift before assault, or doctrine-triggered defensive fire on a registered approach/objective).
  - **Officer Mode:** Commander or Forward Observer calls Shrapnel/HE missions on spotted points via the right dock (integrating with UI Phase U5), subject to LOS, delay, and shell budget.

### Governance & Verification

- **ADR 0034** + **Checkpoint 5 (`SCOPE.md` & `ROADMAP.md`)** + **Checkpoint 2 (`schemaVersion` v11, or batched into v10)**.
- Native Rust tests:
  - Shrapnel cone casualties drop sharply for prone/scraped troops and zero out under intact C1 roofs.
  - 75/77 mm HE breaches `Timber`/`Brick`/`Stone` walls into rubble, collapses roofs, shreds `Woodland` → `Brush` → `Mud`, and caps ground depression at `< 0.35 m` (verified not to provide foxhole cover), while a parameterized heavy-calibre test fixture confirms deeper crater scaling.
  - Direct/close HE transitions an emplaced MG mount to `MountCondition::Destroyed` (blocking re-crewing) and destroys exposed ground gear.
  - Observer LOS, ranging convergence, shell limits, command delay, and incoming-round ducking all verify deterministically.

---

## Phase C3 — Direct-Fire On-Map Field Guns

### Scope

- **Extend `crates/sim-core/src/mounts/` for crew-served 1914 field guns:**
  - **`canon-de-75` (French 75 mm Mle 1897):** `~1140 kg`, 5-man crew (Mle 1892 revolvers / Berthier carbines), **frontal steel gun shield** (blocks rifle/MG fire and frontal shrapnel inside a narrow frontal cone; vulnerable to flank/rear fire and counter-battery HE), narrow `±3°` on-carriage traverse (requiring `~12–15 s` crewed trail shift for wider turns; provisional), `~4–5 s` cyclic reload, direct-fire shrapnel & HE, adjacent caisson reserve.
  - **`fk-96-na` (German 7.7 cm FK 96 n.A.):** `925–1020 kg` by source, 5-man crew (P08; crew long-arm issue unverified), frontal gun shield, `~±3.6°` traverse (`7°15'` total), `~6–7 s` reload (provisional), direct-fire shrapnel & HE, slightly faster crewed manhandling.
- **Shared destruction, reveal & inspection pipeline:**
  - Large muzzle blast and acoustic output (`noise.rs`) immediately reveal firing guns, exposing open-ridge batteries to flank small-arms fire and counter-battery HE.
  - Direct-fire HE uses the exact C2 wall-breaching, tree-shredding, terrain-deformation, and equipment-destruction pipeline — supporting direct-fire wall knocking against garrisoned buildings and counter-battery gun/caisson destruction (with secondary blast risk on direct HE hits to an ammo caisson).
  - Extends `EmplacedWeaponSnapshot` with `MountKind::HeavyMg | FieldGun`, shield facing, and `MountCondition` so `LiveGunStatus` (UI Phase U2) inspects intact, damaged, and destroyed pieces uniformly.
- **Combined-arms 1914 showcase scenario:** Add a Marne-period ridge battery scenario fielding direct-fire 75 mm guns with infantry against advancing German *Züge*, MG 08s, and off-map 77 mm counter-battery support.

### Governance & Verification

- Extends **ADR 0034**.
- Native Rust tests: frontal shield blocks frontal rifle/MG fire while flank hits wound crew; wide target switch forces trail shift; direct-fire HE breaches walls, shreds trees, wrecks enemy mounts, and detonates exposed caissons; immediate firing reveal and acoustic radius.
- Real-browser test: clicking an emplaced or wrecked 75/77 mm piece opens `LiveGunStatus` with shell count, shield facing, `MountCondition`, crew roster, and fog-of-war redaction.

---

## Synergy with `docs/plans/UI_IMPROVEMENTS.md`

| Proposal Phase | UI Phase | Integration Point |
| --- | --- | --- |
| **C1** (enterable buildings, materials, `TerrainDelta`) | **U4, U7** | Roof visibility toggle in `LayersPopover`; Map Maker material/building stamp tools |
| **C2–C3** (artillery, destruction & direct-fire guns) | **U2, U4, U5, U7** | Officer Mode right dock Fire Mission controls; `LiveGunStatus` for intact/wrecked MGs & field guns; PixiJS incremental `TerrainDelta` rendering |

---

## Per-PR Verification Checklist

1. Confirm **Human Checkpoint 5** scope approval is recorded before opening the C1 PR.
2. Author the numbered ADR (`0033` / `0034`) and obtain Checkpoint 2 (`schemaVersion`) and Checkpoint 3 (`fingerprints.json`) approvals where triggered.
3. Run `npm run test:rust`, `npm run lint:rust`, `npm run fmt:check`, `npm run gen:types`, `npm run check:types-sync`, `npm run report:doctrine`, `sim-bench report1914 --seeds 20`, `npm run bench:rust:check`, and `npm run verify:fast` (`npm run verify` before merge).
