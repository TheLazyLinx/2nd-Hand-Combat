<script lang="ts" module>
  /**
   * Map Maker tool palette for the left dock: the Terrain and Entities groups of labelled icon
   * buttons, the active one pressed. The active tool's settings follow in `MakerToolSettings`.
   */
  import type { EditorTool } from '../../lib/editor';
  import type { IconName } from '../Icon.svelte';

  interface ToolButton {
    tool: EditorTool;
    label: string;
    icon: IconName;
  }

  /** The palette: terrain tools, then the tools that place or pick entities. */
  export const TOOL_GROUPS: readonly {
    title: string;
    label: string;
    tools: readonly ToolButton[];
  }[] = [
    {
      title: 'Terrain',
      label: 'Terrain tools',
      tools: [
        { tool: 'surface', label: 'Surface', icon: 'paint' },
        { tool: 'raise', label: 'Raise', icon: 'raise' },
        { tool: 'lower', label: 'Lower', icon: 'lower' },
        { tool: 'set', label: 'Set height', icon: 'set-height' },
        { tool: 'smooth', label: 'Smooth', icon: 'smooth' },
        { tool: 'obstacle', label: 'Obstacle', icon: 'obstacle' },
      ],
    },
    {
      title: 'Entities',
      label: 'Entity tools',
      tools: [
        { tool: 'select', label: 'Select', icon: 'select' },
        { tool: 'soldier', label: 'Soldier', icon: 'soldier' },
        { tool: 'squad', label: 'Squad', icon: 'squad' },
        { tool: 'emplaced', label: 'Crewed gun', icon: 'mg' },
        { tool: 'objective', label: 'Objective', icon: 'objective' },
        { tool: 'patrol', label: 'Patrol', icon: 'patrol' },
      ],
    },
  ];

  /** The palette's name for `tool`, e.g. "Crewed gun" for `emplaced`. */
  export function toolLabel(tool: EditorTool): string {
    for (const group of TOOL_GROUPS) {
      const found = group.tools.find((t) => t.tool === tool);
      if (found) return found.label;
    }
    return tool;
  }
</script>

<script lang="ts">
  import Icon from '../Icon.svelte';

  interface Props {
    tool: EditorTool;
    onChangeTool: (tool: EditorTool) => void;
  }

  let { tool, onChangeTool }: Props = $props();
</script>

{#each TOOL_GROUPS as group (group.title)}
  <div class="tool-group" role="group" aria-label={group.label}>
    <h3 class="dock-eyebrow">{group.title}</h3>
    <div class="tool-grid">
      {#each group.tools as item (item.tool)}<button
          class="tool-button"
          class:active={tool === item.tool}
          aria-pressed={tool === item.tool}
          data-testid={`maker-tool-${item.tool}`}
          onclick={() => onChangeTool(item.tool)}
        >
          <Icon name={item.icon} size={18} /><span>{item.label}</span>
        </button>{/each}
    </div>
  </div>
{/each}
