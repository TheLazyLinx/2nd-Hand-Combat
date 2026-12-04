# Terrain rules

Terrain is static during a battle and resolved by the Rust core. One horizontal world unit represents one metre for these calculations. The following values are initial gameplay tuning, not claims of physical realism.

## Ground and surfaces

Maps contain width × height surface cells and (width + 1) × (height + 1) elevations in row-major order. Elevations can be negative. Each cell's northwest-to-southeast diagonal defines two linear ground triangles, shared by movement and sight queries. Obstacles occupy rectangular cell footprints and extend a specified height above the ground throughout that footprint. Both low and full-height obstacles block movement.

| Surface | Movement multiplier | Spotting-distance multiplier | Vegetation height | Vegetation stop / m |
| --- | ---: | ---: | ---: | ---: |
| Open | 1.00 | 1 | 0 m | 0.00 |
| Road | 1.15 | 1 | 0 m | 0.00 |
| Mud | 0.60 | 1 | 0 m | 0.00 |
| Brush | 0.80 | 2 | 1.8 m | 0.04 |
| Woodland | 0.70 | 3 | 3 m | 0.10 |

All gameplay values live in Rust. The browser receives surface definitions and cell readouts through the catalog. Elevation shading and interpolated contour lines are presentation only. Cell inspection shows surface movement cost; a moving soldier's status includes its current movement effect from terrain, load, and needs.

## Sight, cover, and concealment

Sight, shot, and spotting queries read eye height, muzzle height, target sample heights, and spotting range from each unit definition. For baseline infantry, eyes are 1.6 m above local ground, shots start at 1.4 m, and target samples are at 0.4, 0.9, and 1.4 m. Terrain and solid obstacles block physical sight. Sight/shot segments split at grid and triangle boundaries; the core compares linear ray and ground heights exactly within each interval. Ground above the ray blocks it; touching an obstacle's top or side counts as blocked, including corner grazing. A small numerical tolerance keeps boundary handling stable.

Shots are resolved by two-term angular dispersion and 3D ray tracing rather than a flat hit-probability roll. Each shot aims at the horizontal centre of the target's body (`body_radius` 0.25 m, `body_height` 1.75 m standing / 0.55 m prone for infantry) and the vertical centre of its currently visible target sample span, applies independent seeded horizontal and vertical angular errors (see [INVENTORY.md](INVENTORY.md) for dispersion math and calibration), and traces in 3D until `max_range` or map exit. First collision along the ray wins among any living soldier body (any faction, excluding the shooter), solid obstacles, the ground heightfield, and below-canopy vegetation (continuous world-space stopping chance per metre travelled: provisional `0.04/m` in Brush and `0.10/m` in Woodland). Partial cover therefore works geometrically by intercepting rounds on the obstacle, while unblocked target sample exposure remains in use for aim-point selection, positioning, and protected routing. Successful hits retain full weapon damage; friendly units on the line of fire can be hit. Low obstacles are initially 0.9 m and full-height obstacles 2.4 m. Protection depends on direction and relative elevation; an elevated shooter may see over an obstacle. Full occlusion blocks shooting both ways. There is no peeking; infantry and officers can drop prone when pinned or broken ([ADR 0014](docs/decisions/0014-suppression-morale-fatigue-and-stance.md)), lowering eye, muzzle, and target sample heights.

Baseline infantry spotting has a 300 m maximum distance and budget (with 30 m base voice range for group contact sharing, leadership, volley cues, and Officer Mode voice orders; nearby gunfire and blasts attenuate effective voice range up to 65% under heavy fire, see [ADR 0021](docs/decisions/0021-officer-mode-v1-and-voice-attenuation.md)). Distance inside vegetation counts at the surface's spotting multiplier only for the portion of the ray below the canopy. Within two units, solid geometry permitting, enemies are detectable. Firing removes the shooter's vegetation concealment for 40 simulation ticks (two seconds), without bypassing solid cover or the observer's maximum sight range. No spotting random rolls are used.

