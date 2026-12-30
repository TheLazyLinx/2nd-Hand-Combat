<script lang="ts">
  /**
   * Skirmish deploy palette: the deploying faction's tabs (with its soldier count), a nation
   * filter (defaulting to the nation of the faction's soldiers and remembered per faction), and
   * that nation's squad templates, soldier types and heavy MGs; generic soldier types always show.
   * Click an entry to arm it and click the map (Shift keeps it armed), or drag it onto the map.
   * An armed rifle squad offers its drill formations (F cycles them); any armed entry offers
   * placement by grid cell. Presentation only; `SkirmishDeploy` places and Rust validates.
   */
  import { catalogNations, factionColorHex, factionNation } from '../../lib/factions';
  import { formatDecimal, formatWhole } from '../../lib/format';
  import { formationLabel } from '../../lib/squads';
  import Icon from '../Icon.svelte';
  import type { Catalog, Formation, Scenario } from '../../lib/types';
  import type { Deployable } from './skirmish-deploy.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    faction: number;
    armed: Deployable | null;
    busy: boolean;
    onFaction: (faction: number) => void;
    onArm: (what: Deployable | null) => void;
    onDragStart: (what: Deployable) => void;
    onDragEnd: () => void;
    onPlaceAt: (x: number, y: number) => void;
    /** The armed squad's placement formation and the ones it offers (empty: none). */
    formation: Formation | null;
    formations: readonly (Formation | null)[];
    onFormation: (formation: Formation | null) => void;
  }

  let {
    catalog,
    scenario,
    faction,
    armed,
    busy,
    onFaction,
    onArm,
    onDragStart,
    onDragEnd,
    onPlaceAt,
    formation,
    formations,
    onFormation,
  }: Props = $props();

  const ALL = 'all';
  /** Nation chosen per faction id, overriding the faction's own. */
  let chosen = $state<Record<number, string>>({});
  const nations = $derived(catalogNations(catalog));
  const nation = $derived(chosen[faction] ?? factionNation(scenario, catalog, faction) ?? ALL);
  /** Whether an entry of `entryNation` shows under the filter; generic entries always do. */
  const shows = (entryNation: string | null) =>
    nation === ALL || entryNation === null || entryNation === nation;
  const squadTemplates = $derived(catalog.squadTemplates.filter((t) => shows(t.nation)));
  const units = $derived(catalog.units.filter((u) => shows(u.nation)));
  const guns = $derived(catalog.emplacedWeapons.filter((g) => shows(g.nation)));

  let column = $state(0);
  let row = $state(0);

  const count = $derived(scenario.units.filter((u) => u.faction === faction).length);
  const room = $derived(catalog.maxPerFaction - count);
  const isArmed = (what: Deployable) => armed?.kind === what.kind && armed.id === what.id;
  const cellValid = $derived(
    Number.isInteger(column) &&
      Number.isInteger(row) &&
      column >= 0 &&
      row >= 0 &&
      column < scenario.map.width &&
      row < scenario.map.height,
  );

  function toggle(what: Deployable) {
    onArm(isArmed(what) ? null : what);
  }

  function dragStart(event: DragEvent, what: Deployable) {
    if (!event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData('text/plain', `${what.kind}:${what.id}`);
    onDragStart(what);
  }
</script>

<section class="deploy-palette" aria-label="Deploy units">
  <div class="dock-head">
    <p class="eyebrow">DEPLOYMENT</p>
    <h2>Deploy units</h2>
  </div>
  <div class="faction-tabs" role="tablist" aria-label="Deploying faction">
    {#each scenario.factions as f (f.id)}
      <button
        role="tab"
        aria-selected={f.id === faction}
        class:active={f.id === faction}
        data-testid={`add-soldier-${f.id}`}
        onclick={() => onFaction(f.id)}
      >
        <i class="dot" style={`background:${factionColorHex(f.color)}`}></i>{f.name}
        <small>{scenario.units.filter((u) => u.faction === f.id).length}</small>
      </button>
    {/each}
  </div>

  {#if nations.length > 0}
    <div class="nation-filter" role="radiogroup" aria-label="Nation">
      {#each [ALL, ...nations] as n (n)}
        <button
          role="radio"
          aria-checked={nation === n}
          class:active={nation === n}
          data-testid={`nation-${n}`}
          onclick={() => (chosen[faction] = n)}
        >
          {n === ALL ? 'All' : n}
        </button>
      {/each}
    </div>
  {/if}

  <h3 class="palette-heading">Squads</h3>
  {#each squadTemplates as template (template.id)}
    {@const size =
      template.members.length +
      template.subsquads.reduce((n, squad) => n + squad.members.length, 0)}
    {@const what = { kind: 'squad', id: template.id } as const}
    <button
      class="palette-item"
      class:armed={isArmed(what)}
      draggable={!busy && size <= room}
      disabled={busy || size > room}
      data-testid={`deploy-squad-${template.id}`}
      title={template.description}
      onclick={() => toggle(what)}
      ondragstart={(e) => dragStart(e, what)}
      ondragend={onDragEnd}
    >
      <span class="palette-glyph" aria-hidden="true">
        <Icon name={template.gun ? 'mg' : 'squad'} />
      </span>
      <span>
        <strong>{template.name}</strong>
        <small>
          {size}
          {size === 1 ? 'soldier' : 'soldiers'}{size > room
            ? ` · ${room} spaces free`
            : ''}{template.gun ? ' · emplaced gun' : ''}
        </small>
      </span>
    </button>
    {#if isArmed(what) && formations.length > 0}
      <div class="formation-picker" role="radiogroup" aria-label="Squad formation">
        <span>Formation <kbd>F</kbd></span>
        {#each formations as f (f ?? 'open')}
          <button
            role="radio"
            aria-checked={formation === f}
            class:active={formation === f}
            data-testid={`formation-${f ?? 'open'}`}
            onclick={() => onFormation(f)}
          >
            {formationLabel(f)}
          </button>
        {/each}
      </div>
    {/if}
  {/each}

  <h3 class="palette-heading">Soldiers</h3>
  {#each units as unit (unit.id)}
    {@const what = { kind: 'soldier', id: unit.id } as const}
    <button
      class="palette-item"
      class:armed={isArmed(what)}
      draggable={!busy && room > 0}
      disabled={busy || room <= 0}
      data-testid={`choose-${unit.id}`}
      onclick={() => toggle(what)}
      ondragstart={(e) => dragStart(e, what)}
      ondragend={onDragEnd}
    >
      <span class="palette-glyph" aria-hidden="true">&#10022;</span>
      <span>
        <strong>{unit.name}</strong>
        <small>{formatWhole(unit.maxHp)} HP · {formatDecimal(unit.speed, 2)} m/s</small>
      </span>
    </button>
  {/each}

  <h3 class="palette-heading">Heavy weapons</h3>
  {#each guns as gun (gun.id)}
    {@const what = { kind: 'gun', id: gun.id } as const}
    <button
      class="palette-item"
      class:armed={isArmed(what)}
      draggable={!busy}
      disabled={busy}
      data-testid={`deploy-gun-${gun.id}`}
      title={`Set up for the nearest squad within ${formatDecimal(catalog.gunCrewRadius, 1)} m, which crews it`}
      onclick={() => toggle(what)}
      ondragstart={(e) => dragStart(e, what)}
      ondragend={onDragEnd}
    >
      <span class="palette-glyph" aria-hidden="true">&#8853;</span>
      <span>
        <strong>{gun.name}</strong>
        <small>{gun.mountName} · crewed by the nearest squad</small>
      </span>
    </button>
  {/each}

  <p class="palette-help">
    Click an entry, then the map. <kbd>Shift</kbd>-click keeps placing; <kbd>R</kbd> turns a squad
    or gun;
    <kbd>Esc</kbd> cancels. You can also drag an entry onto the map.
  </p>

  {#if armed}
    <div class="coordinate-entry">
      <span>Or place by grid cell:</span>
      <label>
        Column <input type="number" min="0" max={scenario.map.width - 1} bind:value={column} />
      </label>
      <label>
        Row <input type="number" min="0" max={scenario.map.height - 1} bind:value={row} />
      </label>
      <button disabled={busy || !cellValid} onclick={() => onPlaceAt(column + 0.5, row + 0.5)}>
        Place {armed.kind}
      </button>
    </div>
  {/if}
</section>
