# ADR 0027: Fitted Cover Postures, Gun-Laying Bodies, and Ducking Between Shots

- **Status:** Accepted by the owner on 2026-12-11, with outcome-fingerprint refreshes at Phases 2 and 3 ([ADR 0007](0007-agent-workflow-and-human-checkpoints.md)). Built in three phases, all complete; see "As built" for deviations and the before/after reports.
- **Target phase:** post-Sprint G balance
- **Related:** [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md), [ADR 0014](0014-suppression-morale-fatigue-and-stance.md), [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md) (gunner silhouette), [ADR 0023](0023-two-layer-wound-and-combat-fitness-model.md) (hit zones), [ADR 0025](0025-fire-postures-and-kneeling.md) (fire postures, amended here), [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) (aiming phases), [TERRAIN.md](../../TERRAIN.md)

## Context

A soldier's body is one of three fixed postures (prone, kneeling, standing; ADR 0025), and he shows all of it the whole time he fights. Two playtest findings on 11 December 2026 traced back to this:

1. **Cover worse than open ground.** *Bois-le-Comte*'s 1.15 m village wall is above the kneeling muzzle (1.0 m), so its defenders stand and show 0.60 m of body (1.15–1.75 m, a third of it head). A soldier lying in the open shows 0.45 m. Run with and without the wall, the Germans took the same number of hits (40 against 38) and lost with the wall, won without it. A real rifleman crouches, leans, or rises on his toes just enough to fire over cover, and ducks behind it when he is not firing.
2. **An invulnerable gun.** *La Ferté*'s St-Étienne fires over its 0.6 m parapet from its 0.70 m muzzle while its crew lies prone (eye 0.35 m), so no German can see or shoot back at its gunner. After the French infantry fell it fired unanswered for twenty minutes. ADR 0022 meant the gunner's silhouette to reach the gun's muzzle line; the posture model could not express that.

The owner chose to make cover use behave naturally in the engine rather than to retune the scenarios.

## Decision

### Phase 1 — Per-soldier body geometry (no behaviour change)

A soldier's current body is a `Body`: his posture spec plus a **crouch**, the metres his body is lowered from that posture. Eye and muzzle heights fall by the crouch; the body cylinder shortens by it, and the three target sample heights scale with the shorter body. Every sight, shot, exposure, hit-zone, and collision query reads the live `Body` instead of the static posture spec, and sightings and threat memories keep the body they saw. With a zero crouch every value is the posture's own, so outcomes stay bit-identical.

### Phase 2 — Fitted cover postures and gun-laying bodies

- **Fitted to cover.** When ADR 0025 picks kneeling or standing for a stopped soldier because the next lower posture cannot see and shoot his primary threat, he crouches as far as still keeps his eye and muzzle rays to it open, at most down to the lower posture's eye height. Behind the 1.15 m wall a standing rifleman crouches until his muzzle just clears the wall, showing about 0.4 m instead of 0.6 m. The crouch is re-fitted with the posture, every 0.5 s staggered by unit ID, and is zero while he moves, is pinned, or has no threat.
- **Gun-laying body.** A gunner seated on an emplaced gun lays it through its sights, so his eye is at the gun's sight line: `muzzle_height + 0.10 m`. He takes the lowest posture whose eye reaches that line, crouched down to it (St-Étienne: eye 0.80 m, top 0.90 m; MG 08: eye 0.55 m, top 0.65 m), whatever his doctrine posture. A gunner who goes prone (pinned) drops below the sight line and the gun stays silent until he is back on it. This replaces the ADR 0022 table's "gunner silhouette = muzzle height" with a geometry the engine traces.

### Phase 3 — Ducking between shots

A soldier fitted to cover (or laying a gun behind a parapet) whose ducked body would be hidden from his primary threat ducks below the cover whenever he could not fire anyway: while his weapon cycles, while he reloads or fixes a bayonet, while he waits for a volley command, and while he has no target. A gunner ducks while the gun reloads, clears a jam, or pauses to cool. He rises to aim; rising takes a short, provisional 0.4 s before his line-up starts (ADR 0026 §1). A follow-up shot on the same target keeps ADR 0026's shorter line-up. While ducked he is hidden by geometry from observers at his level, exactly as solid cover hides anyone; observers above him still see him. Firing still reveals him only through vegetation, never through solid cover ([TERRAIN.md](../../TERRAIN.md)).

## Consequences

