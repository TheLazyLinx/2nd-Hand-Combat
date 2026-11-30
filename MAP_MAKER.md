# Map Maker

Map Maker authors complete Skirmish scenarios in the browser. It uses the same map, faction, group, soldier, doctrine, loadout, seed, and time-limit definitions as Skirmish. Scenarios require at least two distinct factions (Skirmish defaults to two and caps each faction at 100 infantry, `catalog.maxPerFaction`, while Map Maker can add, rename, recolor, and remove factions).

## Authoring and testing

Start with a blank map, copy a built-in map, or open a document from the browser library. Paint surfaces, sculpt vertex elevations, place rectangular obstacles, order patrol points, configure factions (name, colour, patrol direction, and optional faction doctrine overrides), organize soldiers into optional recursive groups (fireteams, sections, platoons, or higher echelons with a parent group, optional designated leader, and group doctrine overrides), and place soldiers with per-soldier doctrine overrides. A blank map has open ground, zero elevation, default North/South factions, and no groups, patrol points, or soldiers. Soldiers without patrol points react to visible enemies but do not patrol while searching.

Doctrine resolves hierarchically before battle from most general to most specific: `game default → faction overrides → ancestor groups (root to leaf) → soldier overrides`. Top-level doctrine fields are individually overridable (`grenades` and `medical` override as whole sub-structures). Selecting a faction, group, or soldier displays effective doctrine values alongside their inherited source and offers an `Inherit` action to clear local overrides. Ungrouped soldiers resolve `game default → faction → soldier`.

Use Fit Map, zoom, and pan to navigate maps from 1 to 384 cells wide and 1 to 256 cells tall (`editorRules.maxWidth` / `maxHeight`). Coordinates refer to world cells; rendering and camera transforms never change the scenario. Editing gestures are undoable. Selecting an object exposes its properties; numeric coordinates provide a keyboard-accessible alternative to canvas placement.

Drafts may contain editable layout errors, such as a soldier standing inside a newly painted obstacle, an invalid group leader, or a cross-faction parent. Rust analysis locates errors and reports warnings for cliffs, disconnected regions, missing patrol points, empty groups, and leaderless groups. Structurally malformed data (including group cycles or nesting deeper than 8 levels) is rejected before terrain queries or rendering. Save and Export allow structurally safe drafts; Test battle requires a valid starting scenario.

Test battle opens a detached copy in Skirmish setup. Start runs the normal simulation. Return to MapMaker restores the editor document, history, tool, selection, and camera. Changes made in Skirmish do not change the editor document. Battle reset restores the exact starting scenario rather than reloading a potentially changed library record.

## Resizing

Resizing is anchored at the northwest corner. Retained objects keep their world coordinates. Overlapping surface cells and vertices retain their values; new surface cells are open ground and new vertices extend the nearest old boundary elevation.

Before shrinking, review the cropped area and the soldiers, patrol points, and obstacles affected. Apply resize removes out-of-bounds soldiers and patrol points, clips crossing obstacles, and removes obstacles entirely outside the map. Cancel leaves the document unchanged. The entire resize is one undo action, including deleted objects and terrain. Seed, time limit, unit IDs, and retained doctrine remain unchanged. Rust revalidates the resulting layout and boundary clearance.

## Library and portable files

The library uses IndexedDB and belongs to this site origin and browser profile. It has no backend or account synchronization. Save updates the current record only after the transaction commits. Save As and Duplicate create independent records. Leaving an unsaved draft offers Save, Discard, and Cancel. Export is also available when browser storage fails.

Portable JSON documents have this envelope:

```json
{
  "format": "2nd-hand-combat-scenario",
  "schemaVersion": 5,
  "name": "My scenario",
  "description": "Optional description",
  "scenario": {
    "map": {
      "width": 2, "height": 2,
      "surfaces": ["open", "open", "open", "open"],
      "elevations": [0, 0, 0, 0, 0, 0, 0, 0, 0],
      "obstacles": [], "patrol": []
    },
    "seed": 1,
    "factions": [
      { "id": 0, "name": "North", "color": 3235682, "patrolDirection": "forward", "doctrine": {} },
      { "id": 1, "name": "South", "color": 10637106, "patrolDirection": "reverse", "doctrine": {} }
    ],
    "groups": [],
    "loadouts": [],
    "units": [],
    "timeLimit": 600
  }
}
```

