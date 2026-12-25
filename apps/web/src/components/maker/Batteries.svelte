<script lang="ts">
  /** Optional off-map fire plans, edited through Map Maker document history. */
  import type { Battery, Battlefield, Scenario } from '../../lib/types';
  let {
    scenario,
    onBattlefield,
  }: { scenario: Scenario; onBattlefield: (value: Battlefield) => void } = $props();
  const batteries = $derived(scenario.map.battlefield?.batteries ?? []);
  function change(faction: number, value: Battery | null) {
    const next = batteries.filter((b) => b.faction !== faction);
    if (value) next.push(value);
    onBattlefield({
      rooms: scenario.map.battlefield?.rooms ?? [],
      batteries: next.sort((a, b) => a.faction - b.faction),
    });
  }
  function add(faction: number) {
    change(faction, {
      faction,
      gun: faction === 1 ? 'fk-77' : 'canon-75',
      shell: 'he',
      target: { x: Math.floor(scenario.map.width / 2), y: Math.floor(scenario.map.height / 2) },
      rounds: 8,
      startSeconds: 10,
      intervalSeconds: 5,
      holdForOrders: false,
      liftForFriendlies: true,
    });
  }
  const limits = { rounds: [1, 100], startSeconds: [1, 3600], intervalSeconds: [2, 120] } as const;
  const fields = ['rounds', 'startSeconds', 'intervalSeconds'] as const;
  const labels = { rounds: 'Shells', startSeconds: 'Start (s)', intervalSeconds: 'Interval (s)' };
</script>

<section>
  <h3 class="dock-eyebrow">Off-map artillery</h3>
  <p class="tool-help">
    From its start time, a battery fires at the enemy nearest its target whom its side has spotted,
    up to 40 m from it. With nobody there, it waits.
  </p>
  {#each scenario.factions as f (f.id)}
    {@const a = batteries.find((b) => b.faction === f.id)}
    {#if a}
      <fieldset>
        <legend>{f.name}</legend>
        <label>
          Battery<select
            value={a.gun}
            onchange={(e) => change(f.id, { ...a, gun: e.currentTarget.value })}
          >
            <option value="canon-75">French 75 mm</option><option value="fk-77">
              German 77 mm
            </option>
          </select>
        </label>
        <label>
          Shell type<select
            value={a.shell}
            onchange={(e) =>
              change(f.id, { ...a, shell: e.currentTarget.value as Battery['shell'] })}
          >
            <option value="he">High explosive</option><option value="shrapnel">Shrapnel</option>
          </select>
        </label>
        {#each ['x', 'y'] as axis (axis)}
          {@const key = axis === 'x' ? 'x' : 'y'}
          {@const max = (key === 'x' ? scenario.map.width : scenario.map.height) - 1}
          <label>
            Target {axis.toUpperCase()}<input
              type="number"
              min="0"
              {max}
              value={a.target[key]}
              onchange={(e) =>
                change(f.id, {
                  ...a,
                  target: {
                    ...a.target,
                    [key]: Math.min(max, Math.max(0, Number(e.currentTarget.value))),
                  },
                })}
            />
          </label>
        {/each}
        {#each fields as key (key)}
          <label>
            {labels[key]}<input
              type="number"
              min={limits[key][0]}
              max={limits[key][1]}
              value={a[key]}
              onchange={(e) =>
                change(f.id, {
                  ...a,
                  [key]: Math.min(
                    limits[key][1],
                    Math.max(limits[key][0], Math.round(Number(e.currentTarget.value))),
                  ),
                })}
            />
          </label>
        {/each}
        <label class="checkbox-row">
          <input
            type="checkbox"
            checked={a.holdForOrders}
            onchange={(e) => change(f.id, { ...a, holdForOrders: e.currentTarget.checked })}
          />Wait for Officer Mode request
        </label>
        <label class="checkbox-row">
          <input
            type="checkbox"
            checked={a.liftForFriendlies}
            onchange={(e) => change(f.id, { ...a, liftForFriendlies: e.currentTarget.checked })}
          />Pause within 18 m of friendly troops
        </label>
        <button onclick={() => change(f.id, null)}>Remove battery</button>
      </fieldset>
    {:else}
      <button disabled={batteries.length >= 8} onclick={() => add(f.id)}>
        Add battery · {f.name}
      </button>
    {/if}
  {/each}
</section>

<style>
  fieldset {
    min-width: 0;
    margin: 8px 0;
    padding: 8px;
    border: 1px solid var(--surface-muted);
  }
  legend {
    font-weight: 600;
  }
</style>
