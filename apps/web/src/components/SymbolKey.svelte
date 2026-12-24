<script lang="ts">
  /**
   * Symbol Key: the map header's legend button and the dialog it opens,
   * explaining the map's marks: soldier silhouettes, postures, status rings, heavy MG states and
   * fog-of-war contact markers. Every entry pairs its colour with a shape and a text label. The
   * dialog (`aria-modal`, labelled by its heading) keeps Tab inside, closes on Esc, Close or a
   * click outside, and returns focus to the legend button. Ring colours follow
   * `renderer/unit-view.ts`, MG colours `renderer/mount-painter.ts`. Presentation only.
   */
  import { tick } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  let open = $state(false);
  let trigger = $state<HTMLButtonElement>();
  let dialog = $state<HTMLDivElement>();

  interface Entry {
    label: string;
    /** A ring or marker colour (CSS); absent for silhouette and posture entries. */
    color?: string;
    /** Marker style: an outline ring (default), a filled dot, a hollow double ring, a crossed disc or a squad plate. */
    mark?: 'ring' | 'dot' | 'hollow' | 'wedge' | 'cross' | 'plate';
    /** The sign beside the strength on a squad plate. */
    sign?: string;
    icon?: IconName;
    /** Posture: the sprite's relative height and width. */
    body?: { w: number; h: number; tint?: string };
  }

  const SECTIONS: { title: string; entries: Entry[] }[] = [
    {
      title: 'Soldiers',
      entries: [
        { label: 'Rifleman', icon: 'soldier' },
        { label: 'NCO (chevron)', icon: 'leader' },
        { label: 'Officer (star)', icon: 'officer' },
      ],
    },
    {
      title: 'Posture',
      entries: [
        { label: 'Standing', body: { w: 10, h: 14 } },
        { label: 'Kneeling or crouched (smaller)', body: { w: 8, h: 11 } },
        { label: 'Ducked under fire (smaller, darker)', body: { w: 7, h: 9, tint: '#6d6a5c' } },
        { label: 'Prone or down (flat)', body: { w: 14, h: 7 } },
      ],
    },
    {
      title: 'Status rings',
      entries: [
        { label: 'Lightly wounded (red when bleeding)', color: '#cf8b42' },
        { label: 'Badly wounded (WIA); red while bleeding', color: '#c93b34' },
        { label: 'Wary (calm again, but worn down)', color: '#a9a04e' },
        { label: 'Shaken', color: '#d9a74a' },
        { label: 'Pinned', color: '#e08b36' },
        { label: 'Broken or routing', color: '#d94b3d' },
        { label: 'Charging or in melee', color: '#eef4fa' },
        { label: 'Surrendered (faded soldier)', color: '#f4f0e4' },
      ],
    },
    {
      title: 'Squads, zoomed out',
      entries: [
        {
          label: 'Squad steady, with its fit soldiers',
          color: '#4b5340',
          mark: 'plate',
          sign: '9',
        },
        { label: 'Squad wary', color: '#a9a04e', mark: 'plate', sign: '·' },
        { label: 'Squad shaken', color: '#d9a74a', mark: 'plate', sign: '~' },
        { label: 'Squad pinned', color: '#e08b36', mark: 'plate', sign: '▾' },
        { label: 'Squad broken', color: '#d94b3d', mark: 'plate', sign: '!' },
        { label: 'Squad out of action', color: '#777368', mark: 'plate', sign: '×' },
      ],
    },
    {
      title: 'Crewed guns',
      entries: [
        { label: 'Emplaced: traverse arc', color: '#8c907c', mark: 'wedge' },
        { label: 'Jammed', color: '#d94436' },
        { label: 'Overheated (pale when hot)', color: '#e87b2e' },
        { label: 'Setting up, turning or packing', color: '#e0a243' },
        { label: 'Reloading', color: '#6ba7d6' },
        { label: 'Destroyed (crossed out)', color: '#e4b697', mark: 'cross' },
      ],
    },
    {
      title: 'Fog of war',
      entries: [
        { label: 'Reported contact (hollow, with error ring)', color: '#8c907c', mark: 'hollow' },
        { label: 'Last seen here (fading with age)', color: '#8c907c', mark: 'dot' },
        { label: 'Your own soldier, as last reported (faded)', icon: 'soldier' },
      ],
    },
  ];

  async function show() {
    open = true;
    await tick();
    dialog?.querySelector<HTMLButtonElement>('button')?.focus();
  }

  function close() {
    open = false;
    trigger?.focus();
  }

  function keydown(e: KeyboardEvent) {
    // Keep the screen's own shortcuts out while the key is open.
    e.stopPropagation();
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'Tab') {
      // Close is the only control, so Tab stays on it.
      e.preventDefault();
    }
  }
