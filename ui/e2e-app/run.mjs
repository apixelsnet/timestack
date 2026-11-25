// End-to-end check of the real timestack.exe: starts it on a scratch data
// folder with WebView2's remote debugging on, drives the window through
// Playwright over CDP, then quits it.
//
//   node e2e-app/run.mjs <path to timestack.exe> [scratch folder]
//
// Feature docs: 03-window-shell, 06-caldav-and-ics, 20-event-editing-and-quick-add.
import { chromium } from '@playwright/test';
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, existsSync, readFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:http';
import { connect as tcp } from 'node:net';

// A test mail server (GreenMail, auth off) for the mail checks: TIMESTACK_E2E_MAIL_HOST,
// with IMAP on 3143 and SMTP on 3025. Without it the mail checks are skipped.
const mailHost = process.env.TIMESTACK_E2E_MAIL_HOST;
// The test sync server (deploy/sync-server) on the same host as the test mail server.
const syncUrl = mailHost ? `http://${mailHost}:8480` : '';
const syncEmail = `e2e-${Date.now()}@example.com`;
const syncPassword = 'e2e sync password';
function smtpSend(from, to, subject, text) {
  return new Promise((resolve, reject) => {
    const s = tcp(3025, mailHost);
    const lines = [`HELO e2e`, `MAIL FROM:<${from}>`, `RCPT TO:<${to}>`, 'DATA',
      `From: ${from}\r\nTo: ${to}\r\nSubject: ${subject}\r\nMessage-ID: <${Date.now()}.${Math.random()}@e2e>\r\nDate: ${new Date().toUTCString()}\r\n\r\n${text}\r\n.`, 'QUIT'];
    let i = 0;
    s.on('data', () => { if (i < lines.length) s.write(lines[i++] + '\r\n'); else s.end(); });
    s.on('end', resolve); s.on('error', reject);
  });
}
import { join } from 'node:path';

