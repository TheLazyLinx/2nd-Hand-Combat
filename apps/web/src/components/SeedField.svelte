<script lang="ts">
  /**
   * The battle seed on a setup screen: a number to type and a button that draws a new one. The
   * seed stays as it is from battle to battle until the player changes it. Presentation only.
   */
  import { newSeed, parseSeed } from '../lib/seed';

  interface Props {
    seed: number;
    disabled?: boolean;
    /** `null` when what the player typed is not a seed; the field then shows the kept one. */
    onSeed: (seed: number | null) => void;
  }

  let { seed, disabled = false, onSeed }: Props = $props();

  function typed(input: HTMLInputElement) {
    const next = parseSeed(input.value);
    if (next === null) input.value = String(seed);
    onSeed(next);
  }
</script>

<span class="seed-field">
  <label
    title="The same seed, setup and orders give the same battle. It is kept until you change it."
  >
    Seed <input
      data-testid="battle-seed"
      type="number"
      min="0"
      max="4294967295"
      {disabled}
      value={seed}
      onchange={(e) => typed(e.currentTarget)}
    />
  </label>
  <button
    data-testid="new-seed"
    title="Draw a new seed, so that the next battle goes its own way"
    {disabled}
    onclick={() => onSeed(newSeed(seed))}
  >
    New seed
  </button>
</span>

<style>
  .seed-field {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .seed-field label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin: 0;
  }
  .seed-field input {
    width: 110px;
    margin: 0;
  }
  .seed-field button {
    padding: 5px 10px;
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
  }
</style>
