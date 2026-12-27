import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: 'tests/e2e',
  workers: 1,
  use: {
    baseURL: 'http://127.0.0.1:5173',
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
  webServer: [
    {
      command: 'cargo run --locked --manifest-path ../backend/Cargo.toml',
      url: 'http://127.0.0.1:3100/api/v1/version',
      timeout: 300000,
      gracefulShutdown: { signal: 'SIGINT', timeout: 5000 },
    },
    {
      command: 'npm run dev',
      url: 'http://127.0.0.1:5173',
      timeout: 60000,
      gracefulShutdown: { signal: 'SIGINT', timeout: 5000 },
    },
  ],
})
