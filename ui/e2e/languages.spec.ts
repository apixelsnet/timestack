// Languages of the window: the Language setting, the AI-translation notice with the English beside it,
// the report link that opens a GitHub form (nothing sent from the app), right-to-left for Arabic, and the
// notice shown once on the first start in a translated language (docs/features/13-accessibility-and-language.md).
import type { Page } from '@playwright/test';
import { test, expect, nav, settings } from './fixtures';

const KEY = 'timestack-sample-v6';
const ISSUE = 'https://github.com/apixelsnet/timestack/issues/new?template=6-translation.yml';

/** Keeps the URLs the app asks to open, instead of opening them. */
async function catchOpened(app: Page) {
  await app.evaluate(() => {
    const w = window as unknown as { opened: string[] };
    w.opened = [];
    window.open = (url?: string | URL) => { w.opened.push(String(url)); return null; };
  });
  return () => app.evaluate(() => (window as unknown as { opened: string[] }).opened);
}
const language = (app: Page) => app.locator('.sbody').getByRole('combobox', { name: /^(Language|Sprache|اللغة|语言)$/ });

test('Language shows the window in German at once, with the notice, the English and the report link', async ({ app }) => {
  const opened = await catchOpened(app);
  await settings(app, 'Language and time');
  await expect(language(app).locator('option').first()).toHaveText('Windows language (English (United States))');
  await expect(language(app).locator('option', { hasText: 'Deutsch' })).toHaveText('Deutsch · German · Preview');
  await expect(app.locator('.langnote')).toHaveCount(0);
  await language(app).selectOption('de');

  await expect(app.locator('html')).toHaveAttribute('lang', 'de');
  await expect(app.locator('.sbody > h2')).toHaveText('Sprache und Zeit');
  await expect(app.locator('.rail .nav', { hasText: 'Kalender' })).toBeVisible();
  const note = app.locator('.langnote');
  await expect(note).toContainText('Diese Übersetzung wurde mithilfe von KI erstellt und kann Fehler enthalten.');
  await expect(note.locator('[lang="en-US"]')).toHaveText('This translation was made with the help of AI and may contain mistakes. English (United States) is the original.');
  await note.getByRole('button', { name: 'Übersetzungsfehler melden' }).click();
  await expect.poll(opened).toEqual([`${ISSUE}&language=German%20(de)&page=Settings%20%E2%80%BA%20Language%20and%20time`]);

  // Chosen in Settings, the notice is already seen: no dialog on the next start.
  await expect.poll(() => app.evaluate((k) => JSON.parse(localStorage.getItem(k) ?? '{}').settings?.langNoticeSeen, KEY)).toEqual(['de']);
  await app.reload();
  await expect(app.locator('.rail .nav', { hasText: 'Kalender' })).toBeVisible();
  await expect(app.getByRole('dialog')).toHaveCount(0);

  // Back to Windows' language, which is English here.
  await app.locator('.rail .nav', { hasText: 'Einstellungen' }).click();
  await app.locator('.snav button', { hasText: 'Sprache und Zeit' }).click();
  await language(app).selectOption('system');
  await expect(app.locator('html')).toHaveAttribute('lang', 'en-US');
  await expect(app.locator('.sbody > h2')).toHaveText('Language and time');
  await expect(app.locator('.langnote')).toHaveCount(0);
});

test('Arabic turns the window right to left', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('ar');
  await expect(app.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(app.locator('html')).toHaveAttribute('lang', 'ar');
  await expect(app.locator('.sbody > h2')).toHaveText('اللغة والوقت');
  // The rail is at the start of the line, which is now the right side.
  const width = app.viewportSize()?.width ?? 0;
  const rail = await app.locator('.rail').boundingBox();
  expect(rail && rail.x > width / 2).toBe(true);
  await language(app).selectOption('en-US');
  await expect(app.locator('html')).toHaveAttribute('dir', 'ltr');
  const back = await app.locator('.rail').boundingBox();
  expect(back && back.x < width / 2).toBe(true);
});

test('the first start in a translated language shows the notice once', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('fr');
  await expect(app.locator('html')).toHaveAttribute('lang', 'fr');
  // As if French had come from Windows: not seen yet.
  await app.clock.runFor(1000);
  await app.evaluate((k) => {
    const db = JSON.parse(localStorage.getItem(k) ?? 'null');
    if (!db) throw new Error('no sample data kept');
    db.settings.langNoticeSeen = [];
    localStorage.setItem(k, JSON.stringify(db));
  }, KEY);
  await app.reload();
  const box = app.getByRole('dialog', { name: 'TimeStack en Français' });
  await expect(box).toBeVisible();
  await expect(box).toContainText('Cette traduction a été réalisée avec l’aide de l’IA');
  await expect(box.locator('[lang="en-US"]')).toContainText('English (United States) is the original.');
  const opened = await catchOpened(app);
  await box.getByRole('button', { name: 'Signaler un problème de traduction' }).click();
  await expect.poll(opened).toEqual([`${ISSUE}&language=French%20(fr)&page=First%20start`]);
  await box.getByRole('button', { name: 'OK' }).click();
  await expect(box).toBeHidden();
  await expect.poll(() => app.evaluate((k) => JSON.parse(localStorage.getItem(k) ?? '{}').settings?.langNoticeSeen, KEY)).toEqual(['fr']);
  await app.reload();
  await expect(app.locator('.rail .nav', { hasText: 'Calendrier' })).toBeVisible();
  await expect(box).toHaveCount(0);
});

