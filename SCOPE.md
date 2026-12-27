# Scope

Status: product direction, with an initial Skirmish slice implemented and broader first-playable work remaining.

Source: Game Architecture Options planning discussion, 30 October 2026. This document separates the game's identity from features that remain outside the MVP.

## Core identity

2nd Hand Combat is a browser-based strategy and combat simulation game with 2D, sprite-based visuals viewed from above or a similar perspective.

The player primarily configures how units behave, then watches autonomous combat. Doctrine means the rules and parameters that guide that behavior: when to fire, when to move or withdraw, and how to use cover.

The intended presentation is a straightforward browser game: open a link, reach a splash screen, and enter a mode. The current shell offers Skirmish, Officer Mode, Map Maker, and Options; Campaign and Puzzles are unavailable.

The central gameplay test is whether changing doctrine produces visible, understandable changes in unit behavior.

## Product direction

- Provide usable doctrine presets and simple adjustments instead of requiring players to program behavior from scratch.
- Support configuration by unit or unit type as the product develops.
- Allow parameters and behavioral triggers to express decisions such as holding position, holding fire, seeking cover, or withdrawing.
- Keep weapons and behavior definitions driven by data.
- Keep decisions separate from movement and combat execution so future control methods can be added.
- Allow customization later without implementing a general customization framework in the MVP.

The current slice offers engagement distance, fallback health, position and route preferences, fire on the move, grenade and medical rules, and empty-rifle behavior, configured through optional recursive unit groups with doctrine inheritance (game default → faction → ancestor groups → soldier) as well as per-soldier overrides. Sprint E added squad formations, fire discipline, and curated doctrine presets; Sprint F added fire posture, fire between rushes, the `holdFire` discipline, and group standing plans whose Plan B / Plan C contingencies trigger on perceived state. Sprint G added fire tempo and tempo latitude (how long soldiers aim, and how far they may adapt it to range) and plan steps that wait for another squad to reach its position. A general behavior-trigger editor remains open.

## Intended modes

| Mode | Intended role | Release status |
| --- | --- | --- |
| Skirmish | Configure a sandbox battle and experiment with doctrine | Initial slice implemented |
| Map Maker | Author complete Skirmish scenarios and save or share JSON files | Implemented |
| Officer Mode | Command the battle as a physical officer on the map, issuing squad-level live orders subject to command delay, morale compliance, and second-in-command succession | Implemented |
| Soldier Mode | Directly control one soldier inside the same battle | Future ([North Star](#north-star)) |
| Puzzles | Solve constrained combat scenarios through behavior configuration | Future |
| Campaign | Earn currency and spend it on soldiers and weapons across battles | Future |

All modes should use the same combat simulation. Restrictions, scenario construction, and progression distinguish them.

Skirmish and Officer Mode may link two battles into one operation, in which the survivors of the first fight the second (approved 27 December 2026, [#236](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/236)). This is not Campaign: there is no currency, no buying of soldiers or weapons, and nothing carries over from one operation to the next.

Random maps are part of the intended direction; the current slice uses three handcrafted terrain presets. A future initial generator can be small and simple. Custom maps and full scenarios are authored in Map Maker. Real-world map services and image-derived maps remain future possibilities.

## Player control

Autonomous behavior is the core mechanic. Skirmish uses doctrine configured before the battle and has no live micromanagement; groups may follow pre-authored standing plans that run without player input.

Officer Mode permits live orders (direction approved 2 December 2026), restricted as follows:

- Orders are squad-level and are issued by a physical commander unit on the map, not by an all-seeing player.
- Orders reach squads after a physical command delay that depends on the commander's position, voice range, and combat noise.
- Delivered orders enter the simulation as intentions through the same controller boundary and morale gate as doctrine, so units may hesitate or fail to comply; they never bypass simulation rules.
- If the commander falls, command passes to the next acting leader instead of ending the battle.
- Officer experience bounds the command span and how many order steps and Plan B / Plan C contingencies a plan may carry; contingencies trigger only on what the commander's side has perceived.
- Soldiers may disobey for logical reasons (refusing danger-close fire, balking at a charge, falling back when shaken, wounded, and out of a leader's voice), never by leaving cover, and each refusal is reported.

Direct control of a single soldier (Soldier Mode) is a future direction and not current scope. Whether Campaign and Puzzles permit live orders is unresolved.

## Scope boundary

The MVP is a handful of soldiers, a handful of weapons, simple terrain, and a few behavior rules.

Campaign progression, puzzle content, advanced doctrine editors, leadership/morale systems and division-scale command structures, vehicles, complex logistics, large-scale terrain deformation, nuclear effects, and LLM controllers are outside that baseline.

Large battles are a long-term ambition, not a requirement to build every underlying system before demonstrating the core mechanic.

## North Star

Long-term direction agreed with the project owner on 2 December 2026. It is direction, not current scope.

1. **One deterministic simulation, three ways to play.** Every mode runs on the same browser-independent Rust core and shares its terrain, ballistics, morale, equipment, and fog-of-war rules; the modes sit side by side as sub-modes of one shell.
   - *Doctrine Mode (Skirmish):* configure doctrine, formations, and standing plans, then watch autonomous combat. Campaign archetype: *Order of Battle*, carrying an independent combat element through a war.
   - *Officer Mode:* a physical commander issuing squad-level orders under command delay, morale compliance, and second-in-command succession. Campaign archetype: *Close Combat III*, carrying units across battles, buying and selling equipment and sub-units, with veteran officers earning wider command and contingencies.
   - *Soldier Mode:* direct top-down control (WASD and mouse aim) of one soldier inside the same battle. Campaign archetype: *Running with Rifles*, a campaign spanning one battle, with rank and character carried forward.
2. **Chronological escalation, August 1914 to modern warfare (Ukraine).** History drives mechanical progression. August 1914 strips infantry combat to its barest elements: bolt-action rifles, pistols, bayonets, officer blades, cloth caps, and heavy crew-served machine guns; no grenades, light machine guns, submachine guns, or steel helmets. Selected 1914 scenarios also support light field guns, off-map batteries and local damage to single-storey buildings, vegetation and ground. Wider 1914 armies follow (the BEF first, later Serbia, Austria-Hungary, and Russia), then 1915–1918 layers grenades, trenches and wire, steel helmets, light machine guns, infiltration tactics, submachine guns, heavy artillery, and early armour. Later eras add combined arms, vehicles, radios, drones, and kilometre-scale multi-day operations ([ADR 0012](docs/decisions/0012-world-scale-and-terrain-resolution.md), [ADR 0013](docs/decisions/0013-time-compression-for-multi-day-sequences.md)).
3. **Historical tactics live in doctrine, not hardcoded scripts.** Rigid 1914 tactics (volley fire, formation over cover, waiting on the officer, low initiative, high inertia) are data-driven doctrine rules and presets, not era locks, so the same soldiers, map, and seed can compare 1914 close-order doctrine with later loose skirmish doctrine.

## Unresolved product questions

- Weapon variety, additional doctrine controls, and future victory rules beyond the current slice.
- How much individual configuration is necessary in the first release.
- Restrictions for Soldier Mode direct control, and whether Campaign and Puzzles permit live orders.
- Final campaign economy, puzzle structure, and content progression.
- Supported devices and the minimum acceptable browser experience.

The existing README records an intended later open-source or possibly Creative Commons release. No license has been selected or granted; these planning documents do not change that status.
