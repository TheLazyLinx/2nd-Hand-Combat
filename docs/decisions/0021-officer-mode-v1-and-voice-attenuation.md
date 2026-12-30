# ADR 0021: Officer Mode v1 and Voice Attenuation Under Fire

- **Status:** Accepted (approved 2026-12-03)
- **Target phase:** Sprint E Phase 23 (voice attenuation) & Phase 24 (Officer Mode v1 + single schema v6 bump)
- **Related:** [SCOPE.md](../../SCOPE.md), [ARCHITECTURE.md](../../ARCHITECTURE.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), [ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md), [ADR 0020](0020-objective-zones-and-territorial-victory.md)

## Context

`SCOPE.md` (updated 2 December 2026 under Checkpoint 5) defines **Officer Mode** as a separate playable mode alongside Vanilla Doctrine Skirmish and Map Maker: the player inhabits a physical commander unit on the battlefield and issues squad-level live orders subject to physical command delay, morale compliance, Commander POV fog of war, and second-in-command (2IC) handover.

Separately, ADR 0011 left open **voice attenuation under fire** — combat noise shortening effective voice range — which directly governs squad contact sharing, leadership aura, volley fire cues, and Officer Mode's voice-vs-messenger command radius.

Constraints carried forward:

- **One simulation core:** Officer Mode runs on the exact same browser-independent `crates/sim-core` `Battle` as Vanilla Doctrine Skirmish. Skirmish sends zero live orders and keeps pure pre-battle autonomous doctrine.
- **No unseen-enemy leaks:** Combat noise comes strictly from physical shots/impacts/blasts; Commander POV renders only the commander's own direct sight plus delayed reports arriving from squads.
- **Deterministic live orders (E12):** Live orders apply only at simulation tick boundaries, carry their issued tick, and are recorded in an order log so `(scenario, seed, order_log)` reproduces the battle bit-for-bit.
- **Module hygiene (E13):** Order types, delivery delay, active squad orders, commander intel reports, and 2IC handover live in a new `crates/sim-core/src/orders/` module (`<= 400` lines per file); `battle.rs` only wires in the stage hooks.

## Decision

### Part A — Voice Attenuation Under Fire (Phase 23)

#### 1. Physical combat noise (`crates/sim-core/src/morale/noise.rs`)

Every unit carries a transient scalar `local_noise: f64` (`0.0..=100.0`, initialized to `0.0`), updated strictly from physical combat events emitted during `combat.rs` (zero unseen-enemy reads):

- **Shot origin:** every fired shot adds `SHOT_ORIGIN_NOISE * (1.0 - d / NOISE_RADIUS_M)` to present units within `NOISE_RADIUS_M` (`40.0 m`), where `SHOT_ORIGIN_NOISE = 12.0` (provisional).
- **Shot impact / near miss:** every shot impact within `NOISE_RADIUS_M` (`40.0 m`) adds `SHOT_IMPACT_NOISE * (1.0 - d / NOISE_RADIUS_M)`, where `SHOT_IMPACT_NOISE = 8.0` (provisional). (Each shot contributes at most the larger of origin/impact noise to a given unit.)
- **Grenade blast:** every blast within `BLAST_NOISE_RADIUS_M` (`60.0 m`) adds `BLAST_NOISE * (1.0 - d / BLAST_NOISE_RADIUS_M)`, where `BLAST_NOISE = 40.0` (provisional).
- **Decay:** each tick (`dt = STEP = 0.05 s`), `local_noise = (local_noise - NOISE_DECAY_PER_SECOND * dt).max(0.0)` with `NOISE_DECAY_PER_SECOND = 20.0` (provisional). Isolated rifle shots fade in ~0.6 s; a sustained firefight or squad volley holds `local_noise` in the `50–100` band.

#### 2. Effective voice range formula and consumers