Soldiers independently observe enemies and retain each enemy's last-known position for about ten seconds. Routing considers those known threats; investigation follows the latest selected target's sighting. Unseen enemies never update remembered positions; ungrouped soldiers do not share sightings, while grouped soldiers relay delayed, error-bounded contact reports along the group tree within attenuated voice range ([ADR 0011](docs/decisions/0011-contact-sharing-and-fog-of-war.md)). Acquiring or losing a target interrupts the usual decision interval. Combat rechecks visibility after movement, and supports swept ground/beaten-zone fire with strong known-friendly reticence without reading unseen enemy positions ([ADR 0019](docs/decisions/0019-ground-beaten-zone-fire-and-friendly-reticence.md)). All shooters use the same pre-fire reveal state; firing reveal and simultaneous damage apply after those checks.

Grenade throws require a clear straight path between eye heights and land at the aim point plus a seeded 2D normal offset proportional to throw distance (lobbed throws do not collide with obstacles in flight). Terrain and solid obstacles block blast fragments from 0.3 m above the actual landing point to each soldier's body sample heights; vegetation does not. See [INVENTORY.md](INVENTORY.md) for blast, dispersion, and friendly safety rules.

## Travel and doctrine

Base movement speed comes from the unit definition (1.4 m/s for baseline infantry, scaling up to 2.2× on a bayonet charge). Grade is signed elevation change divided by horizontal distance within each traversed triangle. Uphill speed is multiplied by `1 / (1 + 2 × grade)`. Descent through 20% grade increases speed linearly to 1.15. From 20% to 60% descent the multiplier decreases linearly to 0.55. Grades above 60% are impassable in either direction. Surface and slope multipliers multiply, with an overall cap of 1.30.

Movement spends the fixed 0.05-second step across each encountered surface and triangle boundary. Load and needs scale that movement budget uniformly without changing route topology; see [INVENTORY.md](INVENTORY.md). Routing uses these same travel times, eight neighbours, swept 0.25 m soldier clearance, deterministic ties, and no obstacle corner cutting. A direct route is used only when valid and no slower than the computed fastest route. Routes are cached until the destination, route preference, or known threats materially change.

- **Fastest** minimizes travel time, including terrain effects.
- **Protected** multiplies edge time by `1 + 2 × exposure`, using maximum exposure along the edge and across known threats. Exposure combines physical shot exposure and detectability. Hidden enemies supply no information.
- **Balanced** positioning seeks lower combined incoming exposure; **Cover** prioritizes physical shot protection; **Concealment** prioritizes greater spotting difficulty (normalized against observer spotting range). Candidate firing positions must be reachable, nearby, within effective engagement distance (`min(doctrine engagement distance, equipped weapon range)`), and permit detecting and shooting the target.

Engagement and withdrawal search radii come from each unit type's `TacticsSpec` (for baseline and 1914 infantry: 10 m engagement reposition and 40 m withdrawal using bounded ring sampling and a nearest-4 threat cap). Withdrawal candidates may completely break sight/fire; protected positions take priority, followed by safer allies and increased threat distance. Chosen goals are retained while still useful, avoiding oscillation as protection starts taking effect. A soldier whose last sighting is hidden by full cover can investigate a reachable opening to reacquire it.

## Presets and limits

Training Ground supplies a road, low obstacles, and a central wall with openings. Ridge and Hollow supplies a gradual 6.0 m ridge and a 4.5 m depression. Woodland Crossing supplies vegetation, mud, an exposed road, and defensive obstacles. All three built-in presets are 128 × 80 m and allow up to 100 soldiers per faction.

Loading another setup replaces its map and placements. Battle reset restores its starting map, units, doctrine, and seed. The Skirmish viewer defaults to all-seeing and can switch mid-battle to any faction or group for presentation-only fog of war; terrain status, directional protection, and bounded shot/blast/melee impact events describe the simulation's current state. [Map Maker](MAP_MAKER.md) authors maps and complete scenarios up to 384 × 256, including browser saving and JSON transfer. Procedural generation, terrain destruction, and ballistic drop/time of flight remain outside this feature. Cross-platform deterministic replay remains unproven.
