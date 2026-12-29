# 2nd Hand Combat

**Configure doctrine, terrain, and command structure — then watch autonomous soldiers fight, or step onto the field as a physical commander in Officer Mode.**

In **2nd Hand Combat**, **Skirmish** lets you shape *how* your soldiers think before the first shot: when to open fire, whether to hold formation or scatter to cover, when to fire volleys or fall back, and how squads inherit doctrine along a chain of command. Once a Skirmish starts, every soldier acts autonomously on what they can personally see, remember, and hear through gunfire. Prefer live command? **Officer Mode** puts you inside a single physical officer on the battlefield, issuing squad-level orders that travel at real voice, whistle, and runner speeds with automatic 2IC handover if you go down.

> **Play in your browser (no installation or account):**  
> **[https://thelazylinx.github.io/2nd-Hand-Combat/](https://thelazylinx.github.io/2nd-Hand-Combat/)**  
> *Runs 100% locally in your browser via Rust + WebAssembly (desktop Chromium recommended).*

![Three North and three South infantry advance and exchange fire on Woodland Crossing as their health and behavior change in the roster.](docs/screenshots/skirmish.gif)

[Still image of the skirmish](docs/screenshots/skirmish.png)

---

## What makes it tick

- **Doctrine & 1914 squad cohesion** — Configure engagement distance, withdrawal threshold, positioning (**Balanced**, **Cover**, **Concealment**), routing (**Fastest**, **Protected**), **Fire while moving**, **Mission** (**Patrol** / **Hold**), **Charge distance**, **Bayonet / sabre** policy, **Fire spreading** (`maxShootersPerTarget`), **Formations** (`Loose`, `Line`, `Skirmish Line`, `Column`), **Formation over cover**, **Volley fire** / **Hold fire**, **Fire posture** (auto, standing, kneeling, prone), **Fire between rushes**, **Initiative**, **Deployment inertia**, **Ground / beaten-zone fire** with strong friendly-fire reticence, and curated **Doctrine presets** (*1914 Close Order*, *1914 Skirmish Line*, *1914 Fire Base*, *1914 March Column*, *Loose Skirmish*).
- **Officer Mode v2** — Command a physical lieutenant or Zugführer directly from locked Commander POV fog of war (own sight + delayed squad reports; All-seeing viewer is an explicit pre-battle opt-in). Drag your squads into place before the battle. Click a squad or drag a box to select, right-click to send whoever is selected, hold Shift to line up orders, and group squads with `G`; squads sent together line up side by side. Move the officer with zero delay, follow a squad at distance `D` m, and dispatch squad orders (`Move / Advance`, `Hold`, `Assault / Charge`, `Fall Back / Rally`, `Fire on Beaten Zone`, `Set Formation`, `Set Fire Discipline`) that travel by gunfire-attenuated voice/whistle or running-speed messenger, pass through `morale::gate`, and record into a deterministic tick-stamped order log. Officer experience (Green to Master) sets the command span, how many order steps can be stacked into a queue, and how many Plan B / Plan C contingencies a plan may carry; contingencies trigger only on what the officer's side has perceived and also work as pre-battle standing plans in Skirmish. Shaken soldiers can refuse danger-close fire, balk at a charge, or fall back without orders, and each refusal is reported.
- **Territorial objectives, tactical playback & storytelling** — Scenarios define capture/hold objective zones (`ResultReason::Objective`) rendered with ownership tints, contested rings, and live capture progress. Tactical playback speed (`0.5×`, `1×`, `2×`, `4×`) and optional **Pause on first contact** run purely in Worker scheduling without altering deterministic simulation steps.
- **Linked battles** — Pick **The cottages, September 1914** to take two cottages and, an hour later, hold them against a counterattack in strength with the men you have left and a fresh squad. Or pick **The counterattack, September 1914** to hold them first and then take the wood behind the ridge. In between, your men rearm and rest, but nobody heals. In Skirmish you choose between two assault plans. In Officer Mode you give the orders yourself, and if your officer falls, his successor commands the second battle.
- **3D terrain, sightlines, and ray-traced ballistics** — Maps combine triangulated elevation, directional slopes, roads, mud, brush, woodland, and low/full obstacles. Every rifle shot combines weapon spread and shooter marksmanship and is traced in 3D: range widens dispersion, walls and ridges physically intercept rounds, foliage stops some fire, higher ground looks over low cover, and friendly units on the line of fire can be hit.
- **Recursive unit groups and inherited doctrine** — Author fireteams, sections, platoons, or larger trees in Map Maker with designated acting leaders. Doctrine resolves hierarchically (`game default → faction → ancestor groups → soldier`) so you can set platoon-wide rules and override a single specialist.
- **Chain-of-command contact sharing & voice attenuation** — Grouped soldiers relay delayed, error-bounded enemy sightings to squadmates and across acting-leader links while within effective voice range, which shrinks under nearby gunfire and blasts. Reported contacts drive flanking, investigation, and protected routing without leaking unseen enemies.
- **Live fog of war** — Switch the **Viewer** mid-battle in Skirmish between **All-seeing**, any **Faction**, or any **Group** (including its subordinates). Unspotted enemies disappear from both the battlefield and the simulation snapshot, leaving hollow reported markers with uncertainty rings, fading last-known ghosts, and origin-free impacts when fired from concealment.
- **Heavy machine guns** — German MG 08 (sled mount) and French St-Étienne Mle 1907 (tripod) are physical crew-served weapons: crews mount, traverse, and re-face them, barrels heat, guns jam, and a gun whose crew falls can be re-crewed or captured. Ordered beaten zones are swept by grazing fire.
- **Wounds and combat fitness** — Hits land on body zones and wear down a 0–100 combat condition, with injury states (lightly wounded, incapacitated, killed) and bleeding on top: a wounded soldier moves slower, shoots less accurately, tires sooner, and may need a comrade's field dressing, which takes 5 s under fire. Riflemen holding on open ground scrape rifle pits with their entrenching tools.
- **Morale and close combat** — Every soldier carries a morale model: near misses suppress, nearby losses shake, sustained fire pins soldiers prone, and broken units rout or surrender while leaders and cohesion hold lines together. Soldiers fight from the lowest posture that still sees the enemy (prone, kneeling, or standing), move crouched once in the enemy's view, and advance by alternating rushes under fire. Bayonet charges, butt strokes, officer sabres, and magazine reloads apply across both the stripped-down generic infantry baseline (Lebel-style 8-round tube rifle, bayonet) and the August 1914 catalog; combat and morale calibration remains provisional.
- **Carried load, ammunition, and sustainment** — Every soldier carries finite rifle ammo (with live clip/magazine loading and reloads), bayonets or blades, optional custom-loadout grenades, medical kits, rations, water, and gear inside strict weight and volume limits. Carried load and unmet needs slow movement; pausing lets you inspect live health, morale, ready weapon/magazine state, directional protection, inventory, and known contacts.

---

## Try it in two minutes

### 1. Watch one doctrine rule change the battle

1. Open **[2nd Hand Combat](https://thelazylinx.github.io/2nd-Hand-Combat/)**, choose **Skirmish**, and pick **Training Ground** (128 × 80 m).
2. Place one **North** infantry at column `10`, row `20` and one **South** infantry at column `100`, row `20`.
3. Select the North soldier, set **Engagement distance** to **100**, and press **Start**. Note where North opens fire and how rifle shots disperse at range.
4. Press **Reset**, change only North's **Engagement distance** to **40**, and press **Start** again. Placements, equipment, and seed stay identical — watch North close the distance before opening fire.

As you add more soldiers (up to 100 per faction in Skirmish and Map Maker), compare **Fastest** vs. **Protected** routes, **Cover** vs. **Concealment**, **Fire while moving** on vs. off, and **Charge distance** / **Bayonet** policies.

### 2. Step inside the fog of war

1. Start any battle with walls or woodland between the two sides (such as **Training Ground**, **Bois-le-Comte, 22 August 1914**, or a grouped **Map Maker** test battle).
2. While the battle is running, change the **Viewer** selector in the top bar from **All-seeing** to **North** (or a specific group).
3. Unspotted enemies vanish from the field and roster; sightings relayed along a group appear as hollow contact markers with error rings, and lost sightings fade as last-known ghosts. Switch back to **All-seeing** at any time — changing the viewer is purely visual and never alters the battle outcome.

---

## Built-in battlefields

| Battlefield | Tactical features |
| --- | --- |
| **Training Ground** *(128 × 80 m)* | A road crossing a central wall with openings and low cover — ideal for testing sightlines, partial cover, and engagement distances. |
| **Ridge and Hollow** *(128 × 80 m)* | A central 6.0 m ridge and a 4.5 m depression where elevation opens sightlines over low obstacles and grades alter movement speed. |
| **Woodland Crossing** *(128 × 80 m)* | Roads speed travel, mud slows it, and brush/woodland conceal soldiers and intercept rounds until gunfire briefly reveals the shooter. |
| **Bois-le-Comte, 22 August 1914** *(384 × 256 m scenario)* | A built-in 1914 engagement pitting a French section (Line/Volley fire base + Skirmish Line assault) against a German Zug defending the village-wall objective zone, playable in Skirmish or Officer Mode. |
| **Vaux-sur-Semois, 22 August 1914 (Encounter)** *(384 × 256 m scenario)* | French and German vanguards march in road columns from opposite sides of twin crests in fog of war, deploying under inertia to seize the neutral crossroads stone bridge, playable in Skirmish or Officer Mode. |
| **La Ferté Ridge, September 1914** *(384 × 256 m scenario)* | A French section with a St-Étienne machine-gun section assaults a terraced ridge where two German MG 08 cross their beaten zones over the open slope; a sunken lane offers a flanking route. Playable in Skirmish or Officer Mode. |
| **Château-Bois Counterattack, September 1914** *(384 × 256 m scenario)* | A French section counterattacks a walled château and its home farm under fog of war, each escouade following a pre-authored plan with Plan B / Plan C contingencies against a German Zug and an MG 08. Playable in Skirmish or Officer Mode. |

---

## Map Maker and portable scenarios

**Map Maker** lets you build complete scenarios up to **384 × 256** cells (one cell is one metre) directly in the browser:

- Paint surfaces, sculpt vertex elevations, place low and full-height obstacles, place territorial objective zones (circle or rectangle), and order patrol routes with undo/redo and live Rust connectivity and slope validation.
- Configure arbitrary factions, organize soldiers into recursive groups with acting leaders, apply curated doctrine presets or per-field overrides with provenance, set Officer Mode defaults, and set custom battle time limits (or unlimited battles with **End battle**).
- Click **Test battle** to launch a detached Skirmish copy; returning to Map Maker restores your draft, history, selection, and camera.
- Under **Obstacle**, choose a room material and click the northwest corner of a clear 7 × 7 area. Blue windows have low sills. Enter through the north or south door. Use **Crewed gun** to place a machine gun or field gun.
- In the **Scenario** tab, add a battery, set the target coordinates and choose high explosive for demolition or shrapnel against exposed troops. From its start time it fires at the enemy nearest the target whom its side has spotted, up to 40 m from it, and waits while there is none. Its men correct the next round from where the last one burst. A held battery waits for **Request artillery** in Officer Mode. Try **The mill hamlet, September 1914** in Skirmish to see the effects. Reset restores the authored map.
- Save drafts in your browser's local IndexedDB scenario library, or export/import versioned JSON files to back up or share scenarios (schema v10). Before beta, older saves and files are listed as unsupported (including v9).

![In Map Maker, a woodland brush paints a strip of trees on Ridge and Hollow, then a narrow road branches from the main crossing through the new woodland.](docs/screenshots/map-maker.gif)

[Still image of Map Maker](docs/screenshots/map-maker.png)

---

## Under the hood

2nd Hand Combat is structured to keep simulation deterministic, inspectable, and independent of the browser UI:

- **Rust simulation core (`crates/sim-core`)** — Browser-independent fixed-step (20 Hz) simulation with seeded randomness, static terrain caches, CSR spatial indexing, 3D ray-traced combat, group contact sharing, and read-only fog-of-war snapshot filtering. Runs identically in native tests, headless benchmarks (`crates/sim-bench`), and WebAssembly (`crates/sim-wasm`).
- **Dedicated Web Worker & generated contracts** — Simulation runs off the main thread in one Web Worker streaming zero-copy 48-byte/unit binary frames for every battle, with bulk JSON for setup and the inspected soldier's details. Wire types are generated from Rust into TypeScript via `ts-rs` and verified for parity in CI.
- **Svelte 5 & PixiJS frontend (`apps/web`)** — Svelte 5 runes interface paired with a WebGL PixiJS battlefield renderer (cached faction textures, viewport culling, shot tracers, and fog-of-war contact/ghost overlays). Rendering interpolates snapshots and never modifies game state.
- **Automated verification** — Native Rust unit/oracle/statistical doctrine tests, outcome fingerprints, native release benchmarks, `cargo-deny`, ESLint and Rust module-boundary tests, privacy scans, and real-Worker Playwright E2E tests.

Project documentation: [Decision records (ADRs)](docs/decisions/README.md) · [Product direction](SCOPE.md)

*Current status: **Skirmish**, **Officer Mode v1**, and **Map Maker** are playable now; **Campaign**, **Soldier Mode**, and **Puzzles** are planned future modes.*

---

## Run locally

The current browser target is desktop Chromium. Install Node.js 22.12 or newer, Rust via `rustup`, and `wasm-pack`. From the repository root:

```sh
npm ci
npm run dev
```

Open the local URL Vite prints.

<details>
<summary>Development and verification</summary>

Restart `npm run dev` after changing Rust to rebuild the WASM adapter. `rustup` reads the pinned toolchain, components, and `wasm32-unknown-unknown` target from `rust-toolchain.toml`. On Windows, the MSVC toolchain needs Visual Studio C++ build tools; the repository also recognizes a local GNU toolchain under `.tools` when present.

| Task | Command |
| --- | --- |
| Install Chromium for Playwright tests | `npx playwright install chromium` |
| Run everyday checks and browser smoke tests | `npm run verify:fast` |
| Run full pre-merge verification (requires `cargo-deny`) | `npm run verify` |
| Run the tests of one Rust module | `npm run test:near -- mounts::` |
| Compare doctrine across seeds | `npm run report:doctrine` |
| Count what soldiers and gun crews do in the 1914 battles | `npm run report:conduct` |
| Run native release benchmarks | `npm run bench:rust` |
| Check native step-time budgets | `npm run bench:rust:check` |
| Build the static site in `dist/` and serve it locally | `npm run build`, then `npm run preview` |

The full script list lives in [package.json](package.json). Background-tab pause still needs a manual check in a real browser tab.

</details>

<details>
<summary>Privacy and deployment checks</summary>

Run `npm run check:privacy` for current project files and `npm run test:privacy` for its regression tests. [privacy.yml](.github/workflows/privacy.yml) also scans fetched Git history with a pinned, checksum-verified Gitleaks release, and [pages.yml](.github/workflows/pages.yml) deploys `dist/` to GitHub Pages after [verify.yml](.github/workflows/verify.yml) passes on `main`. Review images and their metadata separately before sharing them.

</details>

## Licensing status

No license has been granted for reuse. An open-source or possibly Creative Commons release is under consideration.

The GIFs and still images were captured from the project’s own desktop Chromium build at `2908ea2` for this README. The project’s licensing status applies to these captures.