```rust
pub(crate) fn effective_voice_range(a: &Unit, b: &Unit) -> f64 {
    let base = a.def.voice_range.min(b.def.voice_range);
    let noise = a.local_noise.max(b.local_noise).clamp(0.0, 100.0);
    base * (1.0 - MAX_VOICE_ATTENUATION * (noise / 100.0))
}
```

With provisional `MAX_VOICE_ATTENUATION = 0.65`:

- Quiet (`noise = 0`): `100%` of base `voice_range` (`30.0 m` for 1914 infantry).
- Moderate firefight (`noise = 50`): `67.5%` (`20.25 m`).
- Intense volley / close gunfire (`noise = 100`): `35%` (`10.5 m`).

Applied uniformly across all four voice consumers:

1. `sharing.rs` (`in_voice_range` for intra-group and leader-to-leader contact sharing).
2. `morale/system/inputs.rs` (`leadership` aura and Broken rally proximity).
3. `formations/volley.rs` and `Initiative::Low` (ADR 0018 squad leader voice cues).
4. `orders/` (Officer Mode voice/whistle vs. messenger delay boundary below).

**Checkpoint 3 impact:** Voice attenuation changes existing Skirmish behavior under fire (contact sharing and leadership reach shrink during firefights). End of Phase 23 stops for human approval with before/after `npm run report:doctrine` tables and updated `crates/sim-bench/fingerprints.json`.

---

### Part B — Officer Mode v1 (Phase 24)

#### 3. Mode configuration and separation (`OfficerModeConfig`)

Add an optional `officer_mode: Option<OfficerModeConfig>` field on `Scenario` (`#[serde(default)]`, portable in schema v6):

```rust
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-export", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub struct OfficerModeConfig {
    /// Faction commanded by the player.
    pub player_faction: u32,
    /// Optional explicit starting commander unit ID. When `None`, defaults to the acting leader
    /// of the player faction's root group (lowest group ID with `parent == None`), or lowest-ID
    /// combat-effective unit if ungrouped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-export", ts(optional))]
    pub commander_unit_id: Option<u32>,
    /// Explicit setup opt-in (default `false`): when `false`, Officer Mode locks the viewer to
    /// Commander POV fog of war; when `true`, the player may toggle to `AllSeeing` mid-battle.
    #[serde(default)]
    pub allow_all_seeing_viewer: bool,
}
```

