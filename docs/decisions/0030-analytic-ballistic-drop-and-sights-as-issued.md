# ADR 0030: Analytic Ballistic Drop and Sights as Issued

- **Status:** Accepted (phase H3 of [HISTORICAL_1914_REALISM.md](../plans/HISTORICAL_1914_REALISM.md)). On 12 December 2026 the owner chose to calibrate the drag model and mark it provisional, and to have every weapon fire with its sights as issued. After reviewing the first report, the owner added the aim-low drill (§3a) the same day. The owner approved the resulting 1914 outcome changes at Checkpoint 3 on 13 December 2026. `fingerprints.json` is unchanged.
- **Amends:**
  - [ADR 0009](0009-ballistic-dispersion-and-traced-shots.md): a traced round is no longer always a straight ray.
  - [ADR 0026](0026-aiming-time-fire-tempo-and-command-paced-volleys.md) §4: a heavy MG's ranging error now moves its strike up or down, not only along the line of fire.
- **Related:**
  - [ADR 0012](0012-world-scale-and-terrain-resolution.md): map size. Ranges of 600 m and more need the larger maps.
  - [ADR 0022](0022-crew-served-heavy-machine-guns-mounts-and-proficiencies.md) (heavy MGs).
  - [ADR 0028](0028-1914-sidearms-carbine-binoculars-and-ncos.md) (pistols and the Berthier).

## Context

Every round flew in a straight line from the muzzle toward its aim point, with angular dispersion around that line. As a result:

- A heavy MG's ranging error (ADR 0026 §4) only moved the aim point along the line of fire. On level ground that barely changed where a round crossed the target, so an unranged gun hit about as often as a ranged one.
- Sights did not exist. Short and long range looked the same to the trajectory.
- Cartridges were indistinguishable: the flat S-Patrone and the heavier Balle D flew alike.
- Pistols reached as far as rifles in height. Only their spread and range limits held them back.

## Decision

### 1. Trajectory model (`ballistics/trajectory.rs`)

- **Speed:** a round's speed decays exponentially with the horizontal distance `s` it has travelled: `v(s) = v0·e^(−k·s)`. This is drag proportional to `v²` with a constant coefficient, in the flat-fire approximation.
- **Curvature:** it follows that `z''(s) = −g / v(s)²`.
- **Drop** below the line of departure:

  `D(s) = g / (4k²v0²) · (e^(2ks) − 1 − 2ks)`

  As `k → 0` this becomes `g·s² / (2v0²)`.
- **Sight elevation:** sights set for range `R` lift the bore `D(R)/R` above the line of sight.
- **Height of the round** above the line of sight at distance `s`:

  `s·D(R)/R − D(s)`

- **Dispersion:** the round's angular error (ADR 0009) still applies to the line toward the aim point. The arc is added on top of that dispersed line.

### 2. Calibration (provisional)

| Bullet | `k` (per metre) | How it was set |
| --- | --- | --- |
| 8 mm Balle D | 0.00074 | One-parameter fit to the period table's trajectory heights. With the sights set for 200, 400, 600 and 800 m, the table gives 0.12, 0.54, 1.43 and 3.01 m. The model gives 0.116, 0.543, 1.435 and 3.008 m, all within 3.1%. The same table lists remaining velocities of 607, 521, 448 and 388 m/s; the model, without being fitted to them, gives 603, 521, 449 and 387 m/s (within 1%). |
| 7.92 mm S-Patrone | 0.00129 | Balle D's `k` scaled by their G1 ballistic coefficients: about 0.575 for Balle D against 0.33 for the S-Patrone. |
| Pistol and revolver bullets | 0.0028 | Unsourced estimate for round-nosed bullets with a G1 coefficient around 0.15. |

**Muzzle velocities:**

