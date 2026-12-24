import type { Page } from '@playwright/test';
import { test, expect, nav, settled } from './fixtures';

test('week view shows events, stacks, free time and load', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.locator('.seg button', { hasText: 'Week' }).click();
  await expect(app.locator('.bar h2')).toContainText('November');
  await expect(app.locator('.dh')).toHaveCount(7);
  // An hour has room for its two items, not for a heading over them.
  await expect(app.locator('.stackcard').first()).toHaveAttribute('aria-label', 'Stack of 2 items. Open it');
  await expect(app.locator('.stackcard').first()).toContainText('11:15 Vendor call');
  await expect(app.locator('.freeblk').first()).toContainText('Free');
  await app.locator('.stackcard').first().click();
  await expect(app.locator('.collapse-btn')).toBeVisible();
});

test('views switch and move', async ({ app }) => {
  await nav(app, 'Calendar');
  for (const v of ['Day', 'Month', 'Agenda', 'Week']) {
    await app.locator('.bar .seg button', { hasText: v }).click();
    await expect(app.locator('.bar .seg button', { hasText: v })).toHaveAttribute('aria-pressed', 'true');
  }
  await app.locator('.bar .seg button', { hasText: 'Month' }).click();
  await app.getByRole('button', { name: 'Next' }).click();
  await expect(app.locator('.bar h2')).toContainText('December');
  await app.locator('.bar .btn', { hasText: 'Today' }).click();
  await expect(app.locator('.bar h2')).toContainText('November');
});

test('new event from the editor, edit and delete with undo', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.getByRole('button', { name: 'New event' }).click();
  await app.locator('#ed-title').fill('Board meeting');
  await app.locator('#ed-from').selectOption({ label: '15:00' });
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  const ev = app.locator('button.ev', { hasText: 'Board meeting' });
  await expect(ev).toContainText('15:00–15:30');
  await ev.click();
  await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await app.locator('#ed-title').fill('Board meeting (moved)');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.detail h4')).toHaveText('Board meeting (moved)');
  await app.locator('.detail').getByRole('button', { name: 'Delete' }).click();
  await expect(ev).toHaveCount(0);
  await app.locator('.toast:not([inert])').getByRole('button', { name: 'Undo' }).click();
  await expect(app.locator('button.ev', { hasText: 'Board meeting (moved)' })).toBeVisible();
});

test('dragging moves an event by a day and an hour', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const ev = app.locator('button.ev', { hasText: 'Lunch with Sam' });
  const box = await ev.boundingBox();
  if (!box) throw new Error('no box');
  const col = await app.locator('.dcol').first().boundingBox();
  await app.mouse.move(box.x + 20, box.y + 8);
  await app.mouse.down();
  await app.mouse.move(box.x + 20 + (col?.width ?? 150), box.y + 8 + 46, { steps: 6 });
  await app.mouse.up();
  await expect(app.locator('.toast:not([inert])')).toContainText('Moved “Lunch with Sam” to Wed, Nov 25, 13:30');
});

test('type chips, lenses and search filter the calendar', async ({ app }) => {
  await nav(app, 'Calendar');
  await expect(app.locator('button.ev', { hasText: 'Standup' }).first()).toBeVisible();
  await app.locator('.search input').fill('dentist');
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
  await expect(app.locator('button.ev', { hasText: 'Dentist' })).toBeVisible();
  await app.locator('.search input').fill('');
  await app.locator('.lens', { hasText: 'Deep work' }).click();
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
  await app.locator('.lens', { hasText: 'Deep work' }).click();
  await app.locator('.chip', { hasText: 'Tasks' }).click();
  await expect(app.locator('.ad .ev', { hasText: 'Pay rent' })).toHaveCount(0);
});

test('other spaces show as busy inside a space', async ({ app }) => {
  await nav(app, 'Calendar');
  await app.locator('.spc', { hasText: 'Life' }).click();
  await expect(app.locator('.ev.busy').first()).toContainText('Busy');
  await expect(app.locator('button.ev', { hasText: 'Standup' })).toHaveCount(0);
});

test('dragging the bottom edge changes the end', async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const ev = app.locator('button.ev', { hasText: 'Lunch with Sam' });
  const box = await ev.boundingBox();
  if (!box) throw new Error('no box');
  await app.mouse.move(box.x + 20, box.y + box.height - 2);
  await app.mouse.down();
  await app.mouse.move(box.x + 20, box.y + box.height - 2 + 46, { steps: 5 });
  await app.mouse.up();
  await expect(app.locator('.toast:not([inert])')).toContainText('“Lunch with Sam” now ends at 14:30');
  await expect(app.locator('.detail')).toHaveCount(0);
});

