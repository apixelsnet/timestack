// Times the window against the speed targets (docs/features/12-speed.md): a view
// switch's work within one frame (16 ms) and the first paint of the window. Over the
// sample backend in Chromium (a production build), so it measures the front end only. Run with
// `npm run screens`; the times are printed and written to screens-out/speed.json.
import { writeFileSync } from 'node:fs';
import { expect } from '@playwright/test';
import { test } from '@playwright/test';

const VIEWS = ['Calendar', 'Mail', 'Insights', 'Settings', 'Today'] as const;
const ROUNDS = 5;

// No fake clock here: it would stand in for the times measured.
test('view switches and first paint', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.app')).toBeVisible();
  const paint = await page.evaluate(async () => {
    // The paint entry can come a moment after the page shows: wait for it, up to 2 s.
    const fcp = await new Promise<number>((done) => {
      new PerformanceObserver((list) => {
        const e = list.getEntriesByName('first-contentful-paint')[0];
        if (e) done(e.startTime);
      }).observe({ type: 'paint', buffered: true });
      setTimeout(() => done(-1), 2000);
    });
    const nav = performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined;
    return { firstContentfulPaint: Math.round(fcp), domContentLoaded: Math.round(nav?.domContentLoadedEventEnd ?? -1) };
  });
  const switches: Record<string, number[]> = {};
  for (let r = 0; r < ROUNDS; r++) {
    for (const v of VIEWS) {
      // The work of a switch: from the click until the new view is in the
      // page and laid out (scripts, style and layout), without the wait for
      // the screen's next frame, which depends on when the click came.
      const ms = await page.evaluate(async (name) => {
        const button = [...document.querySelectorAll<HTMLElement>('.rail .nav')].find((b) => b.textContent?.includes(name));
        if (!button) return -1;
        const t0 = performance.now();
        button.click();
        await new Promise((done) => { const c = new MessageChannel(); c.port1.onmessage = () => done(null); c.port2.postMessage(0); });
        void document.body.offsetHeight;
        return performance.now() - t0;
      }, v);
      (switches[v] ??= []).push(ms);
      await page.waitForTimeout(300);
    }
  }
  const median = (xs: number[]) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
  const views = Object.fromEntries(Object.entries(switches).map(([v, xs]) => [v, Math.round(median(xs) * 10) / 10]));

  const result = { viewSwitchMedianMs: views, ...paint, note: 'Production build, sample backend, Chromium.' };
  console.log(JSON.stringify(result, null, 2));
  writeFileSync('screens-out/speed.json', JSON.stringify(result, null, 2));
});