| Weapon | Velocity | Basis |
| --- | --- | --- |
| Gewehr 98 (S-Patrone) | 878 m/s | 740 mm barrel; sourced |
| Lebel (Balle D) | 700 m/s | the table's muzzle figure |
| Berthier carbine | 630 m/s | provisional |
| MG 08 | 878 m/s | provisional, as the rifle |
| St-Étienne | 700 m/s | provisional, as the rifle |
| Mle 1892 revolver | 220 m/s | provisional |
| C96 | 425 m/s | provisional |
| Pistole 08 and C96 in 9 mm | 350 m/s | provisional |

The table's "trajectory" row is not labelled. It is read here as the highest point of the trajectory above the line of sight, and the fit is the evidence for that reading. The Wikipedia page that gives the table names no source, and the air density it assumes is unknown.

**Still to check** before the values lose their provisional mark (no page numbers are recorded until the books have been read):

- the *Schießvorschrift für die Infanterie* (1909) tables for the S-Patrone;
- the French service range tables for the Balle D;
- the Lebel's leaf graduations in 1914;
- the pistol velocities and fixed zeros;
- the machine guns' muzzle velocities from their own barrels.

### 3. Sights as issued (`Sights`)

- **Rifles and carbines** (`Sights::Graduated`): the firer sets the issued setting nearest the range he judges, never below the lowest one. The judged range carries an estimation error; see the amendment below.
  - **Gewehr 98:** the leaf runs from 400 m to 2,000 m in 100 m steps, with nothing below 400 m (Wikipedia, *Gewehr 98*, "Sights").
  - **Lebel and Berthier:** a fixed 250 m battle sight, then the leaf from 400 m. The 100 m steps to 2,000 m are provisional; sources disagree on the 1914 ladder.
  - **Consequence:** under 400 m a Gewehr 98's sight is set beyond the target. With the S-Patrone the round would pass about 0.30 m above the line of sight at 100 m, 0.44 m at 200 m and 0.36 m at 300 m, over a prone man (0.40 m high). The drill in §3a takes this rise off.
- **Pistols and revolvers** (`Sights::Fixed`): fixed sights zeroed at 25 m (provisional). Beyond 75 m the round falls well below the point of aim: about 0.2 m (Pistole 08) to 0.5 m (revolver) at 75 m, and more than twice that at 100 m.
- **Heavy MGs** (`Sights::Ranged`): the sights are laid for the ranged aim point. That point already carries the gun's ranging error (`mounts::lay`, ADR 0026 §4), so a gun ranged long now fires high and one ranged short fires low.

### 3a. Aim-low drill (owner decision, 12 December 2026)

A rifleman whose graduated sight is set beyond the target (the Gewehr 98's lowest 400 m setting, or the Lebel's 250 m battle sight at close range) holds under it. He lowers his point of aim by the round's rise above the line of sight at the target's range (`Ballistics::hold_under`).

- **Where the round lands:** with the range judged exactly, the round arrives at his intended point of aim: the centre of a standing man, or the body of a prone one.
- **Never holds over:** past his setting the round falls, and he does not compensate.
- **Who does not hold:** pistols with fixed sights, and heavy MGs (laid on their ranged point).
- **Implementation:** the trace carries the hold as a downward tilt of the line of sight (`hold / range`), taken off the arc's lift. The aim point and everything that reads it are unchanged.
- **Once range estimation is modelled:** the hold will use the estimated range, so an error in judging distance will shift the strike.

The first report without the drill showed why it matters. In the symmetric *Vaux-sur-Semois* encounter, German riflemen firing high at 100–300 m swung the result from France 8 / Germany 7 / draw 5 to France 16 / Germany 1 / draw 3.

### 4. Danger space is asymmetric

Rounds are aimed at the centre of mass, about 1.0–1.2 m up on a standing man.

- **A high round** misses once it clears his head.
- **A low round** still strikes his legs, and misses only when it falls below the ground at his feet.

The trace shows this directly. A Balle D gun at 380 m, ranged 120 m long, puts the round about 0.7 m high, over the head. Ranged 120 m short, the round is about 0.6 m low and still hits the legs.

