/**
 * Pauses a running battle when its browser tab is hidden, for Skirmish and Officer Mode. The
 * battle stays paused when the tab is shown again, until the player resumes it. A battle started
 * while the tab is hidden is held by `LiveBattle` itself.
 */
import type { LiveBattle } from './live-battle.svelte';

/** Listens on `document` until the returned function is called. */
export function pauseWhenHidden(battle: Pick<LiveBattle, 'pause'>): () => void {
  const visibility = () => {
    if (document.hidden) battle.pause();
  };
  document.addEventListener('visibilitychange', visibility);
  return () => document.removeEventListener('visibilitychange', visibility);
}