- TERRAIN.md's "There is no peeking" becomes "a soldier behind cover shows only what he needs to fire over it, and ducks between shots".
- Defenders behind walls and parapets present far smaller and intermittent targets; attackers in the open gain from going prone as before. Acceptance checks: run with and without the *Bois-le-Comte* wall, the defenders must do better with it; in *La Ferté*, the MG 08s must engage the St-Étienne once the French infantry are down.
- Each stopped soldier fitted to cover runs a handful of extra two-ray checks every 0.5 s (a binary search on the crouch). Sightings and threat memories carry one more `f64`.
- No scenario change: stance stays prone, kneeling, or standing in snapshots, and `schemaVersion` is unchanged. The compact frame's `flags` byte gained a crouched bit and a ducked bit (added 11 December 2026). Like the posture bits, they are private: set only for the viewer's own soldiers. The renderer draws a kneeling or crouched soldier a step smaller per step lower, and a ducked one smaller still and shaded, so a man firing over a wall bobs between the two. A seated gunner's sprite lies under his gun's, so his crouch and duck are not visible.
- Outcome fingerprints change at Phases 2 and 3.

## As built (11 December 2026)

All three phases are built. Where the build differs from the text above, the build is what the engine does:

- **Phase 1** is bit-identical: every fingerprint and report row unchanged.
- **The fit keeps the shot.** A crouch is accepted only if the crouched body's muzzle still reaches at least as much of the target's body (`shot_aim_t`) as the uncrouched posture, and its spotting cost is no worse. An eye-and-muzzle-open test alone let the muzzle sink to the wall top, and the rifleman stopped hitting. A binary search of six steps finds the lowest such crouch.
- **A gunner shuffling into his seat** already takes his gun-laying body, so he does not stand up on the way in.
- **Ducked height** is his lowest posture's body height (prone). He ducks only if that body is hidden from his primary threat's eye, and a soldier who knows no threat counts as hidden.
- **Volley waits stay up**: a soldier waiting on a volley command has his rifle presented and does not duck. This deviates from the Phase 3 text above.
- **The rise** (0.4 s) is set as an attack cooldown. A rise timed against his weapon's cycle or reload ends when the weapon is ready, so ducking costs a rifleman no rate of fire.
- **With no target he keeps watch**: down 3.0 s, up 1.5 s, staggered by unit ID. A gun crew holding fire under `HoldFire` lies concealed and keeps no watch until released.
- **While ducked he is not looking**: perception holds the sightings he had when he got down, near ones included.
- **A gun fires only while its gunner's eye is on the sights** (within 1 cm) and his rise is over.
- **Perception performance**: `map::detectable_t` is marked `#[inline]`. Without the hint, both perception stages ran about twice as slow whenever the compiler did not inline it. This happened with pristine HEAD too when built as one codegen unit. Measured: `384x256-open-protected` perception 0.10 ms a step (HEAD 0.11); `1914-vaux-loose` mean step 7.5 ms, worst 41–46 ms (HEAD 8.5 ms, worst 45–49 ms).

### Before/after reports (10 seeds each; "before" includes the 11 December food-and-water rate fix)

Doctrine report (`report:doctrine`), changed rows only:

| Scenario | Before | Phase 2 | Phase 3 |
| --- | --- | --- | --- |
| `position_cover` / `position_balanced`: F0 wins, damage taken | 30%, 149.2 | 30%, 147.1 | 90%, 78.1 |
| `medical_low_health`: F0 wins, damage taken, medical uses | 70%, 104.5, 1.3 | 80%, 54.0, 0.6 | 80%, 51.3, 0.6 |
| `medical_never`: F0 wins, damage taken | 50%, 104.8 | 80%, 52.0 | 70%, 55.1 |

Behind their 0.9 m walls the medical fixture's soldiers now show only head and shoulders, so hits were rare and mostly fatal. Only 3 of 10 seeds left a wounded man to treat, and the suite's medical check (≥ 8/10) failed. The engine result is right; the fixture had stopped testing the medical policy. With the owner's approval the walls were removed and the two medical fingerprints refreshed. On open ground: `medical_low_health` 70% wins, 90.3 damage taken, 2.1 medical uses per run; `medical_never` 80%, 86.8.

1914 report (`report1914`), as authored:

