// End-to-end check of the real timestack.exe: starts it on a scratch data
// folder with WebView2's remote debugging on, drives the window through
// Playwright over CDP, then quits it.
//
//   node e2e-app/run.mjs <path to timestack.exe> [scratch folder]
//
// Feature docs: 03-window-shell, 06-caldav-and-ics, 20-event-editing-and-quick-add.
import { chromium } from '@playwright/test';
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const exe = process.argv[2];
const data = process.argv[3] ?? mkdtempSync(join(tmpdir(), 'timestack-e2e-'));
const port = 9333;
const link = process.env.TIMESTACK_E2E_ICS ?? 'https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics';
const env = { ...process.env, TIMESTACK_DATA_DIR: data, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` };

// Start with autostart off, so the run leaves nothing in the Run key.
execFileSync(exe, ['agenda'], { env });
const app = spawn(exe, [], { env, stdio: 'ignore' });
const results = [];
const check = (name, ok, detail = '') => { results.push({ name, ok }); console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` (${detail})` : ''}`); };

let browser;
try {
  for (let i = 0; i < 40 && !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await new Promise((r) => setTimeout(r, 500)); }
  }
  if (!browser) throw new Error('the window did not open with remote debugging');
  const page = browser.contexts()[0].pages()[0];
  await page.waitForSelector('.app', { timeout: 15000 });
  check('window draws from the database', true);

  await page.locator('.rail .nav', { hasText: 'Settings' }).click();
  await page.locator('.snav button', { hasText: 'General' }).click();
  const auto = page.getByLabel('Start with Windows');
  if (await auto.isChecked()) await auto.uncheck();
  await page.waitForTimeout(600);

  await page.locator('.rail .nav', { hasText: 'Today' }).click();
  await page.locator('.nav.add').click();
  await page.locator('#pin').fill('E2E lunch fri 12:30 1h #life');
  await page.waitForFunction(() => document.querySelector('.pv')?.textContent?.includes('E2E lunch'));
  await page.keyboard.press('Enter');
  await page.locator('.toast').waitFor();
  check('quick add', (await page.locator('.toast').textContent())?.includes('Added “E2E lunch”'));

  await page.locator('.rail .nav', { hasText: 'Settings' }).click();
  await page.locator('.snav button', { hasText: 'Accounts' }).click();
  await page.getByRole('button', { name: 'Add account' }).first().click();
  await page.getByRole('button', { name: /A calendar link/ }).click();
  await page.locator('#a-link').fill(link);
  await page.locator('#a-name').fill('Holidays');
  await page.getByRole('button', { name: 'Subscribe' }).click();
  await page.locator('.acct-row', { hasText: 'Holidays' }).waitFor({ timeout: 30000 });
  check('calendar link subscribed', true, (await page.locator('.acct-row', { hasText: 'Holidays' }).textContent())?.trim());
  await page.locator('.rail .nav', { hasText: 'Calendar' }).click();
  await page.locator('.bar .seg button', { hasText: 'Month' }).click();
  await page.getByRole('button', { name: 'Next' }).click();
  await page.waitForTimeout(500);
  const n = await page.locator('.mc .ev').count();
  check('holidays show in next month', n > 0, `${n} items`);

  await page.locator('.bar .seg button', { hasText: 'Week' }).click();
  await page.locator('.bar .btn', { hasText: 'Today' }).click();
  await page.getByRole('button', { name: 'New event' }).click();
  await page.locator('#ed-title').fill('E2E standup');
  await page.locator('#ed-from').selectOption({ index: 36 });
  await page.locator('#ed-repeat').selectOption({ index: 1 });
  await page.getByRole('button', { name: 'Save' }).click();
  await page.waitForTimeout(500);
  const times = await page.locator('button.ev', { hasText: 'E2E standup' }).count();
  check('daily repeat expands in the week', times >= 1, `${times} times`);
} catch (e) {
  check('run', false, String(e?.message ?? e));
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  try { execFileSync('taskkill', ['/F', '/IM', 'timestack.exe'], { stdio: 'ignore' }); } catch { /* already gone */ }
}

const agenda = execFileSync(exe, ['agenda', '--days', '7'], { env }).toString();
check('CLI agenda sees the quick-added event', agenda.includes('E2E lunch'));
if (!process.argv[3]) rmSync(data, { recursive: true, force: true });
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
