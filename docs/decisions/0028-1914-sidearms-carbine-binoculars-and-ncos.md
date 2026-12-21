# ADR 0028: 1914 Sidearms, the Berthier Carbine, Field Binoculars, and NCOs

- **Status:** Accepted (plan accepted by the owner 12 December 2026, phase H1 of [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md)). Changes 1914 outcomes: the before/after reports and any `fingerprints.json` update need Checkpoint 3 approval in the H1 PR.
- **Amends:** [ADR 0017](0017-officer-sidearms-blades-and-weapon-switching.md) (default German sidearm; resolves its Open Question 1 on binoculars). Leaves its §1–§7 weapon-switching rules unchanged.
- **Related:** [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md) (MG crews), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) §4a (ranging), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md) (discipline)

## Context

The 1914 catalog armed German officers and MG crews with the Mauser C96, which was private purchase in 1914; the standard issue was the Pistole 08 (Luger) in 9 mm Parabellum. *Bois-le-Comte* gave its German leader the C96 "Red 9", a 1916 contract pistol, as a deliberate anachronism (ADR 0017). Officers spotted no further than their riflemen although they carried field glasses, and squad leaders were plain riflemen.

## Decision

### 1. Pistole 08 is the German default sidearm

- New item and weapon `p08-luger` (877 g, 222 mm, 8-round detachable box, `9mm-parabellum`). Mass and length follow Walter, *The Luger Story*, **not yet checked against the book** (provisional until a page is recorded here).
- `de-officer-1914` and `de-mg-crew-1914` carry it with 24 rounds (three magazines), as the French officer carries 24 revolver rounds.
- A magazine change is modelled as an 8-round `Reload::Clip` in 3.0 s (provisional) into an empty pistol; the existing clip rule already refuses a part-filled magazine.
- Reach, spread and damage are provisional: revolver reach (`range` 25 m, `max_range` 350 m), damage 40, 0.8 s cycle.
- `c96` and `c96-red9` stay in the catalog for custom scenarios. *Bois-le-Comte*'s German leader now uses the officer's default kit, and both German leaders' engagement distances drop from 50 m to 25 m, matched to the P08's reach (the doctrine already capped them at weapon range, so this only removes the Map Maker warning).

### 2. Mousqueton Berthier Mle 1892

- New item and weapon `berthier-1892` (3.05 kg, 945 mm, `8mm-lebel`; confirmed). Its 3-round Mannlicher *en-bloc* clip is a 3-round `Reload::Clip` into a 3-round magazine, so it loads only when empty, as an *en-bloc* clip does. Reload 3.0 s, range 300 m, `max_range` 600 m and 5 MOA are provisional. No bayonet fits it in the catalog.
- No unit carries it by default yet. H2 gives it, provisionally, to French MG crewmen.
- The Karabiner 98AZ is not added: no source arms 1914 German MG crews with carbines.

### 3. Field binoculars

- New item `binoculars-1914` (`Tool`, 500 g, no hands; provisional), carried by `fr-officer-1914` and `de-officer-1914`.
- **Glasses up** (`optics.rs`): a carrier has them up while he can act, did not move last tick, is not pinned, broken or surrendered, is not charging, in melee or routing, and has not fired, thrown or struck within the reveal window. `optics::update` sets this once a tick, first in the perception stage, with no randomness.
- With glasses up his spotting range is 450 m instead of 300 m (provisional). `Unit::spotting_range` gives the observer's range, and every detection check takes it as an argument (`map::detectable_t`), so perception, fog of war and the friendly-fire check all use the same figure; line of sight, vegetation and target conspicuity apply unchanged. The range is not stored in `Body`: that is built for every target in the sight loops and kept in sightings, and an earlier draft that stored it there pushed `detectable_t` out of line and doubled the perception stage. Exposure scoring for cover decisions, and an enemy's sight range estimated from memory, stay at the naked eye.
- **Objectives and guns** (#89, 21 December 2026): glasses that are up also reach objective zones and emplaced guns, with the same range as for soldiers.
- **MG fall of shot:** a burst's strike counts as seen (`GunLay::after_burst`, ADR 0026 §4a) when the gunner sees it **or** a friendly soldier with glasses up sees it from his own eye, within his binocular range of the strike and within effective voice range of the gunner. Voice range is attenuated by the gun's din (ADR 0021), so the observer must stand close to the gun. A whistle cannot carry a range correction, so whistle range does not count. No multiplier is added: the existing ranging state machine does the convergence.

### 4. NCO unit specs

- `fr-nco-1914` (*caporal / sergent*) and `de-nco-1914` (*Unteroffizier*): the rifleman's body, kit and weapon, with morale `discipline` 0.9, midway between the private (1.0) and the officer (0.8) (provisional; lower scales morale loss down).
- Every rifle squad in the built-in 1914 scenarios and the squad templates is led by its nation's NCO (`ww1::nco_of`). Added to the deploy palette's nations.

## Consequences

- 1914 outcomes change (German officer reach, NCO steadiness, longer officer sight, observed MG ranging). Generic-infantry battles are bit-identical: no generic unit carries binoculars, and `optics_range` stays `0.0`.
- New item IDs are a new registry part after `LATER_ITEMS`, and the two weapons are appended to the 1914 weapon table, so no earlier production ID moves. Test weapon indices shift by two.
- Any custom scenario naming `c96` or `c96-red9` still loads.
- Officer sprites showing a C96 (ADR 0017, [ASSETS.md](../../ASSETS.md)) remain unbundled; the art sprint should draw the P08.

## Open Questions

- Record pages for the P08's mass and length (Walter) and a source for binocular mass before they leave provisional.
- Whether MG leaders (H2's *Gewehrführer* and *chef de pièce*) also carry binoculars. H2 decides.
