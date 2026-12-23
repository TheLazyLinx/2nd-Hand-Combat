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

## Limits

The initial design uses existing crew proficiency, a point mission and a simple delay. It has no separate observer network, supply vehicles or heavy siege guns. The fictional mill hamlet reuses La Ferté's forces and ridge to keep the original scenario available for comparison.
