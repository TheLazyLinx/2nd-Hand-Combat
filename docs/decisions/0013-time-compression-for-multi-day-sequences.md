# ADR 0013: Time Compression for Multi-Day Sequences

- **Status:** Proposed
- **Target phase:** Post-Sprint C (forward architecture)
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [SCALE.md](../../SCALE.md), [DREAM_GOALS.md](../../DREAM_GOALS.md), [ADR 0001](0001-performance-targets.md), [ADR 0004](0004-battle-time-limit-and-end-battle.md), [ADR 0011](0011-contact-sharing-and-fog-of-war.md), [ADR 0012](0012-world-scale-and-terrain-resolution.md)

## Context

Today, `Battle` (`crates/sim-core/src/battle.rs`) advances strictly in fixed `STEP = 0.05 s` (`20 Hz`) increments tracked by `tick: u32`, and the Web Worker (`apps/web/src/worker.ts`) pumps real time with `MAX_CATCHUP_STEPS = 5` (1× wall clock). Sustainment rates in `crates/sim-core/src/definitions.rs` (`nutrition_drain_per_second = 0.5`, `hydration_drain_per_second = 1.0`) are intentionally compressed so food and water matter inside a 3–10 minute skirmish.

Future operational and campaign-style sequences span **hours to multiple days** — road marches, night watches, bivouacs, patrol intervals, and resupply halts punctuated by brief intense firefights. Running every quiet hour at 20 Hz does not scale:

- **Step count:** 1 simulated day (`86,400 s`) equals `1,728,000` ticks at 20 Hz; 3 days equals `5,184,000` ticks.
- **CPU cost:** At the Phase 11/12 company-scale baseline (~14–16 ms/step native, ~25–35 ms/step WASM), simulating one quiet hour at 20 Hz takes ~15–40 minutes of continuous wall time.
- **Physiology mismatch:** At current skirmish rates, a soldier exhausts full nutrition in 200 seconds and hydration in 100 seconds — ~400×–800× faster than human physiology.

At the same time, [AGENTS.md](../../AGENTS.md) rule 5 requires fixed simulation steps and seeded reproducibility: **changing playback speed (`1×` vs. `600×`) must never alter battle outcomes.**

## Decision (Proposed)

### 1. Canonical clock and Contact vs. Quiet step regimes

Keep a single monotonic simulation clock measured in integer **base ticks** (`BASE_STEP = 0.05 s`), upgrading `Battle.tick` from `u32` to `u64` (avoiding overflow or cumulative `f64` drift across multi-week sequences; `u64` up to JavaScript `Number.MAX_SAFE_INTEGER` represents > 14 million years at 20 Hz).

Define discrete simulation step regimes whose durations are exact integer multiples of `BASE_STEP`:

| Regime | Step `Δt` | Base ticks | When active | Work performed per step |
| --- | ---: | ---: | --- | --- |
| **Contact** | `0.05 s` | `1` | Any living unit sees an enemy, holds an unexpired threat memory (`Seen` or `Reported`), has a pending contact report / active projectile / recent impact, has an active short-horizon weapon/item cooldown, or lies within the conservative hostile wake-up distance `d_wake`. | Full existing 20 Hz pipeline: perception, staggered tactical decisions, swept movement, post-movement perception, item/weapon actions, 3D ray-traced combat, contact sharing. |
| **Tactical quiet** | `1.0 s` | `20` | No unit in Contact; at least one living unit is moving along a route or hostiles are within the medium wake-up horizon. | Analytical movement along cached macro/micro routes (spending `1.0 s` travel budget per edge), conservative hostile separation check, exact sustainment/exertion/sleep-debt integration, scheduled routine transitions. |
| **Operational quiet** | `10.0 s` (or `60.0 s`) | `200` (`1,200`) | All living units are far outside hostile wake-up distance for the coarser step (or bivouacked/resting with no near-term scheduled events). | Coarse route advancement / rest recovery, exact sustainment/exertion/sleep-debt integration, coarse proximity check against faction/group bounding circles. |

**Critical boundary — Simulation regime vs. Player playback speed:**
- **Rust owns regime selection** deterministically from world state alone.
- **The Worker / UI owns playback speed** (`1×`, `4×`, `30×`, `300×`, `Max / Skip to contact`), which controls only *how many simulated seconds* the Worker attempts to advance inside each pump's wall-clock frame budget (e.g., ≤ 16 ms compute per pump).
- Even at `1×` playback, a completely quiet march advances in Quiet ticks (with main-thread interpolation smoothing sprite motion); even at `300×` playback, the moment contact begins, Rust steps down to `0.05 s` Contact ticks automatically (and the UI may optionally drop playback speed or pause on contact without affecting simulation state).

### 2. Conservative event wake-ups and hysteresis

Quiet regimes must never allow opposing units to tunnel past each other or miss a first sighting that would occur at 20 Hz:

