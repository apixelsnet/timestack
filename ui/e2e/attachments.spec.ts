// Attachment preview (docs/features/19-attachments.md): images and PDFs open in the window.
import { test, expect, nav } from './fixtures';

test('an image or PDF attachment opens in the preview, and the arrows go through the others', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Your flight to Tokyo' }).click();
  await app.locator('.atts .att', { hasText: 'e-ticket.pdf' }).click();
  const box = app.getByRole('dialog', { name: 'e-ticket.pdf' });
  await expect(box).toContainText('1 of 2');
  await expect(box.locator('iframe')).toHaveAttribute('src', /^blob:/);
  await app.keyboard.press('ArrowRight');
  await expect(app.getByRole('dialog', { name: 'boarding-pass.png' })).toContainText('2 of 2');
  await expect(app.getByRole('dialog').locator('img')).toHaveAttribute('src', /^data:image\/png;base64,/);
  await app.getByRole('button', { name: 'Previous file' }).click();
  await expect(app.getByRole('dialog', { name: 'e-ticket.pdf' })).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(app.getByRole('dialog')).toHaveCount(0);
  // From the Attachments folder too; a file of another kind opens in its app, not here.
  await app.locator('.fold', { hasText: 'Attachments' }).click();
  await app.locator('.msg.file', { hasText: 'boarding-pass.png' }).click();
  await expect(app.getByRole('dialog', { name: 'boarding-pass.png' })).toBeVisible();
  await app.getByRole('dialog').getByRole('button', { name: 'Close' }).click();
  await app.locator('.msg.file', { hasText: 'q4.xlsx' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
});
