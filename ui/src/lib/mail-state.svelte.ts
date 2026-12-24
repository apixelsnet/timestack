// Mail, contacts and follow-ups: the state and actions behind them.
// Feature doc: docs/features/14-mail-accounts-and-reading.md, 15-mail-writing.md, 38-contacts.md, 39-follow-ups.md
import { tick as settled } from 'svelte';
import { backend } from './backend';
import type { Account, DraftIn, MailBody, MailFilter, MailQuery, FolderCount, OwnFolder, Marked, Message, OutboxItem, FollowUp, SigProfile } from './types';
import { addKey, parseKey } from './time';
import { freeGaps } from './day';
import { langNow, msg, tr, trn } from './i18n.svelte';
import { blocks } from './mailtools';
import { parseSearch } from './searchwords';
import { app, toast, fail, saveUi, reloadData, busySpans } from './state.svelte';
import { celebrating, cheer } from './progress-state.svelte';

// ------------------------------------------------------------ mail (docs/features/14-19)
export const mailAccounts = () => app.accounts.filter((a) => a.mail);
/** Mail accounts in the space that is showing. */
export const spaceMailIds = () => mailAccounts().filter((a) => app.space === 'all' || !a.space || a.space === app.space).map((a) => a.id);
/** The accounts of the list showing: one account's folder (from its section of the folder pane), or the space's. */
export const listMailIds = () => { const ids = spaceMailIds(); return app.mail.acct && ids.includes(app.mail.acct) ? [app.mail.acct] : ids; };
/** Opens a list of the folder pane: the space's (`acct` null) or one account's. */
export function mailGo(folder: string, acct: string | null = null) {
  app.mail.folder = folder; app.mail.acct = acct; app.mail.sel = null; app.mail.body = null;
  void loadMail();
}

/** Emails a list shows at first, and adds each time it is scrolled to its end. */
export const MAIL_PAGE = 50;
/** The most emails the backend sends in one page. */
const MAIL_PAGE_MAX = 200;
/** Which list is showing; another one (space, folder, chips, search) starts again from one page. */
const mailKey = () => `${app.space}|${app.mail.acct ?? ''}|${app.mail.folder}|${app.mail.chips.join()}|${app.mail.q}`;
let shownKey = '';
/** Emails asked for in the list showing: a reload (a sync, a star) keeps the pages scrolled to. */
let wanted = MAIL_PAGE;
/** Counts list loads, so a page asked for before a reload is not added to the reloaded list. */
let mailGen = 0;
/** What the list holds. The list and Mark all as read both use this, so they always mean the same emails. */
/** The mailboxes of the space a `space:` search word names, or null without one (docs/features/10-filters-and-lenses.md). */
export function spaceWordAccounts(q: string): string[] | null {
  const w = parseSearch(q).find((p) => p.word.kind === 'space')?.word;
  if (!w) return null;
  const space = app.spaces.find((s) => s.name.toLowerCase() === w.value.toLowerCase());
  return space ? mailAccounts().filter((a) => !a.space || a.space === space.id).map((a) => a.id) : [];
}
/** What a search asks for, with the accounts of a `space:` word in place of the list's: none when it names no space. */
export function searchScope(q: string, accounts: string[]): Pick<MailFilter, 'accounts' | 'spaceAccounts'> {
  const named = spaceWordAccounts(q);
  return named === null ? { accounts, spaceAccounts: null } : named.length ? { accounts: named, spaceAccounts: null } : { accounts, spaceAccounts: [] };
}
/** The saved search a list is, from the folder pane (`search:<id>`). */
export const savedSearchOf = (folder: string) => (folder.startsWith('search:') ? app.settings.savedSearches.find((s) => `search:${s.id}` === folder) ?? null : null);
function listFilter(accounts: string[]): MailFilter {
  const saved = savedSearchOf(app.mail.folder);
  // A saved search looks in every folder but Spam and Trash, with what is typed in the box as well.
  const query = saved ? `${saved.query} ${app.mail.q}`.trim() : app.mail.q;
  const folder = saved ? 'all' : app.mail.folder === 'followups' ? 'sent' : app.mail.folder;
  return { folder, ...searchScope(query, accounts), starred: app.mail.chips.includes('starred'), files: app.mail.chips.includes('att'), plan: app.mail.chips.includes('plan'), query };
}
const listQuery = (accounts: string[]): Omit<MailQuery, 'offset' | 'limit'> => ({ ...listFilter(accounts), unread: app.mail.chips.includes('unread') });
/** The list on screen is the one asked for, not one still to be replaced (a search just typed, another folder). */
export const mailListed = () => app.mail.key === mailKey();

