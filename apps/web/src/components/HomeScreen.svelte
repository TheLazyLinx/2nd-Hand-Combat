<script lang="ts" module>
  /** The built-in scenario the Home screen features (its `catalog.scenarios` id). */
  export const FEATURED_SCENARIO_ID = 'bois-le-comte-1914';
</script>

<script lang="ts">
  /**
   * Home screen (UI_IMPROVEMENTS U1): the playable modes with a line on each, a featured 1914
   * scenario to open in Skirmish or Officer Mode in one click, and the modes still on the roadmap
   * as plain text rather than disabled look-alike buttons. Navigation only; `App` owns the screen.
   */
  interface Props {
    onSkirmish: () => void;
    onMaker: () => void;
    onOfficer: () => void;
    onOptions: () => void;
    /** Opens the featured scenario in Skirmish or Officer Mode. */
    onFeatured: (mode: 'skirmish' | 'officer') => void;
  }

  let { onSkirmish, onMaker, onOfficer, onOptions, onFeatured }: Props = $props();
</script>

<main class="landing">
  <div class="landing-top"><span>FIELD MANUAL / 01</span><span>INFANTRY SANDBOX · 1914</span></div>
  <div class="landing-content">
    <p class="eyebrow">A tactical sandbox</p>
    <h1>2nd Hand<br /><em>Combat</em><span class="period">.</span></h1>
    <p class="intro">Set the doctrine. Place your soldiers. Watch the battle unfold.</p>
    <div class="menu">
      <button class="menu-main" onclick={onSkirmish}>
        <span>01</span><span class="menu-text">
          <strong>Skirmish</strong><small>
            Deploy squads, set their doctrine, and watch them fight.
          </small>
        </span><b>&rarr;</b>
      </button><button onclick={onMaker}>
        <span>02</span><span class="menu-text">
          <strong>MapMaker</strong><small>Shape terrain and author scenarios to test.</small>
        </span><b>&rarr;</b>
      </button><button data-testid="open-officer-mode" onclick={onOfficer}>
        <span>03</span><span class="menu-text">
          <strong>Officer Mode</strong><small>
            Lead from the field: your orders travel by voice, whistle, and runner.
          </small>
        </span><b>&rarr;</b>
      </button><button onclick={onOptions}>
        <span>04</span><span class="menu-text">
          <strong>Options</strong><small>Display, playback, and layout preferences.</small>
        </span><b>&rarr;</b>
      </button>
    </div>
    <section class="featured" aria-labelledby="featured-title" data-testid="featured-scenario">
      <p class="eyebrow">Featured 1914 scenario</p>
      <h2 id="featured-title">Bois-le-Comte, 22 August 1914</h2>
      <p>
        A French section attacks across open fields and a sunken lane to take a village wall held by
        a German Zug.
      </p>
      <div class="featured-actions">
        <button data-testid="featured-skirmish" onclick={() => onFeatured('skirmish')}>
          Watch in Skirmish
        </button><button data-testid="featured-officer" onclick={() => onFeatured('officer')}>
          Command in Officer Mode
        </button>
      </div>
    </section>
    <p class="roadmap" data-testid="roadmap-modes">On the roadmap: Campaign · Puzzles</p>
  </div>
  <div class="landing-foot">A STUDY IN SMALL-UNIT TACTICS <span>&bull;</span> EST. 01</div>
</main>
