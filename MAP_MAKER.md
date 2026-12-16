# Map Maker

Map Maker authors complete Skirmish scenarios in the browser. It uses the same map, faction, group, soldier, doctrine, loadout, seed, and time-limit definitions as Skirmish. Scenarios require at least two distinct factions (Skirmish defaults to two and caps each faction at 100 infantry, `catalog.maxPerFaction`, while Map Maker can add, rename, recolor, and remove factions).

## Authoring and testing

Start with a blank map, copy a built-in map, or open a document from the browser library. Paint surfaces, sculpt vertex elevations, place rectangular obstacles, place territorial objective zones (circle or rectangle, with name, hold duration, and optional initial owner), order patrol points, configure factions (name, colour, patrol direction, and optional faction doctrine overrides or curated doctrine presets), organize soldiers into optional recursive groups (fireteams, sections, platoons, or higher echelons with a parent group, optional designated leader, group doctrine overrides/presets, and an optional standing plan), place heavy machine guns (weapon, facing, packed or emplaced start, ammunition, holding faction, and optional crew squad), configure optional Officer Mode defaults (player faction, starting commander, and explicit All-seeing viewer opt-in defaulting off), and place soldiers with per-soldier doctrine overrides, heavy MG training, starting condition, non-battle illness, and officer experience. A blank map has open ground, zero elevation, default North/South factions, and no groups, objective zones, patrol points, or soldiers. Soldiers without patrol points react to visible enemies but do not patrol while searching.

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
  "schemaVersion": 9,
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
    "objectiveZones": [],
    "units": [],
    "timeLimit": 600
  }
}
```

This minimal draft has no soldiers and cannot start a battle. Maps may be up to 384 cells wide and 256 tall (`editorRules.maxWidth` / `maxHeight`; one cell is one metre). The map contains row-major surface cells and vertex elevations, obstacles, and ordered patrol points. Vertex rows have `width + 1` entries. Factions define stable IDs, display names, 24-bit RGB colours, patrol directions, and optional partial `doctrine` overrides. Optional `groups` form a per-faction tree (up to 8 levels deep): each group carries a unique `id`, `name`, `faction`, optional `parent` group ID (same faction, acyclic), optional designated `leader` (a direct member unit ID of that group), and partial `doctrine` overrides. Scenarios may define named `loadouts` composed of game-wide catalog item IDs and quantities, territorial `objectiveZones` (circle or rectangle zones with `holdSeconds` and optional `initialOwner`; capture takes at least 45 s whatever shorter `holdSeconds` says, and Map Maker notes it, [ADR 0031](docs/decisions/0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) §4), and an optional `officerMode` setup block (`playerFaction`, optional `commanderUnitId`, and `allowAllSeeingViewer` defaulting `false`). Each unit placement carries a stable ID, faction ID, unit `definitionId`, position, optional `group` ID, partial `doctrine` overrides, and an optional `loadout` override (omitting `loadout` uses the unit type's `defaultLoadout`). Version 6 consolidates Sprint E's portable fields: 1914 squad doctrine overrides (`formation`, `formationSpacing`, `formationOverCover`, `fireDiscipline`, `initiative`, `deploymentInertia`), `fireAtSuspected`, `objectiveZones`, and optional `officerMode` (all additive with pre-v6 defaults: `loose`, `0`, `false`, `atWill`, `high`, `1.0`, `false`, `[]`, omitted `officerMode`). `engagementDistance` accepts `2`–`400` metres; above the equipped weapon's range, analysis warns that the soldier will close to weapon range. Version 7 adds Sprint F's optional fields, each omitted when unused: `emplacedWeapons` (heavy MGs with `id`, catalog `definitionId`, `position`, `facingRad`, `initialState` of `packed` or `emplaced`, `ammoRounds`, optional `initialFaction`, and optional `assignedGroup`; with no assigned squad any soldier of the holding side within 2.5 m may crew the gun, see ADR 0022); per-unit `proficiencies` (`["heavyMg"]` trained, `[]` untrained, omitted for the unit type's default), `startingCondition` (1–100, default 100), `nonBattleCondition` (`dysentery`, `exhausted`, or `chronicStress`), and `officerExperience` (`green`, `regular`, `veteran`, or `master`, default `regular`); per-group `standingPlan` (an order plan of 1–4 steps with up to 2 labelled contingency plans of 1–2 steps each, see ADR 0024); a third `fireDiscipline` value, `holdFire` (stay silent until fired upon or an enemy closes within 25 m; ADR 0018); a `firePosture` doctrine override (`auto` by default, or a forced `standing`, `kneeling`, or `prone`; ADR 0025); and a `fireWhileRushing` doctrine override (default `true`: soldiers lying down between rushes under fire shoot from there; ADR 0025 §6). Version 8 adds [ADR 0026](docs/decisions/0026-aiming-time-fire-tempo-and-command-paced-volleys.md)'s fields: the doctrine overrides `fireTempo` (`rapid`, `aimed`, or `deliberate`; default `aimed`) and `tempoLatitude` (`strict`, `limited`, or `free`; default `limited`), and per-gun `rangedIn` (whether the arc around the gun's placed facing is ranged in at the start; absent means ranged in when the gun starts `emplaced`). Map Maker sets **Ranged in on its sector** with the starting state (on for `emplaced`, off for `packed`), and the author can change it afterwards. A standing-plan step or contingency may also wait for another squad of the same side to finish one of its steps (`onGroupStepCompleted` / `groupStepCompleted` with `groupId` and 0-based `stepIndex`, shown 1-based in the plan builder; the word reaches the squad after the runner delay, ADR 0024 §2a); Rust refuses unknown squads, missing steps, and waits that loop. Version 9 adds [ADR 0032](docs/decisions/0032-regulation-doctrine-charge-trigger-entrenching-and-national-specs.md)'s doctrine overrides `chargeTrigger` (`distance`, the default: charge inside `chargeDistance`; or `enemySuppressed`: also wait until the nearest enemy, seen now, is down and the fire on the soldier has slackened) and `entrenchOnHold` (default `true`: a soldier with an entrenching tool digs a rifle pit while holding; `false` never digs). Standing plans start executing at the first tick in both Skirmish and Officer Mode. In Map Maker, select a group and use **Record steps** with the step kind chosen under *Standing plan*; map clicks or **Apply at coordinates** then add steps instead of placing objects, and the route is drawn with numbered stops. The Officer Mode briefing can override the starting commander's experience for one battle without changing the scenario. `timeLimit` defaults to 600 seconds (10 minutes), accepts numeric limits in seconds (1–3600), or `null` for unlimited battles (toggled via "No time limit"). See [TERRAIN.md](TERRAIN.md) for terrain semantics. Export includes unfinished but structurally safe scenarios. Imports create new local records, never silently overwrite an existing one, and pass runtime format checks and Rust structural analysis before use. Unsupported versions and malformed files produce visible errors. Files are limited to 8 MiB. If storing an import fails, it remains open as an unsaved draft for export or testing.

Only version 9 documents open. Before beta, saves and files from older versions are not upgraded (owner decision, 10 December 2026; remediation PR 4b): importing one, or opening one, shows an error that names its format and says whether an older or a newer version of the game made it. Older stored records stay in IndexedDB untouched; Map Maker lists them after the saved scenarios as unsupported, with their reason and a Delete action only, and Skirmish and Officer Mode leave them out of their pickers. Loading does not change the IndexedDB schema; save, rename, duplicate, and export produce version 9.

## Implementation boundaries

TypeScript owns editable documents, input gestures, undo/redo, storage, and navigation. Rust owns supported limits, terrain queries, placement rules, connectivity analysis, and readiness to start a battle. Analysis uses bulk Worker messages with request IDs and editor revisions; stale replies cannot replace newer edits. Each active screen owns one engine Worker and disposes it on departure.

Skirmish and Officer Mode list built-in maps, built-in 1914 scenarios (*Bois-le-Comte, 22 August 1914*, *Vaux-sur-Semois, 22 August 1914 (Encounter)*, *La Ferté Ridge, September 1914*, and *Château-Bois Counterattack, September 1914*, which can also be opened as an unsaved draft in Map Maker via **Open in Map Maker** or copied from Map Maker's **Copy built-in** menu), and saved scenarios. Built-in maps start an empty default setup; built-in and saved scenarios load the complete authored setup. Loading a different setup is available only before battle and replaces the current map, soldiers, doctrine, seed, and time limit.

Maximum dimensions describe supported authoring, not a capacity guarantee for arbitrary terrain. Performance checks exercise representative 128 × 128 maps with sixteen soldiers and protected routing. Additional simulation Workers, shared memory, procedural generation, new victory rules, and remote sharing are outside this feature.

The browser checks require at least 16 simulation ticks per second against the normal 20 Hz rate, frame-gap p95 below 100 ms, and no sustained gaps of 750 ms or more. Full-map searches for nearby destinations and dense slope-warning overdraw were profiled and corrected before these checks passed. Targeted searches preserve weighted shortest paths and unrestricted detours; display aggregation changes only warning presentation.
