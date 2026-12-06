# ADR 0025: Fire Postures and Kneeling

- **Status:** Accepted for §1–§5 (approved 2026-12-05: outcome fingerprints refreshed, *La Ferté* defender wins accepted, `firePosture` added within unreleased schema v7). §6 (movement under fire) approved 2026-12-05: firing from the halts between rushes as a doctrine field (`fireWhileRushing`, on by default, added within unreleased schema v7), and outcome fingerprints refreshed.
- **Target phase:** Sprint F Phase 32 ([docs/sprints/SPRINT_F.md](../sprints/SPRINT_F.md))
- **Related:** [ADR 0014](0014-suppression-morale-fatigue-and-stance.md) (stance and the prone posture), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), [TERRAIN.md](../../TERRAIN.md)

## Context

Until now a soldier went prone only when pinned (ADR 0014 §8). A squad ordered to a firing position arrived and fought standing, even on a skyline 110 m from an enemy behind walls. The *Château-Bois* fire-and-manoeuvre test showed the result: the base of fire broke within ten seconds without firing a shot, so no tactic could work. Riflemen of 1914 lay down, knelt, or used existing cover to fire. The owner asked that soldiers told to hold, without a specific stance command, take the most advantageous fire position the terrain allows without losing sight of the enemy.

## Decision

1. **Kneeling posture.** `Stance` gains `kneeling`. `ProneSpec` (the low-posture companion of a standing spec) carries an optional kneeling `UnitSpec`: eye 1.15 m, muzzle 1.0 m, body 1.25 m, target heights 0.3 / 0.7 / 1.05 m, half speed, aim multiplier 0.85 (the better of that and the rested-in-cover 0.75 applies), and 0.7 s to kneel or to rise from kneeling. The muzzle clears a 0.9 m low wall, which a prone soldier (eye 0.35 m) cannot see over. All production specs have it; the test rifleman has none.
2. **Fire posture rule (`morale/posture.rs`).** With doctrine `firePosture: auto` (the default), a soldier who is stopped to fight takes the lowest posture (prone, then kneeling, then standing) whose eye and muzzle rays to his primary known threat are open, and from which vegetation hides the threat no more than when standing. "Stopped to fight" means not pinned or broken, not moving this tick, no goal still to reach, and one of the behaviours Engaging, Defending, Searching, Advancing or Pinned. He stands when he moves, when he knows no threat, or when the threat is within 25 m or his charge distance, whichever is larger: there he fires at once and stays ready for a rush. The choice is re-checked every 0.5 s, staggered by unit ID. Pinned soldiers still go prone through the morale latch.
3. **Doctrine override.** `firePosture` (`auto`, `standing`, `kneeling`, `prone`) is a doctrine field inherited like the others (faction → groups → unit). A forced posture is held whenever the soldier is stopped, threat or not. Pinned soldiers still go prone and moving soldiers still stand. It is optional, so older documents keep `auto`; it is added within the unreleased schema v7.
4. **Repositioning scores the posture (`decisions/reposition.rs`).** Each candidate cell, and the current one, is scored in the posture the soldier would take there. So the lee of a low wall or a crest line counts as a firing position at its real exposure. Units without low postures keep the previous check exactly.
5. **Wire and snapshot.** `MoraleSnapshot.stance` can be `kneeling`. The compact snapshot carries it in byte 70 bit 5, zeroed for enemy viewers like the prone bit. The renderer passes it to the unit view, which also does not yet draw prone differently.
6. **Movement under fire (`morale/approach.rs`).** A soldier who is Advancing, Searching or Investigating towards a goal more than the arrival distance away, with a known threat beyond 25 m (or his charge distance), carries himself by whether that threat could see him standing (`map::exposed_t` geometry from its remembered position; detection stays with perception):
   - **Hidden:** upright. When his goal is within 8 m and the enemy can see it, he crawls into that firing position. When the ground 8 m ahead is seen and his way goes on beyond, he steps onto it crouched.
   - **In view, not under fire:** crouched walk, in the kneeling body. Kneeling speed is now 0.6 of walking. A soldier who was already crawling keeps crawling.
   - **In view and under fire** (any suppression): rushes. He runs upright at 1.6× walking pace for 7 s, then lies prone for 5 s. He is stationary while dropping, lying, or getting up. Odd and even unit IDs are half a cycle apart, so half the squad is down while the other half runs. A rush keeps its cycle until he leaves view or stops.
   - **Exceptions:** Close Order (`formationOverCover`) marches upright. Pinned soldiers go prone and broken ones stand, as before. Units without low postures are unchanged.
   - **Firing while down:** doctrine `fireWhileRushing` (on by default, inherited like the other fields) lets a soldier lying down between rushes fire from there. `fireWhileMoving` keeps its meaning: it governs shooting on the move. With `fireWhileRushing: off` he fires while down only under `fireWhileMoving: on`.
   - **Timing:** the approach is re-checked every 0.5 s, staggered by unit ID.

## Consequences

- A posture change takes its transition time out of the firing cooldown (1.0 s down, 1.5 s up from prone, 0.7 s to kneel), as the pinned drop already did.
- Defenders behind low walls now kneel and attackers on open ground lie down, so both sides present smaller targets. Outcome fingerprints change for every standard doctrine scenario.
- Prone soldiers keep the existing suppression decay bonus. Kneeling has none beyond being in cover.
- Each stopped soldier with a known threat runs up to three two-ray checks every 0.5 s. Each repositioning candidate needs up to three, where it used to need one.
- §6: each moving soldier with a known threat runs up to two two-ray checks every 0.5 s. Approaches in the enemy's view are slower, so meeting engagements close later. Attackers take fewer losses on the way in and inflict more. Outcome fingerprints changed for 13 of the 15 standard doctrine scenarios (together with the Gewehr 98 top-up of the ADR 0016 amendment) and were refreshed with approval.
