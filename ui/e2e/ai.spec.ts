import { test, expect, nav } from './fixtures';

async function turnOn(app: import('@playwright/test').Page) {
  await nav(app, 'Settings');
  await app.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
  await app.getByLabel('AI features').check();
  await app.clock.runFor(1000);
}

test('AI stays off until turned on and a key is set; Check connection answers', async ({ app }) => {
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await expect(app.getByRole('button', { name: 'Summarize' })).toHaveCount(0);
  await turnOn(app);
  await app.getByRole('button', { name: 'Check connection' }).click();
  await expect(app.locator('.srow', { hasText: 'Check connection' })).toContainText('Add an API key in Settings › AI first.');
  await app.getByLabel('API key', { exact: true }).fill('sk-ant-sample');
  await app.getByLabel('API key', { exact: true }).press('Tab');
  await expect(app.locator('.toast:not([inert])')).toContainText('The key is saved in Windows Credential Manager.');
  await app.getByRole('button', { name: 'Check connection' }).click();
  await expect(app.locator('.srow', { hasText: 'Check connection' })).toContainText('Connected: Claude Opus 5.5 answers.');
});

test('summarize shows what is sent first, then the summary; draft reply and dates are suggestions', async ({ app }) => {
  await turnOn(app);
  await app.getByLabel('API key', { exact: true }).fill('sk-ant-sample');
  await app.getByLabel('API key', { exact: true }).press('Tab');
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.getByRole('button', { name: 'Summarize' }).click();
  const dlg = app.getByRole('dialog', { name: 'What “Summarize” sends' });
  await expect(dlg).toContainText('Subject: Lunch on Friday?');
  await dlg.getByRole('button', { name: 'Send' }).click();
  await expect(app.locator('.aibox')).toContainText('asks for an answer by Friday');
  await app.getByRole('button', { name: 'Summarize' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await app.getByRole('button', { name: 'Draft reply' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Send' }).click();
  await expect(app.locator('#cSubj')).toHaveValue('Re: Lunch on Friday?');
  await expect(app.locator('#cBody')).toContainText('Friday works for me; [choose] a time.');
  await app.getByRole('button', { name: 'Discard' }).click();
  await app.getByRole('button', { name: 'Find dates' }).click();
  await app.getByRole('dialog').getByRole('button', { name: 'Send' }).click();
  await app.locator('.aifound').getByRole('button', { name: 'Add to calendar' }).click();
  await expect(app.locator('.toast:not([inert])').last()).toContainText('Added “Lunch on Friday?” to your calendar.');
});

test('ask about your plans and the brief, and the MCP server switch', async ({ app }) => {
  await turnOn(app);
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.getByLabel('Show what will be sent').uncheck();
  await app.getByLabel('Local MCP server', { exact: true }).check();
  await app.clock.runFor(1000);
  await expect(app.locator('.mcpcfg')).toContainText('"args": [');
  await expect(app.locator('.mcpcfg')).toContainText('timestack.exe');
  await nav(app, 'Today');
  await app.getByLabel('Question about your plans').fill('When am I free on Thursday?');
  await app.getByRole('button', { name: 'Ask', exact: true }).click();
  await expect(app.locator('.aiask .answer')).toHaveText('You are free on Thursday afternoon after 14:00.');
  await app.getByRole('button', { name: 'Write my brief' }).click();
  await expect(app.locator('.aiask .answer')).toContainText('design review at 13:00');
});
