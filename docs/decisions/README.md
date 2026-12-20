# Architecture Decision Records

This directory records approved technical, gameplay, and workflow decisions for 2nd Hand Combat so contributors and agents can rely on the repository rather than chat history.

## Index

| ADR | Title | Status | Target phase |
| --- | --- | --- | --- |
| [0001](0001-performance-targets.md) | Performance targets | Accepted | 0C, 1, 2, 6 |
| [0002](0002-base-materials-and-custom-loadouts.md) | Game-wide base materials and custom loadouts | Accepted | 3 |
| [0003](0003-fire-on-the-move-doctrine.md) | Fire on the move as a doctrine option | Accepted | 3, 4 |
| [0004](0004-battle-time-limit-and-end-battle.md) | Battle time limit, unlimited mode, and End battle | Accepted | 3, 4 |
| [0005](0005-svelte-5-runes-migration.md) | Full migration to Svelte 5 runes | Accepted | 7 |
| [0006](0006-automated-verification-and-ci.md) | Automated verification, generated contracts, and CI | Accepted | 0A, 0B, 0C |
| [0007](0007-agent-workflow-and-human-checkpoints.md) | Agent-maintained workflow and human-approval checkpoints | Accepted | 0D |
| [0008](0008-scaling-spatial-grid-and-storage-layout.md) | Spatial grid, compact binary snapshots, and storage layout evaluation | Accepted | 6 |
| [0009](0009-ballistic-dispersion-and-traced-shots.md) | Ballistic dispersion and traced shots (recorded retrospectively) | Accepted | 9 |
| [0010](0010-recursive-groups-doctrine-inheritance-and-acting-leaders.md) | Recursive groups, doctrine inheritance, and acting leaders (recorded retrospectively) | Accepted | 10 |
| [0011](0011-contact-sharing-and-fog-of-war.md) | Contact sharing along the group tree and fog of war | Accepted | 11, 12 |
| [0012](0012-world-scale-and-terrain-resolution.md) | World scale and terrain resolution | Proposed | Post-Sprint C |
| [0013](0013-time-compression-for-multi-day-sequences.md) | Time compression for multi-day sequences | Proposed | Post-Sprint C |
| [0014](0014-suppression-morale-fatigue-and-stance.md) | Suppression, morale, fatigue, and stance | Accepted | Sprint D 14 |
| [0015](0015-melee-and-the-bayonet-charge.md) | Melee and the bayonet charge | Accepted | Sprint D 15 |
| [0016](0016-the-1914-setting-and-realistic-calibration.md) | The 1914 setting and realistic calibration | Accepted | Sprint D 16–17 |
| [0017](0017-officer-sidearms-blades-and-weapon-switching.md) | Officer sidearms, blades, and weapon switching | Accepted | Sprint D 16 |
| [0018](0018-1914-squad-formations-volley-inertia-and-presets.md) | 1914 squad formations, volley fire, inertia, initiative, and doctrine presets | Accepted | Sprint E 22 |
| [0019](0019-ground-beaten-zone-fire-and-friendly-reticence.md) | Ground / beaten-zone fire, friendly-fire reticence, and disobedience seam | Accepted | Sprint E 21b |
| [0020](0020-objective-zones-and-territorial-victory.md) | Objective zones and territorial victory | Accepted | Sprint E 23–24 |
| [0021](0021-officer-mode-v1-and-voice-attenuation.md) | Officer Mode v1 and voice attenuation under fire | Accepted | Sprint E 23–24 |
| [0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md) | Crew-served heavy machine guns, real mounts, malfunctions, and weapon proficiencies | Accepted | Sprint F 29, 31 |
| [0023](0023-two-layer-wound-and-combat-fitness-model.md) | Two-layer wound and combat fitness model | Accepted | Sprint F 28, 31 |
| [0024](0024-officer-mode-v2-order-queues-contingencies-and-disobedience.md) | Officer Mode v2: experience-scaled capacity, order queues, Plan B/C conditionals, and active disobedience | Accepted | Sprint F 30, 31 |
| [0025](0025-fire-postures-and-kneeling.md) | Fire postures and kneeling; movement under fire | Accepted | Sprint F 32 |
| [0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) | Aiming time, fire tempo, and command-paced volleys | Accepted | Post-Sprint F balance |
| [0027](0027-fitted-cover-postures-and-ducking.md) | Fitted cover postures, gun-laying bodies, and ducking between shots | Accepted | Post-Sprint G balance |
| [0028](0028-1914-sidearms-carbine-binoculars-and-ncos.md) | 1914 sidearms, the Berthier carbine, field binoculars, and NCOs | Accepted | H1 |
| [0029](0029-five-man-mg-crews-setup-pacing-and-cyclic-bursts.md) | Five-man MG crews, setup pacing, and cyclic-rate bursts | Accepted | H2 |
| [0030](0030-analytic-ballistic-drop-and-sights-as-issued.md) | Analytic ballistic drop and sights as issued | Accepted | H3 |
| [0031](0031-wound-lethality-timed-dressing-pacing-and-rifle-pit-scrapes.md) | Wound lethality, timed field dressing, pacing, and rifle-pit scrapes | Accepted | H4 |
| [0032](0032-regulation-doctrine-charge-trigger-entrenching-and-national-specs.md) | Regulation doctrine, charge trigger, entrenching on hold, and national specs | Accepted | H5 |
| [0033](0033-room-terrain.md) | Single-storey rooms and battlefield changes | Accepted | C1 |
| [0034](0034-light-field-artillery.md) | Light field artillery and crewed guns | Accepted | C2–C3 |

## Adding or updating records

- Number new ADRs sequentially (`0008-short-title.md`) and add them to the table above.
- Keep each record short: Context, Decision, Consequences, and any Open Questions.
- Do not silently rewrite an accepted ADR to reverse it. Add a new ADR that supersedes it and cross-link both files.
- Decisions that add dependencies, bump scenario `schemaVersion`, change doctrine meaning, alter scope documents, or change governance checkpoints require human approval (see [ADR 0007](0007-agent-workflow-and-human-checkpoints.md)).
