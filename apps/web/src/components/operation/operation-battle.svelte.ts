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
  doctrineOf,
  underDoctrine,
  underPlan,
  withDoctrine,
  withPlan,
  withStarts,
  type BreakDoctrine,
} from '../../lib/operation-setup';
import { breakScenario, deploy, secondScenario, withPost, type Posts } from '../../lib/regroup';
import type {
  BattleResult,
  Deployment,
  OperationPreset,
  OperationSetup,
  RegroupReport,
  Scenario,
  Viewer,
} from '../../lib/types';
import { LiveBattle } from '../live-battle.svelte';

export type OperationStage = 'briefing' | 'first' | 'break' | 'second';

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class OperationBattle extends LiveBattle {
  preset = $state.raw<OperationPreset | null>(null);
  /** The operation as the player will fight it: the preset with his choices in the briefing. */
  setup = $state.raw<OperationSetup | null>(null);
  /** Which of the preset's plans the first battle follows. */
  plan = $state(0);
  /** The area each squad moved in the briefing starts the first battle in. */
  starts = $state.raw<Posts>({});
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
    const posted = this.report && deploy(this.report, this.posts);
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

  /** Opens the briefing of `preset` with the author's choices. */
  choose(preset: OperationPreset | null) {
    this.preset = preset;
    this.starts = {};
    this.plan = 0;
    this.setup = preset && withPlan(preset, preset.setup, 0);
  }

  /** Picks the plan for the battle to come. */
  choosePlan(index: number) {
    const { preset, setup } = this;
    if (!preset || !setup || this.busy) return;
    if (this.stage === 'break') this.secondPlan = index;
    if (this.stage !== 'briefing') return;
    this.plan = index;
    this.setup = withPlan(preset, setup, index);
  }

  /** Changes the doctrine of the side or a squad for the battle to come. */
  changeDoctrine(change: (draft: Scenario) => void) {
    const { setup, preview } = this;
    if (!setup || this.busy) return;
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
    return !!this.report && deploy(this.report, withPost(this.posts, groupId, area)) !== null;
  }

  private startingAt(groupId: number, area: number | null): OperationSetup | null {
    const { preset, setup, starts } = this;
    return preset && setup && withStarts(preset, setup, withPost(starts, groupId, area));
  }

  /** Places squad `groupId` in `area` for the battle to come, or back where it was with `null`. */
  post(groupId: number, area: number | null) {
    if (this.busy || !this.canPost(groupId, area)) return;
    if (this.stage === 'briefing') {
      this.setup = this.startingAt(groupId, area);
      this.starts = withPost(this.starts, groupId, area);
    } else if (this.stage === 'break') {
      this.error = '';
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
    this.secondPlan = 0;
    this.doctrine = null;
    this.inspecting = false;
  }
}
