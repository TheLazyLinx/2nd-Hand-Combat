# UI Improvements Plan — 2nd Hand Combat

Status: **Proposed planning document** (12 December 2026; merged via PR #43 and revised following technical review).

This plan records the UI/UX design decisions agreed for polishing the browser frontend across Skirmish, Officer Mode, Map Maker, Home, Options, and the PixiJS tactical map. It builds on the map-first shell (PR #40) and the float-safe number formatting pass merged in PR #43.

---

## Goals & Non-Negotiable Constraints

1. **Preserve and elevate the "Field Manual" identity.** Keep the warm parchment, deep olive, and burnt-terracotta palette with serif display headings; replace ad-hoc literals and Unicode placeholders with shared CSS design tokens and crisp inline SVG icons.
2. **Zero new dependencies.** Pure CSS custom properties, Svelte 5 runes, inline SVG icons, and existing PixiJS/TypeScript tooling — no icon libraries, UI frameworks, or Rust crates (Human Checkpoint 1).
3. **Zero simulation or fingerprint drift.** Combat math, RNG streams, decision logic, and `crates/sim-bench/fingerprints.json` stay bit-identical. The sole Rust touch in this plan is an additive, read-only telemetry extension to `FactionResult` (`shots_fired`, `hits_landed`, `friendly_fire_hits`) in Phase U3 tallied outside combat resolution.
4. **Zero `schemaVersion` bumps.** Portable scenario JSON remains schema v8 (Human Checkpoint 2).
5. **Respect module boundaries and file caps.** Enforce `eslint.config.js` (WASM in `worker.ts`, Worker in `BattleClient`, snapshot-only renderer) and keep source files under ~400 lines (`apps/web/AGENTS.md`).
6. **Desktop Chromium target.** Mobile/touch layout overhauls remain deferred per [docs/sprints/ROADMAP.md](../sprints/ROADMAP.md).
7. **Accessibility built in.** Every phase follows concrete keyboard, focus, motion, and color-blind-safety rules:
   - Tabbed docks (U5, U7) implement WAI-ARIA `role="tablist"`, `role="tab"`, `aria-selected`, `aria-controls`, `role="tabpanel"`, and `ArrowLeft`/`ArrowRight`/`Home`/`End` navigation.
   - Modals (U3 AAR modal, U4 Symbol Key) implement `role="dialog"`, `aria-modal="true"`, `aria-labelledby`, keyboard focus trapping (`Tab`/`Shift+Tab`), `Esc` dismissal, and returning focus to their trigger button.
   - Smooth camera pan/center transitions (U4) honor `prefers-reduced-motion: reduce` by jumping directly instead of animating.
   - Status colors (`steady`, `shaken`, `pinned`, `broken`, injury states) are never color-only: every badge, strip, and canvas legend pairs color tokens with explicit text labels or distinct shapes/icons.
8. **Every phase ships independently.** Each phase (U1–U7) is sized for a self-contained PR with explicit Playwright verification over the real Worker/WASM path.

---

## Completed Foundation (`main`, PR #43)

- **Float-safe display formatting (`apps/web/src/lib/format.ts`):** simulation calculations remain full-precision `f64`/`number` while UI readouts display whole numbers or 1–2 decimal places without IEEE-754 noise, `-0`, or `NaN`. Fixed raw `f64` HP leaks in `FactionPanel.svelte` and `hover-card.ts`, kept `nearbyVoice.radiusM` unrounded when sent to Rust, and added unit + real-browser tests in `tests/browser/format.spec.ts`.

---

## Phase Sequence Overview

| Phase | Focus | Touches Rust? | Key Deliverable |
| --- | --- | --- | --- |
| **U1** | Design system, icons, Home & Options persistence | No | `tokens.css`, `Icon.svelte`, `preferences.ts`, refreshed Home & Options |
| **U2** | Clocks, Live Inspector stat bars & Heavy MG panel | No | Unified `mm:ss` clocks, structured `LiveUnitStatus`, clickable `LiveGunStatus` |
| **U3** | Collapsible 1914 rosters & After-Action Report modal | Read-only `FactionResult` stats | Collapsible squads (`AUTO_COLLAPSE_UNIT_THRESHOLD`), accessible AAR modal with shots/hits/accuracy |
| **U4** | Camera, hotkeys, Map Layers popover & Symbol Key | No | `WASD`/arrows, `Space`, `Shift+1`–`Shift+4` speed, double-click center, `LayersPopover`, `SymbolKey` |
| **U5** | Officer Mode UX & Skirmish parity | No | Clickable squad-status strip, tabbed right dock (`Plan`/`Events`/`Inspect`), hover/terrain/shortcuts |
| **U6** | Doctrine Editor overhaul & Skirmish Faction Doctrine | No | Top presets + preview, 4 grouped sections with override badges, Skirmish faction doctrine |
| **U7** | Map Maker shell unification & tabbed inspector | No | Shared collapsible `.shell`, tabbed right dock + pinned Validation bar, grouped tools, hover/shortcuts |

---

## Phase U1 — Design Tokens, Inline SVG Icons, Home & Options Persistence

### Scope
- **Shared CSS design tokens (`apps/web/src/styles/tokens.css`):** centralize surface, ink, olive chrome, terracotta accent, status tone (`steady`/`shaken`/`pinned`/`broken`), spacing, border, and font tokens currently repeated across `base.css`, `shell.css`, `dock-panels.css`, `panels.css`, `officer.css`, `home.css`, and `maker.css`.
- **Inline SVG icon component (`apps/web/src/components/Icon.svelte`):** replace ad-hoc Unicode glyphs (`✦`, `⁂`, `⊕`, `⤢`, `↶`, `↷`, `▲`, `✕`) with consistent 14–16 px stroke icons for soldiers, squads, NCO/officer markers, heavy MGs, undo/redo, camera fit/zoom, dock toggles, layers, and tabs.
- **Preferences persistence (`apps/web/src/lib/preferences.ts`):** save and restore player preferences in `localStorage` under a versioned key (`2hc:prefs:v1`), safely degrading to defaults if storage is blocked or malformed:
  - `showHp` (health indicators on map)
  - `exactEnemyHp` (enemy health under fog)
  - `defaultSpeed` (`0.5 | 1 | 2 | 4`)
  - `pauseOnContact` (boolean)
  - `cameraPanSpeed` (multiplier, e.g. `0.5–2.0`)
  - `layers` (default visibility for terrain grid, squad links, MG arcs, contacts)
  - `docks` (remembered left/right dock open state)
- **Home & Options refresh:**
  - Extract `HomeScreen.svelte` and `OptionsScreen.svelte` out of `App.svelte` (keeping `App.svelte` slim).
  - Update Home copy to reflect the live game (Skirmish, Officer Mode, Map Maker) with short mode descriptions; present Campaign and Puzzles subtly as future Roadmap items rather than dead look-alike buttons; add a compact **Featured 1914 Scenario** / **Quick Launch** card (e.g., *Bois-le-Comte, 22 August 1914* into Skirmish or Officer Mode).
  - Expand `OptionsScreen.svelte` with controls for every persisted preference plus a "Reset preferences to defaults" button.

### Verification
- Browser test verifying preferences survive `page.reload()` and apply on opening Skirmish / Officer Mode, and malformed `localStorage` data falls back cleanly without errors.

---

## Phase U2 — Unified `mm:ss` Clocks, Live Inspector Stat Bars & Heavy MG Panel

### Scope
- **Unified `mm:ss` battle clocks:**
  - Add `formatDuration(seconds: number): string` (`mm:ss`, using whole seconds) to `apps/web/src/lib/format.ts` (replacing `formatClock` in `skirmish-setup.ts` and `battleClock` in `officer-events.ts`).
  - Use `mm:ss` across `SkirmishMapFrame.svelte` (`LIVE VIEW / 00:12 / 30:00`), `OfficerMapFrame.svelte` (adding `/ 30:00` or `/ NO LIMIT` beside elapsed time), and `Results.svelte` (`Duration 03:02`).
  - Keep tenths (`0.1s`) strictly for short sub-minute timers: order delivery ETAs (`OfficerOrderStatus.svelte`, `OfficerHqCard.svelte`) and contact age labels (`LiveUnitStatus.svelte`, `contacts-layer.ts`).
  - *Flagged test update:* `tests/browser/skirmish-transport.spec.ts` currently matches `/\d+\.\ds/` on `battle-clock`; update those two assertions to `/\d{2}:\d{2}/` and flag the test edit explicitly in the PR handoff.
- **Structured `LiveUnitStatus.svelte`:**
  - Replace pipe-delimited prose paragraphs with:
    - Header strip: unit name, `#id`, squad, behavior badge, and injury badge (`Healthy`, `Walking wounded`, `WIA`, `KIA`, plus `Bleeding` / `Stabilized` pill and hit zone / non-battle condition tag).
    - Compact meter grid with horizontal bars + whole-number values: **Condition**, **Morale** (with state label), **Suppression**, and **Exertion**.
    - Status chips: **Posture** (`Standing` / `Kneeling` / `Crouched` / `Ducked` / `Prone`), **Weapon & Magazine** (with reload/bayonet/blade progress tag), **Terrain & Cover** (`Woodland · 2.4 m · ×0.70 · 65% cover` + revealed indicator).
    - Existing Known Contacts list and `InventoryDisplay.svelte` below, visually aligned with the new tokens.
- **Clickable live Heavy MG Inspector (`LiveGunStatus.svelte`):**
  - Clicking a spotted heavy MG during a live battle (in both Skirmish and Officer Mode, and clicking a gun in the Skirmish roster) selects the gun and opens `LiveGunStatus.svelte` in the detail pane.
  - Consumes existing `EmplacedWeaponSnapshot` fields (zero Rust changes): weapon & mount name, holding faction & assigned squad, operating state (`Emplaced` / `Pivoting` / `Packing` / `Packed` / `Setting up`), bearing & traverse arc, active crew list (highlighting Gunner and Loader, clickable to jump to that crewman), ammo (`loaded / feedCapacity` + reserve rounds), **Heat** bar (`0–100`), status pills (`Jammed`, `Clearing jam`, `Overheated`, `Reloading`), and `shotsFired`.
  - Under fog of war, respects Rust's `null` internals (`loadedRounds`, `reserveRounds`, `heat`) by showing a clean "Internal status hidden by fog of war" note rather than blanks or zeroes.

### Verification
- Real-browser tests covering `mm:ss` clocks on Skirmish and Officer Mode, live soldier stat bars & posture/injury badges, and clicking an emplaced MG 08 / St-Étienne in *La Ferté Ridge* (both All-seeing and under fog of war).

---

## Phase U3 — Collapsible 1914 Squad Rosters & After-Action Report Modal

### Scope
- **Collapsible squad groups in `FactionPanel.svelte`:**
  - Each squad header gains an independent expand/collapse chevron button (clicking the header still selects the squad; clicking the chevron toggles its soldier rows).
  - Auto-collapse squads by default during live battle when a faction exceeds a named constant `AUTO_COLLAPSE_UNIT_THRESHOLD = 12` (e.g., *Bois-le-Comte*, *Vaux-sur-Semois*, *La Ferté*, *Château-Bois*), while auto-expanding a squad if the player clicks one of its soldiers on the map so the inspected soldier stays visible.
  - Add a compact `Expand all` / `Collapse all` toggle on each faction header, and list live heavy MGs under each faction during battle too (clickable into `LiveGunStatus.svelte`).
  - Double-clicking a soldier row, squad header, or heavy MG centers the map camera on it (wired to Phase U4's `MapView.centerOn`, or landed directly here as a small helper).
- **Read-only After-Action telemetry in Rust (`crates/sim-core`):**
  - Extend `FactionResult` (`crates/sim-core/src/types/outcome.rs`) with `#[serde(default)]` read-only counters, kept **completely outside** `aim/round.rs` and `combat.rs`:
    - `shots_fired: u32` — summed from `unit.combat.shots` across `self.units` when building `BattleResult` (do **not** add `mount.shots_fired`, because `mounts/fire.rs:290` already credits emplaced MG bursts to the gunner's `unit.combat.shots`). Computed in Rust rather than TypeScript so Fog-of-War views (whose `snapshot.units` omit unseen enemies) still report complete post-battle totals.
    - `hits_landed: u32` and `friendly_fire_hits: u32` — tallied per faction inside `Battle::step` by iterating the `ImpactEvent` slice already emitted by `aim/round.rs` (`hit_unit_id.is_some()` and `friendly_fire`), adding zero counting logic to `aim/round.rs` or `combat.rs` and drawing zero RNG.
  - Regenerate `apps/web/src/generated/sim-types.ts` via `npm run gen:types`.
  - Gate: `standard_doctrine_outcome_fingerprints_match_baseline` and every `report1914` outcome remain byte-identical.
- **After-Action Report modal (`ResultsModal.svelte` + upgraded `Results.svelte`):**
  - When a battle finishes, display a clean, dismissible Field Manual modal (`role="dialog"`, `aria-modal="true"`, `aria-labelledby`, keyboard focus trap, `Esc` dismiss, returning focus to the persistent **After-action report** button on close) centered over the battlefield rather than tucking results into the bottom of the right scroll pane.
  - Contents: Winner / Draw headline, reason (`Objectives captured`, `Objectives held to the time limit`, `Opposing forces routed`, etc.), `mm:ss` duration, per-faction stacked composition bar (**Fit** / **Walking wounded** / **WIA** / **KIA** / **Surrendered** / **Fled**) with exact counts and text labels alongside color segments, **Shots fired & Hit rate %**, and **Objectives held** breakdown.
  - Actions: **Inspect battlefield** (dismisses the modal so the player can pan the final battlefield and inspect soldiers; a persistent **After-action report** pill stays in the action bar to reopen it) and **Reset battle**.

### Verification
- Rust unit tests confirming `FactionResult.shots_fired` and `hits_landed` match fired shots/hits and leave all doctrine fingerprints unchanged.
- Playwright tests verifying squad collapse/expand on *Bois-le-Comte*, auto-expand on map click, AAR modal appearance on battle end, dismiss-to-inspect, reopen pill, and Reset.

---

## Phase U4 — Camera Controls, Playback Hotkeys, Layers Popover & Symbol Key

### Scope
- **Shared keyboard camera & playback controller (`apps/web/src/lib/battle-shortcuts.ts`):**
  - `WASD` / Arrow keys: smooth camera panning in `MapView` (respecting `preferences.cameraPanSpeed`, using a lightweight `requestAnimationFrame` pan loop while keys are held, quiet when typing in inputs/selects).
  - `Space`: strictly pause / resume during a live battle (inactive in setup so accidental presses never start a battle).
  - `Shift+1` / `Shift+2` / `Shift+3` / `Shift+4`: set playback speed to `0.5×` / `1×` / `2×` / `4×` during live battle (leaving unmodified `1`–`7` conflict-free for Officer Mode order tools in Phase U5).
  - `0` or `Home`: fit map to viewport.
  - `MapView.centerOn(x, y, minZoom?)`: smooth center on double-clicked roster units, squads, heavy MGs, or Officer Mode events; jumps directly without animation when `prefers-reduced-motion: reduce` is active.
- **Map Layers popover (`apps/web/src/components/LayersPopover.svelte`):**
  - Replaces the single `Terrain grid` / `Terrain overlay` checkbox in Skirmish and Officer Mode with a compact `Layers` popover button controlling pure presentation toggles (persisted in `preferences.ts`):
    - Terrain grid & contours (`terrainOverlay`)
    - Squad cohesion & formation cues (`showSquadCues`)
    - Heavy MG traverse arcs (`showMgArcs`)
    - Fog contact & ghost markers (`showContacts`)
    - Unit health bars (`showHp`, synced with Options)
  - Passed into `Battlefield.update(...)` as a read-only `LayerVisibility` struct — renderer stays 100% presentation-only.
- **Toggleable Symbol Key (`apps/web/src/components/SymbolKey.svelte`):**
  - Compact popover/modal opened from a legend button next to `?` in the map header.
  - Documents procedural unit silhouettes (rifleman, NCO chevron, officer star), posture cues (standing, kneeling/crouched, ducked, prone), status rings (lightly wounded, WIA/bleeding, shaken, pinned, broken, surrendered), heavy MG states, and fog-of-war reported vs. ghost markers.
- Update `ShortcutSheet.svelte` to list all new camera & playback shortcuts.

### Verification
- Browser tests verifying `WASD`/arrow panning moves camera bounds, `Space` pauses/resumes (and does not start from setup), `Shift+1`–`Shift+4` switches speed buttons, `prefers-reduced-motion: reduce` disables smooth center animation, `LayersPopover` toggles hide/show rendered overlays via dataset counters, and `SymbolKey` opens/closes with focus return.

---

## Phase U5 — Officer Mode UX & Skirmish Parity

### Scope
- **Clickable friendly squad-status strip (`apps/web/src/components/officer/OfficerSquadStrip.svelte`):**
  - Placed in the left dock above the order grid, listing each friendly group in hierarchy order alongside a dedicated `Nearby (voice)` pill.
  - Each row shows: squad name, fit/total count, live morale state pill pairing color tone with an explicit text label (`Steady` / `Shaken` / `Pinned` / `Broken`) so status is color-blind-safe, and a one-line active order / in-transit tag (reusing `squadStatus` + `officer.activeGroupOrders` / `inTransitOrders`).
  - Click selects the squad as order recipient; `Shift`-click adds/removes extra squads (syncing directly with `OfficerOrders.extraGroups`); double-click centers the camera on the squad.
  - Keeps the existing `data-testid="officer-target-select"` synced (or kept accessible) so automation/keyboard navigation remains rock-solid.
- **Tabbed Right Dock (`OfficerReportsDock.svelte`):**
  - Replace the long stacked column with three accessible WAI-ARIA tabs (`role="tablist"`, `role="tab"`, `aria-selected`, `aria-controls`, `role="tabpanel"`, `ArrowLeft`/`ArrowRight`/`Home`/`End` navigation):
    - **Plan** (`OfficerPlanBuilder.svelte`)
    - **Events** (`OfficerEventLog.svelte`, showing an unread badge when new delayed compliance or contingency reports arrive while viewing another tab)
    - **Inspect** (`LiveUnitStatus.svelte` / `LiveGunStatus.svelte`, auto-selected when the player clicks a visible soldier or heavy MG on the map)
  - Preserve every existing `data-testid` and button label inside the panels; where existing tests click controls now housed in an inactive tab (e.g., recording a plan while `Events` or `Inspect` is active), update those tests to switch tabs explicitly and flag the edits under Checkpoint 4.
- **Skirmish map parity in `OfficerMapFrame.svelte` & `OfficerMode.svelte`:**
  - Live hover card beside the pointer (reading `battle.snapshot`, so Commander POV fog hides unseen enemies and withheld internals identically to the map).
  - Live cell terrain readout (`x,y · SURFACE · 2.4 M · ×0.70`) in the map top bar on hover.
  - `?` shortcut sheet and Officer Mode keyboard shortcuts (`1`–`7` arm Move HQ / Inspect / Move-Advance / Hold at Point / Assault-Charge / Fall Back / Beaten Zone; `Shift+1`–`Shift+4` set playback speed; `Esc` returns to default tool or cancels recording; `Space`, `WASD`/arrows, `0`).

### Verification
- Playwright tests in `officer-mode.spec.ts` (or a dedicated `officer-ui.spec.ts`) verifying squad-strip click & Shift-click multi-ordering, right-dock tab switching & Events unread badge, Commander-POV hover card hiding unseen enemies, terrain readout, and Officer keyboard shortcuts.

---

## Phase U6 — Doctrine Editor Overhaul & Skirmish Faction Doctrine

### Scope
- **Top-level Presets with description preview (`DoctrineEditor.svelte`):**
  - Move the Doctrine Preset picker out of the buried `SquadDoctrineFields` section to the top of `DoctrineEditor.svelte`.
  - Selecting a preset shows its catalog `description` directly underneath before the player clicks `Apply`.
- **Four clean collapsible doctrine groups:**
  - Regroup `DoctrineEditor.svelte`, `MissionDoctrineFields.svelte`, `SquadDoctrineFields.svelte`, and `SupplyDoctrineFields.svelte` into 4 logical sections:
    1. **Engagement & Movement** (`mission`, `engagementDistance`, `chargeDistance`, `fallbackHp`, `positionPreference`, `routePreference`) — expanded by default.
    2. **Fire & Discipline** (`fireDiscipline`, `fireTempo`, `tempoLatitude`, `firePosture`, `fireWhileMoving`, `fireWhileRushing`, `maxShootersPerTarget`, `fireAtSuspected`, `bayonet`).
    3. **Formation & Initiative** (`formation`, `formationSpacing`, `formationOverCover`, `initiative`, `deploymentInertia`).
    4. **Supplies & Medical** (`grenades`, `medical`, `outOfAmmoBehavior`).
  - Each section header displays a pill badge with its local override count (e.g., `2 overrides`) so overridden rules stand out even when collapsed, plus a `Reset all` button when any local override is set.
  - Highlight fields with a local override via a subtle left accent bar to distinguish overridden vs. inherited values at a glance.
- **Faction-level doctrine editing in Skirmish setup:**
  - Add a `Doctrine` button to each faction header in `FactionPanel.svelte` during Skirmish setup (`editable === true`).
  - Clicking it selects that faction (`setup.selectedFaction`) and opens `DoctrineEditor` (`eyebrow="FACTION DOCTRINE"`) in the right detail pane, reusing `resolveFactionDoctrineLocal` and `setDoctrineField` / `resetDoctrineField` / `applyDoctrinePreset` from `lib/editor-doctrine.ts`.

### Verification
- Browser tests verifying preset description preview, per-section override count badges, `Reset all`, and applying a faction-level doctrine preset in Skirmish setup so all subordinate squads inherit it in Rust analysis and live combat.

---

## Phase U7 — Map Maker Shell Unification & Tabbed Inspector

### Scope
- **Shared collapsible 3-column shell (`MapMaker.svelte`):**
  - Adopt the `.workspace.shell` / `StageHead` left and right dock toggles and shared CSS tokens from `tokens.css` / `shell.css`, eliminating layout duplication in `maker.css`.
- **Grouped left tool palette (`MakerToolbar.svelte`):**
  - Split the 12 flat lowercase tool buttons into two labeled groups with icons and proper capitalization:
    - **Terrain:** Surface, Raise, Lower, Set height, Smooth, Obstacle
    - **Entities:** Select, Soldier, Squad, Heavy MG, Objective, Patrol
  - Keep tool-specific settings directly beneath the palette, and keep coordinate entry collapsed/compact when unused.
- **Tabbed right inspector (`MapMaker.svelte` / `MakerRightDock.svelte`):**
  - Replace the single giant scrolling right sidebar with four accessible WAI-ARIA tabs (`role="tablist"`, `role="tab"`, `aria-selected`, `aria-controls`, `role="tabpanel"`, `ArrowLeft`/`ArrowRight`/`Home`/`End` navigation), preserving all existing `data-testid`s and labels:
    - **Selected:** multi-selection (`SquadSelection`), soldier/group/faction/obstacle/patrol/objective/heavy MG controls (auto-activates when selecting an entity on the map).
    - **Forces:** Factions list (color, name, patrol direction, Doctrine button), hierarchical Groups tree (`MakerGroupsPanel`), Soldiers / Heavy MGs / Patrol / Objectives entity lists.
    - **Scenario:** Name, description, seed, time limit, map resize with preview, and Officer Mode defaults.
    - **Library:** New blank, Copy built-in, Import, Saved scenarios, Unsupported saves.
  - **Pinned Validation strip:** fixed footer at the bottom of the right dock showing `Ready to test` / error & warning count pill; clicking expands the issue list, and clicking a located issue centers the map camera on its cell/entity.
  - Auto-switching to `Selected` on map selection keeps selection-driven tests working; tests that interact directly with `Forces`, `Scenario`, or `Library` controls when another tab is active will need explicit tab-click navigation steps (flagged under Checkpoint 4).
- **Hover cards & `?` shortcut sheet:**
  - Reuse `hoverCard(...)` over placed units and heavy MGs while using the Select tool, add the cell terrain readout to the map top bar, and wire a Map Maker `?` shortcut sheet (`Esc`, `Delete`, `G`, `Ctrl+Z`/`Ctrl+Y`, `WASD`/arrows).

### Verification
- Existing `map-maker.spec.ts`, `library-*.spec.ts`, `schema-v7.spec.ts`, and `schema-v8.spec.ts` pass, plus new tests verifying dock collapse/expand, auto-switching to `Selected` on click, pinned Validation jump-to-issue, and Map Maker hover card.

---

## Open Checkpoints & Notes

- **Human Checkpoint 4 (expected Playwright test updates):**
  - **Phase U2:** Changes the live battle clock from `12.3s` to `00:12`, updating the two `/\d+\.\ds/` assertions in `tests/browser/skirmish-transport.spec.ts` (lines 199 and 254) to `/\d{2}:\d{2}/`.
  - **Phase U5:** Moves the Officer Mode right dock into `Plan` / `Events` / `Inspect` tabs. Existing `data-testid`s and labels are preserved, and map clicks auto-open `Inspect`, but any test in `tests/browser/officer-mode.spec.ts` (or sibling Officer Mode specs) that clicks a control housed on an inactive tab will require adding an explicit tab-switch step.
  - **Phase U7:** Moves the Map Maker right sidebar into `Selected` / `Forces` / `Scenario` / `Library` tabs. Existing `data-testid`s and labels are preserved and map selection auto-opens `Selected`, but tests in `map-maker.spec.ts`, `library-*.spec.ts`, `schema-v7.spec.ts`, and `schema-v8.spec.ts` that open Library/Forces/Scenario panels directly will require explicit tab-switch steps.
  - In every phase, zero tests are deleted and zero behavioral tolerances are loosened; every test edit is listed explicitly in that PR's handoff.
- **No other checkpoints triggered:** No new dependencies, no `schemaVersion` bump, no doctrine meaning change, no outcome fingerprint change, no scope-doc edits, and no external art/audio assets.
- **Implementation order:** U1 → U2 → U3 → U4 → U5 → U6 → U7 (U1 tokens/icons/prefs unlock clean styling in U2–U7; U2 `LiveGunStatus` and U4 `centerOn`/shortcuts are reused directly in U5 Officer Mode and U7 Map Maker).
