# MVP

Status: **complete (superseded by Sprint D)**. The first-playable infantry sandbox MVP was achieved prior to Sprint D; active scope and roadmap now live in [docs/sprints/SPRINT_D.md](docs/sprints/SPRINT_D.md), [IMPROVEMENT_PLAN.md](IMPROVEMENT_PLAN.md), and [README.md](README.md).

## Purpose

Demonstrate that changing doctrine produces visible, understandable differences in autonomous combat. The first playable game is a small browser sandbox, not a campaign, puzzle collection, or large-scale war simulator.

## Completed Skirmish & Map Maker baseline

- Place up to 100 soldiers per faction on three handcrafted 32 × 20 battlefields (Training Ground, Ridge and Hollow, Woodland Crossing) or launch built-in scenarios such as *Bois-le-Comte, 22 August 1914* (384 × 256 m). Multiple unit types and weapons are available (legacy infantry plus August 1914 French and German infantry and officers).
- Configure engagement distance (2–400 m, capped by each soldier's weapon range), fallback health (0–100%), positioning preference (Balanced, Cover, Concealment), route preference (Fastest, Protected), fire while moving, mission (Patrol, Hold), charge distance, bayonet / sabre policy, fire spreading (`maxShootersPerTarget`), grenade doctrine, medical doctrine, and out-of-ammo behavior — or inherit overrides across optional recursive unit groups (`game default → faction → ancestor groups → soldier`) authored in Map Maker. Doctrine is resolved before battle and fixed during battle.
- Start with at least one soldier on each side; watch autonomous movement, targeting, fire, close combat, damage, morale, and casualties. Pause, resume, end battle early (draw with `stopped` reason), or reset to the starting setup. Results report winner or draw, reason (`elimination`, `simultaneous_elimination`, `rout`, `timeout`, `stopped`), elapsed time, survivors, casualties (including surrendered), and fled counts. The default time limit is 600 seconds (10 minutes), configurable in setup including a "No time limit" option.
- Each soldier observes enemies within its unit type's spotting budget (subject to terrain/obstacle occlusion, vegetation, and conspicuity) and remembers last sightings for approximately 10 seconds. Ungrouped soldiers do not share sightings; grouped soldiers relay delayed, error-bounded contact reports with direct group-mates and across acting-leader links while within voice range (driving investigation and protected routing, never direct fire). The Skirmish **Viewer** defaults to All-seeing and switches mid-battle to any Faction or Group for presentation-only fog of war.
- Low-health soldiers seek a safer reachable position when they know of a threat; they defend when no threat or safer position is available. Shots use two-term angular dispersion and are traced in 3D: range increases spread, directional partial cover and vegetation can intercept rounds, friendly units on the line of fire can be hit, and full occlusion blocks sight and fire. Higher ground can reveal targets over lower obstacles. Successful hits retain full weapon damage. Stationary combat behaviors (`Engaging`, `Defending`) may attack; moving behaviors (`Advancing`, `FallingBack`, `Investigating`) hold fire unless `fire_while_moving` is enabled.
- Elevation includes hills and depressions. Surfaces and directional slope affect movement speed and route cost. Roads and moderate descents can speed movement; mud and steep terrain slow it. Vegetation conceals soldiers, while firing temporarily suppresses that concealment. See [TERRAIN.md](TERRAIN.md).
- A fixed seed supports repeatable comparisons in one environment. Reset restores the starting scenario including its seed; cross-platform deterministic replay is not established.

Fullscreen and health-indicator preferences last for the app session. Map Maker creates complete custom scenarios up to 384 cells wide and 256 tall (one cell is one metre), with resizable terrain, factions, recursive groups, multiple soldier types, doctrine, patrol points, browser-library saves, and versioned JSON import/export (schema v5). Incomplete drafts can be saved; only valid setups can start a battle. Campaign and puzzles are unavailable. The current target is desktop Chromium. See [MAP_MAKER.md](MAP_MAKER.md).

## Soldier inventory

Soldiers carry unit-type default or scenario-defined loadouts with finite ammunition (including magazine capacities and timed reloads for 1914 firearms), grenades, bayonets, officer blades, medical supplies, food, water, and entrenching tools. Load and needs affect movement; doctrine controls grenade use, medical use, cold-steel switching, and behavior when ammunition runs out. Reset restores the full starting state. See [INVENTORY.md](INVENTORY.md) for values and action rules.

## Beyond MVP: Sprint D (Morale, close combat, and August 1914)

Morale, stance, close combat, officer sidearms/blades, the August 1914 catalog, the built-in *Bois-le-Comte, 22 August 1914* scenario, and procedural live combat/morale UI are implemented ([ADR 0014](docs/decisions/0014-suppression-morale-fatigue-and-stance.md)–[ADR 0017](docs/decisions/0017-officer-sidearms-blades-and-weapon-switching.md), Sprint D Phases 13–18). Units with a morale spec can be suppressed, shaken, pinned (prone), broken, routed, or surrendered, and battles can end in a `rout`. The next Sprint D phase (Phase 19) normalizes these systems across the whole game; 1914 sprite-sheet rendering is deferred to a dedicated art sprint.

## Still deferred (outside current sprints)

Campaign currency and progression, puzzles, vehicles, artillery, complex logistics, division-scale command machinery, terrain deformation, external terrain/map-service importers, multiplayer, LLM controllers, live orders, general doctrine scripting, and advanced replay tools remain deferred. Local scenario documents and JSON transfer are implemented by Map Maker; campaign saves and replay persistence remain deferred.

Related: [architecture](ARCHITECTURE.md), [scope](SCOPE.md), [scale](SCALE.md), [dream goals](DREAM_GOALS.md), [Sprint D](docs/sprints/SPRINT_D.md).