- Pure Vanilla Doctrine Skirmish leaves `officer_mode: None` and sends zero live orders.
- Officer Mode launches from its own entry in `App.svelte` (alongside Skirmish and Map Maker), loading either built-in 1914 scenarios or custom Map Maker scenarios and exposing the explicit **"Allow All-seeing viewer"** setup checkbox (unchecked by default, decision E7). A scenario whose `officerMode` block sets `allowAllSeeingViewer` starts with the checkbox as set there, and the player can still change it (amended 21 December 2026, #97).

#### 4. Physical commander movement (zero delay for self)

The player's `active_commander_id` accepts two self-movement commands applied immediately on the next tick boundary (zero messenger delay; still passed through `morale::gate` so a Pinned/Broken officer cannot ignore suppression or routing):

- `CommanderMove { destination: Point, route: Option<RoutePreference> }`: click-to-move the physical commander to a reachable map point.
- `CommanderFollow { group_id: u32, distance_m: f64 }`: automatically holds tactical distance `D` (`3.0–80.0 m`, clamped) behind the target squad's `acting_leader` along the reverse of the squad's heading (ADR 0018), smoothly tracking as the squad advances or wheels.

Issuing either cancels the other; issuing `Hold` to self stops movement.

#### 5. Squad-level live order vocabulary (`crates/sim-core/src/orders/`)

Structured as a clean typed payload so Sprint F can wrap it in an order queue with Plan B/C conditional triggers without changing v1 order variants:

```rust
pub enum OrderTarget {
    /// Physical commander self-movement (zero delay).
    CommanderSelf,
    /// Target a specific friendly group (squad/section/platoon).
    Group { group_id: u32 },
    /// Immediate voice override for combat-effective friendly soldiers within attenuated voice
    /// range of the active commander.
    NearbyVoice { radius_m: f64 },
}

pub enum OrderPayload {
    CommanderMove { destination: Point, route: Option<RoutePreference> },
    CommanderFollow { group_id: u32, distance_m: f64 },
    MoveAdvance { destination: Point, route: Option<RoutePreference> },
    Hold { position: Option<Point> },
    AssaultCharge { target_point: Point },
    FallBackRally { destination: Point },
    FireOnBeatenZone { center: Point, radius: f64 },
    SetFormation { formation: Formation },
    SetFireDiscipline { discipline: FireDiscipline },
    CancelOrder,
}

pub struct CommandOrder {
    pub seq: u32,
    pub issued_tick: u32,
    pub issuer_unit_id: u32,
    pub target: OrderTarget,
    pub payload: OrderPayload,
}
```

- Orders targeting an enemy group or invalid faction are rejected explicitly by `Battle::queue_order` (never panicking).
- Issuing a new movement/combat order (`MoveAdvance`, `Hold`, `AssaultCharge`, `FallBackRally`, `CancelOrder`) to a group replaces its previous active maneuver order upon delivery; `SetFormation`, `SetFireDiscipline`, and `FireOnBeatenZone` update those orthogonal standing channels cleanly (e.g., a squad can `Hold` in `Line` with `Volley` on a `BeatenZone`).
  - **Amendment (22 December 2026, #132, owner decision):** a new `MoveAdvance`, `Hold`, `AssaultCharge` or `FallBackRally` ends a fire-zone order given before it. A zone ordered after a `Hold` still stands beside it.
  - **Amendment (22 December 2026, #131):** orders count in the order they were issued, not the order they arrive. A runner sent before a whistle signal can come in after it (`orders/overtaken.rs`): his order is dropped if the newer one replaces it, and otherwise applied without undoing what the newer one set. A formation or fire-discipline order outlasts a later cancel, as it does when both arrive in turn. A manoeuvre, plan or cancel for a section also replaces the orders its squads had before; until now a squad kept its own older manoeuvre.

#### 6. Physical command delay model (swappable transport seam)

Delivery delay is computed deterministically in Rust inside a single transport function `orders::compute_delivery_ticks(commander, recipient, payload, terrain)` so a future sprint can replace it with physical runner units without changing order semantics:

- `OrderTarget::CommanderSelf` → `0` ticks (immediate on next step).
- Let `d = commander.nav.position.distance(recipient.nav.position)`.
- Let `voice_r = effective_voice_range(commander, recipient)`.
- Simple whistle signals (`Hold`, `MoveAdvance`, `AssaultCharge`, `SetFireDiscipline`) extend audible range to `whistle_r = voice_r * WHISTLE_RANGE_MULTIPLIER` (`1.35`, provisional, still attenuated by `local_noise`).
- **Within voice range (`d <= voice_r`):** `VOICE_ORDER_DELAY_SECONDS` (`1.0 s`, provisional).
- **Within whistle extension (`voice_r < d <= whistle_r`):** `WHISTLE_ORDER_DELAY_SECONDS` (`1.5 s`, provisional).
- **Beyond voice/whistle range (`d > whistle_r`):** abstract messenger delay at soldier running speed:
  `delay_seconds = MESSENGER_DISPATCH_SECONDS + d / MESSENGER_RUN_SPEED_MPS`
  with provisional `MESSENGER_DISPATCH_SECONDS = 2.0 s` and `MESSENGER_RUN_SPEED_MPS = 3.1 m/s` (matching 1914 soldier charge/run speed `1.4 × 2.2 ≈ 3.08 m/s`). For example, an order sent to a squad `150 m` away arrives after `~50.4 s`.
- If the target group's `acting_leader` changes while an order is in transit, delivery resolves to the group's current `acting_leader` at `deliver_tick` (or expires as `Undeliverable` if no combat-effective member remains).
- **Orders nobody can receive (#83, 21 December 2026):** a refusal rests only on what the commander knows himself (`orders/recipients.rs`): a nearby-voice order with nobody fit to act in earshot, or a squad that never had soldiers. An order to a squad with nobody left to take it is still sent, because a refusal would tell the commander of losses he has not heard about. When it finds nobody, the word travels back with the ordinary report delay (voice or runner) and appears as `OfficerSnapshot.recent_undelivered`, in every view only once it has reached him.

#### 7. Decision injection and `morale::gate` compliance

- Delivered active orders feed into `decisions/` as candidate intentions **before `morale::gate`** (ADR 0014 §10), using the same `compliance` seam established in ADR 0019:
  - **Steady:** complies immediately (paying formation reorganization inertia from ADR 0018 if changing formation).
  - **Shaken:** complies after `SHAKEN_ORDER_HESITATION_SECONDS` (`2.0 s`, provisional); refuses `AssaultCharge` (ADR 0015 §8).
  - **Pinned:** `morale::gate` vetoes `MoveAdvance` and `AssaultCharge` (keeping the soldier prone/holding); `Hold`, `FallBackRally` (prone crawl), `FireOnBeatenZone` (at pinned cadence), and `SetFireDiscipline` remain permitted.
  - **Broken / Surrendered:** refuses all orders (`Routing` continues until rallied).
- Orders never teleport units, skip pathfinding, override weapon cooldowns, or bypass morale/suppression.

#### 8. Commander report pipeline and Commander POV fog of war

Add `Viewer::Commander { unit_id: u32 }` to `types/snapshot.rs` (Officer Mode automatically keeps this synced to `active_commander_id` unless the player explicitly opted into `allow_all_seeing_viewer` and toggled `AllSeeing`).

Under `Viewer::Commander`:

1. **Live enemy visibility:** ONLY enemies currently directly seen by the active commander unit (`post_observations[commander_idx]`) appear as live enemy units in snapshots and compact buffers — never live sightings from distant squads!
2. **Delayed squad contact reports (`CommanderIntel`):**
   - Squads within attenuated voice range relay enemy sightings to the commander via existing `sharing.rs` (`report_delay_seconds = 2.0 s`).
   - Squad `acting_leader`s **beyond** attenuated voice range periodically dispatch abstract messenger reports back to `active_commander_id` (provisional cadence every `COMMANDER_REPORT_INTERVAL_SECONDS = 15.0 s` when holding sightings fresher than their last report, plus an immediate report on first contact or heavy loss), using the **exact same `compute_delivery_ticks` messenger running-speed delay**!
   - **Important retention separation:** Because a 150 m messenger takes ~50 s to arrive (longer than an individual soldier's `10 s` `TUNING.memory_expiry_ticks`), `CommanderIntel` stores delivered commander-level enemy contact reports separately with `COMMANDER_REPORT_RETENTION_SECONDS = 90.0 s` (provisional) and feeds `fog::viewer_contacts` for `Viewer::Commander`. Individual soldiers' tactical `PerceptionMemory` remains `10 s`.
3. **Friendly fog (owner decision, 21 December 2026):** the commander sees his own soldiers, squads and guns live only in his own line of sight (the same spotting check as for enemies). Beyond it he is shown the last he saw or heard of them (`orders/friendly.rs`), with its age:
   - At the start of the battle he knows how his whole force stands.
   - Every squad sends word of its men, formation and guns every `COMMANDER_REPORT_INTERVAL_SECONDS`, and at once when it has lost a quarter of its men since its last report, with the same voice or runner delay as its contact reports. A report carries the state when it was sent. The acting leader sends it, or the squad's first fit man when the leader is the commander or unfit; soldiers in no squad report together in the same way.
   - A squad with nobody fit left sends nothing. It stays as last known until the commander sees it, or an order finds nobody there and the word of that comes back (§6).
   - Hits on men out of his sight are not shown, nor where his unseen men fire from.
   - How his squads get on with their orders (`active_group_orders`, owner decision the same day) waits too (`orders/known_orders.rs`). When an order's journey ends he takes it as received and is shown it as he gave it. After that, the step a squad has reached or its turn to Plan B shows once he sees the squad's leader or a report arrives. A squad that turns to a contingency plan reports at once. An order nobody was left to take looks received until the word of that comes back (§6).
   - How a man is holding up (steady, wary, shaken, pinned or broken; owner decision, 25 December 2026) is shown like his place and strength: now while the commander sees him, otherwise as last seen or reported. His exact morale, wounds, weapon and contacts stay unknown.
   - It changes only what is shown: nothing in the simulation reads these reports.
4. **Zero leaks:** `Viewer::Commander` never reveals unseen enemies, distant squads' live targets, or unobserved objective contests (ADR 0020).

#### 9. Automatic 2IC handover

Who succeeds, and what can cost an officer his command, changed on 30 December 2026 (amendment below).

When `active_commander_id` becomes dead, `Surrendered`, `Fled`, or `Broken`:

1. `orders::check_handover` walks the player faction's command hierarchy to pick the next combat-effective successor:
   - First: next living combat-effective designated/acting leader of the commander's root group or highest-echelon officer (`fr-officer-1914` / `de-officer-1914` or root group member).
   - Fallback: acting leader of the lowest-ID subordinate group with combat-effective members, then lowest-ID combat-effective unit in the player faction.
2. **Command-disruption lag:** sets `handover_disruption_until = tick + HANDOVER_DISRUPTION_TICKS` (`4.0 s`, provisional). New orders queued during disruption suffer the remaining disruption time on top of normal delivery delay; in-transit orders already dispatched before the casualty continue to arrive.
3. Shifts `active_commander_id` (and Commander POV origin) to the successor and records a `HandoverEvent` in snapshots so the UI announces the 2IC succession clearly. The battle never ends prematurely while combat-effective subordinates remain.

#### 10. Deterministic tick-stamped order log (E12)

- `Battle::queue_order(&mut self, mut order: CommandOrder) -> Result<u32, String>` assigns monotonic `seq`, stamps `issued_tick = self.tick`, appends to `self.order_log`, and enqueues it for application at the start of the next `step()` (before decisions).
- `WasmBattle::issue_order_json(&mut self, json: &str) -> Result<u32, JsValue>` exposes this cleanly across the WASM boundary; `WorkerCommand` gains `{ type: 'issueOrder'; battleId: number; order: OrderInput }`.
- In `apps/web/src/worker.ts`, arriving orders are queued between `battle.advance(...)` calls so they always land on exact tick boundaries.
- Replaying `(scenario, seed, order_log)` by calling `queue_order` before the matching `issued_tick + 1` step reproduces the battle bit-for-bit.

#### 11. Single Schema v6 Bump (Consolidated across ADRs 0018–0021; executed at end of Phase 24)

All Sprint E portable additions land in **one** `schemaVersion` bump (`5 → 6`) at the end of Phase 24 once field shapes are exercised and stable:

| Location | New fields | Default / v1–v5 migration |
| --- | --- | --- |
| `Doctrine` / `DoctrineOverrides` / `DoctrineProvenance` | `formation`, `formationSpacing`, `formationOverCover`, `fireDiscipline`, `initiative`, `deploymentInertia` (ADR 0018); `fireAtSuspected` (ADR 0019) | `loose`, `0`, `false`, `atWill`, `high`, `1.0`, `false` (preserves pre-v6 behavior cleanly) |
| `Scenario` | `objectiveZones: ObjectiveZoneDefinition[]` (ADR 0020) | `[]` |
| `Scenario` | `officerMode?: OfficerModeConfig` (ADR 0021) | `undefined` / `None` |

In-memory `v1–v5 → v6` migration in `apps/web/src/lib/scenario-library.ts` follows ADR 0002/0007 rules: stored IndexedDB records are never rewritten automatically until an explicit Save or Rename.

#### 12. Wire contract & compact snapshot

- `COMPACT_UNIT_BYTES = 72` remains unchanged. (Since 21 December 2026 the 48-byte record also carries `known_tick`, the tick it describes, in bytes that were reserved; `EmplacedWeaponSnapshot.known_tick` says the same of a gun.)
- `Snapshot` and compact-snapshot replies gain an optional `officer: Option<OfficerSnapshot>` carrying `active_commander_id`, `effective_voice_range`, `handover_until_tick`, `follow_group_id`, `in_transit_orders`, and `active_group_orders` (small bounded list — a few orders per battle).

## Consequences

- Combat noise physically degrades voice communication and leadership reach under heavy fire, rewarding close officer positioning and making volley suppression tactically double-edged.
- Officer Mode v1 delivers authentic physical command (click-move, squad follow, voice-vs-runner delay, delayed reports, morale compliance, 2IC succession) without adding micromanagement to Vanilla Doctrine Skirmish.
- Deterministic tick-stamped order logs guarantee reproducible testing and prepare replay support.
- Single delivery-transport and compliance-gate seams keep Sprint F (order queues, Plan B/C conditionals, disobedience) and later physical runners additive rather than invasive.

## Required tests (Sprint E Phases 23–24 checklists)

- **Voice attenuation (Phase 23):** intense nearby gunfire measurably shrinks `effective_voice_range`, delaying/blocking contact sharing and leadership aura compared to a quiet control (same seed); no-leak and viewer-invariance invariants preserved; before/after `report:doctrine` reviewed and approved.
- **Officer Mode v1 (Phase 24):**
  - Click-move (`CommanderMove`) moves commander with zero delay; `CommanderFollow` tracks behind target squad at requested distance.
  - Closer officer delivers squad orders faster than distant officer (voice delay vs. running-speed messenger delay); combat noise widens delay by pushing a borderline squad from voice to messenger band.
  - Delivered orders pass through `morale::gate`: Steady complies, Shaken hesitates and refuses `AssaultCharge`, Pinned refuses `MoveAdvance`/`AssaultCharge`, Broken refuses all orders.
  - Squad contact reports reach `Viewer::Commander` delayed proportionally to distance; Commander POV never leaks live enemy positions seen only by distant squads or unseen enemies, and enforces `allow_all_seeing_viewer: false`.
  - Commander casualty triggers automatic 2IC handover with disruption lag and shifts POV + order origin without ending the battle.
  - Determinism: identical `(scenario, seed, order_log)` reproduces identical final snapshot bit-for-bit.
  - Schema v6: v1–v5 → v6 in-memory migration in Rust & IndexedDB/JSON + real-browser Playwright Officer Mode smoke test.

## Open Questions

- ~~Whether distant out-of-sight friendly squads should also render at their last reported position under Commander POV.~~ Closed on 21 December 2026: they do (§8, friendly fog).
- Whether `MESSENGER_RUN_SPEED_MPS` should later scale by terrain cost (road vs. mud/hill) between commander and squad before physical runner units arrive. Keep straight-line distance ÷ `3.1 m/s` in v1 for predictable player intuition and fast computation.
- Whether whistle orders should generate a small acoustic cue or reveal signature; not modelled in v1.

## Amendment: every contact report arrives (24 December 2026)

At most 256 enemy contacts could be on their way to the commander (§8), and the rest of a squad's report was dropped without a trace, while the squad counted it as sent. All four 1914 battles played in Officer Mode reached the limit. There is no limit now. Instead a squad leaves out a contact when a report that arrives no later already tells as much of the same enemy, which keeps the number on the way small. `orders/contact_reports.rs` holds the reports; its tests are in `orders/contact_report_tests.rs`.

## Amendment: what the commander is not told is said to be unknown (25 December 2026)

Every squad read "Steady" in Commander view unless it was pinned or running, because the frame left out the men's morale and the screen took that for steady. In ten test battles on the 1914 scenarios with random orders, the men were wary, shaken or broken for 6,106 of the 18,213 squad-seconds shown as "Steady".

- The commander is now told how his men are holding up (§8). It changes only what is shown.
- `COMPACT_FLAG_STATE_WITHHELD` marks every soldier whose own state the viewer is not told. A squad under fog of war then reads "Morale unknown", and a soldier's contacts "Not known to you", in Skirmish too.
- A contact reported to the commander fades on the map over the 90 s he keeps it, not over a soldier's 10 s memory. Two in three of the contacts he no longer saw were older than 10 s, so they were drawn at their faintest.

## Amendment: the commander leads his own squad (26 December 2026)

A commander who leads a squad himself did not go where he ordered it: his men followed him, and he stayed. Such a squad ended 40 m short of its goal after a minute.

- He now carries out the orders he gives to the squad he leads, like any other leader. An order to himself still comes first, and the latest of the two counts.
- An officer who has squads under him and only a few men of his own (`groups::is_command_group`) is not marched off by orders to his command; he goes where he is sent himself.

## Amendment: the command area takes the shape of the unit (26 December 2026, requested by the owner; numbers provisional)

A leader's voice covered a circle, so in the din the ends of a line were out of earshot while the same voice reached empty ground before and behind it.

- The area keeps its size but conforms to the men. Where they stand beyond the circle it stretches along them into an oval, up to twice as far one way and half as far the other (`command.rs`). It never grows so narrow that it loses men beside the leader. A squad that stands within the circle keeps the circle.
- Only men who hold together with the leader shape it, none more than 15 m from the next. Otherwise a single man who had strayed would draw the voice after him.
- An officer with squads under him is shaped by the men of all of them (`groups::is_command_group`). An officer without a unit keeps the circle.
- It counts wherever a leader speaks to his men or they to him: orders by voice and whistle, reports, volleys, called ranges, steadying and rallying. Talk between two men still carries equally in all directions, and so does word of a finished plan step.
- Officer Mode draws the oval (`OfficerSnapshot::command_stretch` and `command_axis`).

**Tests.** `command_tests.rs`.

## Amendment: the player's officer keeps his nerve and his place (30 December 2026, owner decisions, #297, #315, #316, #317)

A playtest of the cottages had the player's own officer rout, which took his orders, his view and his command away. The rules below hold for whoever has the player's command, in both of two linked battles. Officers nobody plays, and Skirmish, are unchanged.

- **He does not break (§9).** His morale never falls below the point at which other men break, so he neither runs nor surrenders, and a charge cannot break him. He still becomes Shaken, is suppressed and goes prone when pinned. Only death or a disabling wound costs him his command. A man who takes over is covered from the same tick (`morale/system/latch.rs`).
- **Without an order he stands by (§4).** He stays where he is, takes cover no farther off than a man on Hold may, from any enemy he knows of, and defends himself. He does not charge, patrol, fall back when wounded, or go to a wounded comrade (`decisions/stand_by.rs`). This replaces, for him alone, the rule that an officer goes with his squads ([ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), 22 December 2026); the player can have him follow a squad. If he leads a squad himself, he still carries out its orders, and without any it stays with him.
- **Squad leaders before privates (§9).** Command passes to the rest of the command group, then to any other officer, then to the listed leader of the lowest-numbered squad who is fit, and only then to the men who lead squads in a fallen leader's place. A leader whose wound sends him back is passed over while others are fit. Squads with no command group above them follow the same order.
- **Alone, he cannot hold the battle open** ([ADR 0020](0020-objective-zones-and-territorial-victory.md)). When no other man of his side can fight, a quiet or fruitless battle ends as a stalemate after 300 s, as it does outside Officer Mode, and whoever holds more zones wins.

**Tests.** `orders/nerve_tests.rs`, `orders/succession_tests.rs`, `decisions/stand_by_tests.rs`, `battle/stalemate_tests.rs`.
