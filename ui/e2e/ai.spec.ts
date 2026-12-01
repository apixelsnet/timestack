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
  await app.getByRole('button', { name: 'Add key' }).click();
  await app.getByLabel('API key', { exact: true }).fill('sk-ant-sample');
  await app.getByRole('button', { name: 'Save key' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
  await expect(app.locator('.toast:not([inert])')).toContainText('The key is saved.');
  await app.getByRole('button', { name: 'Check connection' }).click();
  await expect(app.locator('.srow', { hasText: 'Check connection' })).toContainText('Claude Opus 5.5 answers.');
});

test('summarize shows what is sent first, then the summary; draft reply and dates are suggestions', async ({ app }) => {
  await turnOn(app);
  await app.getByRole('button', { name: 'Add key' }).click();
  await app.getByLabel('API key', { exact: true }).fill('sk-ant-sample');
  await app.getByRole('button', { name: 'Save key' }).click();
  await expect(app.getByRole('dialog')).toHaveCount(0);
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

test('Write with AI: / at the start of a line, what is sent shown first, the text put where the / was', async ({ app }) => {
  await turnOn(app);
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.clock.runFor(1000);
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await expect(app.locator('.ctools').getByRole('button', { name: 'Write with AI' })).toBeVisible();
  await app.locator('#cTo').fill('sam@example.com');
  await app.locator('#cSubj').fill('Lunch');
  await app.locator('#cBody').click();
  await app.keyboard.type('/');
  const ask = app.getByRole('group', { name: 'Write with AI' });
  await expect(ask).toBeVisible();
  await ask.getByLabel('What to write').fill('say Friday works and ask where to meet');
  await ask.getByLabel('What to write').press('Enter');
  const dlg = app.getByRole('dialog', { name: 'What “Write with AI” sends' });
  await expect(dlg).toContainText('Subject: Lunch');
  await expect(dlg).toContainText('Instruction: say Friday works and ask where to meet');
  await dlg.getByRole('button', { name: 'Send' }).click();
  await expect(app.locator('#cBody')).toContainText('Hi Sam,');
  await expect(app.locator('#cBody')).toContainText('Friday at 12:30 works for me. Shall we meet at [choose]?');
  await expect(app.locator('#cBody')).not.toContainText('/');
  await expect(ask).toHaveCount(0);
  // Esc leaves a typed / as it is.
  await app.keyboard.press('Enter');
  await app.keyboard.type('/');
  await expect(ask).toBeVisible();
  await ask.getByLabel('What to write').press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(app.locator('#cBody')).toContainText('/');
  await expect(app.locator('.compose')).toBeVisible();
});

test('suggestions while writing: off until switched on, gray after the cursor, Tab takes them', async ({ app }) => {
  await turnOn(app);
  await app.getByLabel('AI provider').selectOption('ollama');
  await app.clock.runFor(1000);
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cBody').click();
  await app.keyboard.type('Thank you for ');
  await app.clock.runFor(1500);
  await expect(app.locator('.cbody .ghost')).toHaveCount(0);
  await app.getByRole('button', { name: 'Discard' }).click();

  await nav(app, 'Settings');
  await app.getByLabel('Suggest as I write', { exact: true }).check();
  await app.clock.runFor(1000);
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cBody').click();
  await app.keyboard.type('Thank you for ');
  await app.clock.runFor(800);
  await expect(app.locator('.cbody .ghost')).toContainText('your quick reply.');
  await app.keyboard.press('Tab');
  await expect(app.locator('.cbody .ghost')).toHaveCount(0);
  await expect(app.locator('#cBody')).toHaveText('Thank you for your quick reply.');
  // Typing drops a suggestion; it is never sent with the email.
  await app.keyboard.type(' See you ');
  await app.clock.runFor(800);
  await expect(app.locator('.cbody .ghost')).toContainText('on Friday.');
  await app.keyboard.type('s');
  await expect(app.locator('.cbody .ghost')).toHaveCount(0);
  await expect(app.locator('#cBody')).toHaveText('Thank you for your quick reply. See you s');
  await app.getByRole('button', { name: 'Discard' }).click();
  await expect(app.locator('form.compose')).toHaveCount(0);

  // An empty reply offers how to begin, from the email it answers (Suggest how to begin, on at first).
  // The first time, Tab shows what it sends; after that the opening comes on its own.
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.keyboard.press('r');
  await app.clock.runFor(800);
  await expect(app.locator('.cbody .ghost')).toContainText('Suggest how to begin');
  await app.keyboard.press('Tab');
  const sends = app.getByRole('dialog', { name: 'What “Suggest how to begin” sends' });
  await expect(sends).toContainText('The email is empty so far.');
  await expect(sends).toContainText('Lunch on Friday?');
  await sends.getByRole('button', { name: 'Send' }).click();
  await expect(app.locator('.cbody .ghost')).toContainText('Hi Sam, thanks for asking. Friday works for me.');
  await app.keyboard.press('Tab');
  await expect(app.locator('.cbody .ghost')).toHaveCount(0);
  await expect(app.locator('#cBody')).toContainText('Hi Sam, thanks for asking. Friday works for me.');
  await app.getByRole('button', { name: 'Discard' }).click();
  await expect(app.locator('form.compose')).toHaveCount(0);
  await app.keyboard.press('r');
  await app.clock.runFor(800);
  await expect(app.locator('.cbody .ghost')).toContainText('Hi Sam, thanks for asking.');
  await app.getByRole('button', { name: 'Discard' }).click();
  await expect(app.locator('form.compose')).toHaveCount(0);

  // Turned off, an empty reply stays empty.
  await nav(app, 'Settings');
  await app.getByLabel('Suggest how to begin').uncheck();
  await nav(app, 'Mail');
  await app.locator('.msg', { hasText: 'Lunch on Friday?' }).click();
  await app.keyboard.press('r');
  await app.clock.runFor(800);
  await expect(app.locator('.cbody .ghost')).toHaveCount(0);
});
