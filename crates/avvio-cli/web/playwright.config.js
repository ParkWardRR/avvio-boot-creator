import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  timeout: 30_000,
  retries: 0,
  use: {
    baseURL: 'http://127.0.0.1:7700',
    headless: true,
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'chromium', use: { browserName: 'chromium' } },
  ],
  webServer: {
    command: 'cargo run --manifest-path ../../../Cargo.toml --package avvio -- config open --port 7700',
    url: 'http://127.0.0.1:7700',
    reuseExistingServer: true,
    timeout: 300_000,
  },
});
