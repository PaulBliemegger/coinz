import { sveltekit } from '@sveltejs/kit/vite';
import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

import pkg from './package.json' with { type: 'json' };

const revision = process.env.GITHUB_SHA;
const build = revision && /^[a-f0-9]{40}$/.test(revision) ? revision.slice(0, 12) : 'local build';

export default defineConfig({
  define: {
    'import.meta.env.VITE_COINZ_BUILD': JSON.stringify(`Coinz v${pkg.version} · ${build}`),
  },
  plugins: [
    sveltekit({ adapter: adapter({ fallback: 'index.html' }), preprocess: vitePreprocess() }),
  ],
  server: { proxy: { '/api': 'http://127.0.0.1:3000' } },
});
