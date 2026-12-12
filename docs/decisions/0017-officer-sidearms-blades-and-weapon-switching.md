# ADR 0017: Officer Sidearms, Blades, and Weapon Switching

- **Status:** Accepted (approved 2026-11-29, with the §8 physical-dimension revision requested by the owner)
- **Target phase:** Sprint D Phase 16 ([docs/sprints/SPRINT_D.md](../sprints/SPRINT_D.md))
- **Amends:** the hand-set `reach_m` values of [ADR 0015](0015-melee-and-the-bayonet-charge.md) §1/§11 and [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md) §5 (see §8)
- **Related:** [ADR 0015](0015-melee-and-the-bayonet-charge.md), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0007](0007-agent-workflow-and-human-checkpoints.md), [ASSETS.md](../../ASSETS.md), [INVENTORY.md](../../INVENTORY.md)

## Context

On 29 November 2026 the project owner added officer equipment to Sprint D, which had listed "officer sidearms and sabres" as out of scope:

- Three pistols: the French **Modèle 1892** revolver, the German **Mauser C96**, and the **C96 "Red 9"** (9 mm Parabellum).
- Officer blades: the French **sabre M1882** and the German **Degen 1889**.
- Matching officer sprites ([ASSETS.md](../../ASSETS.md)), whose frames show a pistol in hand *or* a drawn sabre, never both at once.

The Red 9 entered German service in 1916. The owner approved it for the August 1914 scenario as a **deliberate anachronism**.

The engine holds one weapon. Melee comes from that weapon's butt stroke or a fixed bayonet (ADR 0015). An officer who carries both a pistol and a sabre needs a ready-weapon choice and a timed switch, and it must not change any legacy behaviour.

## Decision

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
| `sabre-1882` | French infantry officer's sabre (dimensions in §8): one-handed cut, `strike 0.9 s, damage 45, attack 1.1, defence 1.1`; `draw 1.0 s`, `sheathe 1.5 s` |
| `degen-1889` | German infantry officer's sword (dimensions in §8): one-handed cut, `strike 0.9 s, damage 42, attack 1.1, defence 1.05`; `draw 1.0 s`, `sheathe 1.5 s` |
| `fr-officer-1914` | As `fr-infantry-1914` except `discipline 0.8` (steadier) and `conspicuity 1.3` (dark tunic, red kepi with gold braid); loadout `m1892-revolver`, 24 rounds, `sabre-1882`, field dressing, ration ×1, water ×1 |
| `de-officer-1914` | As `de-infantry-1914` except `discipline 0.8` and `conspicuity 1.05`; loadout `c96`, 40 rounds, `degen-1889`, field dressing, ration ×1, water ×1 |

Reach is no longer set by hand. It is derived from real weapon lengths (§8): the Lebel with its épée bayonet narrowly outreaches the Gewehr 98 with the long Seitengewehr 98, and both outreach the officers' blades.

Pistol masses and lengths, and all rifle, bayonet and blade dimensions, are taken from the sources in §8. Ballistic and tuning values (damage, MOA, cooldowns, contest factors) remain provisional gameplay calibration.

### 6. Scenario use (Phase 17)

The French lieutenant uses `fr-officer-1914`. The German Zug leader uses `de-officer-1914` with a scenario loadout override: the Red 9 and 9 mm rounds in place of the C96. Officers are their groups' designated leaders, so leadership, leader-loss shock, and the leader's charge all work through the existing systems.

### 7. Presentation boundary

Command poses on the officer sheet (binoculars, point, whistle, hand on holster) are **presentation only**. Phase 18 picks them from snapshot state, for example a leader with no target or a leader whose group is charging, and they never affect gameplay. The wire fields Phase 18 needs (ready weapon, reload in progress, last shot) are defined in Phase 18, with the 72-byte compact stride preserved or any change called out.

### 8. Physical dimensions and derived reach (owner revision, 29 November 2026)

Weapons record their real dimensions, and melee reach is **computed** from them and the soldier's body, so a longer weapon reaches further. The same length and bulk data are kept for future terrain collision.

**Data**

- `ItemSpec` gains `length_mm` and `width_mm`. `width_mm` is the largest cross-section ("bulk"), for example a stock's depth or a pistol's height with its grip. Both are reserved for future terrain and weapon collision and unused by gameplay until then. `mass` is the mass **as carried** (blades and bayonets with their scabbards); bare masses are listed below for reference.
- `BayonetSpec` gains `blade_length_mm`, `overall_length_mm`, and `projection_mm`, the distance its tip extends past the muzzle when fixed (≈ the blade length).
- `BladeSpec` gains `blade_length_mm` and `overall_length_mm`.
- `MeleeSpec.reach_m` is replaced by `grip: Grip` (`TwoHandThrust`, `ButtStroke`, `OneHandCut`). Strike timing, damage, attack and defence stay as before.
- `UnitSpec` gains provisional body geometry: `shoulder_offset_m` (0.20) and `arm_length_m` (0.65, shoulder to grip, for a ~1.70 m adult).