This minimal draft has no soldiers and cannot start a battle. Maps may be up to 384 cells wide and 256 tall (`editorRules.maxWidth` / `maxHeight`; one cell is one metre). The map contains row-major surface cells and vertex elevations, obstacles, and ordered patrol points. Vertex rows have `width + 1` entries. Factions define stable IDs, display names, 24-bit RGB colours, patrol directions, and optional partial `doctrine` overrides. Optional `groups` form a per-faction tree (up to 8 levels deep): each group carries a unique `id`, `name`, `faction`, optional `parent` group ID (same faction, acyclic), optional designated `leader` (a direct member unit ID of that group), and partial `doctrine` overrides. Scenarios may define named `loadouts` composed of game-wide catalog item IDs and quantities; each unit placement carries a stable ID, faction ID, unit `definitionId`, position, optional `group` ID, partial `doctrine` overrides, and an optional `loadout` override (omitting `loadout` uses the unit type's `defaultLoadout`). Version 5 adds four optional doctrine override fields: `mission` (`patrol`, the default and pre-v5 behaviour, or `hold`), `chargeDistance` (metres, `0`–`200`, default `0` = never charge), `bayonet` (`never`, `onCharge` default, or `fixed`), and `maxShootersPerTarget` (`0`–`16`, default `0` = no limit; with a limit, a soldier spreads fire to the next visible target once that many friends in voice range have fired at the current one in the last 5 s). `engagementDistance` accepts `2`–`400` metres; above the equipped weapon's range, analysis warns that the soldier will close to weapon range. `timeLimit` defaults to 600 seconds (10 minutes), accepts numeric limits in seconds (1–3600), or `null` for unlimited battles (toggled via "No time limit"). See [TERRAIN.md](TERRAIN.md) for terrain semantics. Export includes unfinished but structurally safe scenarios. Imports create new local records, never silently overwrite an existing one, and pass runtime format checks and Rust structural analysis before use. Unsupported versions and malformed files produce visible errors. Files are limited to 8 MiB. If storing an import fails, it remains open as an unsaved draft for export or testing.

Version 1, 2, 3, and 4 documents are normalized in memory to version 5 using current Rust catalog defaults (upgrading numeric faction IDs to faction definitions with empty `doctrine` overrides, defaulting `groups` and `loadouts` to `[]`, filling absent v1/v2 doctrine fields, and preserving every authored unit doctrine field as explicit overrides so migrated battles produce identical outcomes; v4 documents need no rewrite because absent v5 fields, including `maxShootersPerTarget`, inherit the defaults). Loading does not rewrite stored records or change the IndexedDB schema; save, rename, duplicate, and export produce version 5. Old documents receive the unit type's default loadout. See [INVENTORY.md](INVENTORY.md).

## Implementation boundaries

TypeScript owns editable documents, input gestures, undo/redo, storage, and navigation. Rust owns supported limits, terrain queries, placement rules, connectivity analysis, and readiness to start a battle. Analysis uses bulk Worker messages with request IDs and editor revisions; stale replies cannot replace newer edits. Each active screen owns one engine Worker and disposes it on departure.

Skirmish lists built-in maps, built-in scenarios (such as *Bois-le-Comte, 22 August 1914*, which can also be opened as an unsaved draft in Map Maker via **Open in Map Maker** or copied from Map Maker's **Copy built-in** menu), and saved scenarios. Built-in maps start an empty default setup; built-in and saved scenarios load the complete authored setup. Loading a different setup is available only before battle and replaces the current map, soldiers, doctrine, seed, and time limit.

Maximum dimensions describe supported authoring, not a capacity guarantee for arbitrary terrain. Performance checks exercise representative 128 × 128 maps with sixteen soldiers and protected routing. Additional simulation Workers, shared memory, procedural generation, new victory rules, and remote sharing are outside this feature.

The browser checks require at least 16 simulation ticks per second against the normal 20 Hz rate, frame-gap p95 below 100 ms, and no sustained gaps of 750 ms or more. Full-map searches for nearby destinations and dense slope-warning overdraw were profiled and corrected before these checks passed. Targeted searches preserve weighted shortest paths and unrestricted detours; display aggregation changes only warning presentation.
