# ADR 0025: Fire Postures and Kneeling

- **Status:** Accepted for §1–§5 (approved 2026-12-05: outcome fingerprints refreshed, *La Ferté* defender wins accepted, `firePosture` added within unreleased schema v7). §6 (movement under fire) approved 2026-12-05: firing from the halts between rushes as a doctrine field (`fireWhileRushing`, on by default, added within unreleased schema v7), and outcome fingerprints refreshed.
- **Target phase:** Sprint F Phase 32
- **Related:** [ADR 0014](0014-suppression-morale-fatigue-and-stance.md) (stance and the prone posture), [ADR 0016](0016-the-1914-setting-and-realistic-calibration.md), [ADR 0018](0018-1914-squad-formations-volley-inertia-and-presets.md), [TERRAIN.md](../../TERRAIN.md)

## Context

Until now a soldier went prone only when pinned (ADR 0014 §8). A squad ordered to a firing position arrived and fought standing, even on a skyline 110 m from an enemy behind walls. The *Château-Bois* fire-and-manoeuvre test showed the result: the base of fire broke within ten seconds without firing a shot, so no tactic could work. Riflemen of 1914 lay down, knelt, or used existing cover to fire. The owner asked that soldiers told to hold, without a specific stance command, take the most advantageous fire position the terrain allows without losing sight of the enemy.

## Decision

