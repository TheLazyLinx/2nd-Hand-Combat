/**
 * Two linked battles on one screen, in Skirmish or Officer Mode (Svelte 5 runes): the shared `LiveBattle` plus the operation's
 * stages. In the briefing the player picks a plan, places his squads and sets their doctrine. The
 * first battle's end opens the break, with Rust's report on it; he posts the squads he has left,
 * may change their doctrine, and the second battle takes the first one's place. `restart` goes back
 * to the briefing as he left it, with the whole force.
 *
 * Invariants:
 * - The report is asked for once, when the first battle ends. Switching viewers in the break
 *   replays the last frame and neither asks again nor touches the player's choices.
 * - A refused deployment changes nothing: the report, the choices and the first battle stay.
 * - What he changes in the break never reaches `setup`, so a restart does not start from it.
 */
import { BattleRestartedError } from '../../lib/client';
import {
  commanded,
  doctrineOf,
  underDoctrine,
  underPlan,
  withDoctrine,
  withPlan,
  withStarts,
  type BreakDoctrine,
  type CommandChoices,
} from '../../lib/operation-setup';
import {
  allInside,
  NOBODY_DRAGGED,
  withoutStanding,
  withStanding,
  breakScenario,
  deploy,
  secondScenario,
  withPost,
  type Posts,
  type Stands,
} from '../../lib/regroup';
import { menOf, NO_ROOM, withSquadsMoved } from '../../lib/squad-placement';
import type {
  BattleResult,
  Deployment,
  OperationPreset,
  OperationSetup,
  RegroupReport,
  Scenario,
  Viewer,
} from '../../lib/types';
import { acceptsPlacement } from '../accept-placement';
import { LiveBattle } from '../live-battle.svelte';

