import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

const apiProxy = process.env.VXP_API_PROXY || 'http://127.0.0.1:8787';

export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: 'build',
        assets: 'build',
        fallback: 'index.html',
        precompress: false,
        strict: true
      }),
      preprocess: vitePreprocess(),
      csp: {
        // Las páginas estáticas usan hashes en lugar de nonces previsibles.
        // SvelteKit añade los hashes del bootstrap y de los estilos inline.
        mode: 'hash',
        directives: {
          'default-src': ['self'],
          'base-uri': ['self'],
          'object-src': ['none'],
          'frame-ancestors': ['none'],
          'form-action': ['self'],
          'img-src': ['self', 'data:', 'blob:'],
          'font-src': ['self', 'data:'],
          // Los estilos inline ya existentes son datos visuales, no scripts.
          'style-src': ['self', 'unsafe-inline'],
          'script-src': ['self'],
          'connect-src': ['self'],
          'manifest-src': ['self'],
          'worker-src': ['self', 'blob:']
        }
      }
    })
  ],
  // Las pruebas de componentes deben resolver el runtime del navegador, no el SSR.
  resolve: {
    conditions: ['browser']
  },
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
      include: ['src/lib/**/*.ts', 'src/lib/**/*.svelte'],
      exclude: ['src/lib/**/*.test.ts'],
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
