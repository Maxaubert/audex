import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  // WebView2 updates itself, so there is no old browser to support.
  build: { target: 'esnext', assetsInlineLimit: 0 },
  server: { port: 5199, strictPort: true },
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  test: { environment: 'jsdom', globals: true },
});
