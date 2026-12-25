<script lang="ts">
  /**
   * Skirmish right dock: the force roster grouped by squad (scrolling on top) and the details of
   * the selection below it: the squad / multi-soldier card, the selected
   * gun's setup card or live status, a faction's doctrine in setup, the selected
   * soldier's setup editor, or his live status during the battle. Wires roster clicks and squad actions to the `SkirmishDeploy` and
   * `SkirmishSetup` controllers; a double-clicked roster row centres the camera on it (never on
   * a soldier or gun the viewer has not spotted). The after-action report is a modal (`ResultsModal`).
   */
  import { inventoryPending, livePosture, liveUnitState } from '../../lib/live-frame';
  import { squadOf } from '../../lib/live-status';
  import { rosterPoint, type RosterTarget } from '../../lib/roster-focus';
  import FactionPanel from '../FactionPanel.svelte';
  import type { LiveBattle } from '../live-battle.svelte';
  import LiveGunStatus from '../LiveGunStatus.svelte';
  import SquadSelection from '../SquadSelection.svelte';
  import GunCard from './GunCard.svelte';
  import LiveUnitStatus from './LiveUnitStatus.svelte';
  import type { SkirmishDeploy } from './skirmish-deploy.svelte';
  import type { SkirmishSetup } from './skirmish-setup.svelte';
  import SkirmishFactionDoctrine from './SkirmishFactionDoctrine.svelte';
  import SkirmishUnitEditor from './SkirmishUnitEditor.svelte';

  interface Props {
    battle: LiveBattle;
    setup: SkirmishSetup;
    deploy: SkirmishDeploy;
  }

  let { battle, setup, deploy }: Props = $props();

  const phase = $derived(battle.phase);
  const catalog = $derived(battle.catalog);
  const analysis = $derived(battle.analysis);
  const scenario = $derived(setup.scenario);
  const selectedUnit = $derived(setup.selectedUnit);
  const selectedFaction = $derived(
    scenario?.factions.find((f) => f.id === setup.selectedFaction) ?? null,
  );
  const selectedInventoryPending = $derived(
    inventoryPending(battle.snapshot, setup.selected, battle.inspectedInventory),
  );
  const selectedState = $derived(
    liveUnitState(
      battle.snapshot,
      setup.selected,
      battle.inspectedInventory,
      battle.inspectedContacts,
    ),
  );

  function center(target: RosterTarget) {
    const point = scenario ? rosterPoint(target, scenario, battle.snapshot) : null;
    if (point) battle.battlefield?.centerOn(point);
  }
</script>

<aside class="dock dock-right sidebar split-dock" aria-label="Force roster">
  <div class="roster-pane">
    <div class="sidebar-head">
      <p class="eyebrow">FORCE ROSTER</p>
      <h2>Forces</h2>
      {#if phase === 'setup'}<p>
          Click a soldier or squad; Shift/Ctrl-click to add more, then form a squad.
        </p>{/if}
    </div>
    {#each scenario?.factions ?? [] as faction, side (faction.id)}
      <FactionPanel
        {faction}
        {side}
        {scenario}
        snapshot={battle.snapshot}
        {catalog}
        selection={setup.selection}
        editable={phase === 'setup'}
        busy={battle.busy}
        onSelect={(id, modifiers) =>
          phase === 'setup' ? deploy.rosterClick(id, modifiers) : setup.select(id)}
        onSelectSquad={(groupId, modifiers) => deploy.selectSquad(groupId, modifiers)}
        selectedGun={setup.selectedGun}
        onSelectGun={(id) => setup.selectGun(id)}
        onCenter={center}
        onEditDoctrine={() =>
          setup.selectFaction(setup.selectedFaction === faction.id ? null : faction.id)}
        doctrineOpen={phase === 'setup' && setup.selectedFaction === faction.id}
      />
    {/each}
  </div>
  <div class="detail-pane">
    {#if catalog && scenario && phase === 'setup' && setup.selection.length > 1}
      <SquadSelection
        {catalog}
        {scenario}
        {analysis}
        selection={setup.selection}
        busy={battle.busy}
        onEdit={(next) => setup.edit(next)}
        onFormSquad={() => void deploy.formSquad()}
        onJoinSquad={(groupId) => void deploy.joinSquad(groupId)}
        onDisband={(groupId) => void deploy.disband(groupId)}
        onRemove={() => void deploy.removeSelected()}
        onClear={() => (setup.selection = [])}
      />
    {:else if catalog && scenario && phase === 'setup' && setup.selectedGun !== null}
      <GunCard
        {catalog}
        {scenario}
        gunId={setup.selectedGun}
        busy={battle.busy}
        onCrew={(groupId) => void deploy.guns.setCrew(groupId)}
        onTurn={(delta) => void deploy.guns.turn(delta)}
        onRemove={() => void deploy.removeSelected()}
        onClose={() => setup.selectGun(null)}
      />
    {:else if catalog && scenario && phase === 'setup' && selectedFaction}
      <SkirmishFactionDoctrine
        {catalog}
        {scenario}
        {analysis}
        faction={selectedFaction}
        busy={battle.busy}
        onEdit={(change) => setup.editFaction(selectedFaction.id, change)}
        onClose={() => setup.selectFaction(null)}
      />
    {:else if catalog && scenario && selectedUnit && phase === 'setup'}
      <SkirmishUnitEditor
        {catalog}
        {scenario}
        {analysis}
        unit={selectedUnit}
        busy={battle.busy}
        onDoctrine={(doctrine) => setup.editUnit(selectedUnit.id, { doctrine })}
        onClose={() => (setup.selected = null)}
        onRemove={() => void deploy.removeSelected()}
      />
    {:else if catalog && scenario && phase !== 'setup' && setup.selectedGun !== null}
      <LiveGunStatus
        {catalog}
        {scenario}
        frame={battle.snapshot}
        gunId={setup.selectedGun}
        onSelectUnit={(id) => setup.select(id)}
        onClose={() => setup.selectGun(null)}
      />
    {:else if catalog && selectedUnit && selectedState}
      <LiveUnitStatus
        {catalog}
        unit={selectedUnit}
        state={selectedState}
        squad={squadOf(scenario, selectedUnit)}
        posture={livePosture(battle.snapshot, selectedUnit.id)}
        inventoryPending={selectedInventoryPending}
        contactsWithheld={battle.snapshot?.unitSummary(selectedUnit.id)?.stateWithheld}
      />
    {/if}
  </div>
</aside>
