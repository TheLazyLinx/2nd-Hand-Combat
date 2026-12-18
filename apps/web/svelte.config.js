// Svelte compiler options shared by the Vite plugin and svelte-check: runes mode for every
// component, so legacy `export let` and `$:` fail to compile (ADR 0005).

export default {
  compilerOptions: { runes: true },
};