### 5. Weapons without ballistic data fly straight

`WeaponSpec.ballistics` and `MountSpec.ballistics` hold the data. A weapon whose value is `None` is traced as the straight ray it always was, bit for bit. This applies to the generic `rifle` and the test weapons. Battles of generic infantry, which includes every doctrine fingerprint, are unchanged.

### 6. Tracing stays allocation-free (`ballistics/mod.rs`, `hits.rs`)

- **Where the arc is evaluated:** `RaySegment::z(t)` adds the arc to the straight dispersed line. It is evaluated at the grid break points that the trace already uses for the ground, obstacles and vegetation.
- **Between break points:** the round is treated as straight. A chord is at most one cell long, and over that length the arc departs from it by well under a millimetre.
- **Soldier cylinders:** a round crosses a soldier's cylinder along its chord.
- **Level ground (fast path):** the arc only ever curves down, so it crosses a level surface at most once. That crossing is found by bisection, to 0.01 mm over 1 km.
- **Cost:** no flying projectiles and no per-shot heap allocation.

### 7. Deferred

- **Effect 1, long-range divergence at 600–800 m:** the code is in place. Verifying it at scenario level waits for the larger-map ADR (amending ADR 0012).
- **Close-file over-penetration:** omitted.
- **Soft-cover attenuation** (`ObstacleMaterial`): deferred to the schema v10 plan.
- **Range-estimation error for riflemen:** decided 19 December 2026; see the amendment below.
- **Correction from observed strikes:** a rifleman, or his leader, does not yet revise a wrong estimate from where his rounds are seen to land.

### Amendment: range estimate and the leader's call (19 December 2026)

