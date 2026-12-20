import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './tests',
  retries: 0,
  workers: 3,
  timeout: 20000,
  reporter: 'list',
  use: {
    channel: process.env.LUMATRAY_BROWSER || 'chrome',
    baseURL: 'http://127.0.0.1:1420',
    viewport: { width: 1010, height: 728 },
    colorScheme: 'light',
    locale: 'zh-CN',
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
  },
  webServer: {
    command: 'npm run dev',
    url: 'http://127.0.0.1:1420',
    reuseExistingServer: true,
    timeout: 30000,
  },
})
