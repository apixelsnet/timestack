// The email of removed accounts (docs/features/14-mail-accounts-and-reading.md): deleted with the
// account in the background, and what earlier versions left only after a question. Also how Mail,
// Today and the calendar show what has no space (docs/features/11-design.md).
import type { Page } from '@playwright/test';
import { test, expect, nav, settings, settled } from './fixtures';

type Db = { accounts: { id: string; space: string | null }[]; items: Record<string, unknown>[]; removed?: object[] };

/** Changes the sample data kept in the page's storage, and reloads. */
async function change(app: Page, how: string) {
  // A changed setting keeps the sample data there.
  await settings(app, 'Storage');
  await app.getByLabel('Download attachments').selectOption('all');
  await app.clock.runFor(1000);
  await app.evaluate((how) => {
    const key = 'timestack-sample-v5';
    const db = JSON.parse(localStorage.getItem(key) ?? 'null') as Db | null;
    if (!db) throw new Error('no sample data kept');
    if (how === 'left over') {
      db.removed = [
        { account: 'old1', name: 'Old work', address: 'ana@old.example', emails: 1200, deleting: false },
        { account: 'old2', name: 'ana@older.example', address: 'ana@older.example', emails: 34, deleting: false },
      ];
    } else {
      for (const a of db.accounts) a.space = null;
      const like = db.items.find((i) => i.kind === 'event' && i.calendar === 'local');
      const none = { ...like, calendar: 'local', space: null, date: '2026-11-24', endDate: null, done: false, icon: 'star', repeat: null, series: null };
      db.items.push({ ...none, id: 'none1', title: 'No space one', start: 780, end: 810 }, { ...none, id: 'none2', title: 'No space two', start: 810, end: 840 });
      db.items.push({ ...none, id: 'none3', kind: 'task', icon: 'task', title: 'No space task', start: null, end: null });
    }
    localStorage.setItem(key, JSON.stringify(db));
  }, how);
  await app.reload();
  await expect(app.locator('.app')).toBeVisible();
}
const box = (app: Page) => app.getByRole('dialog');
async function remove(app: Page, name: string) {
  await settings(app, 'Accounts');
  await app.locator('.acct-row', { hasText: name }).getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Remove' }).click();
}

