import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

const apiProxy = process.env.VXP_API_PROXY || 'http://127.0.0.1:8787';

export default defineConfig({
  plugins: [sveltekit()],
  // Mantiene el contrato de configuración VXP_ para una PWA estática.
  envPrefix: ['VITE_', 'VXP_'],
  server: {
    host: '0.0.0.0',
    allowedHosts: true,
    proxy: {
      '/api': {
        target: apiProxy,
        changeOrigin: true
      },
      '/healthz': {
        target: apiProxy,
        changeOrigin: true
      }
    }
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts', 'tests/**/*.test.ts'],
    setupFiles: ['./tests/setup.ts'],
    coverage: {
      provider: 'v8',
      include: ['src/lib/api.ts', 'src/lib/format.ts'],
      reporter: ['text', 'json-summary'],
      thresholds: {
        statements: 70,
        branches: 70,
        functions: 70,
        lines: 70
      }
    }
  }
});
