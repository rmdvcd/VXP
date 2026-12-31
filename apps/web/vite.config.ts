import adapter from '@sveltejs/adapter-static';
import { sveltekit, type Config as SvelteKitConfig } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { loadEnv } from 'vite';
import { defineConfig } from 'vitest/config';

const apiProxy = process.env.VXP_API_PROXY || 'http://127.0.0.1:8787';
type ConnectSources = NonNullable<
  NonNullable<NonNullable<SvelteKitConfig['csp']>['directives']>['connect-src']
>;
type ConnectSource = ConnectSources[number];

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  let apiOrigin: ConnectSource | null = null;
  if (env.VXP_API_BASE_URL) {
    try {
      const apiUrl = new URL(env.VXP_API_BASE_URL);
      if (apiUrl.protocol !== 'http:' && apiUrl.protocol !== 'https:') throw new Error('protocolo');
      apiOrigin = apiUrl.origin as ConnectSource;
    } catch {
      throw new Error('VXP_API_BASE_URL debe ser una URL HTTP o HTTPS válida');
    }
  }

  return {
    plugins: [
      sveltekit({
        adapter: adapter({
          pages: 'build',
          assets: 'build',
          // No sobrescribir el index.html prerenderizado de la raíz.
          fallback: 'spa.html',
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
            // Una PWA estática puede usar el servidor Desktop en otro origen.
            'connect-src': ['self', ...(apiOrigin ? [apiOrigin] : [])],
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
  };
});
