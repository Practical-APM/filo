import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './tests/e2e',
  timeout: 30_000,
  retries: 0,
  use: {
    headless: true,
    viewport: { width: 1280, height: 840 },
  },
  webServer: [
    {
      command: 'pnpm dev -- --port 5173 --strictPort',
      url: 'http://localhost:5173',
      reuseExistingServer: true,
      timeout: 120_000,
    },
    {
      command: 'pnpm --dir desktop dev -- --port 1420 --strictPort',
      url: 'http://localhost:1420',
      reuseExistingServer: true,
      timeout: 120_000,
    },
  ],
})
