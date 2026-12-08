// End-to-end check of the real timestack.exe: starts it on a scratch data
// folder with WebView2's remote debugging on, drives the window through
// Playwright over CDP, then quits it.
//
//   node e2e-app/run.mjs <path to timestack.exe> [scratch folder]
//
// Feature docs: 03-window-shell, 06-caldav-and-ics, 20-event-editing-and-quick-add.
import { chromium } from '@playwright/test';
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, existsSync, readFileSync, readdirSync, statSync, unlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { connect as tcp, createServer as tcpServer } from 'node:net';
import { droppingServer } from './dropping-imap.mjs';
import { foldersServer } from './folders-imap.mjs';

const dropping = await droppingServer(45);
const folders = await foldersServer(45, 25);
const picks = await foldersServer(60);

// An IMAP server that signs in and lists INBOX, then never answers SELECT: a
// server that stopped answering mid-sync (docs/features/14, a stalled IMAP server).
const selects = [];
const stalled = tcpServer((s) => {
  s.on('error', () => {});
  s.write('* OK e2e stalled server ready\r\n');
  let buf = '';
  s.on('data', (d) => {
    buf += d;
    for (let i = buf.indexOf('\r\n'); i >= 0; i = buf.indexOf('\r\n')) {
      const [tag, cmd = ''] = buf.slice(0, i).split(' ');
      buf = buf.slice(i + 2);
      const c = cmd.toUpperCase();
      if (c === 'SELECT' || c === 'EXAMINE') { selects.push(Date.now()); continue; }
      if (c === 'LIST') s.write('* LIST (\\HasNoChildren) "/" INBOX\r\n');
      if (c === 'LOGOUT') s.write('* BYE\r\n');
      s.write(`${tag} OK done\r\n`);
    }
  });
});
await new Promise((r) => stalled.listen(0, '127.0.0.1', r));

// A test mail server (GreenMail, auth off) for the mail checks: TIMESTACK_E2E_MAIL_HOST,
// with IMAP on 3143 and SMTP on 3025. Without it the mail checks are skipped.
const mailHost = process.env.TIMESTACK_E2E_MAIL_HOST;
function smtpSend(from, to, subject, text, extra = '') {
  return new Promise((resolve, reject) => {
    const s = tcp(3025, mailHost);
    const lines = [`HELO e2e`, `MAIL FROM:<${from}>`, `RCPT TO:<${to}>`, 'DATA',
      `From: ${from}\r\nTo: ${to}\r\nSubject: ${subject}\r\nMessage-ID: <${Date.now()}.${Math.random()}@e2e>\r\nDate: ${new Date().toUTCString()}\r\n${extra}\r\n${text}\r\n.`, 'QUIT'];
    let i = 0;
    s.on('data', () => { if (i < lines.length) s.write(lines[i++] + '\r\n'); else s.end(); });
    s.on('end', resolve); s.on('error', reject);
  });
}
import { join } from 'node:path';

const exe = process.argv[2];
// Nothing real is used. The program has secrets of its own on a scratch folder, so one made before
// that is refused: on a PC with a backup password, it made backups with it in the real folder.
if (!readFileSync(exe).includes('TimeStack Store backup ')) {
  console.log('This program is too old for this test: it would use the real passwords and keys of this PC.');
  process.exit(2);
}
/** The real backups, and what TimeStack saved in Downloads: names, sizes and times, as one hash. */
const realHome = process.env.USERPROFILE ?? process.env.HOME ?? '';
const realFiles = () => {
  const hash = createHash('sha256');
  for (const [dir, start] of [[join(realHome, 'Documents', 'TimeStack Backups'), ''], [join(realHome, 'Downloads'), 'TimeStack']]) {
    const names = existsSync(dir) ? readdirSync(dir).filter((f) => f.startsWith(start)).sort() : [];
    for (const f of names) { const s = statSync(join(dir, f)); hash.update(`${f} ${s.size} ${s.mtimeMs}\n`); }
  }
  return hash.digest('hex');
};
const realBefore = realFiles();
const data = process.argv[3] ?? mkdtempSync(join(tmpdir(), 'timestack-e2e-'));
const port = 9333;
const link = process.env.TIMESTACK_E2E_ICS ?? 'https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics';
// A mock of Google's and Microsoft's sign-in and calendar APIs.
const seen = [];
/** Whether Gmail and Outlook send gm2 and om2; until then they are too busy for them. */
let sendsLate = false;
/** What the mock model says each of these emails needs, by subject; every other one is only worth reading. */
const needed = { 'Folder message 60': 'reply', 'Folder message 57': 'act', 'Folder message 52': 'reply' };
/** Its answer to What needs me: one mark for each numbered email it was sent. */
const sorted = (text) => JSON.stringify({ items: [...text.matchAll(/^(\d+)\. From: .*\nSubject: (.*)$/gm)].map(([, n, subject]) => ({ n: Number(n), need: needed[subject] ?? 'read', why: 'From the mock model' })) });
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
    if (u.pathname === '/openai/v1/chat/completions' && req.headers.authorization === 'Bearer e2e-key' && body.includes('unread email by what it needs')) {
      const asked = JSON.parse(body).messages.find((m) => m.role === 'user').content;
      return json({ choices: [{ message: { role: 'assistant', content: sorted(asked) }, finish_reason: 'stop' }] });
    }
    if (u.pathname === '/openai/v1/chat/completions') return json({ choices: [{ message: { role: 'assistant', content: req.headers.authorization === 'Bearer e2e-key' ? 'E2E summary from the mock model.' : 'no key' }, finish_reason: 'stop' }] });
    // Changes to tasks kept in step (docs/features/21-tasks.md) are taken and recorded in `seen`.
    if ((req.method === 'PATCH' || req.method === 'DELETE') && /^\/(gtasks\/lists|graph\/me\/todo\/lists)\/[^/]+\/tasks\/[^/]+$/.test(u.pathname)) return json({});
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
    if (u.pathname === '/gmail/messages' && u.searchParams.get('q')?.includes('older_than:')) return json({ messages: [{ id: 'gm1' }, { id: 'gmold' }] });
    if (u.pathname === '/gmail/messages/gmold' && req.method === 'GET') return json({ id: 'gmold', threadId: 'gto', labelIds: ['INBOX', 'UNREAD'], raw: Buffer.from(mime('Gmail Sender <gs@example.com>', 'Gmail older message')).toString('base64url') });
    if (u.pathname === '/gmail/messages' && req.method === 'GET') return json({ messages: [{ id: 'gm1', threadId: 'gt1' }, { id: 'gm2', threadId: 'gt2' }] });
    if (u.pathname === '/gmail/messages/gm2' && req.method === 'GET') return sendsLate ? json({ id: 'gm2', threadId: 'gt2', labelIds: ['INBOX', 'UNREAD'], raw: Buffer.from(mime('Gmail Sender <gs@example.com>', 'Gmail late message')).toString('base64url') }) : json({}, 503);
    if (u.pathname === '/gmail/messages/gm1' && req.method === 'GET') return json({ id: 'gm1', threadId: 'gt1', labelIds: ['INBOX', 'UNREAD'], raw: Buffer.from(mime('Gmail Sender <gs@example.com>', 'Gmail e2e message')).toString('base64url') });
    if (u.pathname.startsWith('/gmail/')) return json({});
    if (u.pathname === '/graph/$batch' && req.method === 'POST') return json({ responses: JSON.parse(body || '{}').requests.map((r) => ({ id: r.id, status: 200 })) });
    if (u.pathname === '/graph/me/mailFolders/inbox/messages/delta') return json({ value: [{ id: 'om1', isRead: false }, { id: 'om2', isRead: false }], '@odata.deltaLink': `${base}graph/mdelta2` });
    if (u.pathname.includes('/mailFolders/') || u.pathname === '/graph/mdelta2') return json({ value: [], '@odata.deltaLink': `${base}graph/mdelta2` });
    if (u.pathname === '/graph/me/messages/om1/$value') { res.writeHead(200, { 'Content-Type': 'text/plain' }); return res.end(mime('Outlook Sender <os@example.com>', 'Outlook e2e message')); }
    if (u.pathname === '/graph/me/messages/om2/$value') { res.writeHead(sendsLate ? 200 : 503, { 'Content-Type': 'text/plain' }); return res.end(sendsLate ? mime('Outlook Sender <os@example.com>', 'Outlook late message') : ''); }
    if (u.pathname === '/graph/me/messages/om2') return json({ id: 'om2', isRead: false });
    // Outlook gives an email another ID in each folder, and no longer knows the old one.
    if (u.pathname === '/graph/me/messages/om1/move') return json({ id: 'om1-archived' });
    if (u.pathname === '/graph/me/messages/om1-archived/move') return json({ id: 'om1-back' });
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

// Registry entries the test exe writes are put back as they were afterwards:
// an installed TimeStack owns the same keys and its own autostart value.
const regKeys = ['HKCU\\Software\\Classes\\AppUserModelId\\net.apixels.timestack', 'HKCU\\Software\\Classes\\timestack'];
const regRun = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run';
const regDir = mkdtempSync(join(tmpdir(), 'timestack-reg-'));
const regSaved = regKeys.map((k, i) => {
  const file = join(regDir, `${i}.reg`);
  try { execFileSync('reg', ['export', k, file, '/y'], { stdio: 'ignore' }); return file; } catch { return null; }
});
const runBefore = (() => {
  try { return execFileSync('reg', ['query', regRun, '/v', 'TimeStack']).toString().match(/TimeStack\s+REG_\w+\s+(.*)/)?.[1]?.trim() ?? null; } catch { return null; }
})();

// Credentials the run adds are removed afterwards; ones already there stay.
const creds = () => new Set(execFileSync('cmdkey', ['/list']).toString().split(/\r?\n/).map((l) => l.match(/target=(TimeStack\/\S+)/)?.[1]).filter(Boolean));
const credsBefore = creds();
const backupDir = mkdtempSync(join(tmpdir(), 'timestack-backup-'));

