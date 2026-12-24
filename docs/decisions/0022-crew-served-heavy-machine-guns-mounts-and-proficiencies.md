# ADR 0022: Crew-Served Heavy Machine Guns, Real Mounts, Malfunctions, and Weapon Proficiencies

- **Status:** Accepted (approved 2026-12-04; Q1 = Yes, Q2 = Yes). Amended 2026-12-05: §7 group movement orders carry the gun (owner decision). Amended 2026-12-24: §3 and §7, who mans a gun and how it moves (#171, #172, #175, #176, #178); §1 and §6, how a gun keeps to an area order and how often the St-Étienne cools (#174, #179).
- **Target phase:** Sprint F Phase 29 (simulation & presentation) & Phase 31 (schema v7 portability & Map Maker authoring)
- **Related:** [ARCHITECTURE.md](../../ARCHITECTURE.md), [INVENTORY.md](../../INVENTORY.md), [ADR 0002](0002-base-materials-and-custom-loadouts.md), [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md), [ADR 0021](0021-officer-mode-v1-and-voice-attenuation.md), [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md)

## Context

August 1914 heavy machine guns were not abstract multi-HP "MG squad" counters; they were heavy, crew-served physical pieces mounted on sleds or tripods that reshaped open-field tactics through sustained grazing beaten-zone fire, crew attrition, overheating, jams, and vulnerability to flanking capture.

Modeling them accurately requires separating **physical emplaced equipment** from **individual soldiers** while keeping base materials game-wide in Rust ([ADR 0002](0002-base-materials-and-custom-loadouts.md)) and reusing Sprint E's `AimTarget::BeatenZone` and 3D `ballistics::trace_shot` pipelines without growing `battle.rs`, `combat.rs`, or `item_actions.rs`.

## Decision

### 1. Game-wide emplaced weapon & mount catalog (`MountSpec`)

Add static `MountSpec` definitions to `crates/sim-core/src/mounts/spec.rs` (exposed in `Catalog.emplaced_weapons`, referenced by string ID on scenario placements):

| Parameter | German **MG 08** (`mg-08`) | French **St-Étienne Mle 1907** (`st-etienne-1907`) | Notes |
| --- | ---: | ---: | --- |
| Mount | *Schlitten 08* sled | Mle 1907 tripod | Physical mount properties |
| Total mass (gun + mount) | `62.0 kg` | `51.0 kg` | Sourced mass scale; provisional drag factors |
| Ammo item / feed | `792-mauser`, `250`-round belt | `8mm-lebel`, `24`-round strip | Reuses existing 1914 ammo IDs |
| Effective / max range | `800 m` / `1,200 m` | `700 m` / `1,100 m` | Provisional tactical scale |
| Burst size / cycle | `6` rounds / `0.70 s` | `5` rounds / `0.80 s` | Sustained burst cadence (`~250–300` rpm eff.) |
| Dispersion (mechanical) | `3.5 MOA` (sled stability) | `4.5 MOA` (tripod) | Combined with gunner marksmanship & proficiency |
| Muzzle / gunner silhouette | `0.45 m` (prone sled) | `0.70 m` (low tripod) | Gunner inherits low posture protection. Amended by [ADR 0027](0027-fitted-cover-postures-and-ducking.md): the gunner's eye is at the sights, muzzle + 0.10 m (MG 08 0.55 m, St-Étienne 0.80 m), and he ducks below them while the gun cannot fire |
| Traverse half-arc | `±25°` (`50°` cone) | `±30°` (`60°` cone) | Targets outside arc require `Pivoting` |
| Reload (solo / with loader) | `7.5 s` / `4.5 s` | `3.5 s` / `2.0 s` | Frequent 24-round strips make loader vital on St-Étienne |
| Cooling & heat / burst | Water-cooled (`+2.5` heat / burst, `-3.0`/s cool) | Air-cooled (`+6.5` heat / burst since 24 December 2026, `+10.0` before; `-1.8`/s cool, `4.0 s` pause at `heat >= 95`) | Provisional `0..=100` heat scale calibrated in Phase 29 `mg-study` |
| Jam chance (cool / hot ≥ 70) | `0.2%` / `1.2%` per burst | `1.5%` / `8.0%` per burst | Captures MG 08 reliability vs. St-Étienne friction |
| Clear jam (trained only) | `3.5 s` | `6.0 s` | Untrained soldiers **cannot** clear jams |
| Setup / Pack / Pivot | `6.0 s` / `5.0 s` / `4.0 s` | `5.0 s` / `4.0 s` / `3.5 s` | Trained times; untrained × `1.8` |
| Drag speed (1 / 2+ crew) | `0.35×` / `0.65×` | `0.40×` / `0.72×` | Multiplies soldier base speed along normal routes |

> All ballistic, cooling, jam, and timing constants above are marked `// Provisional` gameplay calibration and remain data-driven in `MountSpec`.

### 2. Emplaced mount entity & state machine (`crates/sim-core/src/mounts/`)

Scenarios may place zero or more `EmplacedWeaponPlacement`s (`#[serde(default)]`, empty in all existing scenarios for **zero overhead** when unused):

```rust
pub struct EmplacedWeaponPlacement {
    pub id: u32,
    pub definition_id: String,
    pub position: Point,
    pub facing_rad: f64,
    pub initial_state: MountStateKind, // Emplaced | Packed
    pub initial_faction: Option<u32>,
    pub ammo_rounds: u32,
    pub assigned_group: Option<u32>,
}
```

Runtime mount states (`MountState`):
- `Emplaced`: ready to fire inside `[facing_rad - half_arc, facing_rad + half_arc]` when a combat-effective gunner is seated (`distance <= 1.2 m`), weapon is loaded and not jammed.
- `Pivoting { target_facing_rad, ready_tick }`: re-orienting the sled/tripod mid-combat toward a new sector or flank; cannot fire while pivoting.
- `Packing { ready_tick }` → `Packed`: stowed for dragging/carrying by assigned crew along normal `navigation.rs` routes (`Packed` mounts move with their `Gunner` carrier).
- `SettingUp { target_facing_rad, ready_tick }`: unpacking into `Emplaced`.
- `Jammed { clearing_until_tick: Option<u32> }`: orthogonal malfunction flag (or state) halting fire until a **trained** gunner completes the jam-clear action.

### 3. Individual crewmen, replacement, and enemy capture

- **Ordinary soldiers:** Crewmen are standard `Unit`s (`Gunner`, `Loader`, `Bearer`), subject to normal ballistics, morale, wounds (ADR 0023), and personal weapons (e.g. pistol or rifle slung while crewing; if abandoned/overrun, they fight normally).
- **Dynamic crew assignment (`mounts/crew/`):**
  - Each tick (or when a crew slot vacates), an owned or unclaimed mount looks for combat-effective nearby soldiers (`<= 6.0 m` for assigned group, `<= 2.5 m` for opportunistic takeover) sorted by: (1) `HeavyMg` proficiency, (2) same `assigned_group`, (3) proximity, (4) ascending unit ID.
  - When a `Gunner` becomes `Incapacitated` (WIA), `Killed` (KIA), `Broken`, `Surrendered`, or `Fled`, the `Loader` (or next eligible soldier) steps onto the gun with a `1.5 s` takeover delay.
  - **Enemy capture & turning:** When no living non-broken defender remains within `2.5 m` of a mount and a combat-effective enemy soldier moves within `2.5 m` (under orders or opportunistic doctrine), the enemy claims the mount, triggers `Pivoting` toward its own facing/threat direction, and can fire the captured gun using the mount's remaining ammo pool (subject to proficiency penalties if untrained!).
- **Who mans a gun (amendment, 24 December 2026):**
  - **A gun that cannot fire holds nobody but its own squad (#172).** Nobody takes over a gun without rounds for it, or a jammed one he is not trained to clear. Men of another squad leave it once it is out of action.
  - **A captured gun takes two men (#172).** The rest of their squad goes on. A squad leader sends a man instead of going himself.
  - **Idle infantry take over a gun left without a crew (#178, owner decision).** Once a second, a working gun that had a crew looks for a man of its side within `30 m` (`VOLUNTEER_RADIUS_M`, provisional) who is unhurt, holding his ground, and has no enemy to fight, no way to go and no fire on him. Trained men go first; an untrained leader stays with his men. A squad ordered away from its gun does not go back to it this way.
  - **A trained loader relieves an untrained gunner** who reached the gun first, between bursts, with the usual takeover delay.
  - **Every crewman has his own place (#176),** as the squad templates set them out. One within `1.1 m` of it stays put; one on his way goes to within `0.3 m`.

### 4. Per-soldier weapon proficiencies (`WeaponProficiency`)

Add `proficiencies: Vec<WeaponProficiency>` (default empty; `UnitSpec.default_proficiencies` supplies unit-type defaults such as `de-mg-crew-1914` / `fr-mg-crew-1914`, while `UnitPlacement.proficiencies` allows per-soldier overrides in schema v7):

```rust
pub enum WeaponProficiency {
    HeavyMg,
    // Extensible for future eras: LightMg, Mortar, AntiTank, FieldGun
}
```

- **Trained (`has(HeavyMg)`):** `1.0×` cadence, reload, dispersion, setup/pack/pivot, and **may clear jams**.
- **Untrained (`!has(HeavyMg)`):** `0.5×` fire rate (double cycle), `2.0×` reload time, `1.6×` dispersion, `1.8×` setup/pack/pivot time, and **cannot clear jams** (weapon remains jammed until a trained soldier crews it).

### 5. Firing, grazing beaten zones, and fog-of-war privacy

- Every round in a heavy MG burst executes sequentially through existing `ballistics::trace_shot` with deterministic RNG and near-miss suppression collection (producing authentic grazing beaten zones and heavy pinning shock across open fields and hedgerows!).
- Supports both seen enemies inside the traverse arc (automatic) and ordered `AimTarget::BeatenZone` fire lanes (Officer Mode / standing plans), obeying the exact same `aim::safety` known-friendly reticence and `FireCompliance` gate ([ADR 0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md)).
  - **Fix (6 December 2026, Sprint G Phase 35):** the muzzle-obstruction check for an ordered beaten zone uses the mount's `muzzle_height`, the height its rounds are traced from (`aim::muzzle_clear_from`). It used the gunner's body posture, so a gun behind a parapet lower than its muzzle refused to fire whenever its gunner lay prone, although its rounds would have cleared.
- **Fog of war (`EmplacedWeaponSnapshot`):** Non-omniscient viewers see own-faction mounts and enemy mounts that are directly visible (`map::detectable_t` or crew visible) or recently revealed by muzzle fire; unspotted enemy mounts never leak into the compact frame's `mounts_json` or `Snapshot.emplaced_weapons`.

### 6. Officer Mode integration

Extend `OrderPayload` with mount-aware squad orders:
- `OrientEmplaced { mount_id, target_point }` (pivots mount toward new firing sector and locks that sector facing against automatic direct-fire repivoting until canceled, captured, or superseded by `FireOnBeatenZone`).
- `RelocateEmplaced { mount_id, destination, facing_rad }` (packs, drags with crew, sets up facing `facing_rad`, and locks the ordered sector facing).
- Existing `FireOnBeatenZone` issued to a group with an emplaced MG automatically pivots (if needed) and lays grazing MG bursts across the target zone.
- **Keeping to an area order (#174, amendment, 24 December 2026, `mounts/zone.rs`):**
  - A crew under fire answers first, and now turns the gun if the men firing on it are outside its arc. It goes back to its area once nobody has fired on it for `10 s` (provisional).
  - After `75 s` (provisional) ready to fire with no enemy seen in the area or within `15 m` of it, by the crew's own eyes or by word that reached them, the gun goes quiet. It then takes ordinary targets, as a gun without an order does, and it fires on the area again as soon as an enemy is seen there.
  - Every new order to fire on an area starts at once, one that repeats the last included.
- **The St-Étienne waits to cool half as long (#179, owner decision, 23 December 2026):** each burst heats it by `6.5`, not `10`. A shorter pause does not do it: the barrel hardly cools in it, so the next burst overheats the gun again.

### 7. Group movement orders carry the gun (amendment, 2026-12-05)

A squad that owns an MG moves as one apparatus: gun, crew, and riflemen together. Group orders map onto each MG whose `assigned_group` is the ordered group (`mounts/group_move.rs`):

| Group order | Effect on the group's MG |
| --- | --- |
| `MoveAdvance { destination }`, `Hold { position: Some(p) }` | Relocates to the destination: pack → drag with crew → set up, facing the direction of travel. |
| `Hold { position: None }` | Stays. A packed or packing gun sets up where it stands, keeping its facing. |
| `CancelOrder` | Clears gun orders. A packed or packing gun sets up where it stands (a gun is never left stranded packed). |
| `AssaultCharge`, `FallBackRally` | Unchanged: on a charge the crew stays on the gun as fire support; on a fall back the crew leaves it. |

- **Squad keeps pace with the gun:** while a group-ordered relocation is in progress, group members who are not crewing the gun move no faster than the gun's drag speed, and wait whenever they are more than `6 m` (provisional `PACE_LEAD_M`) closer to the destination than the gun. A single-gun `RelocateEmplaced` order does not pace the squad.
- **Facing after a group move (owner decision, 21 December 2026):** a group move or `Hold { position }` no longer locks the gun's facing, and releases a lock left by an earlier order. The gun sets up facing the direction of travel, and its crew then turns it onto enemies outside the arc as an unordered gun does. While the gun still has to pack up and leave, it does not turn first. Only `OrientEmplaced` and `RelocateEmplaced`, which name a facing, lock it.
- **Orders to where the gun already stands (#78, 21 December 2026):** an emplaced gun within `1.2 m` (`RELOCATE_ARRIVAL_M`) of its destination does not pack up, and the order completes. After a group order it keeps its facing. After `RelocateEmplaced` it turns to the ordered facing where it stands.
- **Orders the crew cannot start yet (#77, #85, 21 December 2026):** a relocation ordered while the gun is setting up is carried out: the crew stops at once (owner decision) and packs up again only what it had set up, so packing takes the same share of its full time as set-up had reached. An order given while the gunner is away from an emplaced gun waits until he reaches it. The newest order wins: `FireOnBeatenZone` also drops an `OrientEmplaced` still waiting.
- **Who must receive an order that names a gun (#86, 21 December 2026):** `OrientEmplaced` and `RelocateEmplaced` move the gun only when the squad that owns it, or one of its crew, received the order. A nearby-voice order counts for a crew member who heard it.
- **A packed gun without orders sets up (#171, 24 December 2026):** where it stands, once its gunner is holding or fighting there, facing a known threat or else its placed facing.
- **The crew drags together (#175, 24 December 2026):** crewmen under fire rush and go down with the gunner, not each to his own beat, and one who has fallen more than `2.5 m` behind walks at his own pace until he has caught up.
- **Future order types:** assault move, smart move, retreat with the gun, and dismount are separate later order payloads; each adds one row to the mapping above rather than a new state machine.

## Consequences

- **Positive:** German MG 08 and French St-Étienne Mle 1907 feel historically distinct without hardcoding era scripts; crew losses, flanking, capture, and training immediately matter; zero overhead when `scenario.emplaced_weapons.is_empty()`.
- **Trade-offs:** Multi-round bursts increase `trace_shot` calls per firing MG (`~6` traces/cycle vs. `1` for a rifle), which stays well within native/WASM budgets for 2–6 MGs on a 384 × 256 map because `trace_shot` uses the 8×8 coarse height/obstacle chunk cache (ADR 0012 §4) and zero heap allocations.

## Open Questions

1. **Dedicated crew unit definitions vs. rifleman + proficiency tag:** Should we add lightweight `fr-mg-crew-1914` and `de-mg-crew-1914` catalog unit definitions (pistol + ammo belts/strips + `default_proficiencies: [HeavyMg]`), while STILL allowing any rifleman to carry a `proficiencies: [HeavyMg]` override or step onto a gun untrained? *(Recommended: **yes** — clean ergonomics in Map Maker/scenarios while keeping proficiency 100% trait-based.)*
2. **St-Étienne Mle 1907 overheating meltdown vs. jam spike:** Should hitting `heat == 100` force a mandatory `5 s` cool-down pause in addition to the `8%` hot jam rate, or is the elevated jam probability sufficient? *(Recommended: **`heat >= 95` triggers a brief `4 s` forced cooling pause** on air-cooled MGs while water-cooled MG 08 steams without pausing unless jammed.)*

## Amendment: a gun in vegetation (24 December 2026)

Whether vegetation hides an enemy gun from the viewer (§5) was judged on a line to the observer's own eye height above the gun's position. It is now judged on the line to the gun's muzzle, as its line of sight already was. Presentation only. Test: `mounts/snapshot_tests.rs`, `a_gun_in_brush_is_seen_by_its_own_height_not_by_the_observers`.

## Amendment: a manned gun is concealed until it fires (24 December 2026)

A viewer saw an enemy gun (§5) as soon as one of his men had a clear line to it, with no time needed to spot it. At *La Ferté* a German player saw the French St-Étienne from the first second, although it lies concealed and first fires at 258 s. The owner chose that a manned enemy gun is shown only once it has fired its first round; after that §5 applies as before. Its crew are spotted like any other soldiers. An unmanned gun, and the viewer's own guns, are shown as before. Presentation only. Test: `mounts/snapshot_tests.rs`, `a_manned_enemy_gun_is_shown_only_once_it_has_fired`.