test('the palette and About open the report form with the page', async ({ app }) => {
  const opened = await catchOpened(app);
  await nav(app, 'Mail');
  await app.keyboard.press('Control+K');
  const palette = app.getByRole('dialog', { name: 'Search or run a command' });
  await palette.getByRole('combobox').fill('translation');
  await palette.getByRole('option', { name: /Report a translation problem/ }).click();
  await settings(app, 'About');
  await app.locator('.sbody').getByRole('button', { name: 'Report', exact: true }).click();
  await expect.poll(opened).toEqual([
    `${ISSUE}&language=English%20(United%20States)%20(en-US)&page=Mail`,
    `${ISSUE}&language=English%20(United%20States)%20(en-US)&page=Settings%20%E2%80%BA%20About`,
  ]);
});

test('plurals follow the rules of each language', async ({ app }) => {
  const forms = await app.evaluate(async () => {
    const i18n = await import('/src/lib/i18n.svelte.ts');
    const out: string[] = [];
    for (const lang of ['de', 'ja', 'ar', 'it', 'nl', 'ko', 'zh-CN']) {
      await i18n.setLanguage(lang);
      out.push([1, 2, 5, 11].map((n) => i18n.trn(n, '{n} email', '{n} emails')).join(' | '));
    }
    await i18n.setLanguage('en-US');
    return out;
  });
  expect(forms).toEqual([
    '1 E-Mail | 2 E-Mails | 5 E-Mails | 11 E-Mails',
    '1 件のメール | 2 件のメール | 5 件のメール | 11 件のメール',
    'رسالة واحدة | رسالتان | 5 رسائل | 11 رسالة',
    '1 email | 2 email | 5 email | 11 email',
    '1 e-mail | 2 e-mails | 5 e-mails | 11 e-mails',
    '메일 1개 | 메일 2개 | 메일 5개 | 메일 11개',
    '1 封邮件 | 2 封邮件 | 5 封邮件 | 11 封邮件',
  ]);
});

test('Windows languages pick Italian, Dutch, Korean and Simplified Chinese, but Traditional Chinese goes on to the next', async ({ app }) => {
  const picked = await app.evaluate(async () => {
    const { resolveLanguage } = await import('/src/lib/i18n.svelte.ts');
    return [['it-CH'], ['nl-BE'], ['ko-KR', 'ja-JP'], ['zh-Hans-CN'], ['zh-SG'], ['zh-TW', 'ja-JP'], ['zh-Hant-HK'], ['zh-MO', 'de-DE']].map((l) => resolveLanguage('system', l));
  });
  expect(picked).toEqual(['it', 'nl', 'ko', 'zh-CN', 'zh-CN', 'ja', 'en-US', 'de']);
});

test('Chinese and Korean show the window in their own script', async ({ app }) => {
  await settings(app, 'Language and time');
  await expect(language(app).locator('option', { hasText: '中文（简体）' })).toHaveText('中文（简体） · Chinese (Simplified) · Preview');
  await language(app).selectOption('zh-CN');
  await expect(app.locator('html')).toHaveAttribute('lang', 'zh-CN');
  await expect(app.locator('.sbody > h2')).toHaveText('语言和时间');
  await expect(app.locator('.rail .nav', { hasText: '日历' })).toBeVisible();
  await expect(app.locator('.langnote')).toContainText('此翻译借助 AI 完成，可能有错误。');
  await language(app).selectOption('ko');
  await expect(app.locator('html')).toHaveAttribute('lang', 'ko');
  await expect(app.locator('.sbody > h2')).toHaveText('언어 및 시간');
  await expect(app.locator('.rail .nav', { hasText: '캘린더' })).toBeVisible();
});

test('Today, Calendar and repeat rules follow the language, with its own day and month names', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('de');
  await app.locator('.rail .nav', { hasText: 'Heute' }).click();
  const today = await app.evaluate(() => new Date().toLocaleDateString('de', { weekday: 'long', month: 'long', day: 'numeric' }));
  await expect(app.locator('.todaypage h2').first()).toHaveText(today);
  await app.locator('.rail .nav', { hasText: 'Kalender' }).click();
  await expect(app.getByRole('group', { name: 'Ansicht' }).getByRole('button')).toHaveText(['Tag', 'Woche', 'Monat', 'Agenda']);
  const rules = await app.evaluate(async () => {
    const recur = await import('/src/lib/recur.ts');
    return [recur.describeRule('FREQ=WEEKLY;BYDAY=MO,WE'), recur.describeRule('FREQ=DAILY;COUNT=3')];
  });
  expect(rules).toEqual(['Jede Woche am Montag, Mittwoch', 'Jeden Tag, 3-mal']);
});