/** Reads `count` emails of a list from `offset`, in pages the backend allows. */
async function mailRows(q: Omit<MailQuery, 'offset' | 'limit'>, offset: number, count: number) {
  const out: Message[] = [];
  while (out.length < count) {
    const limit = Math.min(MAIL_PAGE_MAX, count - out.length);
    const page = await backend.mailList({ ...q, offset: offset + out.length, limit });
    out.push(...page);
    if (page.length < limit) break;
  }
  return out;
}

let mailRunning: Promise<void> | null = null;
let mailQueued: Promise<void> | null = null;
/**
 * Loads the mail list, the counts and the outbox. One load runs at a time: calls made
 * while one runs (a sync, a star, spaces switched quickly) share a single load after it,
 * which reads what the window shows by then, so loads never pile up behind each other.
 */
export function loadMail(): Promise<void> {
  if (!mailRunning) {
    mailRunning = loadMailNow().finally(() => { mailRunning = null; });
    return mailRunning;
  }
  mailQueued ??= mailRunning.catch(() => {}).then(() => { mailQueued = null; return loadMail(); });
  return mailQueued;
}

async function loadMailNow() {
  void loadFollowUps();
  const gen = ++mailGen;
  const key = mailKey();
  if (key !== shownKey) { shownKey = key; wanted = MAIL_PAGE; }
  const accounts = spaceMailIds(), listed = listMailIds();
  // An empty account list means every account to the backend, so a space with no mailbox of its own shows no mail here.
  if (!accounts.length) { app.mail.list = []; app.mail.counts = {}; app.mail.tallies = []; app.mail.own = []; app.mail.needs = []; app.mail.outbox = []; app.mail.more = false; app.mail.key = key; return; }
  const count = wanted;
  // Scheduled is the outbox's emails sent later: no stored email is in it.
  const [list, tallies, own, needs, outbox] = await Promise.all([
    app.mail.folder === 'scheduled' ? Promise.resolve([] as Message[]) : mailRows(listQuery(listed), 0, count),
    backend.mailFolderCounts(accounts),
    backend.mailFolders(accounts).catch(() => [] as OwnFolder[]),
    backend.mailNeeds(accounts),
    backend.mailOutbox().catch(() => [] as OutboxItem[]),
  ]);
  // The window moved to another list meanwhile: the load queued behind this one reads it.
  if (gen !== mailGen || key !== mailKey()) return;
  app.mail.outbox = outbox.filter((o) => accounts.includes(o.account));
  app.mail.list = list;
  app.mail.key = key;
  app.mail.more = list.length >= count;
  app.mail.tallies = tallies;
  app.mail.own = own;
  app.mail.counts = unreadByList(tallies);
  app.mail.needs = needs;
  // The folder showing was deleted or renamed: back to the inbox.
  if (app.mail.folder.startsWith('f:') && !own.some((f) => f.id === app.mail.folder && f.account === app.mail.acct)) mailGo('inbox');
  // A saved search deleted while it shows.
  if (app.mail.folder.startsWith('search:') && !savedSearchOf(app.mail.folder)) mailGo('inbox');
}

/** Unread emails by list over every account counted: the rail's count and the space's lists. */
function unreadByList(tallies: FolderCount[]) {
  const out: Record<string, number> = {};
  for (const c of tallies) if (c.unread) out[c.folder] = (out[c.folder] ?? 0) + c.unread;
  return out;
}