**Reach** (edge-to-edge, as ADR 0015 §1: the tip distance from the attacker's body centre minus its `body_radius`)

| Grip | Tip distance from the attacker's centre |
| --- | --- |
| `TwoHandThrust` (rifle with bayonet) | `rifle_length + projection − rear_grip_from_butt + two_hand_extension + lunge` |
| `ButtStroke` (rifle, no bayonet) | `shoulder_offset + arm_length + butt_stroke_fraction × rifle_length` |
| `OneHandCut` (sabre or sword) | `shoulder_offset + arm_length + blade_length + guard_to_hand + lunge` |

The kinematic constants are provisional, `// Provisional` in `MELEE`: `rear_grip_from_butt 0.25 m`, `two_hand_extension 0.35 m`, `lunge 0.30 m`, `butt_stroke_fraction 0.25`, `guard_to_hand 0.05 m`.

**Dimensions used** (length data from the sources below; `width_mm` values are estimates marked †)

| Item | Overall length | Blade / projection | Mass (bare / as carried) | Width † | Derived edge reach |
| --- | ---: | ---: | --- | ---: | ---: |
| `lebel-1886` (Mle 1886/93) | 1,303 mm | — | 4.24 kg | 130 mm | butt stroke 0.93 m |
| `lebel-bayonet` (épée Mle 1886, "Rosalie") | 640 mm † | blade 520 mm; projection 520 mm | 0.40 kg / 0.62 kg † | 25 mm | with the Lebel: **1.97 m** (1,823 mm fixed) |
| `gewehr-98` | 1,250 mm | — | 4.09 kg | 130 mm | butt stroke 0.91 m |
| `sg-98-bayonet` (long Seitengewehr 98; owner's choice, 29 November 2026) | 650 mm | blade 520 mm; projection 520 mm | 0.45 kg † / 0.75 kg † | 30 mm | with the G98: **1.92 m** (1,770 mm fixed) |
| `sabre-1882` | 1,000 mm | blade 850 mm | 0.78 kg / 1.11 kg | 120 mm | **1.80 m** |
| `degen-1889` | 960 mm | blade 820 mm | 0.80 kg † / 1.10 kg † | 110 mm | **1.77 m** |
| `m1892-revolver` | 240 mm | barrel 114 mm | 0.84 kg | 140 mm | no melee |
| `c96` / `c96-red9` | 312 mm | barrel 140 mm | 1.13 kg | 150 mm | no melee |

† estimate: no weight was found for the Degen 1889, and widths and scabbard masses are approximate. Values are checked and replaced as better sources are found; any change is a data edit plus a doctrine-report note.

**Calibration note:** the owner chose the long Seitengewehr 98 (520 mm blade) over the S98/05 (370 mm, which would give the G98 a 1.77 m reach). With it, the Lebel and Rosalie (1.97 m) outreach the Gewehr 98 (1.92 m) by only about 5 cm, and both outreach the officers' blades (1.77–1.80 m).

**Sources** (dealer and auction listings vary by example; ranges were reduced to a representative value):

- Lebel Mle 1886/93 length 1,303 mm and mass 4.24 kg; épée bayonet about 52 cm: [Wikipedia](https://en.wikipedia.org/wiki/Lebel_Model_1886_rifle), [modernfirearms.net](https://modernfirearms.net/rifle/repeating-rifle/fr/lebel-e.html), [HBSA](https://hbsa-uk.org/lebel-1886-m93/). Rifle plus bayonet 1,827 mm: [Great War Forum](https://www.greatwarforum.org/topic/290379-charger-laoding-rifle-lee-enfield/).
- Gewehr 98 length 1,250 mm and mass 4.09 kg: [IMFDB](https://www.imfdb.org/wiki/Mauser_Gewehr_1898). Seitengewehr 98 (long) 650 mm overall and about 52 cm blade; rifle plus bayonet about 1,772 mm: [Wikipedia (Seitengewehr 98)](https://en.wikipedia.org/wiki/Seitengewehr_98), [Great War Forum](https://www.greatwarforum.org/topic/290379-charger-laoding-rifle-lee-enfield/).
- Sabre M1882 blade about 83–89 cm, overall about 97–103 cm, 780 g bare and 1,113 g with scabbard: [Proantic (1903 example)](https://www.proantic.com/en/1770458-french-infantry-officer039s-saber-model-1882-france-dated-1903.html), [Drouot](https://drouot.com/en/l/25711467-).
- Degen 1889 blade about 31–34 in and overall about 36–39.6 in (no weight found): [IMA listing](https://www.ima-usa.com/products/original-imperial-german-wwi-model-1889-prussian-infantry-officer-sword-with-scabbard-by-alcoso-of-solingen), [Bygone Blades](https://bygoneblades.com/buy-german-imperial-army-officers-sword-m1889).
- Modèle 1892 revolver 240 mm, 0.84–0.85 kg, barrel 114–115 mm: [Wikipedia](https://en.wikipedia.org/wiki/Mod%C3%A8le_1892_revolver), [HBSA](https://hbsa-uk.org/french-model-1892-revolver-8mm), [ww2db](https://ww2db.com/weapon.php?q=a268).
- Mauser C96 (pre-1919, 140 mm barrel) 312 mm and 1.13 kg; Red 9 variant: [Wikipedia](https://wikipedia.com/wiki/Red_9), [IMFDB](https://imfdb.org/wiki/Mauser_C96).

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

- Whether officers should carry binoculars with a gameplay effect, for example a longer spotting range while stationary. Not proposed; the frames stay cosmetic. **Resolved by [ADR 0028](0028-1914-sidearms-carbine-binoculars-and-ncos.md)**, which also makes the Pistole 08 the default German sidearm.
- Whether a soldier should drop an empty pistol and draw the sabre automatically under `never`. Not proposed.
- A source for the Degen 1889's weight, and measured widths for all items, before collision uses them.