test('Mail and Contacts follow the language', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('de');
  await app.locator('.rail .nav', { hasText: 'Mail' }).first().click();
  await expect(app.getByRole('button', { name: 'Neue E-Mail' })).toBeVisible();
  await expect(app.getByPlaceholder(/^Alle E-Mails durchsuchen/)).toBeVisible();
  await expect(app.getByRole('button', { name: 'Alle als gelesen markieren' })).toBeVisible();
  await expect(app.getByRole('complementary', { name: 'Ordner' }).first()).toBeAttached();
  await app.locator('.rail .nav', { hasText: 'Kontakte' }).click();
  await expect(app.getByRole('button', { name: 'Neu', exact: true })).toBeVisible();
  await expect(app.getByRole('textbox', { name: 'Kontakte durchsuchen' })).toBeVisible();
});

test('the Settings pages follow the language, and stored choices stay as they were', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('de');
  await app.locator('.snav button', { hasText: 'Benachrichtigungen' }).click();
  await expect(app.locator('.sbody > h2')).toHaveText('Benachrichtigungen');
  const reminders = app.getByRole('combobox', { name: 'Terminerinnerungen' });
  await expect(reminders).toBeVisible();
  await expect(reminders.locator('option', { hasText: '10 Minuten vorher' })).toHaveCount(1);
  await app.locator('.snav button', { hasText: 'Konten' }).click();
  await expect(app.getByRole('heading', { name: 'Verbundene Konten' })).toBeVisible();
  await app.locator('.snav button', { hasText: 'Mail' }).click();
  const markRead = app.getByRole('combobox', { name: 'Als gelesen markieren' });
  await markRead.selectOption({ label: 'Nie' });
  // The label is German, the stored value stays the English key.
  await expect.poll(() => app.evaluate((k) => JSON.parse(localStorage.getItem(k) ?? '{}').settings?.markRead, KEY)).toBe('Never');
  await markRead.selectOption({ label: 'Beim Öffnen' });
});

test('dialogs and notices follow the language', async ({ app }) => {
  await settings(app, 'Language and time');
  await language(app).selectOption('de');
  await app.locator('.rail .nav', { hasText: 'Heute' }).click();
  await app.keyboard.press('n');
  await app.locator('#pin').fill('Coffee with Ana fri 3pm 45m #life');
  await app.keyboard.press('Enter');
  const toast = app.locator('.toast:not([inert])');
  await expect(toast).toContainText(/„Coffee with Ana“ am .*27.* hinzugefügt\./);
  await toast.getByRole('button', { name: 'Anzeigen' }).click();
  await expect(app.locator('.detail h4')).toHaveText('Coffee with Ana');
});

test('Date format orders short dates, and the 12-hour clock writes AM and PM in the language', async ({ app }) => {
  await settings(app, 'Language and time');
  const order = app.getByRole('combobox', { name: 'Date format' });
  await expect(order.locator('option')).toHaveText(['Tue, Nov 24', 'Tue 24 Nov', 'Tue 2026-11-24']);
  await order.selectOption('eu');
  await app.keyboard.press('n');
  await app.locator('#pin').fill('Coffee with Ana fri 3pm 45m #life');
  await app.keyboard.press('Enter');
  await expect(app.locator('.toast:not([inert])')).toContainText('Added “Coffee with Ana” on Fri 27 Nov.');
  await app.locator('.sbody .seg button', { hasText: '12-hour' }).click();
  await language(app).selectOption('ja');
  await app.locator('.rail .nav', { hasText: '今日' }).click();
  await expect(app.locator('.next .w')).toContainText(/午前|午後/);
});

test.describe('on a PC whose Windows language is German', () => {
  test.use({ locale: 'de-DE' });

  test('TimeStack starts in German, and Settings › Language can choose another and go back', async ({ app }) => {
    await expect(app.locator('html')).toHaveAttribute('lang', 'de');
    await expect(app.locator('.rail .nav', { hasText: 'Kalender' })).toBeVisible();
    // The first start in a translated language says so once.
    await app.getByRole('dialog', { name: 'TimeStack auf Deutsch' }).getByRole('button', { name: 'OK' }).click();
    await app.locator('.rail .nav', { hasText: 'Einstellungen' }).click();
    await app.locator('.snav button', { hasText: 'Sprache und Zeit' }).click();
    await expect(language(app)).toHaveValue('system');
    await expect(language(app).locator('option[value="system"]')).toHaveText('Windows-Sprache (Deutsch)');
    await language(app).selectOption('en-US');
    await expect(app.locator('html')).toHaveAttribute('lang', 'en-US');
    await expect(app.locator('.rail .nav', { hasText: 'Calendar' })).toBeVisible();
    await language(app).selectOption('system');
    await expect(app.locator('html')).toHaveAttribute('lang', 'de');
  });
});