1. **Kneeling posture.** `Stance` gains `kneeling`. `ProneSpec` (the low-posture companion of a standing spec) carries an optional kneeling `UnitSpec`: eye 1.15 m, muzzle 1.0 m, body 1.25 m, target heights 0.3 / 0.7 / 1.05 m, half speed, aim multiplier 0.85 (the better of that and the rested-in-cover 0.75 applies), and 0.7 s to kneel or to rise from kneeling. The muzzle clears a 0.9 m low wall, which a prone soldier (eye 0.35 m) cannot see over. All production specs have it; the test rifleman has none.
2. **Fire posture rule (`morale/posture.rs`).** With doctrine `firePosture: auto` (the default), a soldier who is stopped to fight takes the lowest posture (prone, then kneeling, then standing) whose eye and muzzle rays to his primary known threat are open, and from which vegetation hides the threat no more than when standing. "Stopped to fight" means not pinned or broken, not moving this tick, no goal still to reach, and one of the behaviours Engaging, Defending, Searching, Advancing or Pinned. He stands when he moves, when he knows no threat, or when the threat is within 25 m or his charge distance, whichever is larger: there he fires at once and stays ready for a rush. The choice is re-checked every 0.5 s, staggered by unit ID. Pinned soldiers still go prone through the morale latch. *Amended by [ADR 0027](0027-fitted-cover-postures-and-ducking.md) (11 December 2026): kneeling or standing over cover, he crouches toward the next lower posture as far as his shot still clears it, and ducks below the cover between shots.*
   - **Amendment (23 December 2026, [#160](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/160)):** a man no longer rises because his enemy ducked. Where no posture sees the threat as it was last seen, he takes the lowest posture that would see that man standing up there, and where none would, he stays as he is. Before, he stood up, in view of everyone else, each time his enemy got his head down.
3. **Doctrine override.** `firePosture` (`auto`, `standing`, `kneeling`, `prone`) is a doctrine field inherited like the others (faction → groups → unit). A forced posture is held whenever the soldier is stopped, threat or not. Pinned soldiers still go prone and moving soldiers still stand. It is optional, so older documents keep `auto`; it is added within the unreleased schema v7.
   - **Amendment (6 December 2026, Sprint G Phase 35):** a soldier whose doctrine forces `kneeling` or `prone` starts the battle in that posture (`morale::posture::start_in_doctrine_posture`). He took up his position before the battle opened, so he no longer spends its first second getting down in view. A dug-in crew behind a parapet, such as the *La Ferté* St-Étienne, is no longer shot on the first tick while lying down. `auto` and `standing` are unchanged, and no built-in scenario forced a posture before this change.
4. **Repositioning scores the posture (`decisions/reposition.rs`).** Each candidate cell, and the current one, is scored in the posture the soldier would take there. So the lee of a low wall or a crest line counts as a firing position at its real exposure. Units without low postures keep the previous check exactly.
5. **Wire and snapshot.** `MoraleSnapshot.stance` can be `kneeling`. The compact snapshot carries it in byte 70 bit 5, zeroed for enemy viewers like the prone bit. The renderer passes it to the unit view, which also does not yet draw prone differently.
6. **Movement under fire (`morale/approach.rs`).** A soldier who is Advancing, Searching or Investigating towards a goal more than the arrival distance away, with a known threat beyond 25 m (or his charge distance), carries himself by whether that threat could see him standing (`map::exposed_t` geometry from its remembered position; detection stays with perception):
   - **Hidden:** upright. When his goal is within 8 m and the enemy can see it, he crawls into that firing position. When the ground 8 m ahead is seen and his way goes on beyond, he steps onto it crouched.
   - **In view, not under fire:** crouched walk, in the kneeling body. Kneeling speed is now 0.6 of walking. A soldier who was already crawling keeps crawling.
   - **In view and under fire** (any suppression): rushes. He runs upright at 1.6× walking pace for 7 s, then lies prone for 5 s. He is stationary while dropping, lying, or getting up. Odd and even unit IDs are half a cycle apart, so half the squad is down while the other half runs. A rush keeps its cycle until he leaves view or stops.
   - **Exceptions:** Close Order (`formationOverCover`, in any formation but Loose) marches upright. Pinned soldiers go prone and broken ones stand, as before. Units without low postures are unchanged.
   - **Firing while down:** doctrine `fireWhileRushing` (on by default, inherited like the other fields) lets a soldier lying down between rushes fire from there. `fireWhileMoving` keeps its meaning: it governs shooting on the move. With `fireWhileRushing: off` he fires while down only under `fireWhileMoving: on`.
   - **Timing:** the approach is re-checked every 0.5 s, staggered by unit ID.

## Consequences

- A posture change takes its transition time out of the firing cooldown (1.0 s down, 1.5 s up from prone, 0.7 s to kneel), as the pinned drop already did.
- Defenders behind low walls now kneel and attackers on open ground lie down, so both sides present smaller targets. Outcome fingerprints change for every standard doctrine scenario.
- Prone soldiers keep the existing suppression decay bonus. Kneeling has none beyond being in cover.
- Each stopped soldier with a known threat runs up to three two-ray checks every 0.5 s. Each repositioning candidate needs up to three, where it used to need one.
- §6: each moving soldier with a known threat runs up to two two-ray checks every 0.5 s. Approaches in the enemy's view are slower, so meeting engagements close later. Attackers take fewer losses on the way in and inflict more. Outcome fingerprints changed for 13 of the 15 standard doctrine scenarios (together with the Gewehr 98 top-up of the ADR 0016 amendment) and were refreshed with approval.

## Amendment: down long enough for the shot (26 December 2026, decided by the owner; numbers provisional)

*Fire between rushes* rarely gave a shot: 5 s on the ground are not enough to drop, line up and take a careful aim. A man whose doctrine has him fire there now stays down as long as one shot takes him at his tempo and range, between 5 s and 15 s, worked out anew for each rush (`morale/approach.rs`). Others still get up after 5 s. The setting is on by default, so this changes two standard scenarios in which men advance at long range: `engagement_long` (20 seeds: the side with the long approach distance wins 15 instead of 16) and `position_cover` (same wins). With the time held at 5 s, every other standard scenario gives its old result.

**Test.** `morale/tests/approach.rs`, `a_man_who_fires_between_rushes_stays_down_long_enough_for_a_careful_shot`.

## Amendment: a spot he can only see from is no firing position (26 December 2026; numbers provisional)

**Context.** Behind a wall between the height of a standing man's muzzle (1.4 m) and of his eyes (1.6 m) he sees the enemy and cannot fire at him. Repositioning (§4) only takes a spot that leaves him less exposed, and behind such a wall there is none. In a test at 100 m, three men stood there for 100 s in each of four battles without a shot, whatever their mission or formation. Behind a 1.3 m wall they fired 189 to 252 rounds. No built-in 1914 battle has such a wall. The standard scenario `route_protected` does, and all its battles ended undecided.

**Decision.**

- **He leaves it** (`decisions/reposition.rs`). A man who has had an enemy in view for 10 s (`NO_SHOT_SECONDS`), has fired at nobody in that time, and could not hit that enemy from here even if he stood upright, takes the least exposed spot nearby from which he can fire. With none near, he goes on as if he saw nobody: on the attack he closes in, on a post he stays. An enemy who only keeps low never makes a man leave his spot.
- **He closes in by what he will see on his feet** (`decisions/engage.rs`). A man lying down looked for a spot from which he could fire lying down, and often found none.

**Consequences.** In the test the same men fire 120 to 132 rounds, or 40 when a skirmish line is told to hold, since there most of them find no spot near enough. In the 1914 battles the rule is rarely needed: about 9 times a battle in 40 battles of *The mill hamlet*. French wins in 20 battles, before and after: *Bois-le-Comte* 0 and 0, *Château-Bois* 0 and 0, *Vaux* 8 and 8, *La Ferté* 7 and 7, *The mill hamlet* 4 and 5. `route_protected` is now always decided, 10% of the time for the side with protected routes.

**Rejected.** Without the wait for 10 s in view, a man who had had nobody to fire at moved the moment an enemy appeared.

**Tests.** `decisions/reposition_tests.rs`; each fails without its rule.
