import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

// Tauri expects a fixed dev server port and shows its own console output.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    outDir: 'dist',
    target: 'es2022',
    emptyOutDir: true,
  },
  // Svelte 5 components must resolve to their browser build inside jsdom.
  resolve: process.env.VITEST ? { conditions: ['browser'] } : {},
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    setupFiles: ['tests/setup.ts'],
    mockReset: true,
    restoreMocks: true,
    coverage: {
      provider: 'v8',
      include: ['src/**'],
      exclude: ['src/main.ts', 'src/**/*.d.ts', 'src/lib/types.ts', 'src/styles/**'],
      reporter: ['text', 'html', 'lcov'],
      // Svelte compiles `{value}` in markup to `${value ?? ''}`. These fallbacks are
      // compiler output, not our logic, so they do not count as branches.
      ignoreNode: (node, type) =>
        type === 'branch' &&
        node.type === 'LogicalExpression' &&
        node.operator === '??' &&
        node.right.type === 'Literal' &&
        node.right.value === '',
      thresholds: {
        statements: 100,
        branches: 100,
        functions: 100,
        lines: 100,
      },
    },
  },
});