let loadingMore = false;
/** Adds the next page to the list showing, as it is scrolled to its end. */
export async function loadMoreMail() {
  if (!app.mail.more || loadingMore || mailRunning) return;
  loadingMore = true;
  const gen = mailGen, key = mailKey(), offset = wanted;
  try {
    const rows = await mailRows(listQuery(listMailIds()), offset, MAIL_PAGE);
    if (gen !== mailGen || key !== mailKey()) return;
    wanted = offset + MAIL_PAGE;
    // Mail that came in meanwhile moves the rest down a row or more: those already listed stay once.
    const have = new Set(app.mail.list.map((m) => m.id));
    app.mail.list = [...app.mail.list, ...rows.filter((m) => !have.has(m.id))];
    app.mail.more = rows.length >= MAIL_PAGE;
  } catch (e) { fail(e); } finally { loadingMore = false; }
}

/** "1 email", "2 emails". */
export const emails = (n: number) => trn(n, '{n} email', '{n} emails');
/** The offline periods, shortest first. */
export const OFFLINE: [string, string][] = [['30', msg('Last 30 days')], ['90', msg('Last 90 days')], ['365', msg('Last year')], ['all', msg('All mail')]];
/** A size such as "411.4 MB" or "2.1 GB". */
export const fileSize = (n: number) => (n < 1048576 ? `${Math.max(1, Math.round(n / 1024))} KB` : n < 1073741824 ? `${(n / 1048576).toFixed(1)} MB` : `${(n / 1073741824).toFixed(1)} GB`);
/** Reads which removed accounts have email on this PC. */
export async function loadRemoved() {
  try { app.removed = await backend.mailRemoved(); } catch { /* the next change reads it again */ }
}
/** Removes an account. Its email shows nowhere after this, and is deleted from this PC in the background. */
export async function removeAccount(id: string) {
  await backend.removeAccount(id);
  const shown = app.mail.list.find((m) => m.id === app.mail.sel) ?? app.mail.open;
  if (shown?.account === id) { app.mail.sel = null; app.mail.open = null; app.mail.body = null; }
  await reloadData();
  await Promise.all([loadMail(), loadRemoved()]);
}
/** Opens Settings › Storage, with the downloads of older email. */
export function showOlder() { app.nav = 'settings'; app.section = 'storage'; app.setq = ''; saveUi(); }
/** What the title bar says of the downloads of older email that have not ended; nothing when there are none. */
export function olderNow(): string {
  const on = app.older.filter((o) => o.state !== 'done');
  if (!on.length) return '';
  const going = on.filter((o) => o.state === 'downloading');
  const total = going.reduce((n, o) => n + o.total, 0);
  if (going.length) return total ? tr('Downloading email {percent}%', { percent: Math.floor((going.reduce((n, o) => n + o.done, 0) / total) * 100) }) : tr('Downloading email…');
  if (on.some((o) => o.state === 'counting')) return tr('Counting older email…');
  if (on.some((o) => o.error)) return tr('Email download is waiting');
  return on.some((o) => o.state === 'waiting') ? tr('Email download is starting…') : tr('Email download goes on tomorrow');
}
let olderRunning = false, olderAgain = false;
/** Reads how far the downloads of older email are. Calls made meanwhile become one more read. */
export async function loadOlder() {
  if (olderRunning) { olderAgain = true; return; }
  olderRunning = true;
  try {
    do {
      olderAgain = false;
      const before = app.older;
      app.older = await backend.mailOlderStatus();
      for (const o of app.older) {
        if (o.state !== 'done' || !before.some((b) => b.account === o.account && b.state !== 'done')) continue;
        toast(o.failed ? tr('The older email of {name} is here, but the server did not send {emails}.', { name: o.name, emails: emails(o.failed) }) : tr('The older email of {name} is here.', { name: o.name }), { action: msg('Show'), fn: showOlder });
      }
    } while (olderAgain);
  } catch { /* the next change reads it again */ } finally { olderRunning = false; }
}
/** An exact count for a list, such as "17,595"; nothing for none. */
export const tally = (n: number | undefined) => (n ? n.toLocaleString(langNow()) : '');

