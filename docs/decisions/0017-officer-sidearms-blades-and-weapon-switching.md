# ADR 0017: Officer Sidearms, Blades, and Weapon Switching

- **Status:** Proposed
- **Target phase:** Sprint D Phase 16 ([docs/sprints/SPRINT_D.md](../sprints/SPRINT_D.md))
- **Related:** [ADR 0015](0015-melee-and-the-bayonet-charge.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ASSETS.md](../../ASSETS.md), [INVENTORY.md](../../INVENTORY.md)

## Context

On 29 November 2026 the project owner added officer equipment to Sprint D, which had listed "officer sidearms and sabres" as out of scope:

- Three pistols: the French **Modèle 1892** revolver, the German **Mauser C96**, and the **C96 "Red 9"** (9 mm Parabellum).
- Officer blades: the French **sabre M1882** and the German **Degen 1889**.
- Matching officer sprites ([ASSETS.md](../../ASSETS.md)), whose frames show a pistol in hand *or* a drawn sabre, never both at once.

The Red 9 entered German service in 1916. The owner approved it for the August 1914 scenario as a **deliberate anachronism**.

The engine holds one weapon. Melee comes from that weapon's butt stroke or a fixed bayonet (ADR 0015). An officer who carries both a pistol and a sabre needs a ready-weapon choice and a timed switch, and it must not change any legacy behaviour.

## Decision (Proposed)

### 1. Blades are a new item kind, not a `WeaponSpec`

- `BladeSpec { item, melee: MeleeSpec, draw_seconds, sheathe_seconds }` sits in `definitions/melee.rs` next to `BayonetSpec`, with a `blade_spec(item)` lookup and a new `ItemCategory::Blade`. A blade is worn on the belt: it is a stowed item, it is never auto-equipped into the hands, and it has no ammunition or ranged stats.
- The firearm stays the held weapon (`Inventory::held_weapon_entry`) for capacity and hand accounting.

### 2. Ready weapon and switching

- A new runtime field, `CombatState.drawn_blade: Option<(ItemId, ready_tick)>`, controls which weapon is in use. While a blade is drawn, the pistol counts as holstered: the soldier cannot fire, and its effective melee mode is the blade's `MeleeSpec`. Otherwise melee comes from the existing bayonet or butt-stroke rule. Pistols have **no** melee mode.
- `Action::DrawBlade` and `Action::SheatheBlade` are timed actions on the action cooldown (`draw_seconds` and `sheathe_seconds`), so they obey one action per tick. They are blocked while reloading or while another timed action is in progress.

### 3. When to switch: the `bayonet` doctrine becomes "cold steel" (**doctrine meaning change, needs approval**)

The v5 `bayonet` field (`never | onCharge | fixed`) is reused rather than adding a v6 field. Its meaning widens from "fix a bayonet" to "**use cold steel**":

| Policy | Rifle with a compatible bayonet (unchanged) | Soldier with a blade |
| --- | --- | --- |
| `never` | never fixes | never draws; fights with the firearm only |
| `onCharge` (default) | fixes when a charge starts | draws when a charge starts, and also in melee contact when no round is loaded |
| `fixed` | fixed before battle | drawn before battle; never sheathes |

- Under `onCharge`, a drawn blade is sheathed once the soldier has been out of melee contact, not charging, and without a `Seen` hostile within `charge_distance` for `sheathe_after_seconds` (provisional `5 s`). It can then use the pistol again.
- The Map Maker and Skirmish label becomes "Bayonet / sabre". The JSON field stays `bayonet`, so **no schema bump** is needed. Soldiers with neither a bayonet nor a blade are unaffected, and so are all legacy units.

### 4. Pistol reloading

`Reload::PerRound` (ADR 0016 §3) gains `setup_seconds` (`0` for the Lebel), paid once per reload sequence. It models opening a revolver cylinder and ejecting the empties. `Reload::Clip` covers the C96's 10-round charger. Everything else follows ADR 0016 §3.

### 5. Catalog (all `// Provisional`; recorded in [INVENTORY.md](../../INVENTORY.md) when implemented)

