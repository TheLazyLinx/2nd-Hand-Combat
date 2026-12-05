# ADR 0024: Officer Mode v2 — Experience-Scaled Capacity, Order Queues, Plan B/C Conditionals, and Active Disobedience

- **Status:** Accepted (approved 2026-12-04; Q1 = Yes both modes, Q2 = Yes seeded 25%/s roll)
- **Target phase:** Sprint F Phase 30 (simulation & Officer Mode v2 UI) & Phase 31 (schema v7 standing plans & Map Maker authoring) ([docs/sprints/SPRINT_F.md](../sprints/SPRINT_F.md))
- **Related:** [SCOPE.md](../../SCOPE.md), [ARCHITECTURE.md](../../ARCHITECTURE.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), [ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md), [ADR 0020](0020-objective-zones-and-territorial-victory.md), [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md), [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md), [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md)

## Context

Officer Mode v1 (Sprint E Phase 24, ADR 0021) established physical commander positioning, gunfire-attenuated voice/whistle/messenger delivery, Commander POV fog of war, `morale::gate` compliance, tick-stamped `order_log` replay, and automatic 2IC handover — with one active order per squad and passive compliance (Pinned/Broken inability plus Shaken hesitation).

Sprint F expands this foundation into **Officer Mode v2** while honoring three invariants:
1. **Zero unseen-enemy leaks:** Every contingency trigger and disobedience check reads strictly local/perceived squad state.
2. **Deterministic replay (E12):** Queued plans and contingency branches serialize into `CommandOrder` / `order_log`, so `(scenario, seed, order_log)` reproduces bit-for-bit.
3. **Vanilla Doctrine Mode stays pure:** Pre-battle standing plans (`GroupDefinition.standing_plan`) reuse the exact same queue & Plan B/C engine in Skirmish without introducing live micromanagement.
4. **Module hygiene (F7):** Split `crates/sim-core/src/orders/mod.rs` (currently 931 lines) into focused submodules (`<= 400` lines each: `mod.rs`, `queue.rs`, `contingency.rs`, `compliance.rs`, `transport.rs`, `hierarchy.rs`, `intel.rs`, `directive.rs`).

## Decision

### 1. Officer Experience & Command Capacity (`OfficerExperience`)

Add `OfficerExperience` (default `Regular`, optional per-unit override on `UnitPlacement.officer_experience` in schema v7 and selectable in Officer Mode briefing):

| Tier | Direct span (subordinate groups) | Max queue steps / squad | Max Plan B/C branches | Dispatch friction modifier |
| --- | ---: | ---: | ---: | ---: |
| `Green` | `2` | `1` (single order) | `0` | `1.20×` delivery delay |
| `Regular` *(default)* | `4` | `2` | `1` (`Plan B`) | `1.00×` |
| `Veteran` | `6` | `3` | `2` (`Plan B` + `Plan C`) | `0.90×` |
| `Master` | `8` | `4` | `2` (`Plan B` + `Plan C`) | `0.85×` |

- **Span-of-command overload (soft friction, not a hard lockout):** Issuing concurrent active plans to more direct subordinate groups than `direct_span` succeeds, adding `+1.0 s` extra command-overload delay per excess group.
- **2IC handover inheritance:** When the physical commander falls and command transfers to the 2IC (ADR 0021 §9), the new commander uses their own `officer_experience` (defaulting one tier lower if not explicitly set, minimum `Green`), immediately reflecting leadership loss in real command capacity!

### 2. Stacked Order Queues (`OrderPlan` & `OrderStep`)

Wrap existing `OrderPayload` cleanly so single-step v1 orders remain a 1-element `OrderPlan`:

```rust
pub enum StepCompletion {
    Immediate,                                 // Instant posture/discipline change, then advance
    OnArrival { radius_m: f64 },               // Acting leader reaches destination within radius
    OnFormationReady,                          // Formation reorganization finishes (`!reorganizing`)
    AfterSeconds { seconds: f64 },             // Elapsed seconds since step activated
    OnObjectiveCaptured { objective_id: u32 }, // Squad observes/holds objective as owned
}

pub struct OrderStep {
    pub payload: OrderPayload,
    pub advance_when: StepCompletion,
}

pub struct OrderPlan {
    pub steps: Vec<OrderStep>,                 // Validated length `1..=4` (bounded by officer tier)
    pub contingencies: Vec<ContingencyBranch>, // `0..=2` (Plan B, Plan C)
}
```

- Example 3-step queue:
  1. `MoveAdvance(ridge)` (`OnArrival { radius_m: 6.0 }`)
  2. `SetFormation(SkirmishLine)` (`OnFormationReady`)
  3. `AssaultCharge(bridge)` (`OnObjectiveCaptured { objective_id: 1 }`)
- Add `OrderPayload::ExecutePlan(OrderPlan)` (or `OrderInput::plan: Option<OrderPlan>`) so every v1 `OrderInput` remains 100% backward-compatible and recorded in `order_log`.

### 3. Plan B / Plan C Conditionals (`ContingencyBranch`)