/** Runs a marking of many emails, with its progress, then reads the lists again whatever came of it. */
async function marking(work: () => Promise<Marked>): Promise<Marked | null> {
  if (app.mail.marking) return null;
  app.mail.marking = { done: 0, total: 0 };
  try { return await work(); } catch (e) { fail(e); return null; } finally {
    app.mail.marking = null;
    await loadMail().catch(fail);
  }
}
/**
 * Mark all as read (docs/features/16-mail-organizing.md): every unread email the list holds, also beyond
 * the pages shown, or only `ids` when the window narrows the list further. It runs in the background;
 * Undo marks unread again exactly what it changed, and shows longer than for one email, as nothing
 * else keeps which emails were unread. With `ask`, it asks first, as it takes in more than is
 * seen: `name` is the list, and `count` its unread emails, when known.
 */
export async function markAllRead(ids: string[] | null, ask: { name: string; count: number | null } | null = null) {
  const accounts = listMailIds();
  if (!accounts.length || !mailListed()) return;
  // The list as it is now, also when the answer comes later.
  const filter = listFilter(accounts);
  if (!ask) return markListRead(ids, filter);
  app.dialog = {
    kind: 'confirm', title: ask.count === null ? tr('Mark every email in this list as read?') : tr('Mark {emails} as read?', { emails: emails(ask.count) }), about: ask.name,
    button: tr('Mark as read'), working: tr('Marking…'),
    text: tr('This takes in every unread email in this list, also those not showing yet. It changes them on your mail server too. Undo shows for up to 20 seconds after it ends. After that, TimeStack no longer knows which emails were unread.'),
    run: async () => { void markListRead(ids, filter); },
  };
}
async function markListRead(ids: string[] | null, filter: MailFilter) {
  const r = await marking(() => (ids ? backend.mailMark(ids, true, true) : backend.mailReadAll(filter)));
  if (!r) return;
  const undo = r.changed.length ? { action: msg('Undo'), fn: () => { void undoRead(r.changed); } } : {};
  const done = r.emails ? tr('Marked {emails} as read.', { emails: emails(r.emails) }) : '';
  if (r.failed) toast(`${done} ${tr('{emails} could not be marked.', { emails: emails(r.failed) })} ${r.error ?? ''}`.trim(), undo, 20_000);
  else toast(done || tr('Nothing here is unread.'), undo, r.changed.length ? 20_000 : undefined);
}
async function undoRead(ids: string[]) {
  const r = await marking(() => backend.mailMark(ids, false, false));
  if (!r) return;
  if (r.failed) toast(`${tr('{emails} could not be marked unread again.', { emails: emails(r.failed) })} ${r.error ?? ''}`.trim());
  else toast(tr('{emails} marked unread again.', { emails: emails(r.changed.length) }));
}

/** Opens Sent, where emails still waiting to send are listed first. */
export function showOutbox() {
  app.nav = 'mail';
  mailGo('sent');
}
/** Takes an email out of the outbox and opens it again to change it. */
export async function editOutbox(id: string) {
  const draft = await backend.mailUnsend(id).catch(fail);
  if (draft) app.compose = { ...JSON.parse(draft), files: [], title: msg('New mail') };
  else if (draft === null) toast(tr('It was already sent.'));
  void loadMail();
}
/** Sends a waiting email now instead of at its time. */
export async function sendOutboxNow(id: string) {
  const ok = await backend.mailSendNow(id).catch(fail);
  toast(ok ? tr('Sending…') : tr('It was already sent.'));
  void loadMail();
}

/**
 * Opens a draft in Compose: one written here, or one from the server (written on another device),
 * which the draft saved from it then takes the place of. False for any other email. An email being
 * written closes first (it is kept in Drafts as it closes).
 */
export async function openDraft(id: string): Promise<boolean> {
  const d = await backend.mailDraftOpen(id).catch(() => null);
  if (!d) return false;
  if (app.compose?.draftId === id || (app.compose?.replaces === id && !app.compose.draftId)) return true;
  if (app.compose) { app.compose = null; await settled(); }
  const draft = JSON.parse(d) as DraftIn;
  app.compose = { ...draft, files: [], sendAt: null, title: msg('Draft'), reply: !!draft.inReplyTo, draftId: draft.replaces ? undefined : id };
  return true;
}

