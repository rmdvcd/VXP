import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  timeout: 45_000,
  fullyParallel: false,
  use: {
    baseURL: 'http://127.0.0.1:4174',
    headless: true,
    trace: 'retain-on-failure',
    launchOptions: process.env.VXP_CHROMIUM_PATH
      ? {
          executablePath: process.env.VXP_CHROMIUM_PATH,
          args: ['--no-sandbox', '--disable-dev-shm-usage']
        }
      : undefined
  },
  webServer: [
    {
      command: 'node ../../scripts/dev-api.mjs',
      url: 'http://127.0.0.1:8787/healthz',
      reuseExistingServer: true
    },
    {
      command: 'npm run preview -- --port 4174',
      url: 'http://127.0.0.1:4174',
      reuseExistingServer: true
    }
  ]
});