1. **Conservative kinematic wake-up horizon:** Before taking a quiet step of duration `Δt_quiet`, compute the maximum distance any two hostile units could close during that step:
   `d_wake(Δt_quiet) = d_max_interaction + 2 × v_max × Δt_quiet + margin`
   where `d_max_interaction` is the maximum spotting, acoustic/voice, indirect-fire, or sensor trigger range across living units in the battle, and `v_max` is the maximum possible unit speed (including downhill/road caps or air speed).
   - Evaluate minimum hostile distance cheaply using per-group or per-faction bounding circles (or the coarse spatial grid from [ADR 0012](0012-world-scale-and-terrain-resolution.md)).
   - Whenever minimum hostile distance `≤ d_wake(Δt_quiet)`, step down to the next finer regime (`60 s → 10 s → 1 s → 0.05 s`) *before* any hostile pair can enter actual spotting or weapon range.
2. **Deterministic scheduled wake-up queue:** Maintain a min-heap ordered by `(wake_tick: u64, event_kind, entity_id)` for discrete future events:
   - Pending contact report delivery ticks (`deliver_tick`),
   - Unit routine completions (eating, drinking, medical care, planned rest/watch rotation),
   - Scripted scenario orders, reinforcements, or weather/day-night phase shifts,
   - Battle `time_limit` expiry.
   A quiet step clamps `Δt_quiet` (stepping down to the largest fitting regime multiple or single ticks) so it never overshoots the earliest scheduled `wake_tick`.
3. **Contact → Quiet hysteresis:** Return from Contact (`0.05 s`) to Tactical quiet (`1.0 s`) only after all contact conditions remain clear for a fixed cooldown (e.g., `200` base ticks = `10 s`, aligned with `memory_expiry_ticks`), preventing regime oscillation at the edge of spotting range.
4. **UI auto-pause hooks (presentation only):** Optional player settings ("Pause on first contact", "Pause on casualty", "Drop speed to 1× on contact") inspect published snapshot flags in TypeScript and issue a normal Worker `pause` / speed change; they never feed back into Rust stepping rules.

### 3. Determinism across regime switches

Five invariants guarantee reproducible simulation across playback speeds and regime switches:

1. **Playback-speed invariance:** Regime transitions depend exclusively on deterministic Rust state (`base_tick`, unit positions/bounds, threat memories, event queue, hysteresis counter). Running the same scenario and seed at `1×`, `60×`, `600×`, or headless native executes the exact same sequence of Contact and Quiet steps and produces **bit-identical outcomes**.
2. **RNG neutrality in Quiet:** Quiet steps consume zero draws from `Battle.rng` (or, if future non-combat stochastic events occur during Quiet, draw from an independent deterministic hash of `(seed, base_tick, entity_id)`). Entering Contact therefore starts from an identical RNG state regardless of quiet duration.
3. **Exact multi-tick integration:** Sustainment, exertion, and sleep-debt updates integrate analytically over `Δt = ticks as f64 * BASE_STEP` (using closed-form or fixed-precision integer micro-units where needed) so `20 × 0.05 s` and `1 × 1.0 s` do not diverge through repeated rounding.
4. **Forced-20Hz reference oracle (native tests):** Because Quiet always steps down to Contact strictly outside `d_max_interaction`, native Rust tests in `crates/sim-core` can run multi-hour march-to-contact scenarios under both adaptive regimes and forced 20 Hz, verifying matching first-sighting timing, combat engagement, and sustainment trajectories within tight bounds.
5. **Decoupled snapshot cadence:** During high time compression, the Worker still publishes snapshots to the main thread at ~10 Hz wall clock (plus immediately on regime change to Contact or terminal result) rather than emitting snapshots per simulated second, keeping Worker ↔ UI messaging bounded.

### 4. Real-world rates for food, water, exertion, and sleep debt

Sustainment should support two explicit, data-driven **rate profiles** (selected by scenario/mode in `TUNING` / scenario metadata) so existing short Skirmish tests and baseline fingerprints remain untouched while multi-day scenarios use physically grounded human rates:

- **Skirmish-compressed profile (existing default for short sandbox battles):** Preserves today's `0.5/s` nutrition and `1.0/s` hydration rates ([INVENTORY.md](../../INVENTORY.md)) so 3–10 minute skirmishes exercise rationing without breaking existing tests or fingerprints.
  - **Retired (11 December 2026, owner-approved):** the 1914 scenarios run up to 30 minutes, and with the ADR 0023 shortage drain these rates wore every soldier down to the sustainment floor mid-battle. Battles now drain at the combat rates below (resting rate × 2.5: food `0.00145/s`, water `0.0029/s`); outcome fingerprints were refreshed.
- **Operational real-time profile (for multi-day sequences):** Anchored to real-world dismounted infantry physiology carrying ~10–25 kg equipment in temperate conditions (all numbers remain provisional starting points until playtested):