export async function openMail(id: string) {
  // An email of the thread that is not in this list (one in Sent, say) is kept here to show it.
  let m = app.mail.list.find((x) => x.id === id) ?? app.mail.body?.thread.find((x) => x.id === id) ?? app.mail.needs.find((x) => x.id === id) ?? null;
  app.mail.sel = id;
  app.mail.open = m;
  app.mail.body = null;
  const body = await backend.mailBody(id);
  // Another email was opened meanwhile.
  if (app.mail.sel !== id) return;
  app.mail.body = body;
  // From a notification: before the list is read, or beyond its first page.
  m ??= body.thread.find((x) => x.id === id) ?? null;
  app.mail.open ??= m;
  if (m?.unread && app.settings.markRead !== 'Never') {
    const read = async () => { if (app.mail.sel === id) { m.unread = false; await backend.mailAction([id], 'read').catch(fail); void loadMail(); } };
    // In the background: what comes after opening an email, such as a reply, does not wait for its server.
    if (app.settings.markRead === 'After 3 seconds') setTimeout(read, 3000); else void read();
  }
}

/** The emails the list shows, set while Mail is open: "need you" shows fewer than are loaded. */
export const mailShown = { ids: null as (() => string[]) | null };

export async function mailDo(ids: string[], action: string, message?: string) {
  if (!ids.length) return;
  const moving = ['archive', 'trash', 'spam', 'inbox'].includes(action) || action.startsWith('snooze:') || action.startsWith('move:');
  if (moving && ids.includes(app.mail.sel ?? '')) {
    // The next email comes from those that show: the keys then act on it.
    const rows = mailShown.ids?.() ?? app.mail.list.map((m) => m.id);
    const next = rows.filter((id) => !ids.includes(id))[Math.max(0, rows.indexOf(app.mail.sel ?? ''))] ?? null;
    app.mail.sel = next;
    app.mail.body = next ? await backend.mailBody(next) : null;
  }
  const plainInbox = moving && app.mail.folder === 'inbox' && !app.mail.chips.length && !app.mail.q && app.mail.list.length > 0;
  try {
    const moved = await backend.mailAction(ids, action);
    await loadMail();
    const opposite = { star: 'unstar', pin: 'unpin', mute: 'unmute' }[action];
    // Emails go back to the folders they were in, under the IDs they have now. A removed draft does not.
    const undo = moved.length ? () => backend.mailMoveBack(moved) : opposite ? () => backend.mailAction(ids, opposite) : null;
    const cleared = plainInbox && app.mail.list.length === 0 && celebrating();
    if (plainInbox && app.mail.list.length === 0) cheer();
    if (message) toast(cleared ? `${message} ${tr('Inbox empty.')}` : message, undo ? { action: msg('Undo'), fn: () => { void undo().catch(fail).then(loadMail).catch(fail); }, stays: true } : {});
  } catch (e) { fail(e); await loadMail(); }
}

/** The signature profile an address uses for new email or for replies; null for none. */
export function profileFor(account: string, from: string, reply: boolean): SigProfile | null {
  const acc = app.accounts.find((a) => a.id === account);
  const address = (from || acc?.user || '').toLowerCase();
  const use = app.settings.sigUse?.[address];
  const pid = use ? (reply ? use.reply : use.fresh) : '';
  return (app.settings.sigProfiles ?? []).find((p) => p.id === pid) ?? null;
}
/** The header, signature and footer of a new email or reply: a profile's, else the plain signature of Settings › Mail. */
export function edgesFor(account: string, from: string, reply: boolean): { header: string; sig: string; footer: string } {
  const p = profileFor(account, from, reply);
  if (p) return blocks(p, reply);
  const sig = app.settings.sigs?.[account];
  return { header: '', sig: sig && !reply ? `<div data-ts="sig"><p>--<br>${escHtml(sig).replace(/\n/g, '<br>')}</p></div>` : '', footer: '' };
}

