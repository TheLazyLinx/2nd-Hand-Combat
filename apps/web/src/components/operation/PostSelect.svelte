<script lang="ts">
  /**
   * Where a squad stands when the next battle of an operation starts: where its author put it, or
   * one of the areas that have places for a squad. Presentation only.
   */
  import type { DeploymentAreas, GroupDefinition } from '../../lib/types';

  interface Props {
    group: GroupDefinition;
    areas: DeploymentAreas;
    /** The area the squad was sent to, by its index; `undefined` where its author put it. */
    post: number | undefined;
    /** The player dragged it into place on the map. */
    dragged?: boolean;
    /** What the author's place is called. */
    planned: string;
    busy: boolean;
    canPost: (groupId: number, area: number | null) => boolean;
    onPost: (groupId: number, area: number | null) => void;
  }

  let { group, areas, post, dragged = false, planned, busy, canPost, onPost }: Props = $props();
</script>

<label>
  Post <select
    data-testid={`post-${group.id}`}
    aria-label={`Post of ${group.name}`}
    disabled={busy}
    value={dragged ? 'dragged' : post === undefined ? 'authored' : String(post)}
    onchange={({ currentTarget: { value } }) =>
      onPost(group.id, value === 'authored' ? null : Number(value))}
  >
    {#if dragged}<option value="dragged">Where you put it</option>{/if}
    <option value="authored" disabled={!canPost(group.id, null)}>
      As planned{planned ? ` (${planned})` : ''}
    </option>
    {#each areas as area, i (i)}{#if area.places.length > 0}
        {@const room = canPost(group.id, i)}
        <option value={String(i)} disabled={!room}>
          {area.name}{room ? '' : ' (no room)'}
        </option>{/if}{/each}
  </select>
</label>

<style>
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0;
  }
  select {
    flex: 1;
    min-width: 0;
  }
</style>
