# Sprint F — 1914 Firepower, Flesh & Contingencies

Status: **draft / upcoming** (recorded 2 December 2026; refine phases and author ADRs after Sprint E completes).
Home in the repository: `docs/sprints/SPRINT_F.md`.
Forward context: [docs/sprints/ROADMAP.md](ROADMAP.md) · Previous sprint: [docs/sprints/SPRINT_E.md](SPRINT_E.md).

## Goal

Deepen the August–Autumn 1914 battlefield with three tightly interlocking systems that transform how infantry attacks, defends, and endures attrition:

1. **Crew-served Heavy Machine Guns on real mounts** (German **MG 08** on its *Schlitten* sled and French **St-Étienne Mle 1907** on tripod), manned by individual cross-trainable soldiers with real jams/malfunctions and mid-combat re-facing or capture.
2. **A Two-Layer Wound & Combat Fitness model** capturing both combat injuries you can fight through (and WIA vs. KIA) and non-battle attrition hooks (dysentery, malnutrition, dehydration, chronic combat stress) without organ-level micromanagement.
3. **Officer Mode v2** — experience-scaled command capacity, **stacked order queues**, **Plan B / Plan C conditionals**, and early **disobedience** rules in the compliance gate.

Together with wider France vs. Germany 1914 scenarios, Sprint F completes the core 1914 foundation before expanding to the British BEF, 1915+ escalation, Soldier Mode, or Campaigns.

---

## Planned Pillars (ADRs to be authored in Sprint F's opening phase)

### 1. Crew-Served Heavy Machine Guns, Real Mounts & Proficiencies
- **Real-life mounts & emplaced weapons:** Model crew-served weapons as physical equipment with real mount properties rather than abstract multi-HP "MG team" blobs:
  - **German MG 08 (*Schlitten 08* sled mount):** heavy low-profile sled, stable sustained fire, water-cooled reliability, multi-man carry/drag, defined traverse arc and pivot/re-facing delay.
  - **French St-Étienne Mle 1907 (tripod mount):** historically the main August 1914 French front-line heavy MG — noticeably more finicky and jam-prone, giving malfunctions and crew training immediate battlefield drama against the MG 08.
- **Individual crewmen & mid-combat re-orientation:**
  - Gunner, loader, and ammo bearers are ordinary individual soldiers. If the gunner drops, another nearby soldier can step onto the gun.
  - Guns can be packed, dragged/carried, unpacked, **re-faced / turned around mid-combat** (with realistic setup/pivot time), or even **re-crewed and turned by enemies** if overrun.
  - Heavy MGs reuse Sprint E's `AimTarget::BeatenZone` system for grazing fire and lane suppression.
- **Per-soldier weapon proficiency tags & malfunctions:**
  - Proficiency is a per-soldier training trait (not a locked unit class): a trained rifleman in a later modern era can run an MG competently, whereas an untrained 1914 rifleman who has never operated one can still drag or fire it at a **steep handling/rate-of-fire penalty** and **cannot clear jams/malfunctions**.
  - Weapon reliability / malfunction states (jams, overheating/cooling pressure) create authentic differences between weapons and eras.

### 2. Two-Layer Wound & Combat Fitness Model
Replaces flat `55 / 100 HP` attrition with a unified physical-readiness system designed for both tactical fights and future multi-day / campaign attrition:

- **Layer 1 — Condition / Fitness (`0–100`):**
  - Unified physical and mental readiness degraded by wounds, exertion, malnutrition, dehydration, non-battle illness (e.g. dysentery), and chronic combat stress.
  - Governs stamina ceiling, movement speed, aim steadiness, and collapse risk — no organ-level bookkeeping.
- **Layer 2 — Discrete Injury States & Hit Zones:**
  - `Healthy` → `Lightly Wounded` (can keep fighting through injuries with speed/aim/exertion penalties) → `Incapacitated / WIA` (down and combat-ineffective, bleeding slowly unless stabilized with a field dressing; survives battle rather than counting as KIA) → `Killed / KIA`.
  - Lightweight `Head / Torso / Limb` hit-zone roll under the hood so prone posture now — and **1915–16 steel helmets** in later sprints — work physically.
  - Results and snapshots distinguish KIA, WIA (incapacitated), walking wounded, surrendered, and fled — directly preparing future *Close Combat III* / *Order of Battle* / *Running with Rifles* campaign carryover.

### 3. Officer Mode v2 — Planned Orders, Contingencies & Disobedience
- **Officer experience & command capacity:** Officer skill/experience controls span of direct command, maximum stacked orders per squad, and access to conditional branches (establishing progression hooks for Campaigns).
- **Order queues & Plan B / Plan C conditionals:**
  - Queue multi-step orders (*e.g., advance in Column to waypoint A → deploy to Skirmish Line → assault objective*).
  - Attach explicit contingencies (*Plan B / Plan C*) triggered by perceived squad state (e.g., *if pinned for N seconds*, *if casualties exceed X%*, *if objective captured*, *if officer contact lost*) — usable both in Officer Mode and as standing plans in Vanilla Doctrine Mode!
- **Early disobedience in the compliance gate:**
  - Expand the compliance/morale gate beyond passive Pinned/Broken inability to include active **disobedience** — such as refusing danger-close fire near known allies, balking at suicidal charges when Shaken/unled, or unauthorized fire/withdrawal under stress.

### 4. Wider France vs. Germany 1914 Scenarios
- Add new built-in France vs. Germany 1914 scenarios showcasing heavy MG interlocking beaten zones, flank capture/turning of emplaced guns, wound stabilization, and Plan B/C contingencies.

---

## Out of scope for Sprint F

British BEF (SMLE + Vickers) and Eastern/Balkan 1914 armies (Serbia, Austria-Hungary, Russia), Soldier Mode, Campaign economy/persistence, 1915+ weapons/fortifications (recalibrated grenades, trenches, wire, steel helmets, LMGs), sprite art sprint, audio, [ADR 0012](../decisions/0012-world-scale-and-terrain-resolution.md), and [ADR 0013](../decisions/0013-time-compression-for-multi-day-sequences.md).

---

## Expected Human Checkpoints (confirmed before Sprint F starts)

- **Proposed ADRs** covering Crew-Served Mounts/Proficiencies, Two-Layer Wounds/Fitness, and Officer Mode v2 (Order Queues / Plan B–C / Disobedience).
- **Single `schemaVersion` bump (v6 → v7)** if portable scenarios add crewed-gun emplacements, starting fitness/condition profiles, or persisted Plan B/C order trees (with automatic in-memory migration of v1–v6).
- **Outcome-fingerprint & doctrine-report review (Checkpoint 3)** when replacing flat HP damage with the two-layer wound model.
- Any edits to scope docs (`SCOPE.md`, `MVP.md`, `SCALE.md`, `DREAM_GOALS.md`) or new dependencies/assets.
