# MVP

Status: first-playable scope with an initial Skirmish slice implemented. The slice does not yet fulfill every item in the broader MVP minimum.

## Purpose

Demonstrate that changing doctrine produces visible, understandable differences in autonomous combat. The first playable game is a small browser sandbox, not a campaign, puzzle collection, or large-scale war simulator.

## Implemented Skirmish slice

- Place up to 100 infantry on each of two factions (raised from eight on 29 November 2026 so built-in scenarios such as *Bois-le-Comte* can start) on one of three handcrafted 32 × 20 maps: Training Ground, Ridge and Hollow, and Woodland Crossing. Each soldier uses the same rifle.
- Configure engagement distance from 2 to 12 and fallback health from 0 to 100 per soldier, or inherit settings across optional recursive unit groups (game default → faction → ancestor groups → soldier) authored in Map Maker. Defaults are 8 and 30%. Choose Balanced, Cover, or Concealment positioning, Fastest or Protected routes, and whether to fire while moving (defaults are Balanced, Fastest, and Fire while moving off). Doctrine is resolved before battle and fixed during battle.
- Start with at least one soldier on each side; watch autonomous movement, targeting, fire, damage, and casualties. Pause, resume, end battle early (draw with `stopped` reason), or reset to the starting setup. Results report the winner or draw, reason, elapsed time, survivors, and casualties. The default time limit is 600 seconds (10 minutes), configurable in setup including a "No time limit" option.
- Each soldier sees enemies within a 14-unit spotting budget, subject to terrain/obstacle occlusion and vegetation, and remembers a last sighting for approximately 10 seconds. Ungrouped soldiers do not share sightings; soldiers in groups share delayed, error-bounded contact reports with direct group-mates and across acting-leader links while within voice range (driving investigation and protected routing, never direct fire). The player sees the whole map.
- Low-health soldiers seek a safer reachable position when they know of a threat; they defend when no threat or safer position is available. Shots use angular dispersion and are traced in 3D: range increases spread, directional partial cover and vegetation can intercept rounds, friendly units on the line of fire can be hit, and full occlusion blocks sight and fire. Higher ground can reveal targets over lower obstacles. Successful hits retain full weapon damage. Stationary combat behaviors (`Engaging`, `Defending`) may attack; moving behaviors (`Advancing`, `FallingBack`, `Investigating`) hold fire unless `fire_while_moving` is enabled.
- Elevation includes hills and depressions. Surfaces and directional slope affect movement speed and route cost. Roads and moderate descents can speed movement; mud and steep terrain slow it. Vegetation conceals soldiers, while firing temporarily suppresses that concealment. See [TERRAIN.md](TERRAIN.md).
- A fixed seed supports repeatable comparisons in one environment. Reset restores the starting scenario including its seed; cross-platform deterministic replay is not established.

Fullscreen and health-indicator preferences last for the app session. Map Maker creates complete custom scenarios up to 384 cells wide and 256 tall (one cell is one metre), with resizable terrain, soldiers, doctrine, patrol points, browser-library saves, and versioned JSON import/export. Incomplete drafts can be saved; only valid setups can start a battle. Campaign and puzzles are unavailable. The current target is desktop Chromium. See [MAP_MAKER.md](MAP_MAKER.md).

## Soldier inventory

Soldiers carry a fixed loadout with finite rifle ammunition, grenades, medical kits, food, water, and an entrenching tool. Load and needs affect movement; doctrine controls grenade use, medical use, and behavior when rifle ammunition runs out. Reset restores the full starting state. See [INVENTORY.md](INVENTORY.md) for values and action rules.

## Morale, close combat, and August 1914 (Sprint D, in progress)

Morale and close combat are now in scope, with an August 1914 setting as their first realistic test ([ADR 0014](docs/decisions/0014-suppression-morale-fatigue-and-stance.md)–[ADR 0017](docs/decisions/0017-officer-sidearms-blades-and-weapon-switching.md)). Units whose specification enables morale can be suppressed, pinned, shaken, broken, routed, or surrendered; a battle can end in a `rout`. Soldiers can fix bayonets, charge, and fight hand to hand, and officers carry pistols and blades. The 1914 catalog adds French and German infantry and officers at real scale, with sourced weapon dimensions and provisional ballistic, timing, and morale values. Schema v5 adds the `mission`, `chargeDistance`, and `bayonet` doctrine fields. The legacy infantry has no morale, so the original Skirmish battles behave exactly as before. A built-in 1914 scenario and sprite rendering are still to come.

## Broader first-playable scope

The committed minimum includes a handful of soldiers on two teams, a handful of weapons with different characteristics, a few configurable behavior rules, and autonomous combat that makes those rules observable. It must be reachable from a browser link without installation. The inventory slice retains one rifle and adds grenades, medical supplies, food, water, and per-soldier rules for their use. Further weapon variety and usable doctrine presets remain part of the broader goal. A simple map generator remains proposed; the current maps are handcrafted.

The central success test compares the same starting scenario and seed with different doctrine, and checks for an observable, understandable change in behavior. Native Rust simulation tests and browser integration tests exist; their presence alone does not establish acceptance of the full MVP.

## Outside the MVP

Campaign currency and progression, puzzles, vehicles, artillery, complex logistics, division-scale command machinery, terrain deformation, external terrain/map-service importers, multiplayer, LLM controllers, live orders, general doctrine scripting, and advanced replay tools are deferred. Local scenario documents and JSON transfer are implemented by Map Maker; campaign saves and replay persistence remain deferred.

Related: [architecture](ARCHITECTURE.md), [scope](SCOPE.md), [scale](SCALE.md), [dream goals](DREAM_GOALS.md).