export function newMail(init: Partial<DraftIn & { title: string; reply?: boolean }> = {}) {
  const accounts = mailAccounts();
  const inSpace = accounts.find((a) => app.space !== 'all' && a.space === app.space) ?? accounts[0];
  if (!inSpace) { toast(tr('Add a mailbox under Settings › Accounts first.')); return; }
  const account = init.account ?? inSpace.id;
  const reply = init.reply ?? false;
  const e = edgesFor(account, init.from ?? '', reply);
  const quote = init.html ?? '';
  const html = `${e.header}<p><br></p>${e.sig}${e.footer}${quote}`;
  const sender = (init.from || app.accounts.find((a) => a.id === account)?.user || '').toLowerCase();
  const signable = (app.settings.pgpSign ?? false) && sender !== '';
  app.compose = { account, from: '', to: '', cc: '', subject: '', inReplyTo: '', sendAt: null, files: [], calendar: null, title: msg('New mail'), followUp: app.settings.followUpDays || null, sign: signable, encrypt: false, ...init, html, reply };
}

/** Whether an email's remote images show: images are not blocked, were shown for it, or its sender is trusted. */
export const imagesShown = (m: Message) =>
  !app.settings.blockImages || app.mail.images.includes(m.id) || (app.settings.imagesFrom ?? []).includes(m.from.address.toLowerCase());
/** Whether HTML loads anything from the internet: an image, a background or a style's `url(…)`. */
export const hasRemote = (html: string) => /\b(src|background)\s*=\s*["']?\s*https?:|url\(\s*["']?\s*https?:/i.test(html);

const escHtml = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
/**
 * The email a reply quotes, for the composer in the window itself (not a sandboxed frame): its HTML, cleaned when
 * it arrived, without remote images and backgrounds unless they were shown for it; or its text, escaped.
 */
function quotedBody(m: Message, body: MailBody | null): string {
  if (body?.html) {
    const doc = new DOMParser().parseFromString(body.html, 'text/html');
    if (!imagesShown(m)) {
      doc.querySelectorAll('img').forEach((i) => { if (!/^(data|cid):/i.test(i.getAttribute('src') ?? '')) i.remove(); });
      doc.querySelectorAll('[style]').forEach((e) => e.setAttribute('style', (e.getAttribute('style') ?? '').replace(/url\([^)]*\)/gi, 'none')));
    }
    return doc.body.innerHTML;
  }
  return `<div style="white-space:pre-wrap">${escHtml(body?.text || m.snippet)}</div>`;
}
const quote = (m: Message, body: MailBody | null) =>
  `<div data-ts="quote"><p><br></p><p>On ${new Date(m.date).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })}, ${escHtml(m.from.name || m.from.address)} wrote:</p><blockquote style="margin:0 0 0 8px;padding-left:8px;border-left:2px solid #ccc">${quotedBody(m, body)}</blockquote></div>`;

/** Every address an account sends from: its own, then the others. */
export const addressesOf = (a: Account) => [a.user, ...(a.aliases ?? [])];

/** `body` is the email's own, for the quote: by default the open email's. */
export function replyTo(m: Message, mode: 'reply' | 'replyall' | 'forward', body: MailBody | null = app.mail.body) {
  const acc = app.accounts.find((a) => a.id === m.account);
  const mine = (acc ? addressesOf(acc) : []).map((a) => a.toLowerCase());
  const isMine = (a: string) => mine.includes(a.toLowerCase());
  // Answer from the address the mail was sent to (an address on your own domain, say).
  const from = (isMine(m.from.address) ? m.from.address : [...m.to, ...m.cc].map((c) => c.address).find(isMine))?.toLowerCase() ?? '';
  const subject = mode === 'forward' ? (m.subject.startsWith('Fwd:') ? m.subject : `Fwd: ${m.subject}`) : (m.subject.startsWith('Re:') ? m.subject : `Re: ${m.subject}`);
  const others = [...m.to, ...m.cc].map((c) => c.address).filter((a) => !isMine(a) && a !== m.from.address);
  newMail({
    account: m.account,
    from,
    to: mode === 'forward' ? '' : m.folder === 'sent' ? m.to.map((c) => c.address).join(', ') : m.from.address,
    cc: mode === 'replyall' ? others.join(', ') : '',
    subject,
    inReplyTo: mode === 'forward' ? '' : m.messageId,
    title: mode === 'forward' ? 'Forward' : 'Reply',
    html: quote(m, body),
    reply: true,
  });
}

