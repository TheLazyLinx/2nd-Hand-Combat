# ADR 0020: Objective Zones and Territorial Victory

- **Status:** Accepted (approved 2026-12-03)
- **Amended by:** [ADR 0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §4 (capture takes at least 45 s of uncontested control, whatever shorter `holdSeconds` a zone authors)
- **Target phase:** Sprint E Phase 23 (simulation/types) & end of Phase 24 (schema v6 portability and Map Maker authoring)
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [MAP_MAKER.md](../../MAP_MAKER.md), [ADR 0004](0004-battle-time-limit-and-end-battle.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md)

## Context

Today a battle ends only by `Elimination`, `SimultaneousElimination`, `Rout`, `Timeout`, or manual `Stopped` (`results.rs`). Neither attackers nor defenders have a territorial goal to seize or deny: an attacker who drives defenders off a village edge or crossroads cannot win by holding ground unless the enemy faction breaks globally, and a defender who holds a village until time expires gets a `Timeout` draw rather than a defensive victory.

Both Sprint E flagship scenarios — upgraded *Bois-le-Comte, 22 August 1914* (village-edge defence) and the new *1914 Encounter Battle* (race to seize a neutral crossroads/bridge) — need portable objective zones with clear capture, contest, fog-of-war, and victory rules.

Constraints carried forward:

- **Zero cost and zero behavior change when unused:** scenarios with `objective_zones.is_empty()` skip objective evaluation completely and preserve all existing outcomes and fingerprints.
- **Combat-effective occupancy only:** dead, `Broken`, `Surrendered`, and `Fled` soldiers never capture, hold, or contest an objective.
- **No fog-of-war leaks:** non-omniscient viewers must never learn that an unseen enemy has stepped into an unobserved objective zone.
- **Single schema v6 bump (E8):** `Scenario.objective_zones` uses `#[serde(default)]` during Phase 23 and becomes portable (with Map Maker authoring/gizmos and v1–v5 → v6 migration) in the single schema v6 bump at the end of Phase 24.

## Decision

### 1. Portable data model (`crates/sim-core/src/types/scenario.rs`)

Add `objective_zones: Vec<ObjectiveZoneDefinition>` (with `#[serde(default)]`) to `Scenario`:

```rust
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(tag = "kind", rename_all = "camelCase"))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ObjectiveZoneShape {
    Circle { center: Point, radius: f64 },
    Rect { x: f64, y: f64, width: f64, height: f64 },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveZoneDefinition {
    pub id: u32,
    pub name: String,
    pub shape: ObjectiveZoneShape,
    /// Uncontested occupancy duration (seconds) required to capture the zone.
    pub hold_seconds: f64,
    /// Optional faction ID owning the zone at tick 0 (`None` = neutral).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub initial_owner: Option<u32>,
}
```

- `Circle` naturally fits crossroads, bridges, and hilltops; `Rect` naturally fits village edges, orchards, and roadblocks.
- `ObjectiveZoneShape::contains(p: Point) -> bool` uses `p.distance(center) <= radius` for `Circle` and `p.x >= x && p.x <= x + width && p.y >= y && p.y <= y + height` for `Rect`.

### 2. Per-tick capture, contest, and decay (`crates/sim-core/src/objectives.rs`)

New focused module `objectives.rs` (`<= 250` lines), invoked in `Battle::step_with` immediately before `results::evaluate`. Skipped with zero work when `scenario.objective_zones.is_empty()`.

Each zone maintains runtime state `ObjectiveZoneRuntime`:

| Field | Type | Meaning |
| --- | --- | --- |
| `owner` | `Option<u32>` | Faction currently holding the zone (starts at `def.initial_owner`). |
| `capturing_faction` | `Option<u32>` | Faction currently accumulating capture progress toward taking the zone (`None` when `progress == 0`). |
| `progress` | `f64` (`0.0..=1.0`) | Capture progress by `capturing_faction` toward flipping `owner`. |
| `contested` | `bool` | `true` when at least two mutually hostile factions have combat-effective units inside the zone. |

**Per-tick rules (`dt = STEP = 0.05 s`, `rate = dt / def.hold_seconds`):**

1. **Occupancy:** Collect distinct factions that have at least one unit `u` with `u.is_combat_effective()` (`hp > 0`, present, not `Broken`, not `Surrendered`) and `def.shape.contains(u.nav.position)`.
2. **Contested (`hostile_pair(scenario, &present_factions)`):**
   - `contested = true`.
   - `progress` **pauses** (neither advances nor decays); `owner` and `capturing_faction` stay frozen.
3. **Uncontested single faction `F` inside:**
   - `contested = false`.
   - If `owner == Some(F)`: any rival capture progress decays back toward `0.0` at `1.0 × rate` (clearing `capturing_faction` at `0.0`).
   - If `owner != Some(F)`:
     - If `capturing_faction == Some(other)` with `other != F` and `progress > 0.0`: drain `other`'s partial progress at `1.0 × rate` first; once `progress == 0.0`, switch `capturing_faction = Some(F)`.
     - Otherwise set `capturing_faction = Some(F)` and advance `progress = (progress + rate).min(1.0)`.
     - When `progress >= 1.0`: ownership flips — `owner = Some(F)`, `progress = 0.0`, `capturing_faction = None`.
4. **Unoccupied (`present_factions.is_empty()`):**
   - `contested = false`.
   - Established `owner` is **retained** (holding a captured village does not require parking a sentry forever once cleared).
   - Any incomplete `progress > 0.0` decays at `OBJECTIVE_DECAY_FACTOR * rate` (`OBJECTIVE_DECAY_FACTOR = 0.5`, provisional), clearing `capturing_faction` when it reaches `0.0`.

No RNG is consumed by objective evaluation.

### 3. Territorial victory (`ResultReason::Objective` in `results.rs`)

Add `ResultReason::Objective` (serialized as `"objective"` in `snake_case`, matching `ResultReason`'s existing serde rule).

`results::evaluate` checks termination in this order:

1. `SimultaneousElimination` (no faction has a living unit).
2. `Elimination` (no hostile pair among factions with living units, and at least one survivor is effective).
3. `Rout` (no hostile pair among factions with combat-effective units).
4. **Immediate `Objective` victory** (when `!scenario.objective_zones.is_empty()`):
   - If a single faction `F` owns **all** objective zones (`zones.iter().all(|z| z.owner == Some(F))`), AND `F` did **not** already own all objective zones at tick 0 (`!zones.iter().all(|z| z.initial_owner == Some(F))`), then `F` wins immediately with `ResultReason::Objective`!
   - *Why the tick-0 guard matters:*
     - In an **attacker/defender** scenario like *Bois-le-Comte* (Germany starts owning the village zone), Germany does not auto-win at tick 1; if France pushes in and holds the village for `hold_seconds`, France flips ownership and wins immediately by `Objective`.
     - In a **neutral encounter** scenario (crossroads starts `initial_owner: None`), whichever faction captures and holds all neutral zones for `hold_seconds` wins immediately by `Objective`.
5. **Time limit (`scenario.time_limit` reached):**
   - If `!scenario.objective_zones.is_empty()`: count owned zones per faction. If one faction strictly owns more zones than every hostile faction (and at least 1 zone), that faction wins with `ResultReason::Objective` (so Germany defending *Bois-le-Comte* until time expires earns a clear defensive victory instead of a `Timeout` draw!).
   - Otherwise `ResultReason::Timeout` (draw, identical to today).

### 4. Validation and Map Maker rules (`validation.rs`)

- **Structural limit (`structural_problem`):** `ENGINE_MAX_OBJECTIVE_ZONES = 32`; non-finite coordinates/radius/dimensions/hold_seconds rejected before terrain queries.
- **Scenario validation (`validate_scenario` & `analyze_scenario`):**
  - `DuplicateObjectiveId` (Error): duplicate `id` across `objective_zones`.
  - `InvalidObjectiveZone` (Error): empty/overlong name (`> 64` chars), radius `< 2.0 m` (or `width`/`height < 2.0 m`), zone extends outside `[0, map.width] × [0, map.height]`, or `hold_seconds` outside `[5.0, 600.0]`.
  - `UnknownObjectiveFaction` (Error): `initial_owner` references a faction ID not in `scenario.factions`.
  - `BlockedObjectiveZone` (Warning/Error — Error for start): zero walkable open cells exist inside the zone (completely covered by solid obstacles), making capture impossible.
- Map Maker authoring (gizmos, circle/rect placement, owner/timer controls) lands with the schema v6 bump at the end of Phase 24.

### 5. Wire contract, snapshots, and fog-of-war privacy

- New snapshot struct:
  ```rust
  pub struct ObjectiveZoneSnapshot {
      pub id: u32,
      pub owner: Option<u32>,
      pub capturing_faction: Option<u32>,
      pub progress: f64,
      pub contested: bool,
  }
  ```
- Carried as `Snapshot.objectives: Vec<ObjectiveZoneSnapshot>` (`#[serde(default)]`) and as a small sibling array on compact-snapshot Worker replies (preserving `COMPACT_UNIT_BYTES = 72`).
- **Fog-of-war privacy (`fog.rs`):**
  - In `Viewer::AllSeeing`: exact live `ObjectiveZoneSnapshot`.
  - In non-omniscient viewers (`Faction`, `Group`, and Officer Mode `Commander` in ADR 0021):
    - Live `contested`, enemy `capturing_faction`, and enemy `progress` are exposed **only** if at least one living viewer unit is inside the zone OR can physically observe the zone's centre/any visible occupant (or, in Officer Mode `Commander` POV, has received a delivered squad report about the zone).
    - If no viewer unit observes the zone, `contested` reports `false`, enemy capture progress is hidden (`0.0` / `None`), and `owner` reflects only the last observed/initial owner — ensuring unseen enemy entry into a distant objective never leaks through the HUD or map overlay.

## Consequences

- Battles gain clear territorial win conditions alongside Elimination and Rout, supporting both asymmetric attack/defence (*Bois-le-Comte*) and symmetric races (*1914 Encounter*).
- Broken and surrendered units cannot game objective timers.
- Scenarios without objective zones incur zero overhead and keep existing victory behavior bit-identical.
- Fog-of-war privacy extends cleanly to objective overlays.

## Required tests (Sprint E Phase 23 checklist)

- Holding a neutral objective zone uncontested for `hold_seconds` flips ownership and ends the battle with `ResultReason::Objective` and the correct winner.
- Contesting a zone with two mutually hostile combat-effective units pauses progress; removing one side resumes progress; leaving unoccupied decays partial progress at `0.5×`.
- Dead, `Broken`, `Surrendered`, and `Fled` soldiers inside a zone neither capture, hold, nor contest it.
- Pre-owned (`initial_owner: Some(defender)`) zone does not end at tick 1; attacker capturing it wins immediately by `Objective`; defender retaining it until `time_limit` wins by `Objective` instead of `Timeout`.
- **Fog privacy & viewer invariance:** non-omniscient viewer hides live enemy capture/contest state in an unobserved zone, and changing viewer leaves battle outcomes bit-identical.
- Validation rejects duplicate IDs, out-of-bounds shapes, invalid `hold_seconds`, unknown `initial_owner`, and fully blocked zones.

## Amendment: "held" vs "captured" (Sprint G Phase 42, BAL-4, 7 December 2026)

Owner decision. The rule that decides the winner is unchanged; only the reported reason changes.

- At the time limit, a winner whose zones were all its own from the start (`initial_owner`) and never changed hands is reported `ResultReason::ObjectiveHeld` (serialized `"objective_held"`; the results screen says "Objectives held to the time limit").
- Any other objective win (an immediate capture, or a time-limit win on a zone that was neutral, enemy-owned, or lost and retaken) stays `ResultReason::Objective` ("Objectives captured").
- `ObjectiveSystem` records `changed_hands` on each zone when its owner is set. Tests: `objectives/result_tests.rs`.

## Amendment: stalemate (issue #133, 22 December 2026)

Owner decision. A battle in which nothing happens for 300 s ends itself, with or without a time limit; squads behave as before. In all 20 runs measured (five built-in battles, seeds 1–4) no lull longer than 45 s was followed by more fighting, while *Château-Bois* idled for about 25 minutes until its time limit.

- The result is `ResultReason::Stalemate` (serialized `"stalemate"`; the results screen says "Fighting died out"). The winner is found as at the time limit: whoever owns more zones than every hostile side, otherwise a draw.
- The 300 s start again whenever a soldier moves, a round or blast lands, a zone is contested or part-captured, a battery still has a fire mission it can shoot, an order is on its way, or an able squad's plan waits on a clock (`AfterSeconds`, a running pinned or out-of-contact count, word of another squad's step on its way).
- A plan waiting on an event (an arrival, a capture, another squad's step) does not hold the ending off: with no one moving or firing, the event cannot come about.
- In Officer Mode there is no stalemate while the player has an officer who can give orders. The player may be thinking, and decides when the battle is over. (Since 30 December 2026 this needs a man besides the officer who can fight, [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md).)
- Code and tests: `battle/stalemate.rs`, `battle/stalemate_tests.rs`.

## Amendment: a firefight that costs nobody (25 December 2026, owner decision, #208)

**Context.** Any shot or step starts the 300 s above again, so two sides that kept shooting without effect fought on: one *La Ferté* battle ran for 16 minutes without a casualty.

**Decision.** A battle also ends, as a stalemate, after 300 s of fighting (`FRUITLESS_SECONDS`) in which neither side loses a man: dead, down, surrendered or broken. Moving and shooting do not start this count again; only a loss does.

- Only fighting counts: a second counts while a round or a blast has landed in the last 30 s. A long approach march therefore costs nothing.
- The count stands still, without starting again, while a zone is being captured unopposed, a battery has a fire mission it can shoot, or an order or a plan's clock is due.
- In Officer Mode, while the player has an officer who can give orders, the count never ends the battle against him. His enemy breaks off instead and he wins (`ResultReason::BrokeOff`, serialized `"broke_off"`), unless a hostile side owns more zones than he does: then it stays, and the battle goes on until the player acts. Waiting in front of a position he was meant to take therefore wins him nothing.
- The winner is found as for any stalemate. The results screen now says "Stalemate" for both kinds.

**Consequences.** In 62 battles of the five built-in 1914 scenarios, men still fell after spells of up to 244 s without a loss; the one longer spell, 509 s, was a stand-off at *La Ferté* (seed 13). That battle now ends at 1,308 s instead of 1,549 s, and no other battle measured ends by this rule.

**Tests.** `battle/stalemate_tests.rs`: `a_firefight_that_costs_nobody_ends_while_the_shooting_goes_on` (fails without the rule), the two tests of the count, and two for Officer Mode.

## Open Questions

- Whether multi-objective scenarios later need weighted `victory_points` or ticket-bleed mechanics (like *Company of Heroes* victory points). Not needed for Sprint E's 1–3 zone scenarios; adding an optional `#[serde(default)]` weight later is straightforward.
- Whether autonomous `Patrol` units should explicitly prioritize unowned objective zones when `map.patrol` is empty. Keep `map.patrol` as the primary autonomous route axis in Sprint E (scenario authors align patrol waypoints with objective zones) to avoid unexpected drift on existing maps.

## Amendment: who can win on objectives, and captures in a long firefight (25 December 2026, #220)

- **Only a side that can still fight counts.** With three or more sides, a destroyed side kept its zones and could win at the time limit or in a stalemate, or count as ahead of an Officer Mode player. Its zones still show as its own, but only sides with a man fit to fight are compared (`timeout_winner`, `enemy_ahead`).
- **A capture starts the count of fruitless fighting again.** The count used to stay full while the enemy was ahead in Officer Mode, so he broke off on the very tick the player drew level. This adds one case to "only a loss does" above: the 300 s now start again when a zone changes hands, in every battle.
