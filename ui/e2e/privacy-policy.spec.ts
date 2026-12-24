import { test, expect, settings } from './fixtures';

// The privacy policy is one click away where accounts are added and in About (docs/features/46-website.md).

const POLICY = 'https://timestack.apixels.net/privacy/';

test('the privacy policy opens from About and from the window that adds an account', async ({ app }) => {
  await app.evaluate(() => {
    const w = window as unknown as { opened: string[] };
    w.opened = [];
    window.open = (url?: string | URL) => { w.opened.push(String(url)); return null; };
  });
  const opened = () => app.evaluate(() => (window as unknown as { opened: string[] }).opened);
  await settings(app, 'About');
  await app.locator('.sbody').getByRole('button', { name: 'Privacy policy' }).click();
  await expect.poll(opened).toEqual([POLICY]);

  await settings(app, 'Accounts');
  await app.getByRole('button', { name: 'Add account' }).click();
  const box = app.getByRole('dialog');
  await expect(box.locator('.modal-h p')).toContainText('on this PC. Privacy policy');
  await box.getByRole('button', { name: 'Privacy policy' }).click();
  await expect.poll(opened).toEqual([POLICY, POLICY]);
  // Also right before the sign-in, and the window stays open.
  await box.getByRole('button', { name: /^Google/ }).click();
  await expect(box.getByRole('button', { name: /^Sign in with/ })).toBeVisible();
  await box.getByRole('button', { name: 'Privacy policy' }).click();
  await expect.poll(opened).toEqual([POLICY, POLICY, POLICY]);
  await box.getByRole('button', { name: 'Back' }).click();
  await box.getByRole('button', { name: /^A calendar file/ }).click();
  await expect(box.getByRole('button', { name: 'Privacy policy' })).toHaveCount(0);
});
