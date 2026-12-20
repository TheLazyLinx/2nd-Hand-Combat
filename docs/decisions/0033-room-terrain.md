# ADR 0033 — Single-storey rooms and battlefield changes

Accepted for [#54](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/54), Option B. Scope and schema changes approved by the owner on 20 December 2026.

## Decision

Use one v10 document for rooms and [field artillery](0034-light-field-artillery.md). Preserve the pre-beta current-version-only policy. The library lists older saves as unsupported and leaves their contents alone.

An optional `map.battlefield` holds rooms and batteries. Each room occupies seven by seven grid cells. Two open doors allow movement through the north and south walls. Windows use low obstacles so existing eye and muzzle heights govern sight and fire. A roof protects against overhead fragments. Stone, earth, brick and timber resist damage in decreasing order. An intact wall becomes lower when damaged. A breach leaves traversable mud. Roof failure and wall damage are independent. There is no structural load calculation.

## Consequences

All strikes in a tick use the same pre-impact terrain. After combat, Rust applies damage on the battle copy, refreshes terrain summaries and nearby movement links, invalidates routes and forces a fresh sight sample. The next tick sees the new terrain. Restarting uses the original scenario.

Like blast locations, physical damage is public. A revisioned, cumulative `TerrainDelta` carries changed wall heights, collapsed roofs, cleared vegetation and crater cells. Delta records carry no unit or battery identity. The browser redraws a separate overlay only when the map or revision changes. The cumulative form lets a late frame recover without replaying earlier changes. Only a frame with new damage carries the delta. Both live terrain inspectors use its updated cell readouts until reset.
