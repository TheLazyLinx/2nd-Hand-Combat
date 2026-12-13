<script lang="ts" module>
  /**
   * Inline SVG icon set (UI_IMPROVEMENTS U1): 16-unit stroke icons drawn in `currentColor`, so
   * they take the surrounding text tone. No icon library or external asset. Icons are decorative
   * (`aria-hidden`): the button or label around one carries its accessible name.
   */
  export type IconName =
    | 'soldier'
    | 'leader'
    | 'officer'
    | 'squad'
    | 'mg'
    | 'close'
    | 'undo'
    | 'redo'
    | 'fit'
    | 'zoom-in'
    | 'zoom-out'
    | 'dock-left'
    | 'dock-right'
    | 'chevron'
    | 'layers'
    | 'legend';

  interface Shape {
    d: string;
    /** Filled in `currentColor` rather than stroked. */
    fill?: boolean;
  }

  const ICONS: Record<IconName, Shape[]> = {
    soldier: [
      { d: 'M8 2.5a2 2 0 1 1 0 4a2 2 0 1 1 0-4z', fill: true },
      { d: 'M4 13.5c0-3 1.8-5 4-5s4 2 4 5' },
    ],
    // NCO chevron, as on the map's squad-leader sprite.
    leader: [{ d: 'M3 10.5 8 5.5l5 5' }, { d: 'M3 13.5 8 8.5l5 5' }],
    officer: [
      {
        d: 'M8 1.8l1.8 3.9 4.2.5-3.1 2.9.8 4.2L8 11.2l-3.7 2.1.8-4.2L2 6.2l4.2-.5z',
        fill: true,
      },
    ],
    squad: [
      { d: 'M3.5 4a1.6 1.6 0 1 1 0 3.2a1.6 1.6 0 1 1 0-3.2z', fill: true },
      { d: 'M12.5 4a1.6 1.6 0 1 1 0 3.2a1.6 1.6 0 1 1 0-3.2z', fill: true },
      { d: 'M8 8.8a1.6 1.6 0 1 1 0 3.2a1.6 1.6 0 1 1 0-3.2z', fill: true },
    ],
    // Barrel and water jacket over a low mount.
    mg: [{ d: 'M1.5 6.5h9' }, { d: 'M10.5 5h3v3h-3z' }, { d: 'M6 6.5l-3 7M6 6.5l3 7' }],
    close: [{ d: 'M4 4l8 8M12 4l-8 8' }],
    undo: [{ d: 'M5.5 3.5 2.5 6.5l3 3' }, { d: 'M2.5 6.5H10a3.5 3.5 0 0 1 0 7H7' }],
    redo: [{ d: 'M10.5 3.5l3 3-3 3' }, { d: 'M13.5 6.5H6a3.5 3.5 0 0 0 0 7h3' }],
    fit: [{ d: 'M2 5.5V2h3.5M10.5 2H14v3.5M14 10.5V14h-3.5M5.5 14H2v-3.5' }],
    'zoom-in': [{ d: 'M8 3v10M3 8h10' }],
    'zoom-out': [{ d: 'M3 8h10' }],
    'dock-left': [{ d: 'M2 3h12v10H2z' }, { d: 'M6 3v10' }, { d: 'M10.5 6 8.5 8l2 2' }],
    'dock-right': [{ d: 'M2 3h12v10H2z' }, { d: 'M10 3v10' }, { d: 'M5.5 6l2 2-2 2' }],
    /** Points down; a collapsed row rotates it to point right. */
    chevron: [{ d: 'M4 6l4 4 4-4' }],
    // Two stacked sheets.
    layers: [{ d: 'M8 2.5 14 5.5 8 8.5 2 5.5z' }, { d: 'M2 9l6 3 6-3' }],
    // A key's entries: a mark and a line of text, twice.
    legend: [
      { d: 'M3.5 3.5a1.5 1.5 0 1 1 0 3a1.5 1.5 0 1 1 0-3z', fill: true },
      { d: 'M7 5h6.5M7 11h6.5' },
      { d: 'M2 9.5h3v3H2z' },
    ],
  };
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    /** Rendered width and height in CSS pixels (14–16 in panels). */
    size?: number;
  }

  let { name, size = 16 }: Props = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.6"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
  data-icon={name}
>
  {#each ICONS[name] as shape (shape.d)}
    <path
      d={shape.d}
      fill={shape.fill ? 'currentColor' : 'none'}
      stroke={shape.fill ? 'none' : undefined}
    />
  {/each}
</svg>

<style>
  .icon {
    display: inline-block;
    flex: none;
    vertical-align: -0.15em;
  }
</style>