- **When the estimate is made:** a rifleman judges a man's range once, when he identifies him (ADR 0016, recognition amendment). He keeps that estimate while he still recognises the man. He makes a fresh estimate when he identifies him anew.
- **Size of the error:** the relative error is triangular over ±25%, centred on zero. Binoculars halve it. Men identified within 50 m are judged exactly.
- **Determinism:** the error comes from a hash of the battle seed, the observer, the target and the tick. It does not draw on the battle's random stream, so adding it leaves other draws unchanged.
- **What the error moves:** `ShotParams.range_factor` scales the range used for the sight setting and the aim-low hold (§3, §3a). The round still flies the true distance. A long estimate lands high and a short one low. At 200 m a ±25% error shifts the strike by roughly 5–15 cm, so a standing man is still hit, and a prone or walled one less often.
- **Memory and reports:**
  - Memory keeps two points for a man he saw: where he saw him, and where he judges him to be. The judged point lies on the line of sight at the estimated range, clamped to the map.
  - Suspected-area fire, his reports and the contact display use the judged point; so do remembered contacts under fog of war and the reports that reach the Officer Mode commander (#81, 21 December 2026). A receiver ranges it from his own position.
  - Morale (cover, flank, outnumbering) and decisions read where he saw the man, as before.
  - **Why:** a first version stored only the judged point. Morale then tested cover against phantom points moved up to 25% along the line of sight, into dips or past crests. In La Ferté without the MG 08, German rifle fire fell from 827 to 284 rounds and the French won every seed in about 140 s. With both points kept, German fire is back to 806 rounds.
- **The leader's call:**
  - The group's acting leader calls the range of each man he has identified beyond 50 m.
  - Members of his group within voice range take the called range for that man: their error becomes called range ÷ their own distance − 1.
  - A section therefore shares its leader's mistake rather than averaging independent ones.
  - Men out of earshot, and targets the leader has not identified, keep their own estimates.
- **No correction yet:** an estimate is not revised from observed strikes (§7).
- **Effect at 200 m** (range fixture, 20 seeds, hits per ten, Lebel / Gewehr):
  - A standing man in the open, unopposed: unchanged at 6.40 / 6.40.
  - A man lying in the open, under sustained fire: 4.12 → 3.04 / 3.97 → 2.95.
  - A man behind a 1.2 m wall, under sustained fire: 4.11 → 3.83 / 4.43 → 3.64.
  - The first shot comes 1.5–3.5 s later than before observed aim and spotting (standing 5.8 → 7.3 s, lying 6.4 → 9.9 s for the Lebel). That delay is identification, not the estimate.
  - These figures are measured from the `sim-bench range1914` fixture, so they also include observed aim and spotting.
- **La Ferté** (4 seeds, against the recognition run):
  - Lebel 862 → 842 rounds, 26.0% → 24.1%.
  - Gewehr 719 → 1,021 rounds, 33.0% → 29.5%.
  - France still wins three of four in the French 3:1 variant (seed 4 now goes to Germany after 466 s).
  - Without the MG 08 the result swings from France three of four to Germany three of four.
  - The Close Order assault goes from Germany four of four to two each.
  - With four seeds these swings are within seed-to-seed variation; the 20-seed exit comparison will settle them.
- **Outcome fingerprints:** four change (`fallback_high`, `position_balanced`, `position_concealment`, `position_cover`); the owner approved them at Checkpoint 3 on 19 December 2026.

## Consequences

- **Ranging matters:** a heavy MG's ranging error now decides whether its rounds pass over, strike, or fall short of men lying down or behind low cover.
- **Distinct weapons:**
  - The S-Patrone flies flatter than the Balle D up to about 600 m. Beyond that, the Balle D's better ballistic coefficient takes over.
  - Pistols are short-range weapons in height as well as in spread.
- **German rifles below 400 m:** without the drill their fire passed high over prone or well-covered infantry. With it, rifle fire at those ranges lands where it is aimed. The 1914 report's outcome changes are recorded at Checkpoint 3.
- **Performance cost:** a few `exp` evaluations per break point for arced rounds, plus up to 27 on level ground. It is gated by `npm run bench:rust:check`.

## Verification

Native tests in `ballistics/trajectory_tests.rs`:

- Balle D maximum heights against the table, within 5%. Remaining velocities within 2%.
- At 250 m, a ±50 m ranging error shifts the strike 10–15 cm (S-Patrone) or 13–17 cm (Balle D).
- The S-Patrone is flatter than the Balle D at 200, 400 and 600 m.
- Pistols and the revolver are on target at their 25 m zero, more than 0.15 m low at 75 m, and more than twice as low at 100 m.
- Sight settings: the Gewehr 98 never goes below 400 m; the Lebel uses its 250 m battle sight up to 325 m.
- The drill:
  - the hold equals the sight's rise below 400 m, is never a hold-over, and is zero for pistols and guns;
  - a traced Gewehr 98 round at 100, 200 and 300 m strikes within 3 cm of its 1.0 m point of aim.
- Traced rounds:
  - the asymmetry above (a long round misses over the head, a short round hits low);
  - a revolver round lands on level ground where the analytic arc meets it.

## Sources

- Wikipedia, *Spitzer bullet*: the Balle D table (trajectory and velocity at 0–2,000 m, no source given), G1 coefficients for the Balle D and the S-Patrone, and the S-Patrone's 878 m/s from a 740 mm barrel. <https://en.wikipedia.org/wiki/Spitzer_bullet>
- Wikipedia, *Gewehr 98*, "Sights": the S-Patrone leaf from 400 m to 2,000 m in 100 m increments. <https://en.wikipedia.org/wiki/Gewehr_98>
- Wikipedia, *Lebel Model 1886 rifle*: the 250 m battle sight and the ladder. Sources disagree on the ladder's lower limit. <https://en.wikipedia.org/wiki/Lebel_Model_1886_rifle>
- Wikipedia, *7.92×57mm Mauser* and *8×50mmR Lebel*: bullet weights and adoption dates. <https://en.wikipedia.org/wiki/7.92%C3%9757mm_Mauser>, <https://en.wikipedia.org/wiki/8%C3%9750mmR_Lebel>
