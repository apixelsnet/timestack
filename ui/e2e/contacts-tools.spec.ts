import { test, expect, nav, settings, subpage } from './fixtures';
import type { Page } from '@playwright/test';

// Contacts, birthdays, follow-ups, templates, signatures, meeting links, travel time, world clocks and
// encrypted email against the sample backend (docs/features/38-43).

const db = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('timestack-sample-v5') ?? '{}'));

test('contacts: list, add, edit, check, delete with undo, import and export', async ({ app }) => {
  await app.locator('.rail .nav', { hasText: 'Contacts' }).click();
  await expect(app.locator('.prow')).toHaveCount(2);
  // Favorites first; a person with a key shows a lock.
  await expect(app.locator('.prow').first()).toContainText('Sam Lee');
  await expect(app.locator('.prow', { hasText: 'Priya Shah' }).locator('[title="Has an encryption key"]')).toBeVisible();

  await app.getByRole('button', { name: 'New', exact: true }).click();
  await app.getByLabel('Name', { exact: true }).fill('Jordan Blake');
  await app.getByLabel('Email 1').fill('Jordan@Contoso.com');
  await app.getByLabel('Web page 1').fill('javascript:alert(1)');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.pfoot .err-text')).toContainText('is not a web address starting with https://');
  await app.getByLabel('Web page 1').fill('https://jordan.example');
  await app.getByLabel('Birthday').fill('1991-12-02');
  await app.getByLabel('Year unknown').check();
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Saved Jordan Blake.');
  await expect(app.locator('.pcard h3')).toHaveText('Jordan Blake');
  await expect(app.locator('.pcard')).toContainText('jordan@contoso.com');
  await expect(app.locator('.pcard')).toContainText('December 2');
  await expect(app.locator('.pcard')).not.toContainText('1991');

  await app.getByRole('button', { name: 'Edit' }).click();
  await app.getByLabel('Company').fill('Contoso');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.prow', { hasText: 'Jordan Blake' })).toContainText('jordan@contoso.com');

  await app.getByRole('button', { name: 'Delete' }).click();
  await expect(app.locator('.prow', { hasText: 'Jordan Blake' })).toHaveCount(0);
  await app.locator('.toast button', { hasText: 'Undo' }).click();
  await expect(app.locator('.prow', { hasText: 'Jordan Blake' })).toHaveCount(1);

  const vcf = 'BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Kim Park\r\nEMAIL:kim@contoso.com\r\nBDAY:1985-11-30\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nFN:Sam\r\nEMAIL:sam@example.com\r\nORG:Lee Design\r\nEND:VCARD\r\n';
  await app.locator('input[type=file][accept*=".vcf"]').setInputFiles({ name: 'people.vcf', mimeType: 'text/vcard', buffer: Buffer.from(vcf) });
  await expect(app.locator('.toast:not([inert])')).toContainText('Added 1 person, filled in 1.');
  await expect(app.locator('.prow', { hasText: 'Kim Park' })).toHaveCount(1);
  await app.getByRole('button', { name: 'Export .vcf' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('to your Downloads folder');
});

test('birthdays show on the read-only Birthdays calendar and open the person', async ({ app }) => {
  await nav(app, 'Calendar');
  // Sam Lee was born in 1990; the sample puts the birthday two days from today.
  const bday = app.locator('.ev', { hasText: 'Sam Lee turns 36' });
  await expect(bday).toBeVisible();
  await bday.click();
  await expect(app.locator('.detail')).toContainText('Birthdays come from Contacts.');
  await expect(app.locator('.detail').getByRole('button', { name: 'Edit' })).toHaveCount(0);
  await expect(app.locator('.calside')).toContainText('Birthdays');
  await app.locator('.detail').getByRole('button', { name: 'Open in Contacts' }).click();
  await expect(app.locator('.pcard h3')).toHaveText('Sam Lee');
});

test('new email suggests people, fills in templates and adds the signature, header and footer', async ({ app }) => {
  // A template and a signature profile with a header and footer.
  await subpage(app, 'Mail', 'Templates');
  await app.getByRole('button', { name: 'New template' }).click();
  const box = app.getByRole('dialog');
  await box.getByLabel('Name').fill('Thanks');
  await box.getByLabel('Text').fill('Hi {first name},\n\nThank you, {first name}.\n\n{my name}');
  await box.getByRole('button', { name: 'Create template' }).click();
  await expect(box).toHaveCount(0);
  await subpage(app, 'Mail', 'Names and signatures');
  await app.getByRole('button', { name: 'New signature' }).click();
  await expect(app.locator('.sbody > h2')).toHaveText('Edit signature');
  await expect(app.locator('.snav [aria-current=true]')).toHaveText('Mail');
  await expect(app.getByRole('button', { name: 'Back to Names and signatures' })).toBeFocused();
  const ed = app.locator('.sbody');
  await ed.getByLabel('Name', { exact: true }).fill('Ana Silva');
  await ed.getByLabel('Name', { exact: true }).blur();
  await ed.getByLabel('Job title').fill('Product lead');
  await ed.getByLabel('Job title').blur();
  await ed.getByLabel('Header, above your message').fill('Confidential');
  await ed.getByLabel('Header, above your message').blur();
  await ed.getByLabel('Footer, below the signature').fill('Office hours: 9 to 5');
  await ed.getByLabel('Footer, below the signature').blur();
  await expect(ed.locator('.pv iframe').contentFrame().locator('body')).toContainText('Product lead');
  await app.getByRole('button', { name: 'Back to Names and signatures' }).click();
  await expect(app.getByRole('button', { name: 'More for Work' })).toBeFocused();
  // With two mailboxes, nothing is chosen for an address until you choose it.
  await expect(app.getByLabel('Signature for new email from ana@contoso.com')).toHaveValue('');
  await app.getByLabel('Signature for new email from ana@contoso.com').selectOption({ label: 'Work' });

  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cFrom').selectOption({ label: 'Contoso · ana@contoso.com' });
  const body = app.locator('#cBody');
  await expect(body).toContainText('Confidential');
  await expect(body).toContainText('Ana Silva');
  await expect(body).toContainText('Office hours: 9 to 5');
  // Suggestions from Contacts and from mail; Enter takes the first.
  await app.locator('#cTo').fill('pri');
  await expect(app.locator('.sug').first()).toContainText('Priya Shah');
  await app.locator('#cTo').press('Enter');
  await expect(app.locator('#cTo')).toHaveValue('Priya Shah <priya@contoso.com>, ');
  // The template, with the first name filled in.
  await body.click();
  await app.getByRole('button', { name: 'Templates' }).click();
  await app.getByRole('menuitem', { name: 'Thanks' }).click();
  await expect(body).toContainText('Thank you, Priya.');
  // No signature: the header, signature and footer go.
  await app.getByLabel('Signature', { exact: true }).selectOption({ label: 'No signature' });
  await expect(body).not.toContainText('Ana Silva');
  await expect(body).not.toContainText('Confidential');
  await app.getByLabel('Signature', { exact: true }).selectOption({ label: 'Work' });
  await expect(body).toContainText('Ana Silva');
  // Another address without a signature: the work details go, never sent from it.
  await app.locator('#cFrom').selectOption({ label: 'Personal · ana@example.com' });
  await expect(body).not.toContainText('Ana Silva');
  await expect(body).not.toContainText('Office hours');
  await app.locator('#cFrom').selectOption({ label: 'Contoso · ana@contoso.com' });
  await expect(body).toContainText('Ana Silva');
  await app.locator('#cSubj').fill('Thanks');
  await app.locator('form.compose').getByRole('button', { name: 'Send', exact: true }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Sending');
  // What is sent carries no marks of the app.
  const out = await db(app);
  const html = JSON.parse(out.outbox.at(-1).draft).html as string;
  expect(html).toContain('Ana Silva');
  expect(html).not.toContain('data-ts');
});

test('remind me if no reply: the email waits for a reply, then is due', async ({ app }) => {
  await nav(app, 'Mail');
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cTo').fill('kim@contoso.com');
  await app.locator('#cSubj').fill('Slide 3');
  await app.locator('#cBody').click();
  await app.keyboard.type('Did you get a chance to look?');
  await app.getByRole('button', { name: 'Remind me if no reply' }).click();
  await app.getByRole('menuitemradio', { name: 'In 2 days' }).click();
  await expect(app.getByRole('button', { name: 'Remind me if no reply: 2 days' })).toBeVisible();
  await app.locator('form.compose').getByRole('button', { name: 'Send', exact: true }).click();
  await app.locator('.fold', { hasText: 'Waiting for reply' }).click();
  await expect(app.locator('.frow', { hasText: 'Slide 3' })).toContainText('Reminds you on');
  // Two days later with no reply, it is due.
  await app.clock.fastForward('50:00:00');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await app.locator('.fold', { hasText: 'Waiting for reply' }).click();
  await expect(app.locator('.frow', { hasText: 'Slide 3' })).toContainText('No reply yet');
  await expect(app.locator('.fold', { hasText: 'Waiting for reply' }).locator('small')).toHaveText('1');
  await app.locator('.frow', { hasText: 'Slide 3' }).getByRole('button', { name: 'Write a follow-up' }).click();
  await expect(app.locator('#cSubj')).toHaveValue('Re: Slide 3');
  await app.getByRole('button', { name: 'Discard' }).click();
  await app.locator('.frow', { hasText: 'Slide 3' }).getByRole('button', { name: 'Done' }).click();
  await expect(app.locator('.frow', { hasText: 'Slide 3' })).toHaveCount(0);
});

test('meeting links show Join, and travel time is kept free before an event', async ({ app }) => {
  // 1:1 with Priya is the next event; Details opens it in the calendar.
  await app.locator('.next').getByRole('button', { name: 'Details' }).click();
  await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await app.locator('#ed-link').fill('javascript:alert(1)');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.modal-f .err-text')).toHaveText('The meeting link must be one web address starting with https://.');
  await app.getByRole('button', { name: 'Add a link' }).click();
  await app.getByRole('menuitem', { name: /Jitsi Meet/ }).click();
  await expect(app.locator('#ed-link')).toHaveValue(/^https:\/\/meet\.jit\.si\/TimeStack-[a-z0-9]{16}$/);
  await app.locator('#ed-travel').selectOption('30');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.detail').getByRole('button', { name: 'Join Jitsi Meet' })).toBeVisible();
  await expect(app.locator('.detail')).toContainText('leave at 10:30');
  // Today: the next event offers Join and when to leave.
  await nav(app, 'Today');
  await expect(app.locator('.next')).toContainText('leave at 10:30');
  await expect(app.locator('.next').getByRole('button', { name: 'Join Jitsi Meet' })).toBeVisible();
  // A Zoom link in the place is found too.
  await nav(app, 'Calendar');
  await app.locator('.ev', { hasText: 'Lunch with Sam' }).click();
  await app.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await app.locator('#ed-where').fill('Zoom https://us02web.zoom.us/j/123?pwd=x');
  await app.locator('#ed-travel').selectOption('15');
  await app.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await expect(app.locator('.detail').getByRole('button', { name: 'Join Zoom' })).toBeVisible();
  // The travel time shows as a block before the event in the week.
  await expect(app.locator('.travelblk', { hasText: '15 min' })).toBeVisible();
});

test('world clocks on Today and a second time zone from every zone', async ({ app }) => {
  await settings(app, 'Calendar');
  await subpage(app, 'Calendar', 'World clock');
  await app.getByRole('button', { name: 'Add clock' }).click();
  await app.getByLabel('Find a time zone').fill('tok*');
  await app.getByLabel('Find a time zone').fill('tokyo');
  await app.getByLabel('Clock time zone').selectOption('Asia/Tokyo');
  await app.getByLabel('Clock name').fill('Tokyo office');
  await app.getByRole('dialog').getByRole('button', { name: 'Add clock' }).click();
  await expect(app.locator('.srow', { hasText: 'Tokyo office' })).toBeVisible();
  await settings(app, 'Calendar');
  await expect(app.getByLabel('Second time zone')).toBeVisible();
  expect(await app.getByLabel('Second time zone').locator('option').count()).toBeGreaterThan(100);
  await app.getByLabel('Second time zone').selectOption('Asia/Tokyo');
  await nav(app, 'Today');
  const clock = app.locator('.clock', { hasText: 'Tokyo office' });
  await expect(clock).toBeVisible();
  await expect(clock.locator('small')).toHaveText(/Today|Tomorrow/);
});

test('encrypted email: make a key, encrypt to someone with a key, open encrypted mail', async ({ app }) => {
  // Before there is a key, an encrypted email says how to read it, and AI is not offered for it.
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  const enc = app.locator('.msg', { hasText: 'Encrypted email' }).first();
  await expect(enc.locator('.pill', { hasText: 'Encrypted' })).toBeVisible();
  await enc.click();
  await expect(app.locator('.banner.secure')).toContainText('This email could not be opened');

  await subpage(app, 'Mail', 'Encryption');
  await expect(app.locator('.emptylist')).toContainText('No keys yet');
  await app.getByRole('button', { name: 'Create key' }).click();
  const box = app.getByRole('dialog');
  await box.getByLabel('Address for the new key').selectOption('ana@contoso.com');
  await box.getByRole('button', { name: 'Create key' }).click();
  await expect(app.locator('.toast:not([inert])')).toContainText('Created a key for ana@contoso.com');
  await expect(app.locator('.srow', { hasText: 'Fingerprint' })).toContainText('ana@contoso.com');
  // A copy needs a passphrase of 8 characters.
  await expect(box).toHaveCount(0);
  await app.getByRole('button', { name: 'More for the key for ana@contoso.com' }).click();
  await app.getByRole('menuitem', { name: 'Save a copy' }).click();
  const save = box.getByRole('button', { name: 'Save copy' });
  await box.getByLabel('Passphrase', { exact: true }).fill('short');
  await box.getByLabel('Repeat the passphrase').fill('short');
  await expect(save).toBeDisabled();
  await box.getByLabel('Passphrase', { exact: true }).fill('correct horse');
  await box.getByLabel('Repeat the passphrase').fill('correct house');
  await expect(box.getByRole('alert')).toHaveText('This is not the same.');
  await expect(save).toBeDisabled();
  await box.getByLabel('Repeat the passphrase').fill('correct horse');
  await save.click();
  await expect(app.locator('.toast:not([inert])')).toContainText('locked with your passphrase');

  // Now the encrypted email opens, with its real subject.
  await nav(app, 'Mail');
  await app.locator('.fold', { hasText: 'Archive' }).click();
  await app.locator('.msg', { hasText: 'Encrypted email' }).first().click();
  await expect(app.locator('.mread h2')).toHaveText('Salary bands for next year');
  await expect(app.locator('.banner.secure')).toContainText('Encrypted and signed by the sender');

  // Encrypt: on for someone with a key, not for someone without one.
  await app.getByRole('button', { name: 'New mail' }).click();
  await app.locator('#cFrom').selectOption({ label: 'Contoso · ana@contoso.com' });
  await app.locator('#cTo').fill('alex.rivera@newmail.example');
  await expect(app.getByRole('button', { name: 'Encrypt', exact: true })).toBeDisabled();
  await app.locator('#cTo').fill('priya@contoso.com');
  await expect(app.getByRole('button', { name: 'Encrypt', exact: true })).toBeEnabled();
  await app.getByRole('button', { name: 'Encrypt', exact: true }).click();
  await expect(app.locator('.encline')).toContainText('Encrypted to priya@contoso.com');
  await app.locator('#cSubj').fill('Bands');
  await app.locator('#cBody').click();
  await app.keyboard.type('Thanks, keeping them to myself.');
  await app.locator('form.compose').getByRole('button', { name: 'Send', exact: true }).click();
  const out = await db(app);
  expect(JSON.parse(out.outbox.at(-1).draft).encrypt).toBe(true);
  expect(out.outbox.at(-1).msg.subject).toBe('...');
});