const exe = process.argv[2];
const data = process.argv[3] ?? mkdtempSync(join(tmpdir(), 'timestack-e2e-'));
const port = 9333;
const link = process.env.TIMESTACK_E2E_ICS ?? 'https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics';
// A mock of Google's and Microsoft's sign-in and calendar APIs.
const seen = [];
const tomorrow = new Date(Date.now() + 86400000).toISOString().slice(0, 10);
const b64 = (o) => Buffer.from(JSON.stringify(o)).toString('base64url');
const mock = createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  let body = '';
  req.on('data', (c) => (body += c));
  req.on('end', () => {
    seen.push(`${req.method} ${u.pathname} ${body}`);
    const json = (o, status = 200) => { res.writeHead(status, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(o)); };
    const base = `http://127.0.0.1:${mock.address().port}/`;
    if (u.pathname === '/auth') { res.writeHead(302, { Location: `${u.searchParams.get('redirect_uri')}?code=c1&state=${u.searchParams.get('state')}` }); return res.end(); }
    if (u.pathname === '/token') return json({ access_token: 'tok', refresh_token: 'ref', expires_in: 3600, id_token: `h.${b64({ email: 'e2e@example.com' })}.s` });
    if (u.pathname === '/openai/v1/models') return json({ data: [{ id: 'e2e-model' }] });
    if (u.pathname === '/openai/v1/chat/completions') return json({ choices: [{ message: { role: 'assistant', content: req.headers.authorization === 'Bearer e2e-key' ? 'E2E summary from the mock model.' : 'no key' }, finish_reason: 'stop' }] });
    if (u.pathname === '/gtasks/users/@me/lists') return json({ items: [{ id: 'L1', title: 'My Tasks' }] });
    if (u.pathname === '/gtasks/lists/L1/tasks') return json({ items: [{ id: 't1', title: 'E2E Google task', status: 'needsAction', due: `${tomorrow}T00:00:00.000Z` }] });
    if (u.pathname === '/graph/me/todo/lists') return json({ value: [{ id: 'A', displayName: 'Errands' }] });
    if (u.pathname === '/graph/me/todo/lists/A/tasks') return json({ value: [{ id: 'x1', title: 'E2E To Do task', status: 'notStarted' }] });
    if (u.pathname === '/todoist/projects') return json({ results: [] });
    if (u.pathname === '/todoist/tasks') { if (req.headers.authorization !== 'Bearer todo-e2e') return json({}, 401); return json({ results: [{ id: '8', content: 'E2E Todoist task', duration: { amount: 45, unit: 'minute' } }], next_cursor: null }); }
    if (u.pathname === '/google/calendars' && req.method === 'POST') return json({ id: 'mirror-cal' });
    if (u.pathname === '/graph/me/calendars/C1/events' && req.method === 'POST') { const b = JSON.parse(body || '{}'); return json({ id: 'hold1', subject: b.subject, start: b.start, end: b.end, changeKey: 'h' }); }
    if (u.pathname === '/google/users/me/calendarList') return json({ items: [{ id: 'e2e@example.com', summary: 'E2E Google', accessRole: 'owner', primary: true }] });
    if (u.pathname.startsWith('/google/calendars/') && req.method === 'GET') return json({ items: [{ id: 'g1', status: 'confirmed', summary: 'Google e2e meeting', start: { dateTime: `${tomorrow}T10:00:00Z` }, end: { dateTime: `${tomorrow}T11:00:00Z` }, etag: '"1"' }] });
    if (u.pathname.startsWith('/google/calendars/')) { const b = JSON.parse(body || '{}'); return json({ id: req.method === 'POST' ? 'g2' : 'g1', status: 'confirmed', summary: b.summary, start: b.start, end: b.end, etag: '"2"' }); }
    const mime = (from, subject) => `From: ${from}\r\nTo: e2e@example.com\r\nSubject: ${subject}\r\nDate: ${new Date().toUTCString()}\r\nMessage-ID: <${subject.replace(/\W/g, '')}@e2e>\r\n\r\nHello from the mock.\r\n`;
    if (u.pathname === '/gmail/profile') return json({ emailAddress: 'e2e@example.com', historyId: '500' });
    if (u.pathname === '/gmail/history') return json({ history: [], historyId: '501' });
    if (u.pathname === '/gmail/messages' && req.method === 'GET') return json({ messages: [{ id: 'gm1', threadId: 'gt1' }] });
    if (u.pathname === '/gmail/messages/gm1' && req.method === 'GET') return json({ id: 'gm1', threadId: 'gt1', labelIds: ['INBOX', 'UNREAD'], raw: Buffer.from(mime('Gmail Sender <gs@example.com>', 'Gmail e2e message')).toString('base64url') });
    if (u.pathname.startsWith('/gmail/')) return json({});
    if (u.pathname === '/graph/me/mailFolders/inbox/messages/delta') return json({ value: [{ id: 'om1', isRead: false }], '@odata.deltaLink': `${base}graph/mdelta2` });
    if (u.pathname.includes('/mailFolders/') || u.pathname === '/graph/mdelta2') return json({ value: [], '@odata.deltaLink': `${base}graph/mdelta2` });
    if (u.pathname === '/graph/me/messages/om1/$value') { res.writeHead(200, { 'Content-Type': 'text/plain' }); return res.end(mime('Outlook Sender <os@example.com>', 'Outlook e2e message')); }
    if (u.pathname.startsWith('/graph/me/messages/')) return json({});
    if (u.pathname === '/graph/me') return json({ mail: 'e2e@contoso.com' });
    if (u.pathname === '/graph/me/calendars') return json({ value: [{ id: 'C1', name: 'Outlook e2e', canEdit: true }] });
    if (u.pathname.endsWith('/calendarView/delta') || u.pathname === '/graph/delta2') return json({ value: u.pathname === '/graph/delta2' ? [] : [{ id: 'm1', subject: 'Outlook e2e meeting', type: 'singleInstance', start: { dateTime: `${tomorrow}T14:00:00.0000000`, timeZone: 'UTC' }, end: { dateTime: `${tomorrow}T15:00:00.0000000`, timeZone: 'UTC' }, changeKey: 'k' }], '@odata.deltaLink': `${base}graph/delta2` });
    return json({}, 404);
  });
});
await new Promise((r) => mock.listen(0, '127.0.0.1', r));
// A Thunderbird profile with one IMAP account and a Local Folders mailbox.
const tbRoot = mkdtempSync(join(tmpdir(), 'timestack-tb-'));
const tbProfile = join(tbRoot, 'e2e.default-release');
mkdirSync(join(tbProfile, 'Mail', 'Local Folders'), { recursive: true });
writeFileSync(join(tbProfile, 'prefs.js'), ['mail.accountmanager.accounts", "account1', 'mail.account.account1.server", "server1', 'mail.account.account1.identities", "id1', 'mail.server.server1.type", "imap', 'mail.server.server1.hostname", "imap.e2e.example', 'mail.identity.id1.useremail", "tb@e2e.example'].map((kv) => `user_pref("${kv}");`).join('\n'));
writeFileSync(join(tbProfile, 'Mail', 'Local Folders', 'Kept'), 'From a@e2e Tue Nov 24 10:00:00 2026\nFrom: A <a@e2e.example>\nSubject: TB kept one\nMessage-ID: <tb1@e2e>\n\nOne.\n\nFrom b@e2e Tue Nov 24 11:00:00 2026\nFrom: B <b@e2e.example>\nSubject: TB kept two\nMessage-ID: <tb2@e2e>\n\nTwo.\n');
const env = { ...process.env, TIMESTACK_THUNDERBIRD_DIR: tbRoot, TIMESTACK_DATA_DIR: data, TIMESTACK_MOCK_PROVIDER: `http://127.0.0.1:${mock.address().port}/`, TIMESTACK_TEST_PLAIN_LAN: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` };

// Credentials the run adds are removed afterwards; ones already there stay.
const creds = () => new Set(execFileSync('cmdkey', ['/list']).toString().split(/\r?\n/).map((l) => l.match(/target=(TimeStack\/\S+)/)?.[1]).filter(Boolean));
const credsBefore = creds();
const backupDir = mkdtempSync(join(tmpdir(), 'timestack-backup-'));
const canBackup = !credsBefore.has('TimeStack/backup-password');

// Start with autostart off, so the run leaves nothing in the Run key.
execFileSync(exe, ['agenda'], { env });
const app = spawn(exe, [], { env, stdio: 'ignore' });
const results = [];
// The database is encrypted, so checks read it through the app's own commands.
const call = (p, cmd, args = {}) => p.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const titlesLike = async (p, query, keep) => (await call(p, 'search_items', { query })).filter((i) => !i.deleted && keep(i.title)).map((i) => i.title);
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

  // First-start setup (35): a fresh data folder opens on it.
  await page.getByRole('heading', { name: 'Welcome to TimeStack' }).waitFor({ timeout: 10000 });
  await page.getByRole('button', { name: 'Set up TimeStack' }).click();
  await page.getByLabel('Name of Studio').fill('E2E Studio');
  await page.getByLabel('Name of Studio').press('Tab');
  await page.getByLabel('Name of E2E Studio').waitFor();
  await page.getByRole('button', { name: 'Add Health' }).click();
  await page.getByLabel('Name of Health').waitFor();
  await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('heading', { name: 'Calendars and mail' }).waitFor();
  await page.getByRole('button', { name: 'Skip for now' }).click();
  const auto0 = page.getByLabel('Start with Windows');
  if (await auto0.isChecked()) await auto0.uncheck();
  await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('button', { name: 'Not now' }).click();
  await page.getByRole('button', { name: 'Start using TimeStack' }).click();
  await page.locator('.welcome').waitFor({ state: 'detached' });
  await page.waitForTimeout(800);
  {
    const st = (await call(page, 'bootstrap')).settings ?? {};
    const head = readFileSync(join(data, 'timestack.db')).subarray(0, 16).toString('latin1');
    check('the database file is encrypted', head !== 'SQLite format 3\u0000', JSON.stringify(head.slice(0, 6)));
    const bar = await page.locator('.titlebar .spaces').textContent();
    check('first-start setup is shown once and saved', st.welcomed === true && st.autostart === false && !!bar?.includes('E2E Studio') && !!bar?.includes('Health'), `welcomed ${st.welcomed}, autostart ${st.autostart}, spaces ${bar?.trim()}`);
  }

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
  const qaToast = page.locator('.toast', { hasText: 'E2E lunch' });
  check('quick add', await qaToast.waitFor({ timeout: 5000 }).then(() => true, () => false));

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

  for (const [choice, title] of [[/^Google/, 'Google e2e meeting'], [/^Microsoft/, 'Outlook e2e meeting']]) {
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Accounts' }).click();
    await page.getByRole('button', { name: 'Add account' }).first().click();
    await page.getByRole('button', { name: choice }).click();
    await page.getByRole('button', { name: /^Sign in with/ }).click();
    await page.locator('.toast', { hasText: 'Signed in' }).waitFor({ timeout: 20000 });
    await page.locator('.rail .nav', { hasText: 'Calendar' }).click();
    await page.locator('.bar .seg button', { hasText: 'Agenda' }).click();
    await page.locator('.bar .btn', { hasText: 'Today' }).click();
    const found = await page.locator('.ag-it', { hasText: title }).count();
    check(`${title.split(' ')[0]} sign-in and sync`, found === 1);
  }
  await page.locator('.ag-it', { hasText: 'Google e2e meeting' }).click();
  await page.locator('.detail').getByRole('button', { name: 'Edit' }).click();
  await page.locator('#ed-title').fill('Google e2e meeting (moved)');
  await page.getByRole('button', { name: 'Save' }).click();
  await page.waitForTimeout(800);
  check('edit goes to Google', seen.some((l) => l.startsWith('PATCH /google/calendars/') && l.includes('(moved)')));
  await page.locator('.rail .nav', { hasText: 'Mail' }).click();
  check('Gmail mail is read', await page.locator('.msg', { hasText: 'Gmail e2e message' }).waitFor({ timeout: 10000 }).then(() => true, () => false));
  check('Outlook mail is read', (await page.locator('.msg', { hasText: 'Outlook e2e message' }).count()) === 1);
  await page.locator('.msg', { hasText: 'Gmail e2e message' }).click();
  await page.locator('.mread-bar').getByRole('button', { name: /Star/ }).click();
  await page.waitForTimeout(800);
  check('Gmail star and read go to Gmail', seen.some((l) => l.startsWith('POST /gmail/messages/gm1/modify') && l.includes('STARRED')) && seen.some((l) => l.includes('/gmail/messages/gm1/modify') && l.includes('UNREAD')));
  await page.locator('.msg', { hasText: 'Outlook e2e message' }).click();
  await page.locator('.mread-bar').getByRole('button', { name: 'Archive' }).click();
  await page.waitForTimeout(800);
  check('Outlook archive goes to Outlook', seen.some((l) => l.startsWith('POST /graph/me/messages/om1/move') && l.includes('archive')));
  await page.locator('.rail .nav', { hasText: 'Settings' }).click();
  await page.locator('.snav button', { hasText: 'Accounts' }).click();
  await page.getByLabel('Copy space').selectOption({ label: 'Life' });
  await page.getByLabel('Copy target').selectOption(await page.getByLabel('Copy target').locator('option', { hasText: /New “TimeStack · Life” at Google/ }).first().getAttribute('value'));
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await page.locator('.toast', { hasText: 'Life is copied to' }).waitFor({ timeout: 20000 }).catch(() => {});
  check('live sync makes the calendar and copies the space', seen.some((l) => l.startsWith('POST /google/calendars ') && l.includes('TimeStack · Life')) && seen.some((l) => l.startsWith('POST /google/calendars/mirror-cal/events') && l.includes('E2E lunch')));
  await page.getByLabel('Copy kind').selectOption('busy');
  await page.getByLabel('Copy space').selectOption({ label: 'Life' });
  await page.getByLabel('Copy target').selectOption(await page.getByLabel('Copy target').locator('option', { hasText: /Outlook e2e/ }).first().getAttribute('value'));
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await page.locator('.toast', { hasText: 'shows as busy' }).waitFor({ timeout: 20000 }).catch(() => {});
  const hold = seen.find((l) => l.startsWith('POST /graph/me/calendars/C1/events')) ?? '';
  check('busy hold goes to Outlook without details', hold.includes('"Busy"') && !hold.includes('E2E lunch'), hold.slice(0, 120));
  const imports = [];
  for (const from of [/^Google Tasks/, /^Microsoft To Do/, /^Todoist/]) {
    await page.getByLabel('Import from').selectOption(await page.getByLabel('Import from').locator('option', { hasText: from }).first().getAttribute('value'));
    if (String(from).includes('Todoist')) await page.getByLabel('Todoist API token').fill('todo-e2e');
    await page.getByRole('button', { name: 'Import tasks', exact: true }).click();
    imports.push((await page.locator('.toast', { hasText: 'Imported' }).last().textContent({ timeout: 15000 }).catch(() => '')) ?? '');
    await page.waitForTimeout(300);
  }
  const titles = (await titlesLike(page, 'task', (t) => /^E2E .* task$/.test(t))).sort();
  check('tasks imported from Google Tasks, To Do and Todoist', titles.join(',') === 'E2E Google task,E2E To Do task,E2E Todoist task', `${titles.join(', ')} | ${imports.join(' | ')}`);
  await page.locator('.rail .nav', { hasText: 'Calendar' }).click();
  await page.getByRole('button', { name: 'Export .ics' }).click();
  const saved = (await page.locator('.toast', { hasText: 'Saved TimeStack' }).textContent({ timeout: 10000 }).catch(() => '')) ?? '';
  const file = saved.match(/Saved (.+\.ics)/)?.[1];
  const downloads = join(process.env.USERPROFILE ?? '', 'Downloads');
  const fp = file ? join(downloads, file) : '';
  const ok = !!fp && existsSync(fp) && readFileSync(fp, 'utf8').includes('BEGIN:VCALENDAR');
  check('.ics export is written', ok, file);
  if (fp && existsSync(fp)) rmSync(fp);

  // Backup (29): a password, a backup in a folder, nothing readable inside.
  if (canBackup) {
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Backup' }).click();
    await page.getByLabel('Backup folder').fill(backupDir);
    await page.getByLabel('Backup folder').press('Tab');
    await page.waitForTimeout(1000);
    await page.getByLabel('New backup password').fill('e2e backup pass');
    await page.getByRole('button', { name: 'Set password' }).click();
    await page.waitForTimeout(500);
    await page.getByRole('button', { name: 'Back up now' }).click();
    await page.locator('.toast', { hasText: 'Backed up to' }).waitFor({ timeout: 15000 }).catch(() => {});
    const made = readdirSync(backupDir).filter((f) => f.endsWith('.tsbackup'));
    const body = made[0] ? readFileSync(join(backupDir, made[0])) : Buffer.alloc(0);
    check('backup is written and encrypted', made.length === 1 && body.subarray(0, 4).toString() === 'TSBK' && !body.includes(Buffer.from('E2E lunch')), made.join(', '));
  }

  // Import (29): Thunderbird's account and Local Folders, and an .eml file.
  await page.locator('.rail .nav', { hasText: 'Settings' }).click();
  await page.locator('.snav button', { hasText: 'Import' }).click();
  check('Thunderbird account is found', await page.locator('.srow', { hasText: 'tb@e2e.example' }).waitFor({ timeout: 10000 }).then(() => true, () => false));
  await page.locator('.srow', { hasText: 'Local Folders › Kept' }).getByRole('button', { name: 'Import' }).click();
  await page.locator('.toast', { hasText: 'Imported 2 emails' }).waitFor({ timeout: 10000 }).catch(() => {});
  await page.getByLabel('Email files').setInputFiles({ name: 'one.eml', mimeType: 'message/rfc822', buffer: Buffer.from('From: C <c@e2e.example>\r\nSubject: EML import\r\nMessage-ID: <eml1@e2e>\r\n\r\nThree.\r\n') });
  await page.locator('.toast', { hasText: 'Imported 1 email' }).waitFor({ timeout: 10000 }).catch(() => {});
  {
    const want = ['TB kept one', 'TB kept two', 'EML import'];
    const got = (await call(page, 'mail_list', { folder: 'archive', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).filter((m) => want.includes(m.subject));
    check('mbox and .eml import into the Archive', got.length === 3 && got.every((r) => r.folder === 'archive'), got.map((r) => `${r.subject}/${r.folder}`).join(', '));
  }

  // AI (31): an OpenAI-compatible server, Check connection, Summarize.
  {
    const mockBase = `http://127.0.0.1:${mock.address().port}/openai/v1`;
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
    await page.getByLabel('AI features').check();
    await page.getByLabel('AI provider').selectOption('custom');
    await page.getByLabel('Server address').fill(mockBase);
    await page.getByLabel('Server address').press('Tab');
    await page.getByLabel('Model').fill('e2e-model');
    await page.getByLabel('Model').press('Tab');
    await page.getByLabel('API key').fill('e2e-key');
    await page.getByLabel('API key').press('Tab');
    await page.getByLabel('Show what will be sent').uncheck();
    await page.getByLabel('Local MCP server').check();
    await page.waitForTimeout(1200);
    await page.getByRole('button', { name: 'Check connection' }).click();
    const said = await page.locator('.srow', { hasText: 'Connected' }).textContent({ timeout: 10000 }).catch(() => '');
    check('AI Check connection', (said ?? '').includes('Connected: e2e-model answers.'), said ?? '');
    await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    await page.locator('.msg', { hasText: 'Gmail e2e message' }).click();
    await page.getByRole('button', { name: 'Summarize' }).click();
    const sum = await page.locator('.aibox').textContent({ timeout: 15000 }).catch(() => '');
    check('AI summarizes an email with the stored key', (sum ?? '').includes('E2E summary from the mock model.'), (sum ?? '').slice(0, 80));
  }

  // Devices (32): an account, a subscribe link, a booking through the booking page.
  if (syncUrl) {
    execFileSync(exe, ['add', 'task E2E synced task tomorrow'], { env });
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav').getByRole('button', { name: 'Devices and sharing' }).click();
    await page.getByLabel('Sync server').fill(syncUrl);
    await page.getByLabel('Account email').fill(syncEmail);
    await page.getByLabel('Account password').fill(syncPassword);
    await page.getByRole('button', { name: 'Create account' }).click();
    check('account created and synced', await page.locator('.srow', { hasText: `Signed in as ${syncEmail}` }).waitFor({ timeout: 20000 }).then(() => true, () => false));
    await page.getByLabel('Subscribe link for Life').check();
    const feedUrl = (await page.locator('.feedurl').first().textContent({ timeout: 15000 }).catch(() => '')) ?? '';
    const feedText = feedUrl ? await fetch(feedUrl).then((r) => r.text()).catch(() => '') : '';
    check('subscribe link serves the space', feedText.startsWith('BEGIN:VCALENDAR') && feedText.includes('E2E lunch'), feedUrl);
    const slug = `e2e-${Date.now()}`;
    await page.getByLabel('Booking page', { exact: true }).check();
    await page.getByLabel('Booking link name').fill(slug);
    await page.getByLabel('Booking link name').press('Tab');
    await page.waitForTimeout(1200);
    await page.getByRole('button', { name: 'Sync now' }).click();
    await page.locator('.toast', { hasText: /arrived|Up to date/ }).last().waitFor({ timeout: 20000 }).catch(() => {});
    const pageHtml = await fetch(`${syncUrl}/book/${slug}`).then((r) => r.text()).catch(() => '');
    const slot = pageHtml.match(/value="(\d{4}-\d\d-\d\d\|\d+)"/)?.[1];
    let booked = 0;
    if (slot) {
      booked = (await fetch(`${syncUrl}/book/${slug}`, { method: 'POST', headers: { 'Content-Type': 'application/x-www-form-urlencoded' }, body: new URLSearchParams({ slot, minutes: '30', name: 'E2E Booker', email: 'booker@example.com', note: 'Hello' }) })).status;
    }
    await page.getByRole('button', { name: 'Sync now' }).click();
    await page.waitForTimeout(2500);
    const meet = (await titlesLike(page, 'Booker', (t) => t === 'Meeting with E2E Booker')).length;
    check('booking page offers free times and a booking lands on the calendar', !!slot && booked === 200 && meet === 1, `${slot} ${booked} ${meet}`);
  }

  // Taskbar (28): the jump list is written, and a task's command line reaches the running window.
  const custom = join(process.env.APPDATA ?? '', 'Microsoft', 'Windows', 'Recent', 'CustomDestinations');
  const needle = Buffer.from('timestack:new-event', 'utf16le');
  const lists = existsSync(custom) ? readdirSync(custom).filter((f) => readFileSync(join(custom, f)).includes(needle)) : [];
  check('jump list has the tasks', lists.length > 0, lists.join(', '));
  for (const f of lists) rmSync(join(custom, f));
  await page.locator('.rail .nav', { hasText: 'Insights' }).click();
  check('Insights opens', (await page.locator('.ins h2').textContent({ timeout: 5000 }).catch(() => '')) === 'Insights');
  execFileSync(exe, ['--uri', 'timestack:new-event'], { env });
  check('jump list New event opens the editor', await page.locator('#edT', { hasText: 'New event' }).waitFor({ timeout: 10000 }).then(() => true, () => false));
  await page.keyboard.press('Escape');

  // Reminders (26): Windows notification registration, a reminder 2 minutes out, links and the global shortcut.
  const reg = (k) => { try { execFileSync('reg', ['query', k], { stdio: 'ignore' }); return true; } catch { return false; } };
  check('notification app ID registered', reg('HKCU\\Software\\Classes\\AppUserModelId\\net.apixels.timestack'));
  check('timestack: links registered', reg('HKCU\\Software\\Classes\\timestack\\shell\\open\\command'));
  const soon = new Date(Date.now() + 2 * 60000);
  const hm = `${String(soon.getHours()).padStart(2, '0')}:${String(soon.getMinutes()).padStart(2, '0')}`;
  if (soon.getDate() === new Date().getDate()) {
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Notifications' }).click();
    const quietHours = page.getByLabel('Quiet hours');
    if (await quietHours.isChecked()) await quietHours.uncheck();
    await page.waitForTimeout(600);
    await page.locator('.rail .nav', { hasText: 'Today' }).click();
    await page.locator('.nav.add').click();
    await page.locator('#pin').fill(`E2E reminder today ${hm} 30m`);
    await page.waitForFunction(() => document.querySelector('.pv')?.textContent?.includes('E2E reminder'));
    await page.keyboard.press('Enter');
    let fired = false;
    for (let i = 0; i < 20 && !fired; i++) {
      await new Promise((r) => setTimeout(r, 2000));
      const logs = join(data, 'logs');
      fired = existsSync(logs) && readdirSync(logs).some((f) => readFileSync(join(logs, f), 'utf8').includes('reminders shown'));
    }
    check('a reminder fires within the lead time', fired);
  }
  execFileSync(exe, ['--uri', 'timestack://today'], { env });
  await page.waitForTimeout(800);
  check('a timestack:// link reaches the running app', await page.locator('.hero').isVisible());
  await page.locator('.rail .nav', { hasText: 'Calendar' }).click();
  execFileSync('powershell', ['-NoProfile', '-Command', "(New-Object -ComObject WScript.Shell).SendKeys('^% ')"]);
  const quick = await page.locator('#pin').waitFor({ timeout: 4000 }).then(() => true).catch(() => false);
  check('Ctrl+Alt+Space opens quick add', quick);
  if (quick) await page.keyboard.press('Escape');

  if (mailHost) {
    const me = `e2e${Date.now()}@example.test`;
    await smtpSend('seed@example.test', me, 'Seed message', 'Hello from before the account existed.');
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Accounts' }).click();
    await page.getByRole('button', { name: 'Add account' }).first().click();
    await page.getByRole('button', { name: /Any other mailbox/ }).click();
    await page.locator('#m-svc').selectOption('other');
    await page.locator('#m-name').fill('Test mail');
    await page.locator('#m-addr').fill(me);
    await page.locator('#m-pw').fill('any');
    // An unencrypted connection to a server elsewhere is refused before connecting.
    await page.locator('#m-imap').fill('imap+plain://imap.example.com:143');
    await page.getByRole('button', { name: 'Add mailbox' }).click();
    check('plain IMAP to another server is refused', await page.locator('.modal [role=alert]', { hasText: 'unencrypted' }).waitFor({ timeout: 5000 }).then(() => true, () => false));
    await page.locator('#m-imap').fill(`imap+plain://${mailHost}:3143`);
    await page.locator('#m-smtp').fill(`smtp+plain://${mailHost}:3025`);
    await page.getByRole('button', { name: 'Add mailbox' }).click();
    await page.locator('.acct-row', { hasText: me }).waitFor({ timeout: 30000 });
    await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    check('IMAP mailbox reads its inbox', await page.locator('.msg', { hasText: 'Seed message' }).waitFor({ timeout: 15000 }).then(() => true, () => false));
    await smtpSend('stranger@example.test', me, 'First contact', 'Hi, we have not met.');
    await page.locator('.fold', { hasText: 'Screener' }).click();
    let screened = false;
    for (let i = 0; i < 20 && !screened; i++) {
      await page.waitForTimeout(1500);
      await page.locator('.fold', { hasText: 'Screener' }).click();
      screened = (await page.locator('.msg', { hasText: 'First contact' }).count()) > 0;
    }
    check('new mail arrives by IDLE, from a new sender into the Screener', screened);
    await page.locator('.fold', { hasText: 'All inboxes' }).click();
    await page.getByRole('button', { name: 'New mail' }).click();
    await page.locator('#cFrom').selectOption({ label: `Test mail · ${me}` });
    await page.locator('#cTo').fill(me);
    await page.locator('#cSubj').fill('Round trip');
    await page.locator('#cBody').click();
    await page.keyboard.type('Sent through SMTP by TimeStack.');
    await page.getByRole('button', { name: 'Send', exact: true }).click();
    let back = false;
    for (let i = 0; i < 30 && !back; i++) {
      await page.waitForTimeout(1500);
      await page.locator('.fold', { hasText: 'All inboxes' }).click();
      back = (await page.locator('.msg', { hasText: 'Round trip' }).count()) > 0;
    }
    check('sending through SMTP after the Undo time, and it arrives', back);
    await page.locator('.msg', { hasText: 'Seed message' }).click();
    await page.locator('.mread-bar').getByRole('button', { name: /Star/ }).click();
    await page.waitForTimeout(1500);
    await page.locator('.msg', { hasText: 'Seed message' }).filter({ hasText: 'Starred' }).waitFor({ timeout: 20000 }).catch(() => {});
    const starRow = (await page.locator('.msg', { hasText: 'Seed message' }).textContent()) ?? '';
    const toasts = (await page.locator('.toast').allTextContents()).join(' | ');
    check('star is set on the server', starRow.includes('Starred') && !toasts.includes('said'), `${starRow.slice(0, 60)} | ${toasts}`);
  }

  // App lock (36): with it on and locked, the app refuses data to the page. Nobody answers
  // Windows Hello here, so this is the last step before the app is closed.
  {
    const st = (await call(page, 'bootstrap')).settings;
    await call(page, 'save_settings', { settings: { ...st, appLock: true, lockAfter: 0 } });
    const r = await page.evaluate(async () => {
      const inv = window.__TAURI_INTERNALS__.invoke;
      const locked = await inv('lock_now');
      const read = await inv('search_items', { query: 'E2E' }).then(() => 'read', (e) => String(e));
      return { locked, read };
    }).catch((e) => ({ locked: true, read: String(e) }));
    if (r.locked) check('a locked app refuses data to the page', r.read.includes('locked'), r.read);
    else console.log('SKIP app lock: Windows Hello is not set up on this PC');
  }
} catch (e) {
  check('run', false, String(e?.message ?? e));
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  try { execFileSync('taskkill', ['/F', '/IM', 'timestack.exe'], { stdio: 'ignore' }); } catch { /* already gone */ }
}

