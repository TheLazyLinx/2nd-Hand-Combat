/**
 * Two linked battles on one screen (Svelte 5 runes): the shared `LiveBattle` plus the operation's
 * stages. The first battle's end opens the break, with Rust's report on it; the player posts his
 * squads and confirms, and the second battle takes the first one's place. `restart` goes back to
 * the briefing with the same operation and seed.
 *
 * Invariants:
 * - The report is asked for once, when the first battle ends. Switching viewers in the break
 *   replays the last frame and neither asks again nor touches the player's choices.
 * - A refused deployment changes nothing: the report, the choices and the first battle stay.
 */
import { BattleRestartedError } from '../../lib/client';
import { breakScenario, deploy, secondScenario, withPost, type Posts } from '../../lib/regroup';
import type { BattleResult, OperationSetup, RegroupReport, Viewer } from '../../lib/types';
import { LiveBattle } from '../live-battle.svelte';

export type OperationStage = 'briefing' | 'first' | 'break' | 'second';

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class OperationBattle extends LiveBattle {
  setup = $state.raw<OperationSetup | null>(null);
  stage = $state<OperationStage>('briefing');
  report = $state.raw<RegroupReport | null>(null);
  /** Where the player sends his squads. */
  posts = $state.raw<Posts>({});
  /** In the break: the map shows the last battle's field instead of the next one's. */
  inspecting = $state(false);

  readonly deployment = $derived(this.report && deploy(this.report, this.posts));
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

  /** Starts the first battle of `setup`. */
  begin(viewer: Viewer) {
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

  /** Whether squad `groupId` finds room in `area` with the other squads as they are posted. */
  canPost(groupId: number, area: number | null): boolean {
    return !!this.report && deploy(this.report, withPost(this.posts, groupId, area)) !== null;
  }

  post(groupId: number, area: number | null) {
    if (this.busy || this.stage !== 'break' || !this.canPost(groupId, area)) return;
    this.error = '';
    this.posts = withPost(this.posts, groupId, area);
  }

  /** Starts the second battle as posted; `true` once it runs. A second call at once does nothing. */
  async goOn(viewer: Viewer): Promise<boolean> {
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

  /** Back to the briefing: the same operation and seed, with the whole force. */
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
    this.inspecting = false;
  }
}