```rust
pub enum ContingencyTrigger {
    PinnedForSeconds { seconds: f64 },
    CasualtiesExceedPercent { percent: f64 },
    ObjectiveCaptured { objective_id: u32 },
    OfficerContactLostSeconds { seconds: f64 },
    AmmoBelowPercent { percent: f64 },
    HeavyMgJammedOrLost,
}

pub struct ContingencyBranch {
    pub label: String, // e.g. "Plan B" / "Plan C"
    pub trigger: ContingencyTrigger,
    pub steps: Vec<OrderStep>, // 1..=2 fallback steps
}
```

- **Strict local/perceived evaluation (`orders/contingency.rs`):**
  - `PinnedForSeconds`: `>= 50%` of combat-present squad members in `Pinned` or `Broken` state continuously for `seconds`.
  - `CasualtiesExceedPercent`: `(initial_members - combat_effective_members) / initial_members * 100 >= percent` (known locally within squad).
  - `ObjectiveCaptured`: squad's own `known_owner_by_group` matches the squad's faction (zero fog leaks!).
  - `OfficerContactLostSeconds`: elapsed seconds since last in-voice contact with commander or last delivered order exceeds `seconds` (in Vanilla Skirmish, measures loss of acting leader / parent commander).
  - `AmmoBelowPercent`: mean remaining weapon ammo fraction across living squad members `<= percent`.
  - `HeavyMgJammedOrLost`: squad's assigned emplaced weapon is `Jammed` (with no trained clearer) or captured/uncrewed.
- **One-shot priority:** Branches evaluate in order (`Plan B`, then `Plan C`); the first triggered branch replaces the remaining primary queue once and emits a `ContingencyEvent` (delivered to Commander POV with standard report delay in Officer Mode, or immediately visible in All-seeing view).
- **Vanilla Doctrine standing plans:** `GroupDefinition.standing_plan: Option<OrderPlan>` (portable in schema v7) initializes the group's plan at tick 0 with zero live micromanagement, giving pure Doctrine Mode rich Plan A → Plan B/C tactical depth!

### 4. Active Disobedience in the Compliance Gate (`orders/compliance.rs`)

Expands the ADR 0019 `FireCompliance` + ADR 0014 `morale::gate` seams with four deterministic, explainable disobedience behaviors (all zero-leak and gated strictly on own morale, wounds, suppression, and known-friendly/leader voice aura):

| Kind | Trigger condition | Resulting behavior |
| --- | --- | --- |
| `RefusedDangerCloseFire` | `FireOnBeatenZone` ordered while `aim::safety` detects a known friendly in zone or corridor | Withholds fire and logs active refusal (instead of silent drop) |
| `BalkedCharge` | `AssaultCharge` ordered to a `Shaken` soldier without acting leader in attenuated voice range (or under heavy suppression `>= 45`) | Balks into `Hold` / `Pinned` cover-seeking rather than charging |
| `UnauthorizedFallback` | `Hold` ordered to a `Shaken` + (`LightlyWounded` or suppression `>= 65`) soldier with no leader in attenuated voice range | Pulls back locally toward safer cover (`Behavior::FallingBack`) before breaking |
| `BrokeFireDiscipline` | `FireDiscipline::Volley` waiting on volley window while `Shaken` (`suppression >= 40`) and personally seeing a hostile within `40 m` | Fires an unauthorized early shot (creating real gunfire noise and spending ammo) |

- **Visibility & transparency:** Each disobedience occurrence emits a bounded `ComplianceEvent { tick, group_id, unit_id, kind }` on `OfficerSnapshot.recent_events` (deduplicated per squad/cooldown window so the HUD shows crisp, readable alerts like *"3e escouade balked at Assault — Shaken, out of leader voice range"* rather than spamming per-tick logs).
- **Zero Skirmish fingerprint drift in Phase 30:** `RefusedDangerCloseFire`, `BalkedCharge`, and `UnauthorizedFallback` activate on Officer Mode / standing-plan orders; `BrokeFireDiscipline` applies only to `FireDiscipline::Volley` squads (not ungrouped `AtWill` legacy doctrine suites).

## Consequences

- **Positive:** Players can author authentic 1914 tactical plans (*advance in Column → deploy → assault; if pinned 15 s or 30% casualties, Plan B: Fall Back & Rally*) and feel the real difference between Green and Veteran officers; squads act like human soldiers who balk at suicidal orders when leaderless and shaken rather than mindless robots.
- **Trade-offs:** Adds UI density in `OfficerCommandPanel.svelte` and Map Maker group panel; keep the UI crisp with collapsible Plan B / Plan C drawers and sensible defaults so single-click v1 Officer Mode remains effortless.

## Open Questions

1. **Vanilla Doctrine Mode standing plans:** Should `GroupDefinition.standing_plan` be enabled in Vanilla Doctrine Skirmish from Phase 30 (recommended — lets both modes share Plan B/C tactics cleanly without live micromanagement), or restricted to Officer Mode only? *(Recommended: **both modes** — explicitly called out in `SPRINT_F.md`.)*
2. **`BrokeFireDiscipline` threshold:** Should `BrokeFireDiscipline` trigger deterministically once `Shaken && suppression >= 40 && visible_enemy <= 40 m`, or use a seeded per-second probability roll (`~20%/s`) so not every soldier in a volley line snaps on the exact same tick? *(Recommended: **seeded per-second roll (`25%/s`)** so 1–2 rattled soldiers pop early shots realistically instead of firing a simultaneous accidental volley.)*
