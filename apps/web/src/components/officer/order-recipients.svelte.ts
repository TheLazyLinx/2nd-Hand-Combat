/**
 * Whom Officer Mode's next order goes to (Svelte 5 runes): one squad, several, the men within voice
 * or the officer himself; and the groups of squads the player made (#278), kept from the briefing
 * through the battle until he chooses another scenario or side. Presentation only.
 */
import { groupSubtreeIds } from '../../lib/doctrine';
import { sameChoice, withoutLeaders, type SquadChoice } from '../../lib/squad-selection';
import type { Scenario } from '../../lib/types';
import { idSet, soldiersOf } from '../../lib/unit-selection';
import type { LiveBattle } from '../live-battle.svelte';

/** Groups the player can call up by number. */
export const MAX_SQUAD_GROUPS = 9;

export class OrderRecipients {
  /** `none`, `nearby` (voice range), `officer` (himself) or `group:<id>`. */
  selectedTarget = $state('nearby');
  /** Further squads besides the recipient; orders go to each of them too. */
  extraGroups = $state.raw<number[]>([]);
  /** The officer goes with the selected squads. */
  withOfficer = $state(false);
  /** Soldier shown in the live status card. */
  selectedUnitId = $state<number | null>(null);
  /** The groups the player made, by number from 1. */
  squadGroups = $state.raw<(SquadChoice | null)[]>([]);

  readonly planGroupId = $derived(
    this.selectedTarget.startsWith('group:')
      ? Number(this.selectedTarget.slice('group:'.length))
      : null,
  );
  /** Every squad an order goes to: the recipient, then the extra squads. */
  readonly targetGroups: number[] = $derived(
    this.planGroupId === null
      ? []
      : [this.planGroupId, ...this.extraGroups.filter((g) => g !== this.planGroupId)],
  );
  /** Everyone selected, as a group of squads keeps it. */
  readonly choice: SquadChoice = $derived({
    squads: this.targetGroups,
    officer: this.selectedTarget === 'officer' || this.withOfficer,
  });
  /** What a group of the selected squads would hold. */
  private readonly toGroup = $derived.by(() => withoutLeaders(this.scenario(), this.choice));
  /** There is something to group that is not a group yet. */
  readonly canGroup = $derived(
    this.toGroup.squads.length + (this.toGroup.officer ? 1 : 0) > 1 &&
      (this.squadGroups.length < MAX_SQUAD_GROUPS || this.squadGroups.includes(null)) &&
      !this.squadGroups.some((g) => g && sameChoice(g, this.toGroup)),
  );
  /** Only orders propagate down the hierarchy. Deployment drags move direct members. */
  readonly affected = $derived.by(() => {
    const groups = this.scenario()?.groups;
    return groups && this.battle.live
      ? idSet(this.targetGroups.flatMap((id) => [...groupSubtreeIds(groups, id)]))
      : idSet(this.targetGroups);
  });
  /** Soldiers to ring on the map: those selected and the inspected soldier. */
  readonly highlighted: ReadonlySet<number> = $derived.by(() => {
    const ids = soldiersOf(this.scenario(), [...this.affected], this.selectedUnitId);
    const officer = this.choice.officer ? this.battle.officer?.activeCommanderId : null;
    return officer == null ? ids : idSet([...ids, officer]);
  });

  constructor(
    protected readonly battle: LiveBattle,
    protected readonly scenario: () => Scenario | null,
  ) {}

  /** Makes `target` the only recipient. */
  selectTarget(target: string) {
    this.battle.edits.recipient = target;
    this.selectedTarget = target;
    this.extraGroups = [];
    this.withOfficer = false;
  }

  /** Selects `choice`, or adds it to what is selected. An empty choice changes nothing. */
  choose(choice: SquadChoice, additive = false) {
    const before = additive ? this.choice : { squads: [], officer: false };
    const added = choice.squads.filter((id) => !before.squads.includes(id));
    const [first, ...rest] = [...before.squads, ...added];
    const officer = before.officer || choice.officer;
    if (first === undefined) {
      if (officer) this.selectTarget('officer');
      return;
    }
    this.selectTarget(`group:${first}`);
    this.extraGroups = rest;
    this.withOfficer = officer;
  }

  /** Shift-click on a squad: add it to (or remove it from) the ordered squads. */
  toggleSquad(groupId: number) {
    if (this.planGroupId === null) {
      this.choose({ squads: [groupId], officer: this.choice.officer });
    } else if (groupId === this.planGroupId) {
      const [next, ...rest] = this.extraGroups;
      if (next !== undefined) this.choose({ squads: [next, ...rest], officer: this.withOfficer });
      else this.selectTarget(this.withOfficer ? 'officer' : 'none');
    } else {
      this.extraGroups = this.extraGroups.includes(groupId)
        ? this.extraGroups.filter((g) => g !== groupId)
        : [...this.extraGroups, groupId];
    }
  }

  /** Shift-click on the officer: he goes with the selected squads, or no longer does. */
  protected toggleOfficer() {
    if (this.planGroupId === null) this.selectTarget('officer');
    else this.withOfficer = !this.withOfficer;
  }

  private rememberGroups() {
    this.battle.edits.save(
      'control group change',
      () => this.squadGroups,
      (groups) => (this.squadGroups = groups),
    );
  }

  /** Makes a group of everyone selected. */
  groupSelected() {
    if (!this.canGroup) return;
    const groups = [...this.squadGroups];
    const free = groups.indexOf(null);
    groups[free < 0 ? groups.length : free] = this.toGroup;
    this.rememberGroups();
    this.squadGroups = groups;
  }

  /** Selects group number `n` (from 1) again; `false` when there is none. */
  recallGroup(n: number): boolean {
    const group = this.squadGroups[n - 1];
    // A squad lost in the first of two linked battles is not in the second.
    const there = (id: number) => !!this.scenario()?.groups.some((g) => g.id === id);
    if (group) this.choose({ ...group, squads: group.squads.filter(there) });
    return group != null;
  }

  ungroup(n: number) {
    if (!this.squadGroups[n - 1]) return;
    this.rememberGroups();
    this.squadGroups = this.squadGroups.map((g, i) => (i === n - 1 ? null : g));
  }
}