</script>

<button
  bind:this={trigger}
  class="shortcut-button"
  aria-label="Symbol key"
  title="Symbol key"
  data-testid="open-symbol-key"
  onclick={show}
>
  <Icon name="legend" size={12} />
</button>
{#if open}
  <div
    class="modal-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) close();
    }}
  >
    <div
      bind:this={dialog}
      class="modal symbol-key"
      role="dialog"
      aria-modal="true"
      aria-labelledby="symbol-key-heading"
      data-testid="symbol-key"
      tabindex="-1"
      onkeydown={keydown}
    >
      <p class="eyebrow">MAP</p>
      <h2 id="symbol-key-heading">Symbol key</h2>
      <div class="sections">
        {#each SECTIONS as section (section.title)}
          <section>
            <h3>{section.title}</h3>
            <ul>
              {#each section.entries as entry (entry.label)}
                <li>
                  {#if entry.icon}
                    <span class="swatch"><Icon name={entry.icon} /></span>
                  {:else}<svg
                      class="swatch"
                      width="22"
                      height="18"
                      viewBox="0 0 22 18"
                      aria-hidden="true"
                    >
                      {#if entry.body}
                        <rect
                          x={11 - entry.body.w / 2}
                          y={9 - entry.body.h / 2}
                          width={entry.body.w}
                          height={entry.body.h}
                          rx="2"
                          fill={entry.body.tint ?? '#4b5340'}
                        />
                      {:else if entry.mark === 'wedge'}
                        <path d="M4 9 19 3 A16 16 0 0 1 19 15 Z" fill="none" stroke={entry.color} />
                        <circle cx="4" cy="9" r="2.5" fill="#4b5340" />
                      {:else if entry.mark === 'cross'}
                        <circle cx="11" cy="9" r="7" fill="#302b26" />
                        <path d="M7.5 5.5 14.5 12.5 M7.5 12.5 14.5 5.5" stroke={entry.color} />
                      {:else if entry.mark === 'plate'}
                        <rect x="2" y="3" width="18" height="12" fill="#f4efdf" />
                        <rect x="2" y="3" width="4" height="12" fill="#4b5340" />
                        <rect x="2" y="3" width="18" height="12" fill="none" stroke={entry.color} />
                        <text x="13" y="12.5" font-size="10" text-anchor="middle" fill="#262b20">
                          {entry.sign}
                        </text>
                      {:else if entry.mark === 'hollow'}
                        <circle cx="11" cy="9" r="7" fill="none" stroke={entry.color} />
                        <circle cx="11" cy="9" r="3.5" fill="none" stroke={entry.color} />
                      {:else if entry.mark === 'dot'}
                        <circle cx="11" cy="9" r="4" fill={entry.color} opacity="0.55" />
                      {:else}
                        <circle cx="11" cy="9" r="3" fill="#4b5340" />
                        <circle cx="11" cy="9" r="6.5" fill="none" stroke={entry.color} />
                      {/if}
                    </svg>{/if}
                  <span>{entry.label}</span>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
      <button onclick={close}>Close</button>
    </div>
  </div>
{/if}

<style>
  .symbol-key {
    width: min(100%, 620px);
    max-height: calc(100vh - 40px);
    overflow: auto;
  }
  .sections {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: var(--space-3) var(--space-4);
    margin-bottom: var(--space-4);
  }
  h3 {
    margin: 0 0 var(--space-1);
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: 12px;
    color: var(--ink);
  }
  .swatch {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 18px;
    stroke-width: 1.6;
    color: #2d3128;
    background: #a49b77;
    border-radius: 3px;
  }
</style>