| Entry | Values |
| --- | --- |
| `m1892-revolver` | 0.85 kg, one hand; `range 25`, `max_range 300`, `damage 35`, `dispersion_moa 12`, `cooldown 1.2 s` (double action), `magazine 6`, `Reload::PerRound { seconds: 1.5, setup_seconds: 2.0 }` (open, eject, load one by one, close); ammo `8mm-92` (12 g, 4 mL); no melee |
| `c96` | 1.13 kg, one hand; `range 50`, `max_range 500`, `damage 40`, `dispersion_moa 10`, `cooldown 0.8 s`, `magazine 10`, `Reload::Clip { rounds: 10, seconds: 6.0 }`; ammo `763-mauser` (11 g, 4 mL); no melee |
| `c96-red9` | As `c96` but ammo `9mm-parabellum` (12 g, 4 mL) and `damage 45`. **Anachronistic in 1914** (service from 1916); approved for the Bois-le-Comte scenario on 29 November 2026 |
| `sabre-1882` | French infantry officer's sabre: 1.0 kg / 1.0 L; `MeleeSpec { reach 1.1, strike 0.9 s, damage 45, attack 1.1, defence 1.1 }`; `draw 1.0 s`, `sheathe 1.5 s` |
| `degen-1889` | German infantry officer's sword: 0.95 kg / 1.0 L; `MeleeSpec { reach 1.0, strike 0.9 s, damage 42, attack 1.1, defence 1.05 }`; `draw 1.0 s`, `sheathe 1.5 s` |
| `fr-officer-1914` | As `fr-infantry-1914` except `discipline 0.8` (steadier) and `conspicuity 1.3` (dark tunic, red kepi with gold braid); loadout `m1892-revolver`, 24 rounds, `sabre-1882`, field dressing, ration ×1, water ×1 |
| `de-officer-1914` | As `de-infantry-1914` except `discipline 0.8` and `conspicuity 1.05`; loadout `c96`, 40 rounds, `degen-1889`, field dressing, ration ×1, water ×1 |

The fixed-bayonet reaches (1.6–1.8 m, ADR 0016) outreach both blades. The initiative rule (ADR 0015 §3) therefore favours a rifleman with a fixed bayonet over an officer with a sabre, as it did historically. Blade and pistol dimensions must be checked against sources before the values are final.

### 6. Scenario use (Phase 17)

The French lieutenant uses `fr-officer-1914`. The German Zug leader uses `de-officer-1914` with a scenario loadout override: the Red 9 and 9 mm rounds in place of the C96. Officers are their groups' designated leaders, so leadership, leader-loss shock, and the leader's charge all work through the existing systems.

### 7. Presentation boundary

Command poses on the officer sheet (binoculars, point, whistle, hand on holster) are **presentation only**. Phase 18 picks them from snapshot state, for example a leader with no target or a leader whose group is charging, and they never affect gameplay. The wire fields Phase 18 needs (ready weapon, reload in progress, last shot) are defined in Phase 18, with the 72-byte compact stride preserved or any change called out.

## Consequences

- Officers fight as historical 1914 officers did: pistol at range, sabre drawn for the charge. Riflemen are unchanged.
- One doctrine field now covers both bayonets and blades. This is an explicit meaning change and is approved together with this ADR.
- Legacy content has no blades and its pistols have no `PerRound` setup, so fingerprints and oracles stay unchanged and are verified, not assumed.
- The Red 9 is a documented, deliberate anachronism (see also [ASSETS.md](../../ASSETS.md)).

## Required tests

- Drawing a blade takes `draw_seconds` and blocks other actions.
- A drawn blade prevents firing and supplies the melee mode; sheathing restores the pistol after the quiet period under `onCharge` but never under `fixed`.
- The revolver reload pays `setup_seconds` once and then `seconds` per round, and the C96 reloads 10 rounds by charger. Sustained fire over 60 s differs accordingly.
- A rifleman with a fixed bayonet takes the initiative against an officer's sabre.
- A `never` officer fights in contact with the pistol only and draws nothing.
- Legacy fingerprints unchanged.

## Open Questions

- Whether officers should carry binoculars with a gameplay effect, for example a longer spotting range while stationary. Not proposed; the frames stay cosmetic.
- Whether a soldier should drop an empty pistol and draw the sabre automatically under `never`. Not proposed.
