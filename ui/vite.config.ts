import { readFileSync } from 'node:fs';
import { defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

/**
 * Loads `src/locales/en-US.json` as the list of its texts, and each other catalog as the list of its
 * translations in that order, so the exe does not carry every English text once per language
 * (docs/features/13-accessibility-and-language.md). `setLanguage` puts the two together again.
 */
function catalogs(): Plugin {
  const read = (path: string) => JSON.parse(readFileSync(path, 'utf8')) as Record<string, unknown>;
  return {
    name: 'timestack-catalogs',
    enforce: 'pre',
    load(id) {
      const at = /^(.*[\\/]src[\\/]locales[\\/])([\w-]+)\.json$/.exec(id);
      if (!at) return null;
      const english = `${at[1]}en-US.json`;
      this.addWatchFile(english);
      const texts = Object.keys(read(english));
      if (at[2] === 'en-US') return JSON.stringify(texts);
      const catalog = read(id);
      return JSON.stringify(texts.map((t) => catalog[t] ?? null));
    },
  };
}

// The window loads the built files from the exe; `npm run dev` serves them
// with the sample backend for design work and browser tests.
export default defineConfig({
  plugins: [catalogs(), svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true, sourcemap: false, chunkSizeWarningLimit: 800 },
});