test('removing a mailbox deletes its email in the background, and Mail can be used meanwhile', async ({ app }) => {
  await nav(app, 'Mail');
  const list = app.locator('.mlist .msg');
  await app.locator('.mlist .msg:has(.pill.sp-work)').first().click();
  await expect(app.locator('.convo-msg.cur')).toBeVisible();
  const all = await list.count(), work = await app.locator('.mlist .msg:has(.pill.sp-work)').count();
  expect(work).toBeGreaterThan(0);
  await remove(app, 'Contoso');
  for (const text of ['its email are deleted from this PC', 'drafts kept only here and emails waiting to be sent', 'This cannot be undone.', 'imported from files', 'Nothing is deleted from the account itself.']) await expect(box(app)).toContainText(text);
  await box(app).getByRole('button', { name: 'Remove account' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Removed Contoso. Its email is being deleted in the background.');
  // At once, its email is in no list, and the one that was open is closed.
  await nav(app, 'Mail');
  await expect(list).toHaveCount(all - work);
  await expect(app.locator('.pill.sp-work')).toHaveCount(0);
  await expect(app.locator('.convo-msg.cur')).toHaveCount(0);
  // Meanwhile: Storage says what is left, and another email opens.
  await settings(app, 'Storage');
  const row = app.getByRole('group', { name: 'Email of Contoso (ana@contoso.com)' });
  await expect(row).toContainText(/This account was removed\. \d+ emails? left to delete\. You can keep using TimeStack\./);
  await expect(row).toContainText('Deleting…');
  await expect(app.getByRole('button', { name: 'Delete email' })).toHaveCount(0);
  await nav(app, 'Mail');
  await list.first().click();
  await expect(app.locator('.convo-msg.cur')).toBeVisible();
  await settings(app, 'Storage');
  await expect(row).toBeVisible();
  await app.clock.runFor(4000);
  await expect(row).toHaveCount(0);
});

test('removing a calendar says nothing of email', async ({ app }) => {
  await settings(app, 'Accounts');
  await app.evaluate(() => { const w = globalThis as typeof globalThis & { __timestack: { accounts: { mail: boolean }[] } }; w.__timestack.accounts[0].mail = false; });
  await app.locator('.acct-row').first().getByRole('button', { name: /^More for/ }).click();
  await app.getByRole('menuitem', { name: 'Remove' }).click();
  await expect(box(app)).toContainText('its saved sign-in is deleted from this PC');
  await expect(box(app)).not.toContainText('mail');
});

test('email left by earlier versions is deleted only after a question', async ({ app }) => {
  await change(app, 'left over');
  await settings(app, 'Accounts');
  await expect(app.locator('.provnote')).toContainText('Email of accounts you removed earlier is still on this PC.');
  await app.getByRole('button', { name: 'Review it in Storage' }).click();
  await expect(app.locator('.sbody > h2')).toHaveText('Storage');
  const row = app.locator('.srow', { hasText: 'Email of removed accounts' });
  const names = 'Old work (ana@old.example), ana@older.example';
  await expect(row).toContainText(`1,234 emails of ${names} are still on this PC.`);
  for (const sure of [false, true]) {
    await row.getByRole('button', { name: 'Delete email' }).click();
    const ask = app.getByRole('dialog', { name: 'Delete 1,234 emails from this PC?' });
    await expect(ask).toContainText(names);
    await expect(ask).toContainText('This cannot be undone.');
    await expect(ask.getByRole('button', { name: 'Cancel' }), 'Enter deletes nothing').toBeFocused();
    await ask.getByRole('button', { name: sure ? 'Delete email' : 'Cancel' }).click();
    await expect(ask).toHaveCount(0);
    if (!sure) {
      await app.clock.runFor(10_000);
      await expect(row).toContainText('1,234 emails');
    }
  }
  await expect(row).toHaveCount(0);
  await expect(app.getByRole('group', { name: 'Email of Old work (ana@old.example)' })).toContainText('1,200 emails left to delete.');
  await expect(app.getByRole('group', { name: 'Email of ana@older.example' })).toContainText('34 emails left to delete.');
  await app.clock.runFor(4000);
  await expect(app.getByRole('group', { name: /^Email of/ })).toHaveCount(0);
  await settings(app, 'Accounts');
  await expect(app.locator('.provnote', { hasText: 'removed earlier' })).toHaveCount(0);
});

/** The contrast of an element's text or icon with its own background, as painted. 0 when it has no background. */
async function contrast(app: Page, selector: string): Promise<number> {
  return app.locator(selector).first().evaluate((el) => {
    const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
    const rgba = (color: string) => { ctx.clearRect(0, 0, 1, 1); ctx.fillStyle = color; ctx.fillRect(0, 0, 1, 1); return [...ctx.getImageData(0, 0, 1, 1).data]; };
    const light = (c: number[]) => { const [r, g, b] = c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    const css = getComputedStyle(el), back = rgba(css.backgroundColor);
    if (back[3] < 255) return 0;
    const [a, b] = [light(rgba(css.color)), light(back)].sort((x, y) => y - x);
    return (a + 0.05) / (b + 0.05);
  });
}

for (const theme of ['light', 'dark', 'black']) {
  test(`what has no space can be seen (${theme})`, async ({ app }) => {
    await change(app, 'no space');
    await app.evaluate((theme) => {
      document.documentElement.dataset.theme = theme === 'light' ? 'light' : 'dark';
      if (theme === 'black') document.documentElement.dataset.black = '';
    }, theme);
    await nav(app, 'Mail');
    await expect(app.locator('.mlist .msg .av').first()).toHaveText(/\S/);
    await settled(app);
    expect(await contrast(app, '.mlist .msg .av'), 'the initials in the list').toBeGreaterThan(4.5);
    await app.locator('.mlist .msg').first().click();
    await expect(app.locator('.convo-msg.cur .av').first()).toBeVisible();
    await settled(app);
    expect(await contrast(app, '.convo-msg.cur .av'), 'the initials in an email').toBeGreaterThan(4.5);

    await nav(app, 'Today');
    const task = app.locator('.task', { hasText: 'No space task' }).locator('.box');
    await expect(task).toBeVisible();
    expect(await task.evaluate((el) => parseFloat(getComputedStyle(el).borderTopWidth)), 'the check box').toBeGreaterThan(1);
    await settled(app);
    expect(await contrast(app, '.tl-card:has-text("No space one") .ic'), 'the icon in Your day').toBeGreaterThan(4.5);

    await nav(app, 'Calendar');
    await app.locator('.bar .seg button', { hasText: 'Agenda' }).click();
    await expect(app.locator('.ag-it', { hasText: 'No space one' })).toBeVisible();
    await settled(app);
    expect(await contrast(app, '.ag-it:has-text("No space one") .ic'), 'the icon in the agenda').toBeGreaterThan(4.5);
    await app.locator('.bar .seg button', { hasText: 'Week' }).click();
    const card = '.wk .ev:has-text("No space one")';
    await expect(app.locator(card).first()).toBeVisible();
    await settled(app);
    expect(await contrast(app, card), 'the event in the week').toBeGreaterThan(4.5);
  });
}

test('the title of a mail list is whole, and its buttons stay inside', async ({ app }) => {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.clock.runFor(1000);
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'What needs me' }).waitFor();
  for (const name of ['All inboxes', 'White Cloak Consulting inbox']) {
    for (const font of ['', 'Verdana, "DejaVu Sans", sans-serif']) {
      for (const width of [1500, 1280, 1100, 900, 760, 480]) {
        await app.setViewportSize({ width, height: 820 });
        await app.locator('.app').evaluate((el, font) => { (el as HTMLElement).style.fontFamily = font; }, font);
        const h2 = app.locator('.mlist-h h2');
        await h2.evaluate((el, [name, font]) => { el.textContent = name; (el as HTMLElement).style.fontFamily = font; }, [name, font]);
        await settled(app);
        const at = await app.evaluate(() => {
          const h = document.querySelector('.mlist-h h2')!, head = document.querySelector('.mlist-h')!.getBoundingClientRect();
          const text = document.createRange();
          text.selectNodeContents(h);
          const title = text.getBoundingClientRect();
          // Folders shows only in a narrow window, where the folder pane is a drawer.
          const buttons = [...document.querySelectorAll('.mlist-h .ttl button, .mlist-act button')].map((b) => b.getBoundingClientRect()).filter((b) => b.width > 0);
          return {
            cut: h.scrollWidth > h.clientWidth || h.scrollHeight > h.clientHeight + 1,
            over: buttons.some((b) => b.left < title.right && b.right > title.left && b.top < title.bottom && b.bottom > title.top),
            outside: buttons.some((b) => b.left < head.left || b.right > head.right) || title.right > head.right,
            count: buttons.length,
          };
        });
        expect(at, `${name}, ${width} px, ${font || 'the font of the app'}`).toEqual({ cut: false, over: false, outside: false, count: width > 1180 ? 4 : 5 });
      }
    }
  }
});

test('the link in the update window looks like a link', async ({ app }) => {
  await app.evaluate(() => {
    const w = globalThis as typeof globalThis & { __timestack: { update: object } };
    w.__timestack.update = { version: '9.9.9', notes: [], more: 0, changelog: 'https://github.com/apixelsnet/timestack/releases' };
  });
  const link = app.getByRole('dialog').getByRole('button', { name: 'See the full changelog' });
  await expect(link).toBeVisible();
  const css = await link.evaluate((el) => {
    const s = getComputedStyle(el), accent = document.createElement('i');
    accent.style.color = 'var(--accent)';
    document.body.append(accent);
    const color = getComputedStyle(accent).color;
    accent.remove();
    return { border: s.borderTopStyle === 'none' || s.borderTopWidth === '0px', back: s.backgroundColor, line: s.textDecorationLine, accent: s.color === color };
  });
  expect(css).toEqual({ border: true, back: 'rgba(0, 0, 0, 0)', line: 'underline', accent: true });
});
