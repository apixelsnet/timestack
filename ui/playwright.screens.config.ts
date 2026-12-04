import { defineConfig, devices } from '@playwright/test';

// Screenshots of every main view in the light, dark and black themes, and the
// front end's times against the speed targets, over the sample backend in a
// production build (docs/features/11-design.md, 12-speed.md). `npm run screens`
// writes them to ui/screens-out/, which is not committed.
export default defineConfig({
  testDir: './screens',
  // One at a time, so the times are not slowed by the other pages.
  workers: 1,
  reporter: [['list']],
  outputDir: './test-results/screens',
  use: { baseURL: 'http://localhost:5175', viewport: { width: 1440, height: 900 } },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
  webServer: {
    command: 'npx vite build --outDir screens-out/app --emptyOutDir && npx vite preview --outDir screens-out/app --port 5175 --strictPort',
    url: 'http://localhost:5175',
    reuseExistingServer: false,
    timeout: 120_000,
  },
});
