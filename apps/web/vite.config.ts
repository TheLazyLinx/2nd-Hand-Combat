// Vite build for the web app: the Svelte plugin, ES-module Workers, output to `dist/`, and the
// base path from `VITE_BASE_PATH` (set for GitHub Pages; relative otherwise).

import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';

const base = process.env.VITE_BASE_PATH || './';

export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  base,
  plugins: [svelte()],
  build: { outDir: '../../dist', emptyOutDir: true, target: 'es2022' },
  worker: { format: 'es' },
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  preview: { port: 4173, strictPort: true },
});