// Start with autostart off, so the run leaves nothing in the Run key.
execFileSync(exe, ['agenda'], { env });
const app = spawn(exe, [], { env, stdio: 'ignore' });
const results = [];
// The database is encrypted, so checks read it through the app's own commands.
const call = (p, cmd, args = {}) => p.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const titlesLike = async (p, query, keep) => (await call(p, 'search_items', { query })).filter((i) => !i.deleted && keep(i.title)).map((i) => i.title);
let settingsFile = '';
const check = (name, ok, detail = '') => { results.push({ name, ok }); console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` (${detail})` : ''}`); };

let browser;
/** The window's page, for a screenshot when a step fails. */
let shown = null;
try {
  for (let i = 0; i < 40 && !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await new Promise((r) => setTimeout(r, 500)); }
  }
  if (!browser) throw new Error('the window did not open with remote debugging');
  const page = browser.contexts()[0].pages()[0];
  shown = page;
  // Errors in the window are printed, so a failed step shows its cause.
  page.on('pageerror', (e) => console.log(`PAGE ERROR ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') console.log(`CONSOLE ${m.text().slice(0, 300)}`); });
  await page.waitForSelector('.app', { timeout: 15000 });
  check('window draws from the database', true);
  {
    const status = await call(page, 'backup_status');
    check('it has no backup password or folder of this PC', !status.hasPassword && status.dir.startsWith(data) && !status.files.length, `password: ${status.hasPassword}, its own folder: ${status.dir.startsWith(data)}, ${status.files.length} backups`);
  }

  // First-start setup (35): a fresh data folder opens on it.
  await page.getByRole('heading', { name: 'Welcome to TimeStack' }).waitFor({ timeout: 10000 });
  await page.getByRole('button', { name: 'Set up TimeStack' }).click();
  const spaceBox = page.getByRole('dialog', { name: /^(New|Edit) space$/ });
  await page.getByRole('button', { name: 'More for Studio' }).click();
  await page.getByRole('menuitem', { name: 'Edit' }).click();
  await spaceBox.getByLabel('Name').fill('E2E Studio');
  await spaceBox.getByRole('button', { name: 'Save changes' }).click();
  await spaceBox.waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'More for E2E Studio' }).waitFor();
  await page.getByRole('button', { name: 'New space' }).click();
  await spaceBox.getByLabel('Name').fill('Health');
  await spaceBox.getByRole('button', { name: 'Create space' }).click();
  await spaceBox.waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'More for Health' }).waitFor();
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
  // A published program checks for a newer one after 2 minutes, and its window would cover the app.
  await page.locator('.snav button', { hasText: 'About' }).click();
  const updates = page.getByLabel('Automatic updates', { exact: true });
  await updates.selectOption('off');
  await page.waitForTimeout(600);
  {
    // A copy from GitHub points to TimeStack in the Microsoft Store (44), and opens no other product there.
    const store = page.getByRole('group', { name: 'TimeStack in the Microsoft Store' });
    const offered = (await store.textContent({ timeout: 3000 }).catch(() => '')) ?? '';
    const guide = await page.getByRole('button', { name: 'View guide' }).isVisible();
    const refused = await Promise.all(['ms-windows-store://pdp/?ProductId=9WZDNCRFJ3TJ', 'ms-windows-store://pdp/?ProductId=9N7JBBP5X65G&other=1', 'ms-windows-store://home'].map((url) => call(page, 'open_link', { url }).then(() => false, (e) => String(e).includes('only its own pages'))));
    check('About points to the Microsoft Store, and other Store links are refused', offered.includes('New releases are available there first') && offered.includes('View in Microsoft Store') && guide && refused.every(Boolean), `offered: ${!!offered}, guide: ${guide}, refused: ${refused}`);
  }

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
  await page.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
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
  await page.getByRole('button', { name: /^(Create (event|task|focus time|habit|countdown|person)|Save changes)$/ }).click();
  await page.waitForTimeout(800);
  check('edit goes to Google', seen.some((l) => l.startsWith('PATCH /google/calendars/') && l.includes('(moved)')));
  await page.locator('.rail .nav', { hasText: 'Mail' }).click();
  check('Gmail mail is read', await page.locator('.msg', { hasText: 'Gmail e2e message' }).waitFor({ timeout: 10000 }).then(() => true, () => false));
  check('Outlook mail is read', (await page.locator('.msg', { hasText: 'Outlook e2e message' }).count()) === 1);
  await page.locator('.msg', { hasText: 'Gmail e2e message' }).click();
  await page.locator('.mread-bar').getByRole('button', { name: /Star/ }).click();
  await page.waitForTimeout(800);
  // What was asked of a server in one batch, and how the email is kept here after it.
  const batches = (path) => seen.filter((l) => l.startsWith(`POST ${path} `)).map((l) => JSON.parse(l.slice(`POST ${path} `.length)));
  const keptAs = async (subject) => (await call(page, 'mail_list', { folder: 'inbox', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).find((m) => m.subject === subject);
  {
    const sent = batches('/gmail/messages/batchModify');
    const has = (key, label) => sent.some((b) => JSON.stringify(b.ids) === '["gm1"]' && JSON.stringify(b[key]) === JSON.stringify([label]));
    const m = await keptAs('Gmail e2e message');
    check('Gmail star and read go to Gmail', has('addLabelIds', 'STARRED') && has('removeLabelIds', 'UNREAD') && m?.starred === true && m?.unread === false, JSON.stringify({ sent, starred: m?.starred, unread: m?.unread }));
  }
  await page.locator('.msg', { hasText: 'Outlook e2e message' }).click();
  await page.waitForTimeout(800);
  {
    const asked = batches('/graph/$batch').flatMap((b) => b.requests);
    const m = await keptAs('Outlook e2e message');
    check('Outlook read goes to Outlook', asked.some((r) => r.method === 'PATCH' && r.url === '/me/messages/om1' && r.body?.isRead === true && r.headers?.['Content-Type'] === 'application/json') && m?.unread === false, JSON.stringify({ asked, unread: m?.unread }));
  }
  await page.locator('.mread-bar').getByRole('button', { name: 'Archive' }).click();
  await page.waitForTimeout(800);
  check('Outlook archive goes to Outlook', seen.some((l) => l.startsWith('POST /graph/me/messages/om1/move') && l.includes('archive')));
  {
    await page.locator('.toast:not([inert])', { hasText: 'Archived.' }).getByRole('button', { name: 'Undo' }).click({ timeout: 3000 }).catch(() => {});
    await page.waitForTimeout(800);
    const moves = seen.filter((l) => l.startsWith('POST /graph/me/messages/om1') && l.includes('/move'));
    const m = await keptAs('Outlook e2e message');
    check('Undo of Archive in Outlook uses the new ID of the email', moves.length === 2 && moves[1].startsWith('POST /graph/me/messages/om1-archived/move') && moves[1].includes('"inbox"') && m?.folder === 'inbox', moves.join(' | '));
    // Emails Gmail and Outlook were too busy to send (14) come with the next sync.
    const late = async () => [await keptAs('Gmail late message'), await keptAs('Outlook late message')];
    const before = await late();
    sendsLate = true;
    const idle = async () => { for (let i = 0; i < 60 && (await call(page, 'accounts')).some((a) => a.syncing); i++) await page.waitForTimeout(500); };
    await idle();
    await call(page, 'sync_now');
    await idle();
    const after = await late();
    check('emails Gmail and Outlook did not send come with the next sync', before.every((x) => !x) && after.every((x) => x?.unread === true), `${before.filter(Boolean).length} before, ${after.filter(Boolean).length} of 2 after`);
  }
  await page.locator('.rail .nav', { hasText: 'Settings' }).click();
  await page.locator('.snav button', { hasText: 'Accounts' }).click();
  await page.getByRole('button', { name: 'Manage: Copies in other calendars' }).click();
  await page.getByRole('button', { name: 'New copy' }).click();
  await page.getByLabel('Copy space').selectOption({ label: 'Life' });
  await page.getByLabel('Copy target').selectOption(await page.getByLabel('Copy target').locator('option', { hasText: /New “TimeStack · Life” at Google/ }).first().getAttribute('value'));
  await page.getByRole('button', { name: 'Create copy' }).click();
  await page.locator('.toast', { hasText: 'Life is copied to' }).waitFor({ timeout: 20000 }).catch(() => {});
  check('live sync makes the calendar and copies the space', seen.some((l) => l.startsWith('POST /google/calendars ') && l.includes('TimeStack · Life')) && seen.some((l) => l.startsWith('POST /google/calendars/mirror-cal/events') && l.includes('E2E lunch')));
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'New copy' }).click();
  await page.getByRole('radio', { name: /^Busy times only/ }).check();
  await page.getByLabel('Copy space').selectOption({ label: 'Life' });
  await page.getByLabel('Copy target').selectOption(await page.getByLabel('Copy target').locator('option', { hasText: /Outlook e2e/ }).first().getAttribute('value'));
  await page.getByRole('button', { name: 'Create copy' }).click();
  await page.locator('.toast', { hasText: 'shows as busy' }).waitFor({ timeout: 20000 }).catch(() => {});
  const hold = seen.find((l) => l.startsWith('POST /graph/me/calendars/C1/events')) ?? '';
  check('busy hold goes to Outlook without details', hold.includes('"Busy"') && !hold.includes('E2E lunch'), hold.slice(0, 120));
  await page.getByRole('button', { name: 'Back to Accounts' }).click();
  const imports = [];
  for (const from of [/^Google Tasks/, /^Microsoft To Do/, /^Todoist/]) {
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Import tasks', exact: true }).click();
    await page.getByLabel('Import from', { exact: true }).selectOption(await page.getByLabel('Import from', { exact: true }).locator('option', { hasText: from }).first().getAttribute('value'));
    if (String(from).includes('Todoist')) await page.getByLabel('Todoist API token').fill('todo-e2e');
    await page.getByRole('dialog').getByRole('button', { name: 'Import tasks' }).click();
    imports.push((await page.locator('.toast', { hasText: 'Imported' }).last().textContent({ timeout: 15000 }).catch(() => '')) ?? '');
    await page.waitForTimeout(300);
  }
  const titles = (await titlesLike(page, 'task', (t) => /^E2E .* task$/.test(t))).sort();
  check('tasks imported from Google Tasks, To Do and Todoist', titles.join(',') === 'E2E Google task,E2E To Do task,E2E Todoist task', `${titles.join(', ')} | ${imports.join(' | ')}`);
  await page.locator('.rail .nav', { hasText: 'Calendar' }).click();
  await page.getByRole('button', { name: 'Export .ics', exact: true }).click();
  const saved = (await page.locator('.toast', { hasText: 'Saved TimeStack' }).textContent({ timeout: 10000 }).catch(() => '')) ?? '';
  const file = saved.match(/Saved (.+\.ics)/)?.[1];
  const fp = file ? join(data, file) : '';
  const ok = !!fp && existsSync(fp) && readFileSync(fp, 'utf8').includes('BEGIN:VCALENDAR');
  check('.ics export is written', ok, file);
  if (fp && existsSync(fp)) rmSync(fp);

  // Backup (29): a password, a backup in a folder, nothing readable inside.
  {
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Backup' }).click();
    await page.getByRole('button', { name: 'Change the backup folder' }).click();
    await page.getByRole('dialog').getByLabel('Backup folder', { exact: true }).fill(backupDir);
    await page.getByRole('dialog').getByRole('button', { name: 'Save changes' }).click();
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.waitForTimeout(1000);
    await page.getByRole('button', { name: 'Set password' }).click();
    await page.getByLabel('New backup password').fill('e2e backup pass');
    await page.getByLabel('Repeat the password').fill('e2e backup pass');
    await page.getByRole('dialog').getByRole('button', { name: 'Set password' }).click();
    await page.getByRole('dialog').waitFor({ state: 'detached' });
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
    // Imported mail is only on this PC: what is kept in TimeStack works on it too (16).
    const id = got[0]?.id;
    const now = async () => (await call(page, 'mail_list', { folder: 'archive', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).find((m) => m.id === id);
    for (const act of ['pin', 'mute', 'star', `snooze:${Date.now() + 86400000}`]) await call(page, 'mail_action', { ids: [id], action: act });
    const on = await now();
    for (const act of ['unpin', 'unmute', 'unstar', 'unsnooze']) await call(page, 'mail_action', { ids: [id], action: act });
    const off = await now();
    check('pin, mute, star and snooze work on imported email', on?.pinned && on.muted && on.starred && on.snoozed > Date.now() && !off.pinned && !off.muted && !off.starred && !off.snoozed, JSON.stringify({ pinned: on?.pinned, muted: on?.muted, starred: on?.starred, snoozed: !!on?.snoozed }));
  }

  // AI (31): an OpenAI-compatible server, Check connection, Summarize.
  {
    const mockBase = `http://127.0.0.1:${mock.address().port}/openai/v1`;
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav').getByRole('button', { name: 'AI', exact: true }).click();
    await page.getByLabel('Local MCP server', { exact: true }).check();
    await page.waitForTimeout(1200);
    {
    await page.getByLabel('AI features').check();
    await page.getByLabel('AI provider').selectOption('custom');
    await page.getByLabel('Server address', { exact: true }).fill(mockBase);
    await page.getByLabel('Server address', { exact: true }).press('Tab');
    await page.getByLabel('Model', { exact: true }).fill('e2e-model');
    await page.getByLabel('Model', { exact: true }).press('Tab');
    await page.getByRole('button', { name: 'Add key' }).click();
    await page.getByLabel('API key', { exact: true }).fill('e2e-key');
    await page.getByRole('button', { name: 'Save key' }).click();
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.getByLabel('Show what will be sent').uncheck();
    await page.waitForTimeout(1200);
    await page.getByRole('button', { name: 'Check connection' }).click();
    const conn = page.locator('.srow', { hasText: 'Check connection' });
    await conn.locator('.stat[data-tone="ok"]').waitFor({ timeout: 10000 }).catch(() => {});
    const said = await conn.textContent().catch(() => '');
    check('AI Check connection', (said ?? '').includes('e2e-model answers.') && (said ?? '').includes('Connected'), said ?? '');
    await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    await page.locator('.msg', { hasText: 'Gmail e2e message' }).click();
    await page.getByRole('button', { name: 'Summarize' }).click();
    const sum = await page.locator('.aibox').textContent({ timeout: 15000 }).catch(() => '');
    check('AI summarizes an email with the stored key', (sum ?? '').includes('E2E summary from the mock model.'), (sum ?? '').slice(0, 80));
    }

    // Habits (23, 31): its time of day and the habit of a session are kept; AI gets no names of events, and an answer it cannot use is refused.
    {
      const space = (await call(page, 'bootstrap')).spaces[0].id;
      const habit = { id: await call(page, 'new_id'), title: 'E2E habit', space, perWeek: 2, minutes: 30, part: 'evening', done: [] };
      await call(page, 'save_habit', { habit });
      const part = (await call(page, 'bootstrap')).habits.find((x) => x.id === habit.id)?.part;
      const session = await call(page, 'save_item', { item: { id: await call(page, 'new_id'), kind: 'event', title: 'E2E secret session', calendar: 'local', space, date: tomorrow, start: 1110, end: 1140, icon: 'star', habit: habit.id } });
      const kept = (await call(page, 'items_between', { from: tomorrow, to: tomorrow })).find((x) => x.id === session.id)?.habit;
      check('a habit keeps its time of day, and a session its habit', part === 'evening' && kept === habit.id, `${part}, ${kept === habit.id}`);
      {
      const note = JSON.stringify({ need: 1, planned: [], options: [{ date: tomorrow, start: 1200, load: 30 }, { date: tomorrow, start: 1260, load: 30 }] });
      const text = await call(page, 'ai_preview', { kind: 'habit', id: habit.id, draft: null, note });
      const answer = await call(page, 'ai_do', { kind: 'habit', id: habit.id, note }).then(() => 'used', (e) => String(e?.message ?? e));
      check('AI gets a habit and its free times, without the names of events', text.includes('Habit: E2E habit, 30 minutes, 2 times a week') && text.includes('20:00–20:30, a free day') && !text.includes('secret'), text.slice(0, 160));
      check('an answer that does not fit the free times is not used', answer.includes('did not fit the free times'), answer);
      }
      await call(page, 'delete_item', { id: session.id });
      await call(page, 'delete_habit', { id: habit.id });
    }
  }

  // Settings file (29): export here; the second install imports it below.
  {
    const st = (await call(page, 'bootstrap')).settings;
    await call(page, 'save_settings', { settings: { ...st, evLen: 45 } });
    settingsFile = await call(page, 'export_settings');
    const doc = JSON.parse(readFileSync(settingsFile, 'utf8'));
    check("settings export to a file without this PC's own", doc.timestack === 'settings' && doc.settings.evLen === 45 && !('autostart' in doc.settings) && doc.spaces.length > 0, settingsFile);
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
    const quietHours = page.getByLabel('Do not disturb hours', { exact: true });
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

  // A mail server that stops answering (14): the account shows Syncing…, Sync now
  // says it is still syncing, and after 2 minutes of silence the reason shows.
  {
    await page.locator('.rail .nav', { hasText: 'Settings' }).click();
    await page.locator('.snav button', { hasText: 'Accounts' }).click();
    await page.getByRole('button', { name: 'Add account' }).first().click();
    await page.getByRole('button', { name: /Any other mailbox/ }).click();
    await page.locator('#m-svc').selectOption('other');
    await page.locator('#m-name').fill('Stalled mail');
    await page.locator('#m-addr').fill('stalled@e2e.example');
    await page.locator('#m-pw').fill('any');
    await page.locator('#m-imap').fill(`imap+plain://127.0.0.1:${stalled.address().port}`);
    await page.locator('#m-smtp').fill('smtp+plain://127.0.0.1:3025');
    await page.getByRole('button', { name: 'Add mailbox' }).click();
    const row = page.locator('.acct-row', { hasText: 'Stalled mail' });
    check('a first sync shows Syncing…', await row.locator('.stat', { hasText: 'Syncing…' }).waitFor({ timeout: 15000 }).then(() => true, () => false));
    await page.getByRole('button', { name: 'Sync now' }).click();
    const said = (await page.locator('.toast', { hasText: 'still syncing' }).textContent({ timeout: 90000 }).catch(() => '')) ?? '';
    check('Sync now says the stalled account is still syncing', said.includes('Stalled mail is still syncing.'), said.slice(0, 160));
    const reason = (await row.locator('.err-text').textContent({ timeout: 180000 }).catch(() => '')) ?? '';
    const secs = selects.length ? Math.round((Date.now() - selects[0]) / 1000) : -1;
    check('a server that stops answering fails the sync after 2 minutes', reason.includes('stopped answering for 2 minutes') && secs >= 115 && secs < 180, `"${reason}" ${secs} s after SELECT`);
    check('the stalled account shows Problem', ((await row.locator('.stat').textContent().catch(() => '')) ?? '').includes('Problem'));
    // A sync that has ended no longer reads "Syncing…" (the window is told after the account is free).
    const others = await page.locator('.acct-row', { hasNotText: 'Stalled mail' }).locator('.stat').allTextContents();
    check('accounts whose sync ended do not show Syncing…', others.length > 0 && !others.some((t) => t.includes('Syncing')), others.join(', '));
    await row.getByRole('button', { name: /^More for/ }).click();
    await page.getByRole('menuitem', { name: 'Remove' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Remove account' }).click();
    await row.waitFor({ state: 'detached', timeout: 10000 }).catch(() => {});
  }

  // A dropped connection (14): the first read goes on from its last batch; a
  // connection closed later shows why and removes no mail from this PC; and
  // accounts sync at the same time.
  {
    const { seen } = dropping;
    const add = (name, at = dropping.port) => call(page, 'add_imap', { mailbox: { name, address: `${name.toLowerCase()}@e2e.example`, password: 'any', imap: `imap+plain://127.0.0.1:${at}`, smtp: 'smtp+plain://127.0.0.1:3025', space: null } });
    const state = async (id) => (await call(page, 'accounts')).find((a) => a.id === id);
    const kept = async (id) => (await call(page, 'mail_list', { folder: 'inbox', accounts: [id], unread: false, starred: false, files: false, query: '', offset: 0, limit: 100 })).length;
    // A sync the app started itself may be running: wait for it, then sync again.
    const sync = async (id) => {
      for (let i = 0; i < 60 && (await state(id)).syncing; i++) await page.waitForTimeout(500);
      await call(page, 'sync_now');
      for (let i = 0; i < 60 && (await state(id)).syncing; i++) await page.waitForTimeout(500);
      return state(id);
    };
    const one = await add('Dropping');
    for (let i = 0; i < 60 && !(await state(one.id)).synced; i++) await page.waitForTimeout(500);
    const first = await state(one.id);
    check('a connection dropped in the first read is opened again', first.synced > 0 && !first.error && (await kept(one.id)) === 45, `${await kept(one.id)} of 45, ${first.error ?? 'no problem'}`);
    check('the first read goes on from its last batch', seen.bodies.length === 45 && new Set(seen.bodies).size === 45 && seen.searches.some((q) => q.startsWith('UID 21:* SINCE ')), `${seen.bodies.length} bodies; ${seen.searches.join(' | ')}`);
    seen.mode = 'end';
    const ended = await sync(one.id);
    check('a closed connection shows why', (ended.error ?? '').includes('the connection to the mail server was lost'), ended.error ?? 'no problem');
    check('a closed connection removes no mail from this PC', (await kept(one.id)) === 45, `${await kept(one.id)} of 45`);
    seen.mode = 'ok';
    const again = await sync(one.id);
    check('the next sync works again and reads nothing twice', !again.error && (await kept(one.id)) === 45 && seen.bodies.length === 45, `${again.error ?? 'no problem'}, ${seen.bodies.length} bodies`);
    // Mark all as read (16): only what the list holds, in one request, in the background:
    // lists stay quick while a slow server is asked. A refusal, or a folder whose UIDs now
    // name other emails, changes nothing here.
    const list = { folder: 'inbox', accounts: [one.id], starred: false, files: false, plan: false, query: '' };
    const unread = async () => (await call(page, 'mail_list', { ...list, unread: true, offset: 0, limit: 100 })).length;
    const unreadAtFirst = await unread();
    const starredOnly = await call(page, 'mail_read_all', { ...list, starred: true });
    check('Mark all as read with Starred on leaves the others unread', unreadAtFirst === 45 && starredOnly.emails === 0 && (await unread()) === 45 && !seen.stores.length, `${starredOnly.emails} marked, ${await unread()} of ${unreadAtFirst} unread`);
    const noMailbox = await call(page, 'mail_read_all', { ...list, accounts: [] });
    check('Mark all as read without a mailbox marks nothing', noMailbox.emails === 0 && (await unread()) === 45);
    seen.slow = 3000;
    const started = Date.now();
    const running = call(page, 'mail_read_all', list);
    for (let i = 0; i < 100 && !seen.stores.length; i++) await page.waitForTimeout(50);
    const second = await call(page, 'mail_read_all', list).then(() => 'it started', (e) => String(e?.message ?? e));
    const waits = [];
    for (let i = 0; i < 10; i++) {
      const at = Date.now();
      await kept(one.id);
      await call(page, 'mail_folder_counts', { accounts: [] });
      waits.push(Date.now() - at);
    }
    const listsDone = Date.now() - started;
    const marked = await running;
    const took = Date.now() - started;
    seen.slow = 0;
    check('lists stay quick while emails are marked', Math.max(...waits) < 500 && listsDone < took, `slowest ${Math.max(...waits)} ms; ten done at ${listsDone} ms, the marking at ${took} ms`);
    check('a second Mark all as read waits for the first', second.includes('still being marked'), second.slice(0, 120));
    check('45 emails are marked read in one request', marked.emails === 45 && marked.changed.length === 45 && !marked.failed && seen.stores.length === 1 && (await unread()) === 0, `${marked.emails} marked, ${seen.stores.length} requests`);
    await sync(one.id);
    check('a sync keeps them read', (await unread()) === 0, `${await unread()} unread`);
    const undone = await call(page, 'mail_mark', { ids: marked.changed, read: false, copies: false });
    check('Undo marks the same emails unread again', undone.changed.length === 45 && seen.stores.length === 2 && (await unread()) === 45, `${undone.changed.length} unread again`);
    seen.refuse = true;
    const refused = await call(page, 'mail_read_all', list);
    seen.refuse = false;
    check('a refused change is reported and not kept', refused.emails === 0 && refused.failed === 45 && !!refused.error && (await unread()) === 45, refused.error ?? 'no reason');
    // Straight after a sync, so none reads the new UIDVALIDITY first.
    await sync(one.id);
    const asked = seen.stores.length;
    seen.validity = 8;
    const rebuilt = await call(page, 'mail_read_all', list);
    seen.validity = 7;
    check('UIDs of a rebuilt folder are not used', rebuilt.failed === 45 && (rebuilt.error ?? '').includes('was rebuilt') && seen.stores.length === asked, rebuilt.error ?? 'no reason');
    const two = await add('Second');
    for (let i = 0; i < 60 && !(await state(two.id)).synced; i++) await page.waitForTimeout(500);
    seen.together = 0;
    await sync(two.id);
    check('accounts sync at the same time', seen.together >= 2, `${seen.together} together`);
    for (const a of [one, two]) await call(page, 'remove_account', { id: a.id });

    // Emails a server does not send (14): the others come, and these are asked for again.
    const server = folders.state;
    server.refuse.add(7);
    server.bare.add(30);
    const three = await add('Folders', folders.port);
    for (let i = 0; i < 60 && !(await state(three.id)).synced; i++) await page.waitForTimeout(500);
    const inFolder = (folder) => call(page, 'mail_list', { folder, accounts: [three.id], unread: false, starred: false, files: false, query: '', offset: 0, limit: 100 });
    const find = async (n, folder) => (await inFolder(folder)).filter((m) => m.subject === `Folder message ${n}`);
    const firstRead = (await inFolder('inbox')).map((m) => m.subject);
    check('one email a server does not send does not hold back the others', firstRead.length === 43 && !firstRead.includes('Folder message 7') && !firstRead.includes('Folder message 30'), `${firstRead.length} of 43`);
    for (let i = 0; i < 60 && (await state(three.id)).syncing; i++) await page.waitForTimeout(500);
    server.refuse.clear();
    server.bare.clear();
    server.fetched.length = 0;
    const caughtUp = await sync(three.id);
    check('the next sync reads what the server did not send, and nothing else again', !caughtUp.error && (await kept(three.id)) === 45 && server.fetched.join(' ') === [7, 30].map(server.uid).join(','), `${await kept(three.id)} of 45; asked for ${server.fetched.join(' ')}`);

    // Undo of a move (16): on the server too, whether or not it says the new UID.
    await page.locator('.spaces .spc', { hasText: 'All' }).click();
    await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    for (const [n, says] of [[45, true], [44, false]]) {
      server.says = says;
      await page.locator('.fold', { hasText: 'All inboxes' }).click();
      await page.locator('.msg', { hasText: `Folder message ${n}` }).click();
      await page.locator('.mread-bar').getByRole('button', { name: 'Archive' }).click();
      const undo = page.locator('.toast:not([inert])', { hasText: 'Archived.' }).last().getByRole('button', { name: 'Undo' });
      await undo.waitFor({ timeout: 5000 }).catch(() => {});
      const archived = server.where(n);
      await undo.click({ timeout: 3000 }).catch(() => {});
      for (let i = 0; i < 20 && server.where(n) !== 'INBOX'; i++) await page.waitForTimeout(250);
      const there = server.where(n);
      await sync(three.id);
      const now = [(await find(n, 'inbox')).length, (await find(n, 'archive')).length];
      check(`Undo of Archive moves the email back on the server${says ? '' : ' that does not say its new UID'}`, archived === 'Archive' && there === 'INBOX' && now.join() === '1,0', `${archived}, then ${there}; here ${now[0]} in the inbox, ${now[1]} in Archive`);
    }
    server.says = true;
    const [pinned] = await find(43, 'inbox');
    await call(page, 'mail_action', { ids: [pinned.id], action: 'pin' });
    const toArchive = await call(page, 'mail_action', { ids: [pinned.id], action: 'archive' });
    await sync(three.id);
    const archivedHere = await find(43, 'archive');
    const toTrash = await call(page, 'mail_action', { ids: toArchive.map((m) => m.id), action: 'trash' });
    const inTrash = server.where(43);
    await call(page, 'mail_move_back', { moved: toTrash });
    const fromTrash = server.where(43);
    const stale = await call(page, 'mail_move_back', { moved: toTrash }).then(() => 'moved', (e) => String(e?.message ?? e));
    check('an email keeps its pin and one record through a move and a sync', archivedHere.length === 1 && archivedHere[0].pinned && archivedHere[0].id === toArchive[0]?.id, `${archivedHere.length} in Archive, pinned ${archivedHere[0]?.pinned}`);
    check('Undo of Delete in Archive moves it back to Archive', toTrash[0]?.from === 'archive' && inTrash === 'Trash' && fromTrash === 'Archive', `${inTrash}, then ${fromTrash}`);
    check('Undo says when the email is no longer there', stale.includes('could not be moved back'), stale);

    // Older email (29): none until it is asked for, then all of it, and only once.
    {
      const before = (await call(page, 'bootstrap')).settings;
      const set = (more) => call(page, 'save_settings', { settings: { ...before, ...more } });
      const old = async () => (await Promise.all(['inbox', 'archive', 'sent', 'trash'].map(inFolder))).flat().filter((m) => m.subject.startsWith('Old message'));
      const costs = () => call(page, 'mail_older_count', { period: 'all' });
      const status = async (id) => (await call(page, 'mail_older_status')).find((o) => o.account === id);
      const start = (id) => call(page, 'mail_older_start', { accounts: [id], period: 'all' }).then(() => 'started', (e) => String(e?.message ?? e));
      const until = async (id, ...states) => { for (let i = 0; i < 80 && !states.includes((await status(id))?.state); i++) await page.waitForTimeout(250); return status(id); };
      const everyCost = await costs();
      const plain = everyCost.find((c) => c.account === three.id);
      server.gmail = true;
      server.fetched.length = 0;
      const cost = (await costs()).find((c) => c.account === three.id);
      const unsaved = await start(three.id);
      // A rule that deletes is for new email; one that sorts applies to older email too.
      const rule = (then) => ({ field: 'subject', contains: 'Old message', then });
      await set({ offlineMail: 'all', mailRules: [rule('trash'), rule('stack:receipts')] });
      await sync(three.id);
      check('older email is counted, without what Gmail has in two folders', plain.emails === 30 && cost.emails === 29 && cost.bytes > 0 && cost.days === 1 && !cost.error, `${plain.emails}, and ${cost.emails} as Gmail, about ${cost.bytes} bytes; ${cost.error}`);
      check('a longer offline period downloads nothing on its own', unsaved.includes('was not saved') && (await old()).length === 0 && !server.fetched.length, `${unsaved} ${(await old()).length} here`);
      server.slow = 1500;
      await start(three.id);
      const bar = page.locator('.titlebar .syncst', { hasText: /^Downloading email \d+%$/ });
      const inBar = await bar.waitFor({ timeout: 8000 }).then(() => bar.textContent(), () => 'nothing');
      await bar.click({ timeout: 3000 }).catch(() => {});
      const line = page.getByRole('progressbar', { name: 'Download of the older email of Folders' });
      const ofAll = await line.getAttribute('aria-valuemax', { timeout: 3000 }).catch(() => null);
      const at = await page.locator('.sbody > h2').textContent({ timeout: 3000 }).catch(() => null);
      for (let i = 0; i < 40 && (await old()).length < 10; i++) await page.waitForTimeout(250);
      await call(page, 'mail_older_stop', { account: three.id });
      await page.waitForTimeout(4000);
      const stopped = (await old()).length;
      check('the title bar shows a download, and opens its progress', /^Downloading email \d+%$/.test(inBar ?? '') && at === 'Storage' && ofAll === '29' && (await bar.count()) === 0, `${inBar}; ${at}, of ${ofAll}; ${await bar.count()} in the title bar after Stop`);
      check('Stop ends the download and keeps what is here', stopped >= 10 && stopped < 29 && !(await status(three.id)), `${stopped} of 29`);
      server.slow = 0;
      server.refuse.add(1003);
      await start(three.id);
      for (let i = 0; i < 80 && !(await status(three.id))?.error; i++) await page.waitForTimeout(250);
      const waits = await status(three.id);
      const without = await old();
      check('it goes on from there, also past an email the server does not send', without.length === 28 && waits?.state === 'waiting' && !!waits.error, `${without.length} of 28; ${waits?.state}: ${waits?.error}`);
      server.refuse.clear();
      server.fetched.length = 0;
      await start(three.id);
      const done = await until(three.id, 'done');
      const all = await old();
      check('then it is asked for again, alone, and the download is done', done?.state === 'done' && done.failed === 0 && all.length === 29 && server.fetched.join(' ') === String(server.uid(1003)), `${all.length} of 29; asked for ${server.fetched.join(' ')}; ${done?.state}`);
      const there = Array.from({ length: 25 }, (_, i) => server.where(1001 + i));
      const inInbox = all.filter((m) => m.folder === 'inbox');
      check('rules sort older email but do not delete it', !there.some((f) => f.includes('Trash')) && inInbox.length === 25 && inInbox.every((m) => m.stack === 'receipts' && m.unread) && all.every((m) => m.folder !== 'trash'), `${inInbox.filter((m) => m.stack === 'receipts').length} of 25 sorted`);
      check('folders with only older email are read, each email once', new Set(all.map((m) => m.subject)).size === 29 && all.filter((m) => m.folder === 'sent').length === 2 && all.filter((m) => m.folder === 'archive').length === 2, all.filter((m) => m.folder !== 'inbox').map((m) => m.subject).join(', '));
      server.fetched.length = 0;
      await sync(three.id);
      check('a sync keeps older email and reads none of it again', (await old()).length === 29 && !server.fetched.length, `${(await old()).length} of 29`);

      const accounts = await call(page, 'accounts');
      const costOf = (kind) => everyCost.find((c) => c.account === accounts.find((a) => a.kind === kind)?.id);
      const google = costOf('google'), outlook = costOf('microsoft');
      await start(google?.account);
      const fromGoogle = await until(google?.account, 'done');
      const older = (await call(page, 'mail_list', { folder: 'inbox', accounts: [google?.account], unread: false, starred: false, files: false, query: '', offset: 0, limit: 100 })).filter((m) => m.subject === 'Gmail older message');
      check('older email comes from Gmail too, and is offered for Outlook', google?.emails === 1 && fromGoogle?.state === 'done' && older.length === 1 && outlook?.available === true, `${google?.emails} counted, ${older.length} here, ${fromGoogle?.state}; Outlook available: ${outlook?.available}`);
      await set({});
    }
    await call(page, 'remove_account', { id: three.id });
  }

  // Only the emails that show or are selected are changed (16): in the window, in the database and on the server.
  {
    const server = picks.state;
    const box = await call(page, 'add_imap', { mailbox: { name: 'Picks', address: 'me@e2e.example', password: 'any', imap: `imap+plain://127.0.0.1:${picks.port}`, smtp: 'smtp+plain://127.0.0.1:3025', space: null } });
    const until = async (done, tries = 40) => { for (let i = 0; i < tries; i++) { if (await done()) return true; await page.waitForTimeout(250); } return false; };
    const list = (more) => call(page, 'mail_list', { folder: 'inbox', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0, limit: 100, ...more });
    const here = async (more) => (await list({ accounts: [box.id], ...more })).map((m) => Number(m.subject.split(' ').pop())).sort((a, b) => a - b).join();
    // In the mailboxes there are, as All inboxes shows them. Without any, it is also the email of those removed above.
    const boxes = (await call(page, 'accounts')).filter((a) => a.mail).map((a) => a.id);
    const unread = async () => (await list({ accounts: boxes, unread: true })).map((m) => m.id).sort().join();
    const seenThere = () => server.marked('\\Seen').join();
    const row = (n) => page.locator('.mlist .mrow:not([inert])').filter({ has: page.locator('.subj', { hasText: new RegExp(`^Folder message ${n}$`) }) });
    // Also those that are leaving, so one that stays behind is found.
    const rows = async () => (await page.locator('.mlist .mrow .subj').allTextContents()).map((t) => t.replace('Folder message ', '')).join();
    const toast = (text) => page.locator('.toast:not([inert])', { hasText: text }).last();
    const shows = (what, timeout = 10000) => what.waitFor({ timeout }).then(() => true, () => false);
    // A button that is missing fails its check, not the run.
    const click = (what) => what.click({ timeout: 3000 }).then(() => true, () => false);
    const textOf = async (what) => ((await what.textContent({ timeout: 1000 }).catch(() => '')) ?? '').trim();
    const title = page.locator('.mread h2');
    const bar = page.getByRole('toolbar', { name: 'Selected emails' });
    await until(async () => (await here()).split(',').length === 60, 120);
    await page.locator('.spaces .spc', { hasText: 'All' }).click();
    await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    await page.locator('.fold', { hasText: 'All inboxes' }).click();
    await shows(row(60), 20000);
    const before = await unread();
    const count = before.split(',').length;

    const markAll = page.getByRole('button', { name: 'Mark all as read' });
    const ask = page.getByRole('dialog', { name: /emails as read\?$/ });
    await click(markAll);
    await shows(ask, 5000);
    const asks = (await textOf(ask.getByRole('heading'))) === `Mark ${count} emails as read?`;
    const focus = await page.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
    await click(ask.getByRole('button', { name: 'Cancel' }));
    await page.waitForTimeout(1500);
    const untouched = (await unread()) === before && !seenThere();
    check('Mark all as read asks before it takes in more than 50 emails, and Cancel changes none', count >= 60 && asks && focus === 'Cancel' && untouched, `${count} unread; asked: ${asks}, focus on ${focus.slice(0, 20)}, unchanged: ${untouched}`);
    await click(markAll);
    await click(ask.getByRole('button', { name: 'Mark as read' }));
    const told = await shows(toast(`Marked ${count} emails as read.`), 20000);
    const allSeen = await until(() => server.marked('\\Seen').length === 60);
    const none = !(await unread());
    // Other messages are gone after 4.5 seconds.
    await page.waitForTimeout(8000);
    const undone = await click(toast(`Marked ${count} emails as read.`).getByRole('button', { name: 'Undo' }));
    const back = await until(async () => (await unread()) === before && !seenThere());
    check('after a yes it marks them all, and Undo is still there 8 seconds later', told && allSeen && none && undone && back, `said: ${told}, on the server: ${allSeen}, none unread: ${none}, Undo: ${undone}, unread again: ${back}`);

    {
      const needs = page.getByRole('button', { name: /needs? you$/ });
      await click(page.getByRole('button', { name: 'What needs me' }));
      await shows(needs, 15000);
      await until(async () => (await rows()) === '60,57,52', 12);
      const found = await rows();
      const pressed = await needs.getAttribute('aria-pressed', { timeout: 1000 }).catch(() => '');
      const pills = (await page.locator('.mlist .mrow .pill.need').allTextContents()).map((t) => t.trim().split(':')[0]).join();
      check('What needs me shows only the emails the model found', found === '60,57,52' && pressed === 'true' && pills === 'Needs a reply,To do,Needs a reply', `${found.slice(0, 60)}; pressed: ${pressed}; ${pills.slice(0, 60)}`);
      const only = page.getByRole('button', { name: 'Mark 3 as read', exact: true });
      const noAll = (await markAll.count()) === 0;
      // Without it, the button that is there instead: what it takes in is the bug that was seen.
      await click((await only.count()) ? only : markAll);
      await shows(toast('as read.'));
      await until(() => server.marked('\\Seen').length >= 3);
      const marks = seenThere(), left = (await unread()).split(',').filter(Boolean).length;
      check('Mark 3 as read marks only those 3, here and on the server', noAll && marks === '52,57,60' && left === count - 3, `on the server: ${marks.slice(0, 60)}; ${left} of ${count} still unread`);
      await click(toast('as read.').getByRole('button', { name: 'Undo' }));
      const again = await until(async () => (await unread()) === before && !seenThere());
      check('its Undo marks those 3 unread again', again, `read on the server: ${seenThere().slice(0, 60) || 'none'}`);

      const opened = [];
      for (const n of [60, 57, 52, 60]) {
        await page.keyboard.press('j');
        await shows(title.filter({ hasText: `Folder message ${n}` }), 5000);
        opened.push((await textOf(title)).replace('Folder message ', ''));
        // The title shows before the text. An email left before its text shows was not read, and stays unread.
        await until(() => server.marked('\\Seen').includes(n));
      }
      check('J opens only the emails that show, and reads no other', opened.join() === '60,57,52,60' && seenThere() === '52,57,60', `${opened.join()}; read on the server: ${seenThere()}`);

      await row(60).locator('.mpick').check({ timeout: 3000 }).catch(() => {});
      await page.getByRole('checkbox', { name: 'Select all' }).check({ timeout: 3000 }).catch(() => {});
      const threeSelected = (await textOf(bar)).includes('3 selected');
      // Never more than those.
      if (threeSelected) await click(bar.getByRole('button', { name: 'Archive' }));
      const zero = await shows(page.getByRole('button', { name: '0 need you' }));
      await until(async () => !(await rows()), 12);
      const rest = await rows();
      const says = (await textOf(page.locator('.mlist'))).includes('Nothing here needs you now.');
      const buttons = await page.getByRole('button', { name: /^Mark .+ as read$/ }).count();
      const moved = Array.from({ length: 60 }, (_, i) => i + 1).filter((n) => server.where(n) === 'Archive').join();
      check('with its last email gone, the view stays on and offers nothing to mark', threeSelected && zero && !rest && says && !buttons && moved === '52,57,60', `3 selected: ${threeSelected}, 0 need you: ${zero}, rows: ${rest.slice(0, 40) || 'none'}, buttons: ${buttons}; in Archive: ${moved}`);
      await click(needs);
      const others = await shows(row(59));
      const stillUnread = (await unread()).split(',').length;
      check('turning the view off shows the other emails, still unread', others && stillUnread === count - 3, `shown: ${others}; ${stillUnread} of ${count - 3}`);
    }

    // The keys of the bar change the selected emails, not the open one.
    const readBefore = server.marked('\\Seen');
    await click(row(59).locator('.msg'));
    await shows(title.filter({ hasText: 'Folder message 59' }));
    const press = async (key) => {
      for (const n of [58, 56]) await row(n).locator('.mpick').check({ timeout: 3000 }).catch(() => {});
      await shows(bar.getByText('2 selected'), 3000);
      // The keys do nothing in a check box.
      await click(title);
      await page.keyboard.press(key);
    };
    await press('s');
    const starred = await until(async () => server.marked('\\Flagged').join() === '56,58' && (await here({ starred: true })) === '56,58');
    await press('u');
    const read = [...readBefore, 56, 58, 59].sort((a, b) => a - b).join();
    const marked = await until(() => seenThere() === read);
    await press('e');
    const archived = await until(() => server.where(56) === 'Archive' && server.where(58) === 'Archive');
    await page.waitForTimeout(1000);
    const stays = server.where(59) === 'INBOX' && (await textOf(title)).includes('Folder message 59');
    check('S, U and E change the selected emails, not the open one', starred && marked && archived && stays, `starred: ${starred}; read: ${marked}; archived: ${archived}; the open one stays: ${stays}`);

    // Removing a mailbox (14): its email shows nowhere at once and is deleted in the background, with
    // everything else as quick as before. 400 emails of about 120 KB are imported into it first.
    {
      const words = (n, count) => Array.from({ length: count }, (_, i) => `w${(n * 31 + i * 17) % 20000}`).join(' ').replace(/(.{70}) /g, '$1\n');
      const file = Array.from({ length: 76 }, (_, i) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef'[i % 32]).join('');
      const large = (n) => `From big@e2e Tue Nov 24 10:00:00 2026\nFrom: Big Sender <big@e2e.example>\nTo: me@e2e.example\nSubject: Large ${n}\nMessage-ID: <large${n}@e2e>\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=part\n\n--part\nContent-Type: text/plain\n\n${words(n, 900)}\n--part\nContent-Type: application/octet-stream; name=a.bin\nContent-Disposition: attachment; filename=a.bin\nContent-Transfer-Encoding: base64\n\n${`${file}\n`.repeat(1500)}--part--\n\n`;
      writeFileSync(join(tbProfile, 'Mail', 'Local Folders', 'Large'), Array.from({ length: 400 }, (_, n) => large(n)).join(''));
      const path = (await call(page, 'thunderbird_scan')).flatMap((x) => x.folders).find(([name]) => name === 'Large')?.[1];
      const [added] = await call(page, 'import_mail_path', { account: box.id, path });
      const removed = () => call(page, 'mail_removed');
      const earlier = await until(async () => !(await removed()).length, 480);
      check('the email of the mailboxes removed above is deleted', earlier, JSON.stringify((await removed()).map((r) => r.emails)));
      const stored = async () => (await call(page, 'mail_storage'))[0];
      const known = async () => (await call(page, 'people_suggest', { query: 'big@e2e' })).length;
      const one = (await list({ folder: 'archive', accounts: [box.id], query: 'Large' }))[0];
      const total = await stored(), knew = await known();
      const others = boxes.filter((id) => id !== box.id);
      const wal = () => { try { return Math.round(statSync(join(data, 'timestack.db-wal')).size / 1e6); } catch { return 0; } };

      await page.locator('.rail .nav', { hasText: 'Settings' }).click();
      await page.locator('.snav button', { hasText: 'Accounts' }).click();
      const account = page.locator('.acct-row', { hasText: 'Picks' });
      await account.getByRole('button', { name: /^More for/ }).click();
      await page.getByRole('menuitem', { name: 'Remove' }).click();
      const asked = await textOf(page.getByRole('dialog'));
      const at = Date.now();
      await page.getByRole('dialog').getByRole('button', { name: 'Remove account' }).click();
      await page.getByRole('dialog').waitFor({ state: 'detached', timeout: 20000 }).catch(() => {});
      const closed = Date.now() - at;
      const first = await removed();
      const hidden = (await known()) === 0 && !(await list()).some((m) => m.account === box.id) && !(await list({ folder: 'archive' })).some((m) => m.account === box.id);
      check('removing a mailbox says its email is deleted, and it shows nowhere at once', asked.includes('its email are deleted from this PC') && added === 400 && knew === 1 && hidden && closed < 3000, `${added} imported, suggested ${knew} time before, hidden: ${hidden}, the window closed after ${closed} ms`);

      // Meanwhile: lists, counts, saving, and an email opened in the window.
      const took = { list: 0, counts: 0, save: 0, open: 0 };
      let samples = 0, most = wal();
      const timed = async (what, work) => { const t = Date.now(); await work(); took[what] = Math.max(took[what], Date.now() - t); };
      const note = await call(page, 'save_item', { item: { id: await call(page, 'new_id'), kind: 'task', title: 'E2E meanwhile', calendar: 'local', space: null, date: tomorrow, start: null, end: null, icon: 'task' } });
      await page.locator('.rail .nav', { hasText: 'Mail' }).click();
      await page.locator('.fold', { hasText: 'All inboxes' }).click();
      for (let left = first; left.some((r) => r.deleting) && Date.now() - at < 120000; left = await removed()) {
        samples += 1;
        most = Math.max(most, wal());
        await timed('list', () => list({ accounts: others }));
        await timed('counts', () => call(page, 'mail_folder_counts', { accounts: others }));
        await timed('save', () => call(page, 'save_item', { item: { ...note, title: `E2E meanwhile ${samples}` } }));
        if (samples % 5 === 1) {
          const subject = samples % 10 === 1 ? 'Gmail e2e message' : 'Outlook e2e message';
          await timed('open', async () => { await click(page.locator('.mlist .msg', { hasText: subject })); await shows(title.filter({ hasText: subject }), 10000); });
        }
        await page.waitForTimeout(20);
      }
      const gone = await until(async () => !(await removed()).length, 240);
      const deleted = total - (await stored());
      const body = await call(page, 'mail_body', { id: one?.id ?? '' }).then((b) => `${b.html}${b.text}`.trim(), () => '');
      check('its email is deleted from this PC', gone && deleted === 460 && !!one && !body, `${deleted} of 460 deleted in ${Math.round((Date.now() - at) / 1000)} s; its text is ${body ? 'still there' : 'gone'}`);
      check('lists, counts, saving and opening an email stay quick meanwhile', samples >= 5 && Object.values(took).every((ms) => ms < 1000), `${samples} times; slowest list ${took.list}, counts ${took.counts}, save ${took.save}, open ${took.open} ms`);
      check('the write-ahead log stays small', most < 150, `at most ${most} MB`);
      await call(page, 'delete_item', { id: note.id });
    }
  }

  // Countdowns (07): added in the window, kept through a reload, and drawn for how near their day is.
  {
    const day = (n) => { const d = new Date(); d.setDate(d.getDate() + n); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
    const space = (await call(page, 'bootstrap')).spaces.find((s) => s.name === 'Life').id;
    const minute = new Date().getHours() * 60 + new Date().getMinutes();
    // It is going on now, so the countdown with its name says until when.
    const launch = await call(page, 'save_item', { item: { id: await call(page, 'new_id'), kind: 'event', title: 'E2E launch', calendar: 'local', space, date: day(0), start: Math.max(0, minute - 5), end: Math.min(1439, minute + 30), icon: 'star' } });
    await page.locator('.rail .nav', { hasText: 'Today' }).click();
    for (const [name, days] of [['E2E launch', 0], ['E2E anniversary', 0], ['E2E dentist', 1], ['E2E trip', 10]]) {
      await page.locator('.card', { hasText: 'Countdowns' }).getByRole('button', { name: 'Add' }).click();
      await page.locator('#c-name').fill(name);
      await page.locator('#c-date').fill(day(days));
      await page.locator('#c-sp').selectOption({ label: 'Life' });
      await page.getByRole('button', { name: 'Create countdown' }).click();
      await page.getByRole('dialog').waitFor({ state: 'detached' });
    }
    await page.reload();
    await page.locator('.app').waitFor({ timeout: 20000 });
    await page.locator('.rail .nav', { hasText: 'Today' }).click();
    await page.locator('.cdown', { hasText: 'E2E trip' }).scrollIntoViewIfNeeded({ timeout: 10000 }).catch(() => {});
    await page.waitForTimeout(800);
    const drawn = await page.locator('.cdown').evaluateAll((all) => all.map((el) => {
      const tile = el.querySelector('.n'), box = (x) => x.getBoundingClientRect();
      const t = box(tile), edit = box(el.querySelector('button')), middle = (edit.top + edit.bottom) / 2;
      return {
        name: el.querySelector('.tx b').textContent, line: el.querySelector('.tx > span').textContent, tile: tile.innerText.replace(/\s+/g, ' ').trim(),
        week: el.classList.contains('cd-week'), star: !!tile.querySelector('svg'), dots: el.querySelectorAll('.hdots i.on').length, of: el.querySelectorAll('.hdots i').length,
        color: getComputedStyle(tile).backgroundColor, top: box(el).top, bottom: box(el).bottom,
        fits: [...tile.children].every((x) => box(x).left >= t.left && box(x).right <= t.right), beside: edit.left > t.right && middle > t.top && middle < t.bottom,
      };
    }));
    const [now, plain, next, far] = ['E2E launch', 'E2E anniversary', 'E2E dentist', 'E2E trip'].map((name) => drawn.find((c) => c.name === name) ?? {});
    check('on its day, a countdown has a star and says how far the event with its name is', now.star && plain.star && /^Now, until .+ · Life$/.test(now.line) && plain.line === 'It’s today · Life' && now.tile === 'Today' && now.dots === 7, `${now.line} | ${plain.line} | ${now.tile}, ${now.dots} dots`);
    check('in its last week it has its color and dots, and before that neither', next.week && next.line === 'Tomorrow · Life' && next.tile === '1 day' && next.dots === 6 && next.of === 7 && !next.star && far.week === false && far.of === 0 && far.tile === '10 days' && next.color === now.color && far.color !== now.color, `${next.line}, ${next.tile}, ${next.dots} of ${next.of}, ${next.color} | ${far.tile}, ${far.of} dots, ${far.color}`);
    check('each countdown has its own row, with Edit beside its tile and nothing outside it', drawn.length === 4 && drawn.every((c, i) => c.fits && c.beside && c.bottom > c.top && (!i || c.top >= drawn[i - 1].bottom)), drawn.map((c) => `${c.name} ${Math.round(c.top)}-${Math.round(c.bottom)}${c.fits ? '' : ' outside'}${c.beside ? '' : ' Edit apart'}`).join('; '));
    for (const c of (await call(page, 'bootstrap')).countdowns.filter((x) => x.title.startsWith('E2E '))) await call(page, 'delete_countdown', { id: c.id });
    await call(page, 'delete_item', { id: launch.id });
  }

  if (mailHost) {
    // The mail checks read every inbox: All in the title bar.
    console.log(`space before the mail checks: ${await page.locator('.spaces .spc[aria-pressed=true]').textContent().catch(() => '?')}`);
    await page.locator('.spaces .spc', { hasText: 'All' }).click();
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
    await page.locator('.fold', { hasText: 'All inboxes' }).click();
    let arrived = false;
    for (let i = 0; i < 20 && !arrived; i++) {
      await page.waitForTimeout(1500);
      await page.locator('.fold', { hasText: 'All inboxes' }).click();
      arrived = (await page.locator('.msg', { hasText: 'First contact' }).count()) > 0;
    }
    check('new mail arrives by IDLE, from a new sender straight into the inbox', arrived);

    // Notifications and Today's Email that needs you (docs/features/07, 26).
    {
      const box = (await call(page, 'bootstrap')).accounts.find((a) => a.user === me)?.id;
      const inbox = () => call(page, 'mail_list', { folder: 'inbox', accounts: [box], unread: true, starred: false, files: false, query: '', offset: 0 });
      const until = async (done, tries = 30) => { for (let i = 0; i < tries; i++) { if (await done()) return true; await page.waitForTimeout(1000); } return false; };
      // How many emails each notification was for.
      const told = () => {
        const logs = join(data, 'logs');
        return readdirSync(logs).sort().flatMap((f) => [...readFileSync(join(logs, f), 'utf8').replace(/\x1b\[[0-9;]*m/g, '').matchAll(/new email announced count=(\d+)/g)].map((m) => Number(m[1])));
      };
      const section = async (name) => {
        await page.locator('.rail .nav', { hasText: 'Settings' }).click();
        await page.locator('.snav button', { hasText: name }).click();
      };
      await section('Notifications');
      const hours = page.getByLabel('Do not disturb hours', { exact: true });
      if (await hours.isChecked()) await hours.uncheck();
      await page.waitForTimeout(6000);
      const before = told().length;
      for (let i = 1; i <= 5; i++) await smtpSend(`sender${i}@example.test`, me, `Burst ${i}`, 'Hello.');
      const all = await until(async () => (await inbox()).filter((m) => m.subject.startsWith('Burst')).length === 5);
      await page.waitForTimeout(6000);
      const early = told().slice(before);
      // What is held comes at once when the time between notifications gets shorter.
      await page.getByLabel('New email', { exact: true }).selectOption('0');
      const sum = () => told().slice(before).reduce((x, y) => x + y, 0);
      await until(() => sum() >= 5, 40);
      const late = told().slice(before);
      check('five emails bring at most one notification at first, and none is lost', all && early.length <= 1 && late.length <= 2 && sum() >= 5, `${early.join('+') || 'none'}, then ${late.join('+')}`);

      const code = 'Partner Center - Action Center - Email Address Verification OTP';
      await smtpSend('verify@example.test', me, code, 'Your code is 123456. Questions?');
      await smtpSend('links@example.test', me, 'E2E link', 'The photos: https://example.test/?id=1');
      await smtpSend('asks@example.test', me, 'E2E question', 'Can you send me the plan?');
      await until(async () => { const s = (await inbox()).map((m) => m.subject); return [code, 'E2E link', 'E2E question'].every((x) => s.includes(x)); });
      const needs = async () => (await call(page, 'mail_needs', { accounts: [box] })).map((m) => m.subject);
      const asked = await needs();
      check('a question needs you, a one-time code and a link do not', asked.join() === 'E2E question', asked.join(', '));
      const question = (await inbox()).find((m) => m.subject === 'E2E question');
      execFileSync(exe, ['--uri', `timestack://mail/${question?.id}`], { env });
      const opened = await page.locator('.mread h2', { hasText: 'E2E question' }).waitFor({ timeout: 10000 }).then(() => true, () => false);
      const gone = await until(async () => (await needs()).length === 0, 10);
      check('the link of a notification opens its email, which then no longer needs you', opened && gone, `${opened}, ${gone}`);

      // A sound file: refused, then kept, played (it is silent) and removed.
      const refused = await call(page, 'keep_own_sound', { event: 'mail', data: btoa('ID3 song') }).catch((e) => String(e));
      const outside = await call(page, 'keep_own_sound', { event: '../mail', data: null }).catch((e) => String(e));
      const kept = join(data, 'sounds', 'mail.wav');
      check('only a .wav file is kept, under a known name', String(refused).includes('.wav') && String(outside).includes('Unknown') && !existsSync(kept), `${refused} | ${outside}`);
      if ((await call(page, 'own_sounds')).can) {
        const wav = Buffer.alloc(44 + 1600);
        wav.write('RIFF', 0); wav.writeUInt32LE(wav.length - 8, 4); wav.write('WAVEfmt ', 8); wav.writeUInt32LE(16, 16);
        wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22); wav.writeUInt32LE(8000, 24); wav.writeUInt32LE(16000, 28); wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34);
        wav.write('data', 36); wav.writeUInt32LE(1600, 40);
        await section('Notifications');
        await page.getByRole('button', { name: 'Manage: Sounds' }).click();
        const dialog = page.getByRole('dialog', { name: 'Change sound' });
        const change = async (sound) => {
          await page.getByRole('button', { name: 'Change: New email' }).click();
          await dialog.getByLabel(sound).check();
          if (sound === 'Your own sound') await dialog.locator('input[type=file]').setInputFiles({ name: 'silence.wav', mimeType: 'audio/wav', buffer: wav });
          await dialog.getByRole('button', { name: 'Save changes' }).click();
          await dialog.waitFor({ state: 'detached', timeout: 10000 });
        };
        await change('Your own sound');
        const same = existsSync(kept) && readFileSync(kept).equals(wav);
        await page.getByRole('button', { name: 'Test: New email' }).click();
        await page.waitForTimeout(2000);
        const logs = join(data, 'logs');
        const problem = readdirSync(logs).map((f) => readFileSync(join(logs, f), 'utf8')).join().match(/notification: .*/)?.[0] ?? '';
        await change('Windows default');
        check('a sound file is kept, used without a problem and removed', same && !problem && !existsSync(kept), problem || `${same}, ${existsSync(kept)}`);
      } else console.log('SKIP sound file: this version of Windows does not tell when Do Not Disturb is on');
      await page.locator('.rail .nav', { hasText: 'Mail' }).click();
    }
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
    // What the database holds, to tell a list shown late from a star lost.
    const stored = (await call(page, 'mail_list', { folder: 'inbox', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).find((m) => m.subject === 'Seed message')?.starred;
    check('star is set on the server', starRow.includes('Starred') && !toasts.includes('said'), `${starRow.slice(0, 60)} | ${toasts} | stored ${stored}`);

    // Contacts, birthdays and meeting links (docs/features/38, 41).
    {
      const blank = { id: '', name: 'E2E Person', emails: ['E2E.Person@example.test'], phones: [], company: '', title: '', birthday: '--12-31', address: '', links: [], notes: '', favorite: false, key: '', updated: 0 };
      const p = await call(page, 'person_save', { person: blank });
      const year = new Date().getFullYear();
      const bdays = await call(page, 'items_between', { from: `${year}-12-31`, to: `${year}-12-31` });
      const bday = bdays.find((i) => i.calendar === 'birthdays');
      check('a person is saved and their birthday is on the calendar', p.emails[0] === 'e2e.person@example.test' && bday?.title === "E2E Person's birthday", bday?.title ?? 'none');
      const refused = await call(page, 'save_item', { item: { ...bday, title: 'Changed' } }).then(() => 'saved', (e) => String(e));
      check('a birthday cannot be changed in the calendar', refused.includes('Contacts'), refused);
      const bad = await call(page, 'person_save', { person: { ...p, links: ['javascript:alert(1)'] } }).then(() => 'saved', (e) => String(e));
      check('a person with a script link is refused', bad.includes('https://'), bad);
      const sug = await call(page, 'people_suggest', { query: 'seed@' });
      check('address suggestions come from mail, never your own address', sug.some((s) => s.address === 'seed@example.test') && !sug.some((s) => s.address === me), sug.map((s) => s.address).join(', '));
      const vcf = await call(page, 'people_export');
      check('Contacts export to a .vcf file', existsSync(vcf) && readFileSync(vcf, 'utf8').includes('EMAIL;TYPE=INTERNET:e2e.person@example.test'), vcf);
      try { unlinkSync(vcf); } catch { /* already gone */ }
      await call(page, 'person_delete', { id: p.id });
      const item = { id: await call(page, 'new_id'), kind: 'event', title: 'E2E call', calendar: 'local', space: null, date: tomorrow, endDate: null, start: 600, end: 630, icon: 'call', location: '', notes: '', tags: [], done: false, estimate: null, fromEmail: false, updated: 0, repeat: null, skip: [], series: null, remote: null, meeting: 'javascript:alert(1)', meetingNew: null, travel: 9999 };
      const s1 = await call(page, 'save_item', { item });
      const s2 = await call(page, 'save_item', { item: { ...s1, meeting: 'https://meet.jit.si/TimeStack-e2e' } });
      check('only an https meeting link is kept, and travel time is capped', s1.meeting === '' && s1.travel === 600 && s2.meeting === 'https://meet.jit.si/TimeStack-e2e', `${s1.meeting}|${s1.travel}|${s2.meeting}`);
      await call(page, 'delete_item', { id: s2.id });
    }

    // A signature, and Remind me if no reply answered by a real reply (docs/features/39, 40).
    {
      const other = `e2e-other${Date.now()}@example.test`;
      const st = (await call(page, 'bootstrap')).settings;
      const sig = { id: 'e2esig', name: 'E2E', fullName: 'E2E Signer', pronouns: '', title: 'Tester', department: '', company: '', phone: '', mobile: '', email: '', website: '', address: '', links: [], layout: 'line', custom: '', color: '#0F6CBD', logo: '', dashes: false, header: '', footer: 'E2E footer', inReplies: true, edgesInReplies: false };
      await call(page, 'save_settings', { settings: { ...st, sigProfiles: [sig], sigUse: { [me]: { fresh: 'e2esig', reply: 'e2esig' } } } });
      await page.reload();
      await page.locator('.app').waitFor({ timeout: 20000 });
      await page.locator('.rail .nav', { hasText: 'Mail' }).click();
      await page.getByRole('button', { name: 'New mail' }).click();
      await page.locator('#cFrom').selectOption({ label: `Test mail · ${me}` });
      await page.locator('#cTo').fill(other);
      await page.locator('#cCc').fill(me);
      await page.locator('#cSubj').fill('Follow me');
      await page.locator('#cBody').click();
      await page.keyboard.type('Waiting for your answer.');
      await page.locator('form.compose').getByRole('button', { name: 'Remind me if no reply' }).click();
      await page.getByRole('menuitemradio', { name: 'In 1 day' }).click();
      await page.locator('form.compose').getByRole('button', { name: 'Send', exact: true }).click();
      let f = null;
      for (let i = 0; i < 10 && !f; i++) { await page.waitForTimeout(1000); f = (await call(page, 'follow_ups')).find((x) => x.subject === 'Follow me'); }
      check('a reminder waits for a reply', f?.state === 'waiting' && f?.to.includes(other), JSON.stringify(f ?? {}));
      // The copy sent to yourself arrives with the signature, without the app's marks, and is not a reply.
      let copy = null;
      for (let i = 0; i < 30 && !copy; i++) {
        await page.waitForTimeout(1500);
        copy = (await call(page, 'mail_list', { folder: 'inbox', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).find((m) => m.subject === 'Follow me');
      }
      const body = copy ? await call(page, 'mail_body', { id: copy.id }) : { html: '' };
      check('the signature and footer are sent, without marks', body.html.includes('E2E Signer') && body.html.includes('E2E footer') && !body.html.includes('data-ts'), body.html.slice(0, 120));
      if (f) {
        await smtpSend(other, me, 'Re: Follow me', 'Here is my answer.', `In-Reply-To: <${f.messageId}>\r\nReferences: <${f.messageId}>\r\n`);
        let state = f.state;
        for (let i = 0; i < 60 && state !== 'replied'; i++) { await page.waitForTimeout(2500); state = (await call(page, 'follow_ups')).find((x) => x.id === f.id)?.state; }
        check('a real reply closes the reminder (and the copy to yourself did not)', state === 'replied', String(state));
      }
    }

    // Encrypted email (docs/features/43-encrypted-email.md): an email to yourself, encrypted and signed.
    {
      const key = await call(page, 'pgp_create', { address: me, name: 'E2E' });
      check('a key is made for the mailbox', key.address === me && key.fingerprint.length >= 40 && !('sealed' in key), key.fingerprint);
      const rsa = await call(page, 'pgp_import', { armored: '-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nnot a key\n-----END PGP PRIVATE KEY BLOCK-----', passphrase: '' }).then(() => 'added', (e) => String(e));
      check('a broken private key is refused', rsa.includes('not an OpenPGP private key'), rsa);
      const [own, list] = await call(page, 'pgp_recipients', { sender: me, addresses: [me] });
      check('your own key counts as a recipient key', own === true && list[0]?.[1] === 'own', JSON.stringify(list));
      await call(page, 'mail_send', { draft: { account: (await call(page, 'accounts')).find((a) => a.user === me).id, to: me, cc: '', subject: 'Secret plans', html: '<p>Meet at the old mill.</p>', inReplyTo: '', sendAt: null, files: [], calendar: null, encrypt: true, sign: true } });
      let enc = null;
      for (let i = 0; i < 40 && !enc; i++) {
        await page.waitForTimeout(1500);
        enc = (await call(page, 'mail_list', { folder: 'inbox', accounts: [], unread: false, starred: false, files: false, query: '', offset: 0 })).find((m) => m.protection === 'encrypted');
      }
      check('the encrypted email arrives with its subject hidden', enc?.subject === '...' && enc?.snippet === 'Encrypted email', JSON.stringify({ s: enc?.subject, n: enc?.snippet }));
      const found = enc ? await call(page, 'mail_list', { folder: '', accounts: [], unread: false, starred: false, files: false, query: 'mill', offset: 0 }) : [];
      check('nothing of it is in the search index', found.length === 0, `${found.length} found`);
      const opened = enc ? await call(page, 'mail_body', { id: enc.id }) : null;
      check('it opens with the key: subject, text and a verified signature', opened?.secure?.subject === 'Secret plans' && opened?.html.includes('Meet at the old mill.') && opened?.secure?.signature?.state === 'verified', JSON.stringify(opened?.secure ?? {}).slice(0, 160));
      await call(page, 'pgp_delete', { id: key.id });
    }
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
  try {
    const shot = join(tmpdir(), 'timestack-e2e-fail.png');
    await shown?.screenshot({ path: shot });
    console.log(`screenshot ${shot}; section ${await shown?.locator('.rail .nav[aria-current=page]').textContent().catch(() => '?')}`);
  } catch { /* the window is gone */ }
} finally {
  await browser?.close().catch(() => {});
  stalled.close();
  dropping.server.close();
  folders.server.close();
  picks.server.close();
  app.kill();
  try { execFileSync('taskkill', ['/F', '/IM', 'timestack.exe'], { stdio: 'ignore' }); } catch { /* already gone */ }
}

// Backup (29): restore onto a fresh install, with an empty data folder.
if (readdirSync(backupDir).some((f) => f.endsWith('.tsbackup'))) {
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
    await p2.getByRole('button', { name: 'Change the backup folder' }).click();
    await p2.getByRole('dialog').getByLabel('Backup folder', { exact: true }).fill(backupDir);
    await p2.getByRole('dialog').getByRole('button', { name: 'Save changes' }).click();
    await p2.getByRole('dialog').waitFor({ state: 'detached' });
    await p2.getByRole('button', { name: 'View backups: Restore a backup' }).click();
    await p2.locator('.bkrow').first().waitFor({ timeout: 10000 });
    await p2.locator('.bkrow').first().getByRole('button', { name: /^Restore/ }).click();
    await p2.getByRole('dialog').getByLabel('Backup password').fill('e2e backup pass');
    await p2.getByRole('dialog').getByRole('button', { name: 'Restore backup' }).click();
    await p2.locator('.toast', { hasText: 'Restored' }).waitFor({ timeout: 15000 }).catch(() => {});
    await p2.waitForTimeout(500);
    const back = (await titlesLike(p2, 'E2E', (t) => t === 'E2E lunch' || t === 'E2E standup')).length;
    check('backup restores onto a fresh install', back === 2, `${back} of 2 own events`);
    if (settingsFile) {
      const r = await call(p2, 'import_settings', { text: readFileSync(settingsFile, 'utf8') });
      const st2 = (await call(p2, 'bootstrap')).settings;
      check('settings import on another PC keeps its own', r.spaces > 0 && st2.evLen === 45 && st2.welcomed === true, JSON.stringify(r));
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
check('the real backups and downloads are unchanged', realFiles() === realBefore);
rmSync(tbRoot, { recursive: true, force: true });
if (settingsFile) rmSync(settingsFile, { force: true });
mock.close();
const agenda = execFileSync(exe, ['agenda', '--days', '7'], { env }).toString();
check('CLI agenda sees the quick-added event', agenda.includes('E2E lunch'));
// Leave no trace of the test exe in the registry: what was there comes back. Nothing starts the
// exe after this: each start registers it again (link, notification ID, start with Windows).
regKeys.forEach((k, i) => {
  try { execFileSync('reg', ['delete', k, '/f'], { stdio: 'ignore' }); } catch { /* not there */ }
  if (regSaved[i]) try { execFileSync('reg', ['import', regSaved[i]], { stdio: 'ignore' }); } catch { /* reported below */ }
});
try {
  if (runBefore === null) execFileSync('reg', ['delete', regRun, '/v', 'TimeStack', '/f'], { stdio: 'ignore' });
  else execFileSync('reg', ['add', regRun, '/v', 'TimeStack', '/t', 'REG_SZ', '/d', runBefore, '/f'], { stdio: 'ignore' });
} catch { /* no value to remove */ }
rmSync(regDir, { recursive: true, force: true });
// Last: the database key is among the credentials the run added.
for (const t of creds()) if (!credsBefore.has(t)) try { execFileSync('cmdkey', [`/delete:${t}`], { stdio: 'ignore' }); } catch { /* gone */ }
if (!process.argv[3]) rmSync(data, { recursive: true, force: true });
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
