# 2nd Hand Combat

**Configure doctrine, terrain, and command structure — then watch autonomous soldiers fight without live micromanagement.**

In **2nd Hand Combat**, you never click to move or shoot during a battle. Before the first shot, you shape *how* your soldiers think: when to open fire, whether to favour hard cover or concealment, when to fall back or treat wounds, how to spend limited grenades, and how squads inherit orders along a chain of command. Once the battle starts, every soldier acts on what they can personally see, remember, and hear from nearby teammates.

> **Play in your browser (no installation or account):**  
> **[https://thelazylinx.github.io/2nd-Hand-Combat/](https://thelazylinx.github.io/2nd-Hand-Combat/)**  
> *Runs 100% locally in your browser via Rust + WebAssembly (desktop Chromium recommended).*

![Three North and three South infantry advance and exchange fire on Woodland Crossing as their health and behavior change in the roster.](docs/screenshots/skirmish.gif)

[Still image of the skirmish](docs/screenshots/skirmish.png)

---

## What makes it tick

- **Doctrine over micromanagement** — Configure engagement distance, withdrawal threshold, positioning preference (**Balanced**, **Cover**, **Concealment**), route preference (**Fastest**, **Protected**), **Fire while moving**, **Mission** (**Patrol** / **Hold position**), **Charge distance**, **Bayonet / sabre** policy, **Fire spreading** (`maxShootersPerTarget`), grenade rules, medical care, and out-of-ammo behavior. Resetting preserves placements, equipment, and seed so changing a single rule becomes a repeatable tactical experiment.
- **3D terrain, sightlines, and ray-traced ballistics** — Maps combine triangulated elevation, directional slopes, roads, mud, brush, woodland, and low/full obstacles. Every rifle shot combines weapon spread and shooter marksmanship and is traced in 3D: range widens dispersion, walls and ridges physically intercept rounds, foliage stops some fire, higher ground looks over low cover, and friendly units on the line of fire can be hit.
- **Recursive unit groups and inherited doctrine** — Author fireteams, sections, platoons, or larger trees in Map Maker with designated acting leaders. Doctrine resolves hierarchically (`game default → faction → ancestor groups → soldier`) so you can set platoon-wide rules and override a single specialist.
- **Chain-of-command contact sharing** — Grouped soldiers relay delayed, error-bounded enemy sightings to squadmates and across acting-leader links while within voice range. Reported contacts drive flanking, investigation, and protected routing — never direct fire, and never leaking an unseen enemy's live position.
- **Live fog of war** — Switch the **Viewer** mid-battle between **All-seeing**, any **Faction**, or any **Group** (including its subordinates). Unspotted enemies disappear from both the battlefield and the simulation snapshot, leaving hollow reported markers with uncertainty rings, fading last-known ghosts, and origin-free impacts when fired from concealment.
- **Morale and close combat** — Every soldier carries a morale model: near misses suppress, nearby losses shake, sustained fire pins soldiers prone, and broken units rout or surrender while leaders and cohesion hold lines together. Bayonet charges, butt strokes, officer sabres, and magazine reloads apply across both the base Skirmish infantry and the August 1914 catalog (including the built-in **Bois-le-Comte, 22 August 1914** scenario: 384 × 256 m, 48 French vs. 32 German); combat and morale calibration remains provisional.
- **Carried load, ammunition, and sustainment** — Every soldier carries finite rifle ammo (with live clip/magazine loading and reloads), bayonets or blades, grenades, medical kits, rations, water, and gear inside strict weight and volume limits. Carried load and unmet needs slow movement; pausing lets you inspect live health, morale, ready weapon/magazine state, directional protection, inventory, and known contacts.

---

## Try it in two minutes

### 1. Watch one doctrine rule change the battle

1. Open **[2nd Hand Combat](https://thelazylinx.github.io/2nd-Hand-Combat/)**, choose **Skirmish**, and pick **Training Ground** (128 × 80 m).
2. Place one **North** infantry at column `10`, row `20` and one **South** infantry at column `100`, row `20`.
3. Select the North soldier, set **Engagement distance** to **100**, and press **Start**. Note where North opens fire and how rifle shots disperse at range.
4. Press **Reset**, change only North's **Engagement distance** to **40**, and press **Start** again. Placements, equipment, and seed stay identical — watch North close the distance before opening fire.

As you add more soldiers (up to 100 per faction in Skirmish and Map Maker), compare **Fastest** vs. **Protected** routes, **Cover** vs. **Concealment**, **Fire while moving** on vs. off, and **Charge distance** / **Bayonet** policies. See [INVENTORY.md](INVENTORY.md) for equipment and combat rules.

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
| **Bois-le-Comte, 22 August 1914** *(384 × 256 m scenario)* | A built-in 1914 engagement pitting a French section (fire base + assault) against a German Zug behind village walls, with morale, magazines, bayonets, and officer blades. |

---

## Map Maker and portable scenarios

**Map Maker** lets you build complete scenarios up to **384 × 256** cells (one cell is one metre) directly in the browser:

- Paint surfaces, sculpt vertex elevations, place low and full-height obstacles, and order patrol routes with undo/redo and live Rust connectivity and slope validation.
- Configure arbitrary factions, organize soldiers into recursive groups with acting leaders, inspect inherited doctrine provenance, and set custom battle time limits (or unlimited battles with **End battle**).
- Click **Test battle** to launch a detached Skirmish copy; returning to Map Maker restores your draft, history, selection, and camera.
- Save drafts in your browser's local IndexedDB scenario library, or export/import versioned JSON files to back up or share scenarios (schema v1–v4 files upgrade in memory to v5 automatically).

![In Map Maker, a woodland brush paints a strip of trees on Ridge and Hollow, then a narrow road branches from the main crossing through the new woodland.](docs/screenshots/map-maker.gif)

[Still image of Map Maker](docs/screenshots/map-maker.png)

Guides: [Map Maker guide](MAP_MAKER.md) · [Terrain and sightlines](TERRAIN.md) · [Inventory and ballistics](INVENTORY.md)

---

## Under the hood

2nd Hand Combat is structured to keep simulation deterministic, inspectable, and independent of the browser UI:

- **Rust simulation core (`crates/sim-core`)** — Browser-independent fixed-step (20 Hz) simulation with seeded randomness, static terrain caches, CSR spatial indexing, 3D ray-traced combat, group contact sharing, and read-only fog-of-war snapshot filtering. Runs identically in native tests, headless benchmarks (`crates/sim-bench`), and WebAssembly (`crates/sim-wasm`).
- **Dedicated Web Worker & generated contracts** — Simulation runs off the main thread in one Web Worker using bulk JSON for small battles and zero-copy 72-byte/unit binary buffers for larger ones (`≥ 32` units). Wire types are generated from Rust into TypeScript via `ts-rs` and verified for parity in CI.
- **Svelte 5 & PixiJS frontend (`apps/web`)** — Svelte 5 runes interface paired with a WebGL PixiJS battlefield renderer (cached faction textures, viewport culling, shot tracers, and fog-of-war contact/ghost overlays). Rendering interpolates snapshots and never modifies game state.
- **Automated verification** — Native Rust unit/oracle/statistical doctrine tests, outcome fingerprints, native release benchmarks, `cargo-deny`, ESLint and Rust module-boundary tests, privacy scans, and real-Worker Playwright E2E tests.

Project documentation: [Architecture](ARCHITECTURE.md) · [Playable scope](MVP.md) · [Decision records (ADRs)](docs/decisions/README.md) · [Product direction](SCOPE.md)

*Current status: **Skirmish** and **Map Maker** are playable now; **Campaign** and **Puzzles** are planned future modes.*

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
| Compare doctrine across seeds | `npm run report:doctrine` |
| Run native release benchmarks | `npm run bench:rust` |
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
