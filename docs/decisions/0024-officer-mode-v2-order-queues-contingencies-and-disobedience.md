# ADR 0024: Officer Mode v2 — Experience-Scaled Capacity, Order Queues, Plan B/C Conditionals, and Active Disobedience

- **Status:** Accepted (approved 2026-12-04; Q1 = Yes both modes, Q2 = Yes seeded 25%/s roll). Amended 2026-12-05: §4 disobedience follows cover and stress (owner decision; replaces the unreachable suppression `>= 45` / `>= 65` branches); `Pinned` obedience is one seeded roll per order, not certain refusal (owner decision). Amended 2026-12-06 (Sprint G Phase 39): §2a, a plan can wait on another squad completing a step of its plan; word of it travels with the commander-report delay (owner decision).
- **Target phase:** Sprint F Phase 30 (simulation & Officer Mode v2 UI) & Phase 31 (schema v7 standing plans & Map Maker authoring)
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

### 2a. Waiting on another squad (amendment, 2026-12-06)

Fire and manoeuvre needs "bound when the other squad is in position", not a timer. A step completion and a Plan B/C trigger name a friendly group and a step of the plan it is following:

```rust
StepCompletion::OnGroupStepCompleted { group_id: u32, step_index: u32 } // 0-based; shown as "step 1"
ContingencyTrigger::GroupStepCompleted { group_id: u32, step_index: u32 }
```

- **What completes a step:** the named group's own step completion rule (`OnArrival`, `OnFormationReady`, and so on), now also checked on the final step, which records its completion without advancing. Only **main-plan** steps count: once a group's Plan B/C branch fires, it completes nothing others can wait on. A new live plan for a group restarts its step numbering.
- **Word is not known at once (owner decision):** each completion is recorded once, with the tick and the completing group's acting leader (position, voice, noise). Word of it reaches a waiting squad's acting leader directly, not through the commander, at that tick plus the delay commander reports use (ADR 0021 §8): `report_delay_seconds` within attenuated voice range, otherwise a runner (`transport::report_delay_ticks`, 2 s dispatch plus the run at 3.1 m/s). The waiting squad acts only once the word reaches it. A step completed while its group had no combat-effective leader is never told; a squad without one hears nothing until it has one again.
- **The runner passes the word on (owner decision, 2026-12-06):** a squad that starts waiting after the completion (a later live order, or a Plan B/C branch) still hears of it: the word reaches it at the completion tick plus the runner's time from where the reporting leader stood to where the waiting leader stands now. If that time has passed, it knows at once.
- **No enemy reads:** the condition reads only a friendly group's plan state and the two leaders' positions.
- **A destroyed or diverted squad's condition never fires.** The waiting plan's own Plan B/C (pinned, casualties, contact lost, and so on) is what moves it on.
- **Validation (`orders/coordination_checks.rs`):** refused with a player-facing message are a wait on the squad's own plan, an unknown or hostile group, a step the named group's plan does not have (standing plans: its standing plan; live orders: the latest plan issued to it, else the one it is running, else its standing plan), and a loop of main-plan steps waiting on each other. Crossed waits that can both complete (A's step 2 waits on B's step 1 while B's step 2 waits on A's step 1) are accepted.
- **Events:** each report is logged as a `StepReport { completed_tick, from_group_id, step_index, to_group_id, deliver_tick }` (`Battle::recent_step_reports`, native only until the Phase 41 UI). Live plans carrying the condition are recorded in `order_log` like any plan, so replay stays exact.
- **Schema:** portable documents gain the condition in the `schemaVersion` 8 bump (Sprint G Phase 41), together with its authoring UI.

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
  - `HeavyMgJammedOrLost`: squad's assigned emplaced weapon is `Jammed` (with no trained clearer), captured, or has lost its gunner after being crewed (a gun still waiting for its first crew at battle start is not lost).