export type OperationStage = 'briefing' | 'first' | 'break' | 'second';

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class OperationBattle extends LiveBattle {
  preset = $state.raw<OperationPreset | null>(null);
  /** The operation as the player will fight it: the preset with his choices in the briefing. */
  setup = $state.raw<OperationSetup | null>(null);
  /** Which of the preset's plans the first battle follows. */
  plan = $state(0);
  choices = $state.raw<CommandChoices>({
    commander: null,
    experience: null,
    allowAllSeeing: false,
    seed: 0,
  });
  /** The area each squad moved in the briefing starts the first battle in. */
  starts = $state.raw<Posts>({});
  /** The men he dragged into place in the briefing, and in the break. */
  private startStands = $state.raw<Stands>(NOBODY_DRAGGED);
  private stands = $state.raw<Stands>(NOBODY_DRAGGED);
  stage = $state<OperationStage>('briefing');
  report = $state.raw<RegroupReport | null>(null);
  /** Where the player sends his squads in the break. */
  posts = $state.raw<Posts>({});
  /** Which of the preset's plans the second battle follows. In Officer Mode it follows none. */
  secondPlan = $state(0);
  /** The doctrine he gave them in the break; `null` while it is as the report has it. */
  private doctrine = $state.raw<BreakDoctrine | null>(null);
  /** In the break: the map shows the last battle's field instead of the next one's. */
  inspecting = $state(false);

  readonly deployment: Deployment | null = $derived.by(() => {
    const posted = this.report && deploy(this.report, this.posts, this.stands);
    if (!posted) return null;
    const plans = this.setup?.first.officerMode ? [] : (this.preset?.secondPlans ?? []);
    const planned = underPlan(posted, plans[this.secondPlan]);
    return this.doctrine ? underDoctrine(planned, this.doctrine) : planned;
  });
  /** The ground of the second battle with the player's men as posted, for the break. */
  readonly preview = $derived(
    this.setup && this.deployment && this.stage === 'break'
      ? breakScenario(this.setup, this.deployment)
      : null,
  );
  /** The second battle as it was started. */
  readonly second = $derived(
    this.setup && this.deployment && this.stage === 'second'
      ? secondScenario(this.setup, this.deployment)
      : null,
  );

  /** Keep each choice together with the places and orders it changed, never the live battle. */
  private remember(label: string) {
    this.edits.save(
      label,
      () => ({
        setup: this.setup,
        plan: this.plan,
        choices: this.choices,
        starts: this.starts,
        startStands: this.startStands,
        posts: this.posts,
        stands: this.stands,
        secondPlan: this.secondPlan,
        doctrine: this.doctrine,
      }),
      (saved) => {
        Object.assign(this, saved);
        this.error = '';
      },
    );
  }

  changeSeed(seed: number) {
    const setup = this.setup;
    if (!setup || this.stage !== 'briefing' || setup.first.seed === seed) return;
    this.remember('seed change');
    this.setup = { ...setup, first: { ...setup.first, seed } };
  }

  /** Opens the briefing of `preset` with the author's choices. */
  choose(preset: OperationPreset | null) {
    this.preset = preset;
    this.starts = {};
    this.startStands = NOBODY_DRAGGED;
    this.plan = 0;
    this.setup = preset && withPlan(preset, preset.setup, 0);
  }

  /** Puts the player in command, with his squads where he has placed them. */
  command(choices: CommandChoices, initial = false) {
    const { preset, stage } = this;
    if (!preset || stage !== 'briefing') return;
    if (!initial) this.remember('commander settings');
    this.choices = choices;
    const setup = commanded(preset, choices);
    this.setup = withStarts(preset, setup, this.starts, this.startStands) ?? setup;
  }

  /** Picks the plan for the battle to come. */
  choosePlan(index: number) {
    const { preset, setup } = this;
    if (!preset || !setup || this.busy) return;
    if (this.stage !== 'briefing' && this.stage !== 'break') return;
    if (index === (this.stage === 'break' ? this.secondPlan : this.plan)) return;
    this.remember('plan choice');
    if (this.stage === 'break') this.secondPlan = index;
    if (this.stage !== 'briefing') return;
    this.plan = index;
    this.setup = withPlan(preset, setup, index);
  }

  /** Changes the doctrine of the side or a squad for the battle to come. */
  changeDoctrine(change: (draft: Scenario) => void) {
    const { setup, preview } = this;
    if (!setup || this.busy) return;
    if (this.stage !== 'briefing' && !preview) return;
    this.remember('doctrine edit');
    if (this.stage === 'briefing')
      this.setup = { ...setup, first: withDoctrine(setup.first, change) };
    else if (preview) this.doctrine = doctrineOf(withDoctrine(preview, change), setup.faction);
  }

  /** Starts the first battle of `setup`. In Officer Mode the player's officer is the viewer. */
  begin(viewer?: Viewer) {
    const { client, setup } = this;
    if (!client || !setup || this.busy || this.stage !== 'briefing') return;
    this.error = '';
    this.clearLive();
    this.starting = setup.first;
    this.stage = 'first';
    client.startOperation(setup, this.startOptions(viewer));
    this.runOrPauseIfHidden();
  }

  protected override finish(result: BattleResult) {
    super.finish(result);
    if (this.stage !== 'first') return;
    // The break takes the place of the after-action report.
    this.reportOpen = false;
    this.orderNotice = this.orderError = '';
    this.stage = 'break';
    void this.askForReport();
  }

  private async askForReport() {
    const { client, generation } = this;
    if (!client) return;
    try {
      const report = await client.regroup();
      if (generation === this.generation) this.report = report;
    } catch (e) {
      if (generation === this.generation && !(e instanceof BattleRestartedError))
        this.error = message(e);
    }
  }

  /** Whether squad `groupId` finds room in `area` with the other squads as they are placed. */
  canPost(groupId: number, area: number | null): boolean {
    if (this.stage === 'briefing') return this.startingAt(groupId, area) !== null;
    const posts = withPost(this.posts, groupId, area);
    return !!this.report && deploy(this.report, posts, this.without(groupId)) !== null;
  }

  private startingAt(groupId: number, area: number | null): OperationSetup | null {
    const { preset, setup } = this;
    const posts = withPost(this.starts, groupId, area);
    return preset && setup && withStarts(preset, setup, posts, this.without(groupId));
  }

  /** Where men were dragged for the battle to come, but for squad `groupId`. */
  private without(groupId: number): Stands {
    const briefing = this.stage === 'briefing';
    const scenario = briefing ? this.setup?.first : this.preview;
    const men = scenario ? menOf(scenario, [groupId]) : [];
    return withoutStanding(briefing ? this.startStands : this.stands, men);
  }

  /** Whether the player dragged squad `groupId` into place himself for the second battle. */
  wasDragged(groupId: number): boolean {
    return (
      this.posts[groupId] === undefined &&
      !!this.preview?.units.some((u) => u.group === groupId && this.stands.has(u.id))
    );
  }

  /**
   * Shifts the squads `groupIds` by (`dx`, `dy`) metres before the battle to come. All of them must
   * stay on the ground marked out for them, or nobody moves. Other squads keep their places.
   */
  async moveSquads(groupIds: readonly number[], dx: number, dy: number) {
    const { preset, setup, report } = this;
    const briefing = this.stage === 'briefing';
    const before = briefing ? setup?.first : this.preview;
    const areas = briefing ? setup?.startAreas : report?.deploymentAreas;
    if (!preset || !setup || !before || !areas || this.busy) return;
    if (areas.length === 0) {
      this.error = 'In this battle your squads start where they are.';
      return;
    }
    const after = withSquadsMoved(before, groupIds, dx, dy);
    const men = menOf(after, groupIds);
    if (!allInside(areas, men)) {
      this.error = `${NO_ROOM} Keep them on the ground marked out for your squads.`;
      return;
    }
    if (!(await acceptsPlacement(this, after))) return;
    this.remember('squad placement');
    let posts = briefing ? this.starts : this.posts;
    // The posted squads stay on the places they have now, whatever this one leaves free.
    const posted = menOf(after, Object.keys(posts).map(Number));
    const dragged = briefing ? this.startStands : this.stands;
    const stands = withStanding(dragged, [...posted, ...men]);
    for (const id of groupIds) posts = withPost(posts, id, null);
    if (briefing) {
      this.startStands = stands;
      this.starts = posts;
      // He may have chosen another officer while Rust was asked.
      const now = this.setup ?? setup;
      this.setup = withStarts(preset, now, posts, stands) ?? now;
    } else {
      this.stands = stands;
      this.posts = posts;
    }
  }

  /** Places squad `groupId` in `area` for the battle to come, or back where it was with `null`. */
  post(groupId: number, area: number | null) {
    if (this.busy || !this.canPost(groupId, area)) return;
    this.remember('squad post');
    if (this.stage === 'briefing') {
      this.setup = this.startingAt(groupId, area);
      this.startStands = this.without(groupId);
      this.starts = withPost(this.starts, groupId, area);
    } else if (this.stage === 'break') {
      this.error = '';
      this.stands = this.without(groupId);
      this.posts = withPost(this.posts, groupId, area);
    }
  }

  /** Starts the second battle as posted; `true` once it runs. A second call at once does nothing. */
  async goOn(viewer?: Viewer): Promise<boolean> {
    const { client, deployment, generation } = this;
    if (!client || !deployment || this.busy || this.stage !== 'break') return false;
    this.busy = true;
    this.error = '';
    try {
      await client.startSecondBattle(deployment, this.startOptions(viewer));
      if (generation !== this.generation) return false;
      this.clearLive();
      this.inspecting = false;
      this.stage = 'second';
      this.runOrPauseIfHidden();
      return true;
    } catch (e) {
      if (generation === this.generation && !(e instanceof BattleRestartedError))
        this.error = message(e);
      return false;
    } finally {
      if (generation === this.generation) this.busy = false;
    }
  }

  /** Back to the briefing: the same choices and seed, with the whole force. */
  restart() {
    this.reset();
    this.forget();
  }

  override close() {
    super.close();
    this.forget();
  }

  private forget() {
    this.stage = 'briefing';
    this.report = null;
    this.posts = {};
    this.stands = NOBODY_DRAGGED;
    this.secondPlan = 0;
    this.doctrine = null;
    this.inspecting = false;
  }
}