type Ev = { id: string; title: string; calendar: string; date: string; start: number; end: number; notes: string; remote: unknown; kind: string };
/** Puts only these events on the calendar, on a subscribed (read-only) calendar unless they say otherwise. */
async function show(app: Page, events: Partial<Ev>[]) {
  await app.evaluate((list) => {
    const t = (globalThis as unknown as { __timestack: { items: Ev[]; calendars: unknown[] } }).__timestack;
    const base = JSON.parse(JSON.stringify(t.items.find((i) => i.kind === 'event'))) as Ev;
    t.calendars = [...t.calendars, { id: 'sub', name: 'Team feed', source: 'ics', account: 'Team feed', color: null, space: 'work', visible: true, readOnly: true, remote: '' }];
    t.items = list.map((x, i) => ({ ...base, id: `x${i}`, calendar: 'sub', date: '2026-11-25', notes: '', location: '', remote: null, repeat: null, series: null, travel: null, tags: [], fromEmail: false, ...x }));
  }, events);
}

test('clicking an event that cannot be moved opens its details', async ({ app }) => {
  await nav(app, 'Calendar');
  await show(app, [
    { title: 'Subscribed standup', start: 630, end: 645, notes: '<p>Bring <b>numbers</b></p><script>1</script>Room 4<br>Floor 2' },
    { title: 'Series elsewhere', start: 840, end: 900, calendar: 'local', remote: { uid: 'u', href: 'h', etag: 'e', recurring: true } },
  ]);
  await settled(app);
  await app.locator('button.ev', { hasText: 'Subscribed standup' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Subscribed standup');
  await expect(app.locator('.detail .when')).toContainText('10:30–10:45');
  await expect(app.locator('.detail')).toContainText('Team feed is a subscribed calendar');
  expect(await app.locator('.detail .notes').textContent()).toBe('Bring numbers\nRoom 4\nFloor 2');
  await app.locator('.detail').getByRole('button', { name: 'Close' }).click();
  await app.locator('button.ev', { hasText: 'Series elsewhere' }).focus();
  await app.keyboard.press('Enter');
  await expect(app.locator('.detail h4')).toHaveText('Series elsewhere');
});

for (const density of ['comfortable', 'compact']) {
  test(`free time and other events never cover an event's title (${density})`, async ({ app }) => {
    await nav(app, 'Calendar');
    await app.evaluate((d) => { (globalThis as unknown as { __timestack: { settings: { density: string } } }).__timestack.settings.density = d; }, density);
    await show(app, [
      { title: 'Standup', start: 630, end: 645 },
      { title: 'Sync A', start: 840, end: 855 }, { title: 'Sync B', start: 855, end: 870 },
      { title: 'No length', start: 930, end: 930 }, { title: 'An hour later', start: 990, end: 1020 },
      { title: 'Late', start: 1435, end: 1440 },
    ]);
    await settled(app);
    await expect(app.locator('.dcol button.ev')).toHaveCount(6);
    await expect(app.locator('.stackcard')).toHaveCount(0);
    const covered = await app.evaluate(() => {
      const out: string[] = [];
      const cards = [...document.querySelectorAll('.dcol .ev')];
      const free = [...document.querySelectorAll('.dcol .freeblk')];
      const hit = (a: DOMRect, b: DOMRect) => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
      cards.forEach((c, i) => {
        const r = c.getBoundingClientRect(), title = c.querySelector('.t span') as HTMLElement, tr = title.getBoundingClientRect();
        if (tr.top < r.top - 0.5 || tr.bottom > r.bottom + 0.5) out.push(`${title.textContent} is cut off`);
        if (title.scrollWidth > title.clientWidth) out.push(`${title.textContent} is shortened`);
        for (const o of [...cards.slice(i + 1), ...free]) if (hit(r, o.getBoundingClientRect())) out.push(`${title.textContent} meets ${o.textContent}`);
      });
      return out;
    });
    expect(covered).toEqual([]);
  });
}

test("today's column is laid out like the other days", async ({ app }) => {
  await nav(app, 'Calendar');
  await settled(app);
  const boxes = await app.evaluate(() => ['.dh', '.dcol'].map((s) => [...document.querySelectorAll(s)].map((e) => {
    const r = e.getBoundingClientRect(), day = e.querySelector('.d');
    return { w: Math.round(r.width), h: Math.round(r.height), inner: e.clientWidth, top: Math.round((day ?? e).getBoundingClientRect().top), overflow: getComputedStyle(e).overflowY };
  })));
  for (const days of boxes) {
    expect(days).toHaveLength(7);
    for (const d of days) {
      expect(Math.abs(d.w - days[0].w)).toBeLessThanOrEqual(1);
      expect(Math.abs(d.inner - days[0].inner)).toBeLessThanOrEqual(1);
      expect([d.h, d.top, d.overflow]).toEqual([days[0].h, days[0].top, 'visible']);
    }
  }
});
