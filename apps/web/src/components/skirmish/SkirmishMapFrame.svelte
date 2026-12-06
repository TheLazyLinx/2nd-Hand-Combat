<script lang="ts">
  /**
   * Skirmish tactical map frame: header (behind-real-time badge, battle clock against the time
   * limit), the Battlefield host element (sized to the map's aspect ratio, exposing the map size
   * for tests), and the legend with the current map hint. Presentation only; `Skirmish` owns the
   * Battlefield created in `host`.
   */
  import { factionColorHex } from '../../lib/factions';
  import { formatClock } from '../../lib/skirmish-setup';
  import type { PlaybackSpeed, Scenario } from '../../lib/types';

  interface Props {
    scenario: Scenario | null;
    /** Seconds elapsed in the live battle, or `null` before the first frame. */
    elapsed: number | null;
    setup: boolean;
    running: boolean;
    behindRealTime: boolean;
    playbackSpeed: PlaybackSpeed;
    defaultTimeLimit: number;
    hint: string;
    host?: HTMLElement;
  }

  let {
    scenario,
    elapsed,
    setup,
    running,
    behindRealTime,
    playbackSpeed,
    defaultTimeLimit,
    hint,
    host = $bindable(),
  }: Props = $props();

  const width = $derived(scenario?.map.width ?? 128);
  const height = $derived(scenario?.map.height ?? 80);
</script>

<div class="map-frame">
  <div class="map-top">
    <span>TACTICAL MAP</span>{#if behindRealTime && running}<span
        class="lag-badge"
        role="status"
        data-testid="behind-realtime"
      >
        {playbackSpeed > 1 ? `Behind ${playbackSpeed}× target` : 'Simulation behind real time'}
      </span>{/if}<span data-testid="battle-clock">
      {setup ? 'DEPLOYMENT' : 'LIVE VIEW'} / {elapsed !== null ? `${elapsed.toFixed(1)}s` : '00:00'} /
      {scenario?.timeLimit === null
        ? 'NO LIMIT'
        : formatClock(scenario?.timeLimit ?? defaultTimeLimit)}
    </span>
  </div>
  <div
    class="battlefield"
    style={`aspect-ratio: ${width} / ${height}; max-height: 70vh`}
    data-testid="battlefield"
    data-map-width={width}
    data-map-height={height}
    bind:this={host}
  ></div>
  <div class="map-bottom">
    {#each scenario?.factions ?? [] as f (f.id)}<span>
        <i class="dot" style={`background:${factionColorHex(f.color)}`}></i>{f.name.toUpperCase()}
      </span>{/each}<span><i class="square cover"></i>LOW OBSTACLE</span><span>
      <i class="square wall"></i>FULL OBSTACLE
    </span><span class="map-hint">{hint}</span>
  </div>
</div>
