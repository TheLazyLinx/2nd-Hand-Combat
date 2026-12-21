# ADR 0033 — Single-storey rooms and battlefield changes

Accepted for [#54](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/54), Option B. Scope and schema changes approved by the owner on 20 December 2026.

## Decision

Use one v10 document for rooms and [field artillery](0034-light-field-artillery.md). Preserve the pre-beta current-version-only policy. The library lists older saves as unsupported and leaves their contents alone.

An optional `map.battlefield` holds rooms and batteries. Each room occupies seven by seven grid cells. Two open doors allow movement through the north and south walls. Windows use low obstacles so existing eye and muzzle heights govern sight and fire. A roof protects against overhead fragments. Stone, earth, brick and timber resist damage in decreasing order. An intact wall becomes lower when damaged. A breach leaves traversable mud. Roof failure and wall damage are independent. There is no structural load calculation.

## Consequences

All strikes in a tick use the same pre-impact terrain. After combat, Rust applies damage on the battle copy, refreshes terrain summaries and nearby movement links, and wakes the soldiers it concerns (see the amendment below). The next tick sees the new terrain. Restarting uses the original scenario.

Like blast locations, physical damage is public. A revisioned, cumulative `TerrainDelta` carries changed wall heights, collapsed roofs, cleared vegetation and crater cells. Delta records carry no unit or battery identity. The browser redraws a separate overlay only when the map or revision changes. The cumulative form lets a late frame recover without replaying earlier changes. Only a frame with new damage carries the delta. Both live terrain inspectors use its updated cell readouts until reset.

## Amendment: a shell concerns only the soldiers near its ground (21 December 2026)

**Context.** Every impact that changed terrain cleared all routes, had every soldier decide at once and looked again along every sight line. The tick after an impact took up to 130 ms on the 384 × 256 maps ([#79](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/79)).

**Decision.** `artillery::deform` reports the box of cells each shell changed, with one cell around it (`changed_ground.rs`). Only that ground matters:

- **Routes.** A route is planned again if the rest of the way crosses the ground, if a sight line that a protected route was planned around crosses it, or if a wall fell within one house's width (7 m) of the way, since a shorter way may now be open. A goal with no way to it is tried again when any wall falls. Shells lower walls and never raise them, so the old route can still be walked: the soldier follows it until his staggered replan tick, at most half a second later. A routing soldier asks for a new protected route within the existing budget.
- **Decisions.** A soldier decides at once if his own spot or his goal changed. Everyone else decides at his usual time, at most a second later, or when his contacts change.
- **Sight.** Far sight lines that cross the ground are checked fresh on the next tick. The others keep their cadence.
- **Roofs.** A fallen roof changes shelter from fragments only, so it wakes nobody.

**Consequences.** Battles with high-explosive shells play out differently from before. Battles without them do not change.
