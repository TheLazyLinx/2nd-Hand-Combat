/**
 * Asks Rust whether the men may stand where `candidate` has them. While it checks, the screen is
 * `busy`; a refusal is shown as `NO_ROOM`, whatever Rust's reason, because the reason may name an
 * enemy the player has not seen.
 */
import { NO_ROOM } from '../lib/squad-placement';
import type { Scenario } from '../lib/types';
import type { LiveBattle } from './live-battle.svelte';

export async function acceptsPlacement(battle: LiveBattle, candidate: Scenario): Promise<boolean> {
  const { client, generation } = battle;
  if (!client || battle.busy) return false;
  battle.busy = true;
  battle.error = '';
  try {
    const { valid } = await client.validate(candidate, false);
    if (generation !== battle.generation) return false;
    if (!valid) battle.error = NO_ROOM;
    return valid;
  } catch (e) {
    if (generation === battle.generation) battle.error = e instanceof Error ? e.message : String(e);
    return false;
  } finally {
    if (generation === battle.generation) battle.busy = false;
  }
}