- **Several recipients:** with more squads Shift-selected, Send plan gives each of them the same plan as its own order. Send stays disabled while Rust would refuse it for any of them, and the refusal names the squad (21 December 2026, #96).
- **One-shot priority:** Branches evaluate in order (`Plan B`, then `Plan C`); the first triggered branch replaces the remaining primary queue once and emits a `ContingencyEvent` (delivered to Commander POV with standard report delay in Officer Mode, or immediately visible in All-seeing view).
- **Vanilla Doctrine standing plans:** `GroupDefinition.standing_plan: Option<OrderPlan>` (portable in schema v7) initializes the group's plan at tick 0 with zero live micromanagement, giving pure Doctrine Mode rich Plan A → Plan B/C tactical depth!

### 4. Active Disobedience in the Compliance Gate (`orders/compliance.rs`)

Expands the ADR 0019 `FireCompliance` + ADR 0014 `morale::gate` seams with four deterministic, explainable disobedience behaviors (all zero-leak and gated strictly on own morale, wounds, suppression, and known-friendly/leader voice aura):

**Guiding rule (amendment, 2026-12-05):** disobedience is logical. A soldier never disobeys in a way that takes him *out* of cover, is most likely to refuse orders that would take him out of cover, and under fire becomes careless about who is near his line of fire. `Pinned` (suppression latched at or above the spec's `pinned_above`, `40` for `STANDARD_MORALE`) is therefore a disobedience state in its own right, not only `Shaken`. "In cover" uses the morale model's existing test: protection from the soldier's primary known threat `>= cover_protection_threshold`.

**Pinned obedience is one roll per order (amendment, 2026-12-05).** Being `Pinned` never guarantees disobedience; it changes its likelihood and its shape. When a delivered order first conflicts with a soldier's pin (`MoveAdvance` or `AssaultCharge` anywhere, or `Hold` while exposed to a known threat; `Hold` in cover is no conflict), `orders/pinned.rs` settles one verdict for that whole order. The roll is a pure hash of `(scenario seed, unit id, order delivery tick)`, so it draws nothing from the battle RNG and reruns identically. The soldier disobeys when the roll falls below:

`chance = clamp(base + 0.30 × stress + 0.15 × leaves_cover − 0.25 × leader_in_voice, 5%, 95%)`, with `stress = clamp((suppression − 20) / 80, 0, 1)`; `base` is `35%` for `MoveAdvance`, `55%` for `AssaultCharge`, and `35%` for an exposed `Hold`; `leaves_cover` is `1` when obeying would take him out of cover (a movement order received in cover). All weights are provisional.

An obeying soldier carries the order out and `morale::gate`'s pin hold is lifted for it (he still moves at prone crawl speed: the pin's posture stays). A disobeying soldier's response depends on where he is: in cover he stays put (`RefusedAdvance` / `BalkedCharge`); in the open he crawls to cover (`UnauthorizedFallback`). The verdict stands until a new order is delivered, even if suppression changes meanwhile. `Shaken` rules stay deterministic: a pinned soldier who is also `Shaken` disobeys every `AssaultCharge`, whatever he rolled, for as long as he is `Shaken` (owner decision, 30 December 2026).

| Kind | Trigger condition | Resulting behavior |
| --- | --- | --- |
| `RefusedDangerCloseFire` | `FireOnBeatenZone` ordered while `aim::safety` detects a known friendly in zone or corridor, and the soldier keeps his head (passes the stress roll below) | Withholds fire and logs active refusal (instead of silent drop) |
| `FiredDespiteFriendlies` | Same situation, but the stressed soldier fails a seeded roll: chance per second `= 50% × clamp((suppression − 20) / 80, 0, 1)` (none below `20`, `12.5%/s` at `40`, `50%/s` at `100`; provisional) | Fires on the ordered zone anyway (blue-on-blue risk) and logs it. Applies to riflemen and MG gunners alike. Calm soldiers (`suppression <= 20`) draw no RNG. |
| `BalkedCharge` | `AssaultCharge` ordered to a `Shaken` soldier without acting leader in attenuated voice range, or to a `Pinned` soldier in cover who is also `Shaken` or settles to disobey | Holds rather than charging |
| `RefusedAdvance` | `MoveAdvance` ordered to a `Pinned` soldier in cover who settles to disobey | Stays in cover and logs the refusal |
| `UnauthorizedFallback` | (a) `Hold`, `MoveAdvance`, or `AssaultCharge` ordered to a `Pinned` soldier in the open with a known threat who settles to disobey (for `AssaultCharge` also one who is `Shaken`); or (b) `Hold` ordered to a `Shaken` + `LightlyWounded` soldier with no leader in attenuated voice range | Crawls (a) or pulls back (b) toward the nearest safer cover (`Behavior::FallingBack`) |
| `BrokeFireDiscipline` | `FireDiscipline::Volley` waiting on volley window while `Shaken` or `Pinned` with `suppression >= 40`, personally seeing a hostile within `40 m` | Fires an unauthorized early shot (seeded `25%/s`; creates real gunfire noise and spends ammo). Firing early never leaves cover, so `Pinned` soldiers may do it. |

- **Commander self-orders** are never refused by these rules.
- **Replaced thresholds:** the original suppression `>= 45` (`BalkedCharge`) and `>= 65` (`UnauthorizedFallback`) branches could never fire because those soldiers are already `Pinned`; the `Pinned` rows above replace them.

- **Visibility & transparency:** Each disobedience occurrence emits a bounded `ComplianceEvent { tick, group_id, unit_id, kind }` on `OfficerSnapshot.recent_events` (deduplicated per squad/cooldown window so the HUD shows crisp, readable alerts like *"3e escouade balked at Assault — Shaken, out of leader voice range"* rather than spamming per-tick logs).
- **Fingerprint scope:** `RefusedDangerCloseFire`, `FiredDespiteFriendlies`, `BalkedCharge`, `RefusedAdvance`, and `UnauthorizedFallback` activate only on Officer Mode / standing-plan orders. `BrokeFireDiscipline` applies only to `FireDiscipline::Volley` squads (not ungrouped `AtWill` legacy doctrine suites); because the 2026-12-05 amendment makes it reachable for `Pinned` soldiers, Volley scenarios may drift and any fingerprint refresh goes through Checkpoint 3.

## Consequences

- **Positive:** Players can author authentic 1914 tactical plans (*advance in Column → deploy → assault; if pinned 15 s or 30% casualties, Plan B: Fall Back & Rally*) and feel the real difference between Green and Veteran officers; squads act like human soldiers who balk at suicidal orders when leaderless and shaken rather than mindless robots.
- **Trade-offs:** Adds UI density in `OfficerCommandPanel.svelte` and Map Maker group panel; keep the UI crisp with collapsible Plan B / Plan C drawers and sensible defaults so single-click v1 Officer Mode remains effortless.

## Open Questions

1. **Vanilla Doctrine Mode standing plans:** Should `GroupDefinition.standing_plan` be enabled in Vanilla Doctrine Skirmish from Phase 30 (recommended — lets both modes share Plan B/C tactics cleanly without live micromanagement), or restricted to Officer Mode only? *(Recommended: **both modes** — explicitly called out in `SPRINT_F.md`.)*
2. **`BrokeFireDiscipline` threshold:** Should `BrokeFireDiscipline` trigger deterministically once `Shaken && suppression >= 40 && visible_enemy <= 40 m`, or use a seeded per-second probability roll (`~20%/s`) so not every soldier in a volley line snaps on the exact same tick? *(Recommended: **seeded per-second roll (`25%/s`)** so 1–2 rattled soldiers pop early shots realistically instead of firing a simultaneous accidental volley.)*

## Amendment: a platoon keeps its shape and does not wait for its last squad (26 December 2026)

An order to a platoon sent every squad to the same point: three squads 20 m apart ended with their leaders within half a metre of each other. A platoon's plan also waited for its officer to arrive, who does not march with the squads, so its second step never began.

- The squads keep their places relative to each other, centred on the point ordered. A squad more than 60 m from the centre is drawn in to 60 m, about the half width of a platoon. An assault still has one target for all.
- "On arrival" is met for a platoon once more than half of its squads that can still fight have reached their places. A single squad still arrives with its leader.
- `orders/places.rs` holds both rules; its tests are in `orders/places_tests.rs`.
