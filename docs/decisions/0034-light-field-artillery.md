# ADR 0034 — Light field artillery and crewed guns

Accepted for [#54](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/54). The owner approved opt-in fire plans and officer requests on 20 December 2026. Uses [schema v10](0033-room-terrain.md).

## Decision

An optional battery per faction has a target point, shell type, finite ammunition, start time and interval. The friendly safety option postpones a round when friendly troops are close. A hold order waits for a live commander. A commander request redirects the remaining mission, respects the existing schedule and adds a minimum five-second delay. It passes through order validation and the replay log. No infantry doctrine changes.

High explosive damages nearby structures and equipment, clears vegetation and produces shallow muddy craters. Shrapnel covers a wider area but leaves the map intact. Both use the existing blast, suppression and simultaneous injury systems. All numerical values are provisional game tuning.

On-map field guns share the mount crew, capture, movement, targeting, visibility and laying systems. They use single rounds from a finite reserve and cannot replenish from infantry ammunition. A frontal shield protects the gunner and loader at the gun. Shell strikes can permanently disable any mount. Wrecks remain inspectable under existing visibility rules.

## Limits

The initial design uses existing crew proficiency, a point mission and a simple delay. It has no separate observer network, supply vehicles or heavy siege guns. The fictional mill hamlet reuses La Ferté's forces and ridge to keep the original scenario available for comparison.