| Need / State | Physical reference | Proposed baseline rate (0–100 scale or hours) | Activity / condition scaling | Recovery & tactical effect |
| --- | --- | --- | --- | --- |
| **Food (nutrition)** | ~2,200 kcal/day resting; ~3,500–4,500 kcal/day active march/combat; 1 field ration ≈ 1,200–1,500 kcal (~3/day). | Resting drain `~0.00058 / s` (~50 pts / 24 h; empty after ~48 h fasting at rest, ~24–30 h active). | `1.0×` rest, `1.6–2.0×` marching (scaled by `load_factor`), `2.5×` combat. | Eating 1 ration takes ~10–15 min out of contact, restores `+35–40` pts. Low nutrition reduces stamina recovery, max speed, and long-term exertion tolerance. |
| **Water (hydration)** | ~2.5–3.0 L/day resting; ~4–6 L/day marching under load; 0.5–1.0 L per canteen. | Moderate drain `~0.00116 / s` (~100 pts / 24 h without drinking). | `0.6×` rest, `1.5–2.2×` marching/load, `2.5×` combat (hook for future ambient temperature multiplier). | Drinking 0.5 L takes ~1–2 min (or brief halt), restores `+15–20` pts. Dehydration (`< 50`, severe `< 25`) degrades speed, stamina cap, and **shooter marksmanship** (ADR 0009 multiplier). |
| **Exertion (acute stamina + chronic fatigue)** | Acute breath/heart-rate fatigue builds over minutes of sprinting, uphill climbs, or combat; chronic muscular fatigue builds over hours of marching. | Acute exertion `0–100`: builds `+0.15–0.40 / s` under heavy march/climb/combat; recovers `-0.08–0.15 / s` at halt. Chronic fatigue builds slowly during sustained high exertion (`~4–8 pts / hr`). | Scaled by terrain grade (`map.rs`), surface (`Mud`), and `load_factor`. | High acute exertion slows movement and increases **ADR 0009 shooter-term dispersion** (elevated breathing/pulse). Chronic fatigue caps acute recovery until prolonged rest/sleep. |
| **Sleep debt (circadian / cognitive fatigue)** | Humans need ~7–8 h sleep / 24 h; noticeable vigilance loss > 16–18 h awake; severe impairment > 24–36 h; breakdown > 48–72 h. | `sleep_debt_hours` accrues at `+0.5 hr_debt / hr_awake` (`+8 h` debt after 16 h awake; `+12 h` after 24 h). | Extra cognitive stress during active combat/night watch (`1.2–1.5×` accrual). | Uninterrupted sleep recovers `-1.0 hr_debt / hr_asleep` (bivouac/interrupted rest `0.6–0.7×`). High sleep debt degrades **spotting range**, **decision cadence**, **contact-report accuracy/delay**, and **ADR 0009 marksmanship**. |

**Doctrine interaction:** Real-world rates create authentic operational doctrine choices — march pace vs. exertion, scheduled halts to eat/drink, rotating security pickets vs. unit-wide rest during night hours, and carrying extra water/rations vs. `load_factor` mobility penalties.

## Consequences

- Multi-day scenarios compress hours of quiet marching or night bivouac into seconds of wall time while preserving full 20 Hz fidelity and deterministic outcomes during combat.
- Playback speed (`1×`–`600×`) stays strictly decoupled from simulation physics and outcomes.
- Existing 10-minute Skirmish tests and outcome fingerprints remain unchanged when the skirmish-compressed sustainment profile stays active for legacy/short skirmish scenarios; introducing operational profiles and new fatigue/sleep states requires a future scenario schema revision (Checkpoint 2) and doctrine review (Checkpoint 3).

## Open Questions

1. **Long-range threats in `d_wake`:** When indirect artillery (`10 km`) or aircraft (`150 m/s`) exist alongside infantry, computing a single global `d_wake` from the fastest/longest-range unit on the map could prevent Operational quiet whenever an artillery battery is deployed. Should `d_wake` be computed **per hostile pair / weapon capability** (or by keeping sleeping units in Quiet while only active fire/air corridors step at high frequency)?
2. **Per-region vs. global stepping:** Is a single global regime simpler and safer for determinism, or will division-scale multi-day battles eventually require per-group / per-sector multi-rate stepping so a minor outpost skirmish does not force a distant resting brigade to run at 20 Hz?
3. **Day/night cycle and illumination:** Multi-day sequences naturally cross nightfall, which strongly affects spotting range and sleep schedules. Should illumination curves be designed together with ADR 0013 before implementing operational time compression?
4. **Replay seeking:** Should multi-day playback support scrubbing backward via periodic deterministic state checkpoints (e.g., every 5–15 simulated minutes)?
5. **Timed item actions:** Real-world eating/bandaging/resting have durations (`minutes`), whereas current `INVENTORY.md` specifies instantaneous single-tick actions. How should timed actions interact with interruption under fire?
