<script lang="ts">
  /**
   * Map Maker inspector, Scenario tab: the document's name and description, seed and time limit,
   * the map resize (northwest anchor, previewed before it applies) and the Officer Mode defaults.
   */
  import Batteries from './Batteries.svelte';
  import { unitDefinition } from '../../lib/factions';
  import type { Catalog, OfficerModeConfig, Scenario, ScenarioDocument } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    doc: ScenarioDocument;
    scenario: Scenario;
    width: number;
    height: number;
    resizePreview: boolean;
    onNameChange: (value: string) => void;
    onDescriptionChange: (value: string) => void;
    onNumberChange: (field: 'seed' | 'timeLimit', input: HTMLInputElement) => void;
    onToggleNoTimeLimit: (unlimited: boolean) => void;
    onBattlefield: (value: import('../../lib/types').Battlefield) => void;
    onUpdateOfficerMode: (cfg: OfficerModeConfig | undefined) => void;
    onApplyResize: () => void;
  }

  let {
    catalog,
    doc,
    scenario,
    width = $bindable(),
    height = $bindable(),
    resizePreview = $bindable(),
    onNameChange,
    onDescriptionChange,
    onNumberChange,
    onToggleNoTimeLimit,
    onBattlefield,
    onUpdateOfficerMode,
    onApplyResize,
  }: Props = $props();

  const resizeValid = $derived(
    Number.isInteger(width) &&
      Number.isInteger(height) &&
      width >= catalog.editorRules.minDimension &&
      height >= catalog.editorRules.minDimension &&
      width <= catalog.editorRules.maxWidth &&
      height <= catalog.editorRules.maxHeight,
  );
</script>

<section>
  <h3 class="dock-eyebrow">Scenario</h3>
  <label>
    Name <input
      maxlength="100"
      value={doc.name}
      onchange={(e) => onNameChange(e.currentTarget.value)}
    />
  </label><label>
    Description <textarea
      maxlength="2000"
      value={doc.description}
      onchange={(e) => onDescriptionChange(e.currentTarget.value)}></textarea>
  </label><label>
    Seed <input
      type="number"
      min="0"
      max="4294967295"
      value={scenario.seed}
      onchange={(e) => onNumberChange('seed', e.currentTarget)}
    />
  </label><label>
    Time limit <input
      type="number"
      min="1"
      disabled={scenario.timeLimit === null}
      value={scenario.timeLimit ?? ''}
      onchange={(e) => onNumberChange('timeLimit', e.currentTarget)}
    />
  </label><label class="checkbox-row">
    <input
      data-testid="maker-no-time-limit"
      type="checkbox"
      checked={scenario.timeLimit === null}
      onchange={(e) => onToggleNoTimeLimit(e.currentTarget.checked)}
    /> No time limit
  </label>
</section>
<section>
  <h3 class="dock-eyebrow">Map size</h3>
  <label>
    Width <input
      type="number"
      min={catalog.editorRules.minDimension}
      max={catalog.editorRules.maxWidth}
      bind:value={width}
    />
  </label><label>
    Height <input
      type="number"
      min={catalog.editorRules.minDimension}
      max={catalog.editorRules.maxHeight}
      bind:value={height}
    />
  </label><button disabled={!resizeValid} onclick={() => (resizePreview = true)}>
    Preview resize
  </button>{#if resizePreview}<p>
      Northwest anchor. {scenario.units.filter(
        (u) => u.position.x >= width || u.position.y >= height,
      ).length} soldiers and {scenario.map.patrol.filter((p) => p.x >= width || p.y >= height)
        .length} patrol points removed; {scenario.map.obstacles.filter(
        (o) => o.x + o.width > width || o.y + o.height > height,
      ).length} obstacles clipped or removed. {scenario.map.battlefield?.rooms.filter(
        (r) => r.x + 7 > width || r.y + 7 > height,
      ).length ?? 0} rooms and {scenario.map.battlefield?.batteries.filter(
        (a) => a.target.x >= width || a.target.y >= height,
      ).length ?? 0} batteries removed.
    </p>
    <button disabled={!resizeValid} onclick={onApplyResize}>Apply resize</button><button
      onclick={() => (resizePreview = false)}
    >
      Cancel resize
    </button>{/if}
</section>
<section aria-label="Officer Mode" data-testid="maker-officer-mode">
  <h3 class="dock-eyebrow">Officer Mode</h3>
  <label class="checkbox-row">
    <input
      type="checkbox"
      data-testid="maker-officer-enabled"
      checked={scenario.officerMode !== undefined}
      onchange={(e) => {
        if (e.currentTarget.checked) {
          const fid = scenario.factions[0]?.id ?? 0;
          onUpdateOfficerMode({ playerFaction: fid, allowAllSeeingViewer: false });
        } else {
          onUpdateOfficerMode(undefined);
        }
      }}
    /> Include Officer Mode defaults
  </label>
  {#if scenario.officerMode}
    {@const cfg = scenario.officerMode}
    <label>
      Player faction <select
        data-testid="maker-officer-faction"
        value={String(cfg.playerFaction)}
        onchange={(e) => {
          const nextFaction = Number(e.currentTarget.value);
          onUpdateOfficerMode({
            playerFaction: nextFaction,
            allowAllSeeingViewer: cfg.allowAllSeeingViewer,
          });
        }}
      >
        {#each scenario.factions as side (side.id)}
          <option value={String(side.id)}>{side.name}</option>
        {/each}
      </select>
    </label>
    <label>
      Starting commander <select
        data-testid="maker-officer-commander"
        value={cfg.commanderUnitId === undefined ? '' : String(cfg.commanderUnitId)}
        onchange={(e) => {
          const val = e.currentTarget.value;
          onUpdateOfficerMode({
            playerFaction: cfg.playerFaction,
            ...(val !== '' ? { commanderUnitId: Number(val) } : {}),
            allowAllSeeingViewer: cfg.allowAllSeeingViewer,
          });
        }}
      >
        <option value="">Auto (root commander)</option>
        {#each scenario.units.filter((u) => u.faction === cfg.playerFaction) as u (u.id)}
          <option value={String(u.id)}>
            #{u.id}
            {unitDefinition(catalog, u.definitionId).name}
          </option>
        {/each}
      </select>
    </label>
    <label class="checkbox-row">
      <input
        type="checkbox"
        data-testid="maker-officer-allow-all-seeing"
        checked={cfg.allowAllSeeingViewer}
        onchange={(e) =>
          onUpdateOfficerMode({
            ...cfg,
            allowAllSeeingViewer: e.currentTarget.checked,
          })}
      /> Allow All-seeing viewer
    </label>
  {/if}
</section>

<Batteries {scenario} {onBattlefield} />