// ------------------------------------------------------------ contacts and follow-ups (docs/features/38-contacts.md, 39-follow-ups.md)
export async function loadPeople() {
  try { app.people = await backend.peopleList(); app.peopleRead = true; } catch (e) { fail(e); }
}
export async function loadFollowUps() {
  try { app.followUps = await backend.followUps(); } catch { /* shown again at the next load */ }
}
/** The person in Contacts with this address. */
export const personOf = (address: string) => app.people.find((p) => p.emails.includes(address.trim().toLowerCase()));
/** Opens Contacts at a person, or a new one with the name and address filled in. */
export async function openPerson(name: string, address: string) {
  if (!app.peopleRead) await loadPeople();
  const p = personOf(address);
  app.nav = 'contacts';
  app.personOpen = p ? p.id : `new:${name.replace(/[\r\n]+/g, ' ')}\n${address.replace(/[\r\n]+/g, '')}`;
}
/** Mail with a person, from their card (docs/features/38-contacts.md): every folder, searched by their addresses, `id` opened. */
export async function showPersonMail(addresses: string[], id: string | null) {
  app.nav = 'mail';
  Object.assign(app.mail, { folder: '', acct: null, chips: [], q: `with:${addresses.join(',')}`, sel: null, open: null, body: null });
  await loadMail();
  if (id) await openMail(id);
}
/** Writes a follow-up email: a reply to the one sent. */
export function writeFollowUp(f: FollowUp) {
  newMail({ account: f.account, to: f.to.join(', '), subject: f.subject.startsWith('Re:') ? f.subject : `Re: ${f.subject}`, inReplyTo: f.messageId, title: 'Follow up', reply: true });
}

/** Sends after the Undo time; the toast offers Undo while it waits. */
export async function sendMail(d: DraftIn & { draftId?: string }) {
  try {
    const { draftId, ...draft } = $state.snapshot(d) as DraftIn & { draftId?: string; title?: string; reply?: boolean };
    const id = await backend.mailSend({ ...draft, fromName: app.settings.senderNames?.[d.account] ?? '' });
    app.compose = null;
    // Sent (or waiting in the outbox, where Undo opens it again): no longer a draft.
    if (draftId) await backend.mailDraftDelete(draftId).catch(() => {});
    // The outbox, Drafts and the counts of Sent and Scheduled in the folder pane.
    void loadMail();
    const later = d.sendAt && d.sendAt > Date.now() + 60_000;
    toast(later ? tr('Scheduled for {time}.', { time: new Date(d.sendAt ?? 0).toLocaleString(langNow(), { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }) }) : tr('Sending…'), {
      action: msg('Undo'),
      fn: () => { void backend.mailUnsend(id).then((draft) => { if (draft) { app.compose = { ...JSON.parse(draft), files: [], title: msg('New mail') }; toast(tr('Not sent. The email is open again.')); } else toast(tr('It was already sent.')); }); },
    });
  } catch (e) { fail(e); }
}

/** Free times in the next three working days, for a reply. */
export function freeTimesText(): string {
  const out: string[] = [];
  for (let d = 0; out.length < 3 && d < 10; d++) {
    const k = addKey(app.today, d), wd = parseKey(k).getDay();
    if (wd === 0 || wd === 6) continue;
    const busy = busySpans(app.items.filter((i) => i.date === k && i.start !== null));
    const from = d === 0 ? Math.max(9 * 60, Math.ceil(app.now / 30) * 30) : 9 * 60;
    const gap = freeGaps(busy, from, 17 * 60, 60)[0];
    if (gap) {
      const f = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
      out.push(`${parseKey(k).toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })}, ${f(gap.from)}–${f(gap.to)}`);
    }
  }
  return out.length ? `I'm free: ${out.join('; ')}.` : 'My week is full; could we look at next week?';
}
