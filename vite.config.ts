import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

export default defineConfig({
  plugins: [svelte()],
  // Discover the desktop bridge fixture up front. Lazy optimization would
  // otherwise reload concurrent Playwright pages during their first test.
  optimizeDeps: { include: ['@tauri-apps/api/mocks'] },
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/.work/**'] },
  },
  build: { target: 'es2022', cssMinify: true },
})