| Scenario | Before | Phase 2 | Phase 3 |
| --- | --- | --- | --- |
| *Bois-le-Comte* | France by Rout 10/10; casualties FR 18.2, DE 28.4 | France 5, Germany 5; FR 28.3, DE 24.0 | Germany by Rout 10/10; FR 33.3, DE 9.1 |
| *Vaux-sur-Semois* | France 5, Germany 4, draw 1; FR 16.7, DE 15.1 | France 2, Germany 6, draw 2; FR 17.4, DE 12.8 | France 6, Germany 3, draw 1; FR 13.1, DE 16.7 |
| *La Ferté Ridge* | Germany 10/10, mean 1136 s; St-Étienne 874 rounds | Germany by Rout 10/10, 151 s; St-Étienne 3 rounds | Germany 8, France 2, 429 s; St-Étienne 32 rounds, MG 08s 698 |
| *Château-Bois* | Germany 10/10; FR 21.0, DE 3.3 | Germany 10/10; FR 20.6, DE 3.5 | Germany 10/10; FR 21.0, DE 3.0 |

### Acceptance checks

- *Bois-le-Comte* with the village wall: Germany wins 10/10 (casualties France 33.3, Germany 9.1). The same battle without the wall: Germany wins 0/10. The wall now helps its defenders.
- *La Ferté*: the St-Étienne stays concealed under `HoldFire` until its 40 s order, opens fire, and the MG 08s engage and silence it within 10–20 of its rounds. It no longer fires unanswered after the French infantry fall.

## Open questions

- Leaning around corners (sideways exposure at building and wall ends) is not covered; it needs a horizontal offset of the body, not a height.
- A doctrine setting for how readily soldiers duck (for example, staying up to keep watch) may follow once the default behaviour is calibrated.

## Amendment: getting down, a man does not stand up first (23 December 2026)

**Context.** A soldier changing posture moved through it upright. A man ducked behind a wall who was pinned therefore rose to his full height for the second it took him to lie down.

**Decision.** While he changes to a lower posture he keeps the crouch he had. Getting up is unchanged.

**Tests.** `morale/tests/duck.rs`, `rifleman_pinned_behind_a_wall_gets_down_without_standing_up` (fails without the rule).

## Amendment: room over his own cover (24 December 2026)

**Context.** The crouch search stopped where the muzzle only just cleared the cover, on average by about a centimetre, so ordinary dispersion put many rounds into the wall a man fired over: about one in ten of the German rounds at *Bois-le-Comte* and *La Ferté*.

**Decision.** His line of fire must clear everything within 5 m of him (`OWN_COVER_M`) by 2.5 cm (`MUZZLE_CLEARANCE_M`); both values are provisional. A posture without that room gives way to the next higher one, and the crouch stops where the room runs out. Ground farther off does not count: when it did, the *Encounter*'s bridge was often disputed late or not at all.

**Result.** Over seeds 1-4, German rounds into their own cover fell from 502 of 4,903 to 1 of 3,676 at *Bois-le-Comte* and from 178 of 1,386 to 1 of 756 at *La Ferté*.

**Tests.** `morale/tests/posture.rs`, `a_man_crouched_behind_a_wall_keeps_his_muzzle_clear_of_it` (fails without the rule).

## Amendment: getting up, he looks afresh (24 December 2026)

A man back up from a duck went on with the far sightings he had when he got down until his next half-second sample, and could fire at where an enemy had been up to 11 s earlier. He now looks at every enemy afresh on the tick he is up. Such shots were rare: 8 of 8,881 aimed shots in twelve battles before, none after. Test: `perception_tests.rs`, `a_man_getting_up_from_cover_looks_afresh_at_once`.

## Amendment: room over a crest farther ahead (25 December 2026, #208)

**Context.** The room over cover of 24 December reaches 5 m. A man behind a crest farther ahead still crouched until his line of fire only just cleared it, so ordinary dispersion put his rounds into it. At *La Ferté* (seeds 13 to 28) 16% of the aimed French rounds stopped within 40 m of the rifle, and one firefight went on for 16 minutes without a casualty.

**Decision.** The crouch also stops where the line of fire comes too near the ground or a wall between 5 m and 40 m ahead (`CREST_M`), on the near half of the way. The room is 2.5 cm and a further 0.5 cm for every metre (`CREST_ROOM_PER_M`), about two standard deviations of a hurried 1914 rifleman's aim; both values are provisional. This only limits the crouch. It never sends a man to a higher posture, so ground farther off still does not decide his posture. A trial in which it did cost the French about half of their wins at *La Ferté*.

**Consequences.** At *La Ferté*, seeds 13 to 28, French rounds that stopped short this way fell from 757 of 4,820 to 237 of 3,774. French–German wins, 12 seeds each, with all the changes of this date: *Encounter* 1–11 before, 5–7 after; *Bois-le-Comte* 2–10, 1–11; *Château-Bois* 0–12 both.

**Tests.** `morale/tests/posture.rs`, `a_man_does_not_crouch_until_his_rounds_graze_a_crest_farther_ahead` (fails without the rule).