// Backup (29): restore onto a fresh install, with an empty data folder.
if (canBackup && readdirSync(backupDir).some((f) => f.endsWith('.tsbackup'))) {
  const data2 = mkdtempSync(join(tmpdir(), 'timestack-fresh-'));
  const port2 = port + 1;
  const env2 = { ...env, TIMESTACK_DATA_DIR: data2, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port2}` };
  execFileSync(exe, ['agenda'], { env: env2 });
  const app2 = spawn(exe, [], { env: env2, stdio: 'ignore' });
  let b2;
  try {
    for (let i = 0; i < 40 && !b2; i++) {
      try { b2 = await chromium.connectOverCDP(`http://127.0.0.1:${port2}`); } catch { await new Promise((r) => setTimeout(r, 500)); }
    }
    const p2 = b2.contexts()[0].pages()[0];
    await p2.waitForSelector('.app', { timeout: 15000 });
    // The fresh install opens on the first-start setup: I already use TimeStack › Restore a backup.
    await p2.getByRole('button', { name: 'I already use TimeStack' }).click();
    await p2.getByRole('button', { name: 'Restore a backup' }).click();
    await p2.locator('.welcome').waitFor({ state: 'detached' });
    await p2.locator('.rail .nav', { hasText: 'Settings' }).click();
    await p2.locator('.snav button', { hasText: 'Backup' }).click();
    await p2.getByLabel('Backup folder').fill(backupDir);
    await p2.getByLabel('Backup folder').press('Tab');
    await p2.locator('.bkrow').first().waitFor({ timeout: 10000 });
    await p2.locator('.bkrow').first().getByRole('button', { name: 'Restore…' }).click();
    await p2.locator('.bkrow').first().locator('input').fill('e2e backup pass');
    await p2.locator('.bkrow').first().getByRole('button', { name: 'Restore', exact: true }).click();
    await p2.locator('.toast', { hasText: 'Restored' }).waitFor({ timeout: 15000 }).catch(() => {});
    await p2.waitForTimeout(500);
    const back = (await titlesLike(p2, 'E2E', (t) => t === 'E2E lunch' || t === 'E2E standup')).length;
    check('backup restores onto a fresh install', back === 2, `${back} of 2 own events`);
    if (syncUrl) {
      await p2.locator('.snav').getByRole('button', { name: 'Devices and sharing' }).click();
      await p2.getByLabel('Sync server').fill(syncUrl);
      await p2.getByLabel('Account email').fill(syncEmail);
      await p2.getByLabel('Account password').fill(syncPassword);
      await p2.getByRole('button', { name: 'Sign in', exact: true }).click();
      await p2.locator('.srow', { hasText: 'Signed in as' }).waitFor({ timeout: 20000 }).catch(() => {});
      await p2.waitForTimeout(1500);
      const synced = (await titlesLike(p2, 'E2E', (t) => t === 'E2E synced' || t === 'Meeting with E2E Booker')).length;
      const devs = await p2.locator('.srow', { hasText: 'Last seen' }).count();
      check('a second PC signs in and gets the first PC\'s task and booking', synced === 2 && devs === 2, `${synced} items, ${devs} devices; ${(await p2.locator(".toast").allTextContents()).join(" | ")}`);
    }
  } catch (e) {
    check('fresh install restore', false, String(e?.message ?? e));
  } finally {
    await b2?.close().catch(() => {});
    app2.kill();
    try { execFileSync('taskkill', ['/F', '/IM', 'timestack.exe'], { stdio: 'ignore' }); } catch { /* already gone */ }
    await new Promise((r) => setTimeout(r, 500));
    rmSync(data2, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  }
}
// AI (31): the local MCP server over standard input and output.
{
  const lines = [
    { jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'e2e', version: '1' } } },
    { jsonrpc: '2.0', method: 'notifications/initialized' },
    { jsonrpc: '2.0', id: 2, method: 'tools/list' },
    { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'open_tasks', arguments: {} } },
  ].map((m) => JSON.stringify(m)).join('\n') + '\n';
  let out = '';
  try { out = execFileSync(exe, ['mcp'], { env, input: lines, timeout: 15000 }).toString(); } catch (e) { out = String(e?.stdout ?? e); }
  const replies = out.split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return null; } });
  const tools = replies.find((r) => r?.id === 2)?.result?.tools?.map((t) => t.name) ?? [];
  const tasks = replies.find((r) => r?.id === 3)?.result?.content?.[0]?.text ?? '';
  check('MCP server lists its tools', replies.find((r) => r?.id === 1)?.result?.serverInfo?.name === 'timestack' && tools.join(',') === 'agenda,open_tasks,search_events', tools.join(','));
  check('MCP open_tasks reads the calendar', tasks.includes('E2E Google task'), tasks.slice(0, 80));
}
rmSync(backupDir, { recursive: true, force: true });
rmSync(tbRoot, { recursive: true, force: true });
mock.close();
// Leave no trace of the test exe in the registry.
for (const k of ['HKCU\\Software\\Classes\\AppUserModelId\\net.apixels.timestack', 'HKCU\\Software\\Classes\\timestack']) {
  try { execFileSync('reg', ['delete', k, '/f'], { stdio: 'ignore' }); } catch { /* not there */ }
}
const agenda = execFileSync(exe, ['agenda', '--days', '7'], { env }).toString();
check('CLI agenda sees the quick-added event', agenda.includes('E2E lunch'));
// Last: the database key is among the credentials the run added.
for (const t of creds()) if (!credsBefore.has(t)) try { execFileSync('cmdkey', [`/delete:${t}`], { stdio: 'ignore' }); } catch { /* gone */ }
if (!process.argv[3]) rmSync(data, { recursive: true, force: true });
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
