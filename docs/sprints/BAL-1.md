# BAL-1 — What can a 1914 rifleman see and hit?

Proposed sprint for [issue #53](https://github.com/TheLazyLinx/2nd-Hand-Combat/issues/53) · 19 December 2026 · baseline `f39b98d`

## What should change on the battlefield?

A section taking fire from a wall may know where to look long before anyone sees a man to shoot at. A corporal can pass down a useful range estimate, or a bad one. The men can lose the ability to advance and still defend themselves. A well-supported advance should have a chance to exploit a lull. An unsupported rush into intact fire can still be disastrous.

Prioritise believable behaviour, using period evidence where comparable. Keep the 25–33% French win band at 3:1 as a reference only. Leave maps, forces, plans, deadlines and weapon manufacture quality alone. Keep soldiers of the same specification alike. Differences should emerge from what each sees, hears and experiences.

## Evidence to reproduce

The [earlier 20-seed comparison](https://github.com/TheLazyLinx/2nd-Hand-Combat/blob/0008ab2/docs/plans/HISTORICAL_1914_REALISM.md#L432-L508) recorded 17 French wins in reinforced La Ferté and none on its flank. Château-Bois gave 13 wins under the original plans and 2 or 3 with scripted fire and manoeuvre.

Fresh La Ferté observations at 141 versus 47, seeds 1–4, from the report and temporary probes:

| Plan | Observed | Question |
| --- | --- | --- |
| Original reinforced attack | Four French wins averaging 223 seconds. Mean casualties 72.5 French and 46.25 German. No charges. | Why do both forces lose so many men so quickly? |
| Same attack, infantry groups only | French 236 enemy hits in 882 shots, German 214 in 617. All those hits beyond 150 m. | How much comes from exposure, target selection, accuracy or hitting another man? |
| Reinforced flank | Four German holds. All five French gun crew down before each first charge. The team's last shot preceded it by 70–110 seconds. Three holding rifle squads fired zero rounds. | What fire actually reached the defenders during the rush? |
| Flank without German MG mounts, crews retained | Four German holds, zero melee strikes. | Can rifles alone stop the same plan? |

These are small samples. The hit denominators include all shots by those groups. They cannot establish accuracy against a single target at 200 m. The flank provides an example of failed support. It cannot tell us whether effective covering fire works.

## Work in order

### 1. Establish a repeatable comparison

- [x] In `crates/sim-bench`, reproduce the measurements without drawing randomness or changing battle state. Separate rifles from MGs, direct from area fire, intended hits from incidental and friendly hits, and hits from casualties. Carry the intended target on each shot record next to the man struck, so a hit on another man is not counted as an intended hit; this adds a field to the record only and must leave `npm run report:doctrine` unchanged. Count shots at each range including misses. Report observation opportunities, time to identification, shots taken and hits separately. Done as `node scripts/tool.mjs cargo run --release -p sim-bench -- fire1914` (same options as `report1914`), reading the opt-in `Battle::record_shots` log; the doctrine fingerprints are unchanged.
- [ ] Use a stationary, exposed standing target at 200 m and a prone ordinary rifleman with ten rounds. Compare known range, unopposed combat, intermittent incoming fire and sustained fire with a nearby casualty. Keep weapon, posture and fire tempo constant. Use repeated seeds, a fixed observation period and report unfired rounds. Repeat with fleeting exposure and cover. Sample 100 and 300 m as checks.
- [x] Review the [historical evidence](#historical-evidence-for-calibration) for the owner's initial expectations of 4–5, 2–3, 1 and 0.5 hits per ten respectively. All four remain hypotheses. No like-for-like 1914 combat percentages were established.
- [ ] Record hits per minute as well as hits per shot. Compare a lone target against a line of targets at the same range. Include a short exposure with an unexpected location and a partly exposed target. (The shared wrong estimate and the unobserved miss need the range estimate from step 2 and are checked there.)

### 2. Make rifle fire depend on what was observed

- [ ] Before adding to them, split [`perception.rs`](../../crates/sim-core/src/perception.rs) (511 lines) and [`sharing.rs`](../../crates/sim-core/src/sharing.rs) (525 lines) into coherent submodules under the line cap, with no change in behaviour.
- [ ] Start with the [sampled sighting](../../crates/sim-core/src/perception.rs) and audit [target selection](../../crates/sim-core/src/aim/select.rs) through [shot execution](../../crates/sim-core/src/aim/mod.rs). A held sighting currently leads to a live aim position. Test a moving target between samples. Preserve obstruction and safety checks, but never silently track its new coordinates or posture. Trace against real bodies and terrain.
- [ ] Limit graduated spotting to three practical states for 1914 rifle fire. No useful cue, a suspected patch of ground, or an identified target. Use exposure time, distance, movement and existing concealment on the current sampling schedule. A fleeting cue can direct attention. Only identification permits direct fire. Preserve existing permission and ammunition rules for area fire. A cue must never reveal an unseen soldier through reports, targeting, the viewer or the after-action report. Amend ADR 0016 (spotting), ADR 0019 and ADR 0026 §1 (target selection and the aim hold) to match.
- [ ] Keep a bounded, deterministic range estimate for the observed position. Repeated shots retain the error. Better observation or a credible correction can improve it. Expire it when the reference is stale. Share the estimated location through existing delayed, noise-limited [reports](../../crates/sim-core/src/sharing.rs). A receiver computes range from his own position. Relaying the same report must not create independent confirmation. Derive the error from a hash of the shooter, the observed target and the observation tick, or from a separate stream, never from the simulation's main random stream, so the change can be measured on its own and does not reshuffle every later draw. Amend ADR 0030 §3, which currently states there is no range-estimation error.
- [ ] Use estimated range for [sight setting and hold-under](../../crates/sim-core/src/ballistics/trajectory.rs), keeping physical flight distance exact. Verify known-range shots match the existing trajectory. Preserve fixed sights, MG ranging and mechanical dispersion. Measure each change separately. If range error has little effect at 200 m, report that result. Run `npm run report:doctrine` as soon as range error is wired in to learn early whether fingerprints move (AGENTS.md checkpoint 3); stop for the owner if they do, and likewise before changing any existing test that assumes live tracking (checkpoint 4).
- [ ] With the estimate in place, give a group one shared, deliberately wrong estimate, and check whether a miss the shooter cannot observe changes his estimate (moved from step 1).

### 3. Check what happens under fire

- [ ] Compare the same short advance with support absent, ending early, or active during the advance in a controlled fixture. Measure incoming rounds around the threatened defenders, their return fire, time down, recovery after the last burst, ground gained and losses. In La Ferté also log crew status, last support shot and first charge. Report absent charges explicitly.
- [ ] Audit [near misses and impacts](../../crates/sim-core/src/morale/events.rs) before changing weights. Test overhead fire, strikes against the shielding wall, harmless distant noise and a direct threat. Count each round once per recipient. Suppression must work without identifying the shooter.
- [ ] Only if a measured gap remains, trial one bounded change to existing suppression or recovery. Check whether repeated harmless bursts behind sound cover permit cautious recovery and renewed danger interrupts it. Keep the simpler model if it already does this. Defer a general threat-learning system.

## Exit checks

- [ ] Repeat seeds 1–4 after each step. For the final comparison run seeds 1–20 on both revisions for the reinforced variants of La Ferté and Château-Bois, plus original Bois-le-Comte (`--scenario bois-le-comte --variant "as authored"`) and Vaux (`--scenario encounter`) as controls. Use `node scripts/tool.mjs cargo run --release -p sim-bench -- report1914 --seeds 20 --scenario la-ferte --variant "French 3:1"` and the corresponding filters. `--variant` keeps every variant whose name contains the text, ignoring case: here both La Ferté 3:1 variants and all three Château-Bois 3:1 variants, including the two fire-and-manoeuvre ones. Ship one PR per step so each behaviour or fingerprint change is reviewed on its own. Compare win reasons, elapsed time, losses, flight and effective fire. Explain changes including surprising regressions. No victory or melee quota.
- [ ] Show deterministic replay, stale-contact and fog regressions, persistent range error, correction with and without communication, and a live-support comparison. Record any remaining implausible outcomes against #53. If lethality remains unexplained, keep it open.
- [ ] Run `npm run verify:fast` on every change. Before merge run `npm run verify`, `npm run report:doctrine` and unloaded `npm run bench:rust:check`. Check the release Worker in Chromium for fog, replay and step timing. Keep existing budgets. Follow [AGENTS.md](../../AGENTS.md), especially owner review before doctrine meaning or fingerprint changes.

## Scope boundary

Keep the sprint focused on the exchange of fire. If time runs short, retain the measurements, observed aim and shared range work before adding suppression changes. Keep the existing charge and surrender rules this sprint. Track the final rush, defender shock and contagious surrender separately so their effects can be distinguished from changes to incoming fire.

Later work can address command initiative, loss of support, fallible signals and physical runners, wounded behaviour, detailed melee, individual personalities and decisions to withdraw or end a battle. No new command system, scenario format or player controls are required here.

## Historical evidence for calibration

Research pass, 19 December 2026. **Measure how often a soldier gets a useful shot before changing how accurately he fires it.** At La Ferté the numerator includes any enemy struck, potentially a different man behind the intended target. A high hit fraction can coexist with very few firing opportunities. Check how many rifles can return effective fire during the seconds that matter to an advance.

### What soldiers were taught

**France.** Commandant Félix Chapuis, [L’Instruction théorique du soldat par lui-même, 22nd edition, 1913–14](https://www.gutenberg.org/files/39884/39884-h/39884-h.htm), pp. 73–78, questions 140–152, distinguishes the number of shots a man fires in a minute from the number he puts on target in that minute. Three details matter here.

- An isolated man was to seek a view, cover and a rest, judge the distance in broad bands, fire sparingly and watch the effect. The guidance distinguished a single man out to 400 m from a group of four or more out to 600 m. These are limits on when to fire. They say nothing about the probability of spotting a particular prone man.
- In a group the leader controlled opening, stopping and resuming fire. The men checked the ordered sight setting and relayed commands. The suggested ceilings were 8–9 rounds a minute, or 11–12 with magazine fire. Compare a short opportunity with sustained fire including reloads. A ceiling gives no reason to force every man to shoot at that rate.
- Training included instruction out to 400 m, individual problems at unknown distances and group work. The captain classified men across the season's technical and tactical work. The top insignia was capped at one fifth of corporals and men. Neither the award nor the classification establishes how often the average recruit hit a standing man at 200 m.

The [1905 French firing regulation, updated April 1912, selected passages](https://kwize.com/fr/textes/R%C3%A8glement-sur-l-instruction-du-tir-de-l-infanterie-approuv%C3%A9-par-le-ministre-de-la-guerre-le-31-ao%C3%BBt-1905-%C3%A0-jour-au-30-avril-1912/) describes using prominent terrain points as range references, a 2 m square target surface in one exercise, and company discretion in distributing ammunition. Do not equate paper hits with body hits or allowances with rounds actually fired. The complete [Gallica scan](https://gallica.bnf.fr/ark:/12148/bpt6k6556551p) could not be checked directly.

**Germany.** Arthur Fonjallaz's contemporary review of the 21 October 1909 instruction, [“Tirs de combat”, Revue militaire suisse 57 (1912), pp. 471–474](https://doi.org/10.5169/seals-339426), describes two standing exercises per class, a 30 cm high head target replacing a bust target, and field practice recognising fleeting opportunities, changing pace and watching the leader. These details justify testing small exposures. They do not establish an average score. The exact pass tables in the [1909 German manual](https://openlibrary.org/books/OL24243289M) remain unverified.

Colonel Balck, [Tactics, vol. I, fourth edition, English translation 1911](https://www.gutenberg.org/cache/epub/64927/pg64927-images.html), pp. 135–146, describes platoon fire direction through squad leaders, including the target and sight setting. All men practised range estimation out to 800 m. He describes reporting bounds 100 m apart at ranges up to 500 m. That interval is a communication convention, not a measured error distribution. He also lists the stringent conditions needed to see the fall of trial shots. An unseen miss should give no automatic correction.

**Implication for formation fire.** A nearby line can share a wrong setting and miss together. A delayed report to a displaced group should convey a reference from which it judges its own range. Test both. A relayed report should never sharpen itself with each hop. Keep the existing individual and group controls for this sprint.

### What numbers can we use?

| Evidence | Result | Appropriate use |
| --- | --- | --- |
| Italian trials reported by [Balck, pp. 140–141](https://www.gutenberg.org/cache/epub/64927/pg64927-images.html), 100 skirmishers, 6.5 mm rifles, 30 m wide by 1 m high plate, 500 m | At four shots/min, measured vs estimated range gave 21.5% vs 14.8% hits. At fourteen shots/min, 15.8% vs 11.3%. | Compare direction of effects for tempo and range knowledge. The target spans a whole line. |
| Rohne's calculations reproduced by [Balck, pp. 169–172](https://www.gutenberg.org/cache/epub/64927/pg64927-images.html), fair shots, target 1 m high | Correct vs individually estimated elevation gave 50.4 vs 47.8 hits per hundred at 400 m, 23.3 vs 13.9 at 800 m. | Theoretical comparison. Expect range errors to matter more at distance. No extrapolation to a lone man at 200 m. |

**A later comparison near 200 m.** Norman Hitchman, [Operational Requirements for an Infantry Hand Weapon, ORO-T-160 (1952)](https://www.cfspress.com/sharpshooters/pdfs/Operational-Requrements-For-An-Infantry-Hand-Weapon.pdf), pp. 15–17, 50–51, tables A1–A2 and figures A2, A6, A10, A14, A18, A22, A26 and A30. Two Fort Belvoir trials in 1951 used prone US soldiers, M1 rifles and battle sights. At 205 yards (187.5 m), men fired once per three-second silhouette exposure. The lowest qualification was called marksman. The table counts hits on the silhouette only, excluding strikes on the surrounding screen.

| Group | Trial 1 | Trial 2 | Pooled hits / shots |
| --- | ---: | ---: | ---: |
| Lower qualification, individual fire | 19/72 | 12/72 | 31/144 (21.5%) |
| Expert, individual fire | 36/80 | 22/64 | 58/144 (40.3%) |
| Lower qualification, simultaneous fire | 4/32 | 10/65 | 14/97 (14.4%) |
| Expert, simultaneous fire | 12/32 | 19/64 | 31/96 (32.3%) |

This tests hitting a briefly presented head-and-torso silhouette. It does not isolate detecting it. The sample was selected by skill, the equipment and era differ, and nobody was shooting back. The two higher figures in the owner's proposed curve look possible under some conditions. These trials cannot validate that curve. The [US Infantry School's 1966 Small Arms Handbook, §19](https://www.airforcebase.net/uploads/marksmanship/Army_Small_Arms_Handbook_c.1966-DTIC.pdf#page=19) separately describes individual detection beyond 300 m as uncommon. Avoid a hard 300 m cutoff or treating yards as metres.

### How much would range error change this build?

For a level 200 m shot, substitute an estimated 150 or 250 m into the existing [sight and hold calculation](../../crates/sim-core/src/ballistics/trajectory.rs) while keeping the real path at 200 m. Using the [current rifle parameters](../../crates/sim-core/src/definitions/ww1/arms.rs), the change in strike height relative to perfect ranging is about **−12 or +13 cm for the Lebel** and **−9 or +9 cm for the Gewehr 98**. This is a calculation with the game's provisional model, before dispersion. It is not a measured service result. The same error matters more against a head above a wall than a whole standing man.

For reproduction, let D be the model's drop, R the estimate and S the selected sight. At 200 m the vertical offset in metres is `200 × min(D(S)/S, D(R)/R) − D(200)`. Chapuis questions 142 and 146 describe a low sight through 250 m, going to the higher graduation between marks, a 400 m close-combat recommendation and a low aim on the visible target. The game's nearest-setting rule and exact compensation are approximations. Check the relationship between sight choice and aim point before proposing any change to [ADR 0030](../decisions/0030-analytic-ballistic-drop-and-sights-as-issued.md).

### What happened under fire?

- **Maissin, 22 August 1914.** French 116th Infantry, 6th Company, halted under rifle and MG fire without a clear target. After glimpsing a few Germans the captain ordered six rounds per man toward the outskirts. The account emphasises restoring control. The subsequent attack succeeded. [US Infantry School, Infantry in Battle, chapter XXIV, example 1, drawing on Major Pugens](https://www.ibiblio.org/hyperwar/USA/rep/InfantryInBattle/InfantryInBattle.asp). This supports a stalled yet recoverable attack and limited area fire. It cannot establish that the six shots suppressed the defenders.
- **Bertrix, same day.** A [translated account attributed to German Infantry Regiment 88](https://german1914.com/the-battle-of-the-frontiers/) describes Frenchmen approaching undetected until machine gunners noticed bayonets above young trees. Treat this as a secondary illustration of different observers picking up different clues, with no numerical detection threshold.
- **Perceived danger.** [Balck, pp. 174–176](https://www.gutenberg.org/cache/epub/64927/pg64927-images.html) discusses poorer shooting with sudden danger, prolonged fire, visible effects and inadequate shelter. His discussion allows fear to ease when shelter proves effective. It supplies no measured recovery time. Test renewed danger after harmless bursts separately from repeated casualties. A soldier going quiet, missing more often and losing the will to advance are different outcomes.

**Decision for BAL-1.** Keep the four 200 m cases and measure detection, firing opportunities, hits and recovery separately. Give priority to stale targeting, partial exposure and shared estimates. No evidence found fixes a 1914 combat hit percentage, a numerical national bonus, a suppression timer or a 3:1 win rate. Do not tune any of those to match the illustrative numbers.
