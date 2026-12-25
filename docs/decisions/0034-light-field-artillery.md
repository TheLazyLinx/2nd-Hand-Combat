# ADR 0034 — Light field artillery and crewed guns

Accepted for [#54](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/54). The owner approved opt-in fire plans and officer requests on 20 December 2026. Uses [schema v10](0033-room-terrain.md).

## Decision

An optional battery per faction has a target point, shell type, finite ammunition, start time and interval. The friendly safety option postpones a round when friendly troops are close. A hold order waits for a live commander. A commander request redirects the remaining mission, respects the existing schedule and adds a minimum five-second delay. It passes through order validation and the replay log. No infantry doctrine changes.

High explosive damages nearby structures and equipment, clears vegetation and produces shallow muddy craters. Shrapnel covers a wider area but leaves the map intact. Both use the existing blast, suppression and simultaneous injury systems. All numerical values are provisional game tuning.

On-map field guns share the mount crew, capture, movement, targeting, visibility and laying systems. They use single rounds from a finite reserve and cannot replenish from infantry ammunition. Shell strikes can permanently disable any mount. Wrecks remain inspectable under existing visibility rules.

## The shield and the trail (amended for [#119](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/119), 21 December 2026)

The shield is a steel plate that rounds strike, not a protection given to the gunner and loader. It is 3 m wide (the shield and the armoured ammunition wagon set down beside it) and 1.5 m high, and stands half a metre ahead of the gunner's place. A round from the front that meets it stops there, whoever is behind. Rounds over the top, past the edge, from the flank or from behind go on, and the crew's own fire passes out. The plate is there while the crew turns, sets up or reloads the gun. A gun packed for the road or wrecked gives no cover. Shells still wreck the gun behind it.

A man with the plate between him and the shooter feels a tenth of the suppression of that shooter's rounds. Before this the shield stopped a round and the gunner behind it was still pinned flat below his sights. The fire of a platoon can still pin him, and shell bursts frighten him as before.

Turning a field gun takes 2 s for the smallest shift of the trail and rises with the angle to the full 6 s from a quarter turn on. Its carriage traverses only 3° or 4° to each side, so most turns are small. Machine guns keep one time for any turn ([ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)).

In the mill hamlet the 75 used to lose its crew in about ten seconds without firing. With these rules it fired in each of ten measured battles before the 77 wrecked it. The owner then had it moved from the crest's eastern edge, in full view of the ridge, to a hull-down place at the western edge. All values are provisional.

## When a crew holds its shells (amended for [#169](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/169), [#170](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/170), [#173](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/173) and [#177](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/177), 24 December 2026)

A field gun does not fire at an enemy when a friend its gunner can hear or see is within 9 m of him (the 7 m blast and 2 m to spare), nor at one within 12 m of the gun, where the burst would reach its own crew. It takes another target if it has one. Ordered area fire keeps the same distances from the edge of the area; a stressed gunner may still ignore a friend there ([ADR 0024](0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md)).

Over the first 30 m its shell must clear the ground by twice the gun's scatter. A crew behind a crest whose range error would lay the gun into that crest lays long instead.

A gunner lets go of a gun he cannot use and fights with his own weapon: one with no ammunition, one with a jam he is not trained to clear (machine guns too, [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md)), or a field gun while an enemy he knows of is within 12 m. He takes it up again when it can fire. All distances are provisional.

## Shells frighten farther than grenades, and walls no longer smother them (amended for [#216](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/216), 25 December 2026)

A blast suppresses out to a multiple of its harm radius ([ADR 0014](0014-suppression-morale-fatigue-and-stance.md) §4), but every burst used the grenade's 1.5 m. Shells thus frightened nobody beyond 4.5 m, though high explosive harms to 7 m and shrapnel to 12 m. Each burst now uses its own radius, so with the present factor of 3 a high-explosive shell is felt to 21 m and shrapnel to 36 m. The strength at the centre and the grenade are unchanged.

A shell that strikes a wall from the side bursts just short of it, and one that comes down on a wall bursts on its top. Before this the burst began inside the wall, which shielded everybody, even men in the open beside it. A shell on any face of a house now damages its roof; before, only the west and north faces counted.

The owner decided that men behind the wall still feel such a burst, at half strength, though its fragments cannot reach them.

## A battery waits for an enemy its side has seen (amended for [#216](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/216), 25 December 2026)

A scheduled battery fired at its target point from its start time, whoever was there. In the mill hamlet the shells of both sides landed far from any enemy: the German shrapnel about 107 m from the nearest Frenchman, the French high explosive about 36 m from the nearest German.

The owner decided that a battery waits for a sighting and then fires at the enemy. Before each round it takes the enemies seen in the last 10 s by its own side's men who can act, no more than 40 m from its target point, and lays on the nearest to that point, where the men judge him to be. The friendly safety option applies to the spot it lays on. With nobody there it waits, keeps its shells and looks again after its interval. A waiting battery does not hold off the end of a stand-off ([ADR 0020](0020-objective-zones-and-territorial-victory.md)), as the sighting may never come.

An officer's request is exempt: the rest of the mission lands where he points, seen enemy or not. Both distances and the 10 s are provisional.

Results in the mill hamlet with all the changes for #216:

- **Shells, seeds 1 to 4:** the 75's shells that struck a wall harmed 24 of the 124 men within their radius, most of the others being behind the wall (none before). The French battery's 40 shells harmed 7 men and frightened 25 (none before). The German battery saw nobody near its target and kept its shells.
- **French–German results, seeds 1 to 16:** 4–12 before and 3–13 after, which is within chance. The mean length went from 650 s to 605 s.

Known limit: the French battery's shells still landed a median 30 m from the nearest German. The men misjudge the range to each enemy by up to a quarter ([ADR 0030](0030-analytic-ballistic-drop-and-sights-as-issued.md)), and of some 37 spotted enemies the one judged nearest the target is as a rule the one judged much too near. Nobody corrects the fire from where the shells burst; the next amendment changes that.

## A battery corrects its fire (25 December 2026)

The owner decided that a scheduled battery corrects its aim from where its rounds burst.

- **A burst that was seen:** when a man with an enemy in view also sees the round burst, the side knows how far it fell from each enemy its men see. The next aim is the last one shifted by that gap. They misjudge the gap by up to a quarter, as they do any range. The smoke is taken to stand 3 m high.
- **A round lost from sight:** until a burst has been seen, a man who sees an enemy can tell only whether the last round was short or over. He calls a range 20 m longer or shorter on his line to the enemy. If that would leave the 40 m around the target, he calls the same range again. In the mill hamlet a single French officer on the crest directs the first rounds, and the hollow before the ridge hides every short one from him.
- **Afterwards:** a lost round does not replace one that was seen. A corrected aim goes before an uncorrected estimate.

An officer's request needs no correction: it lands where he points. Riflemen and crewed guns still do not correct their ranges. The height of the smoke and the 20 m are provisional.

Results in the mill hamlet, without and with the correction:

- **French battery, seeds 1 to 4 (40 shells):** the median distance to the nearest German fell from 30 m to 10 m. Men harmed rose from 7 to 28, and men frightened from 25 to 116.
- **French wins, seeds 1 to 32:** 4 without and 13 with, more than chance explains. The mean length fell from 651 s to 605 s.

## Limits

The initial design uses existing crew proficiency, a point mission and a simple delay. It has no separate observer network, supply vehicles or heavy siege guns. The fictional mill hamlet reuses La Ferté's forces and ridge to keep the original scenario available for comparison.
