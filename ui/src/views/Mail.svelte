<script lang="ts">
  import RowMenu from '../components/RowMenu.svelte';
  import { typing } from '../lib/focus';
  import { fitRow } from '../lib/fit';
  import Icon from '../components/Icon.svelte';
  import { app, spaceMailIds, spaceName, savedSearchOf, loadMail, loadMoreMail, openMail, openDraft, markAllRead, mailShown, mailListed, emails, reloadData, mailDo, newMail, replyTo, mailAccounts, fail, toast, showOutbox, editOutbox, sendOutboxNow, saveItem, newItem, refresh, openItem, openMenu, type MenuAction, aiRun, aiAuto, openSource, loadPeople, openPerson, personOf, writeFollowUp, loadFollowUps, imagesShown, hasRemote, settingsChanged } from '../lib/state.svelte';
  import { untrack } from 'svelte';
  import { backend } from '../lib/backend';
  import { fmtT, keyOf, dowLong, dateText, whenText, timeText, parseKey, fmtDay, fmtDayKey } from '../lib/time';
  import type { AiAnswer, AiFound, AiMark, AiQuick, Attachment, DraftIn, MailBody, MailRule, Message, OutboxItem, PersonSuggestion } from '../lib/types';
  import { parseSearch, withoutPiece, chipText, typingWord, SEARCH_HELP } from '../lib/searchwords';
  import MailFrame, { designed, quoteAt } from '../components/MailFrame.svelte';
  import { printDoc, emailPage } from '../lib/print';
  import { previewable } from '../components/AttachmentPreview.svelte';
  import MailPane, { STACKS, ACCOUNT_LISTS } from '../components/MailPane.svelte';
  import PersonCard from '../components/PersonCard.svelte';
  import Tip from '../components/Tip.svelte';
  import { tr, trn, msg, langNow } from '../lib/i18n.svelte';
  import { stackWhy, peopleRule, ruleFor } from '../lib/stackwhy';
  import { flip, rise, pop, fade } from '../lib/motion';

  // Feature docs: 14-mail-accounts-and-reading, 16-mail-organizing, 17-mail-and-calendar, 19-attachments
  const CHIPS: [string, string][] = [['unread', msg('Unread')], ['starred', msg('Starred')], ['att', msg('Attachments')], ['plan', msg('Has a date')]];
  // The list starts over, without row motion, when what it shows changes; rows move only when mail comes or goes.
  const listKey = $derived(`${app.space}|${app.mail.acct}|${app.mail.folder}|${app.mail.chips.join()}|${app.mail.q}`);
  const sel = $derived(app.mail.list.find((m) => m.id === app.mail.sel) ?? (app.mail.open?.id === app.mail.sel ? app.mail.open : null));
  const acct = (id: string) => app.accounts.find((a) => a.id === id);
  const title = $derived.by(() => {
    const f = app.mail.folder, a = app.mail.acct ? acct(app.mail.acct) : null;
    // One account's folder, from its section of the folder pane.
    if (a) return `${ACCOUNT_LISTS.find((l) => l.id === f)?.label ?? app.mail.own.find((o) => o.id === f && o.account === a.id)?.name ?? f} · ${a.name}`;
    if (f === 'inbox') return app.space === 'all' ? tr('All inboxes') : tr('{space} inbox', { space: spaceName(app.space) });
    if (f.startsWith('stack:')) return STACKS.find((s) => s[0] === f.slice(6))?.[1] ?? '';
    if (f === '') return tr('All mail');
    if (f.startsWith('search:')) return savedSearchOf(f)?.name ?? tr('Search');
    return { files: tr('Attachments'), followups: tr('Waiting for reply'), starred: tr('Starred'), snoozed: tr('Snoozed'), scheduled: tr('Scheduled'), sent: tr('Sent'), drafts: tr('Drafts'), archive: tr('Archive'), trash: tr('Trash'), spam: tr('Spam') }[f] ?? f;
  });
  // The folder pane in a narrow window: a drawer, opened with Folders.
  let paneOpen = $state(false);
  let snoozeOpen = $state(false);
  // Contacts for Add to Contacts, and follow-ups (docs/features/38-contacts.md, 39-follow-ups.md).
  $effect(() => { if (!app.peopleRead) void loadPeople(); });
  const followShown = $derived(app.followUps.filter((f) => spaceMailIds().includes(f.account)));
  async function followDone(id: string) { try { await backend.followUpDone(id); await loadFollowUps(); toast(tr('Put away.')); } catch (e) { fail(e); } }
  const subjectOf = (m: Message) => (m.protection === 'encrypted' && m.subject === '...' ? tr('Encrypted email') : m.subject);
  const sigWord = (s: { state: string } | undefined, enc: boolean) => !s || s.state === 'none' ? (enc ? tr('Encrypted: only you and the other recipients can read it.') : '') : s.state === 'verified' ? (enc ? tr('Encrypted and signed by the sender; the signature matches their key in Contacts.') : tr('Signed by the sender; the signature matches their key in Contacts.')) : s.state === 'unknown' ? (enc ? tr('Encrypted and signed, but the sender’s key is not in Contacts, so the signature was not checked.') : tr('Signed, but the sender’s key is not in Contacts, so the signature was not checked.')) : enc ? tr('Encrypted, but the signature does not match: the email was changed, or it is not from the sender’s key.') : tr('The signature does not match: the email was changed, or it is not from the sender’s key.');
  let quick = $state('');
  // The quick reply box and the box that tells AI what to reply show only once asked for.
  let qOpen = $state(false);
  let noteOpen = $state(false);

  // Check for new mail now, without waiting for the next sync (docs/features/14-mail-accounts-and-reading.md).
  let checking = $state(false);
  async function checkMail() {
    if (checking) return;
    checking = true;
    try {
      const problems = await backend.syncNow();
      await Promise.all([reloadData(), loadMail()]);
      if (problems.length) toast(problems.join(' '));
    } catch (e) { fail(e); } finally { checking = false; }
  }
  /** A draft (written here or on another device) opens in Compose; any other email in the reader. */
  async function openRow(m: Message) {
    if (m.folder === 'drafts' && (await openDraft(m.id))) return;
    await openMail(m.id);
  }
  function chip(k: string) { app.mail.chips = app.mail.chips.includes(k) ? app.mail.chips.filter((x) => x !== k) : [...app.mail.chips, k]; void loadMail(); }
  let qTimer: ReturnType<typeof setTimeout> | undefined;
  function search() { clearTimeout(qTimer); qTimer = setTimeout(() => void loadMail(), 200); }

  // Search words (docs/features/10-filters-and-lenses.md): a chip for each word understood, people for from: and to:,
  // the words offered while the box is empty, and Save search.
  const searchChips = $derived(parseSearch(app.mail.q).flatMap((p, i) => { const t = chipText(p.word); return t ? [{ i, t }] : []; }));
  function dropWord(i: number) { app.mail.q = withoutPiece(app.mail.q, i); void loadMail(); }
  let qInput = $state<HTMLInputElement>();
  let qFocus = $state(false);
  let qSug = $state<{ list: PersonSuggestion[]; i: number } | null>(null);
  let qSugTimer: ReturnType<typeof setTimeout> | undefined;
  function suggestPeople() {
    clearTimeout(qSugTimer);
    const t = typingWord(app.mail.q);
    if (!t || !t[1]) { qSug = null; return; }
    qSugTimer = setTimeout(async () => {
      const list = await backend.peopleSuggest(t[1]).catch(() => []);
      qSug = list.length && typingWord(app.mail.q)?.[1] === t[1] ? { list: list.slice(0, 6), i: 0 } : null;
    }, 120);
  }
  function takePerson(p: PersonSuggestion) {
    app.mail.q = app.mail.q.replace(/(from|to|cc|with):"?[^\s"]*$/i, (_, k: string) => `${k}:${p.address} `);
    qSug = null; void loadMail(); qInput?.focus();
  }
  function offerWord(w: string) { app.mail.q = w.endsWith(':') ? w : `${w} `; if (!w.endsWith(':')) void loadMail(); qInput?.focus(); }
  function searchKeys(e: KeyboardEvent) {
    if (qSug) {
      if (e.key === 'ArrowDown') { e.preventDefault(); qSug.i = (qSug.i + 1) % qSug.list.length; return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); qSug.i = (qSug.i - 1 + qSug.list.length) % qSug.list.length; return; }
      if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); takePerson(qSug.list[qSug.i]); return; }
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); qSug = null; return; }
    }
    if (e.key === 'Enter' && question) { e.preventDefault(); void askMail(); }
  }
  const saveSearch = () => { app.dialog = { kind: 'search', id: null, query: app.mail.q.trim() }; };

  // A person's card from the sender's name or picture (docs/features/38-contacts.md).
  let card = $state<{ name: string; address: string; anchor: HTMLElement } | null>(null);
  function showCard(t: Message, anchor: Element) {
    card = card?.address === t.from.address ? null : { name: t.from.name, address: t.from.address, anchor: anchor as HTMLElement };
  }

  // The outbox (docs/features/15-mail-writing.md): emails waiting to send, listed first in Sent.
  const draftOf = (o: OutboxItem): Partial<DraftIn> => { try { return JSON.parse(o.draft) as DraftIn; } catch { return {}; } };
  const when = (ms: number) => new Date(ms).toLocaleString(langNow(), { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 });
  const scheduled = (o: OutboxItem) => !o.error && o.sendAt > Date.now() + 60_000;
  function outStatus(o: OutboxItem): string {
    if (o.error) return tr('Not sent: {error} Tries again at {time}.', { error: o.error, time: timeText(o.sendAt, { hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }) });
    return scheduled(o) ? tr('Scheduled for {when}', { when: when(o.sendAt) }) : tr('Sending…');
  }
  const failing = $derived(app.mail.outbox.filter((o) => o.error).length);
  // Sent lists first what is sending or failed; Scheduled what waits for its time.
  const outboxHere = $derived(app.mail.folder === 'scheduled' ? app.mail.outbox.filter(scheduled) : app.mail.folder === 'sent' ? app.mail.outbox.filter((o) => !scheduled(o)) : []);
  const initials = (n: string) => n.split(/[\s,@.]+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase();
  function rel(ms: number) {
    const d = new Date(ms), k = keyOf(d);
    if (k === app.today) return fmtT(d.getHours() * 60 + d.getMinutes(), app.settings.h12);
    const y = new Date(); y.setDate(y.getDate() - 1);
    if (k === keyOf(y)) return tr('Yesterday');
    const w = new Date(); w.setDate(w.getDate() - 7);
    if (d > w) return dowLong(d.getDay());
    return dateText(d, { month: 'short', day: 'numeric' });
  }
  const size = (b: number) => (b < 1024 ? `${b} B` : b < 1048576 ? `${Math.round(b / 1024)} KB` : `${(b / 1048576).toFixed(1)} MB`);
  const ext = (n: string) => (n.split('.').pop() ?? '').toUpperCase().slice(0, 4);

  // The reader shows the whole conversation (docs/features/14-mail-accounts-and-reading.md): every email of the
  // thread on one page, oldest first; the open one in full, the others as rows that open in place, as Gmail does.
  const convo = $derived(sel ? (app.mail.body ? [...app.mail.body.thread.filter((t) => t.id !== sel.id), sel].sort((x, y) => x.date - y.date) : [sel]) : []);
  let opened = $state<string[]>([]);
  let showAll = $state(false);
  let bodies = $state<Record<string, MailBody | null>>({});
  $effect(() => { void app.mail.sel; untrack(() => { opened = []; showAll = false; lit = []; asEmail = []; quick = ''; qOpen = false; noteOpen = false; replyNote = ''; }); });
  // Reading view (Settings › Mail): stacked (the default), cards or chat.
  const view = $derived(app.settings.mailView ?? 'stacked');
  // In the dark theme, stacked shows simple email in the window's colors; the sun button shows one on white.
  const darkQuery = window.matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(darkQuery.matches);
  $effect(() => { const h = () => (systemDark = darkQuery.matches); darkQuery.addEventListener('change', h); return () => darkQuery.removeEventListener('change', h); });
  const dark = $derived(app.settings.theme === 'dark' || (app.settings.theme !== 'light' && systemDark));
  let lit = $state<string[]>([]);
  let asEmail = $state<string[]>([]);
  const toggleIn = (list: string[], id: string) => (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);
  const bodyFor = (t: Message, curId: string) => (t.id === curId ? app.mail.body : bodies[t.id] ?? null);
  const fullDate = (ms: number) => new Date(ms).toLocaleString(langNow(), { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 });
  const timeOf = (ms: number) => new Date(ms).toLocaleTimeString(langNow(), { hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 });
  const dayOf = (ms: number) => keyOf(new Date(ms));
  function dayLabel(ms: number) {
    const k = dayOf(ms);
    if (k === app.today) return tr('Today');
    const y = new Date(); y.setDate(y.getDate() - 1);
    if (k === keyOf(y)) return tr('Yesterday');
    return fmtDay(new Date(ms));
  }
  // A chat bubble holds an email's own words, without the email it quotes.
  function ownText(b: MailBody): string {
    const text = b.text.trim() || (new DOMParser().parseFromString(b.html, 'text/html').body.textContent ?? '').trim();
    const at = quoteAt(text);
    const own = (at > 0 && text.slice(0, at).trim() ? text.slice(0, at) : text).trim();
    return own.length > 1200 ? own.slice(0, 1200).trimEnd() + '…' : own;
  }
  // Chat shows every email's words, so their bodies are read as the conversation opens.
  $effect(() => { if (view === 'chat') { const ids = convo.filter((x) => x.id !== sel?.id).map((x) => x.id); untrack(() => { for (const id of ids) void bodyOf(id); }); } });
  type Row = { more: number; m?: undefined } | { m: Message; more?: undefined };
  // A long conversation shows its first email, how many more, and the two before the open one, until expanded.
  const rows = $derived.by((): Row[] => {
    const i = convo.findIndex((x) => x.id === sel?.id);
    const all: Row[] = convo.map((m) => ({ m }));
    if (showAll || i <= 4) return all;
    return [all[0], { more: i - 3 }, ...all.slice(i - 2)];
  });
  const allOpen = $derived(convo.length > 1 && convo.every((x) => x.id === sel?.id || opened.includes(x.id)));
  const mine = (t: Message) => { const a = acct(t.account); return t.folder === 'sent' || t.folder === 'drafts' || (!!a && [a.user, ...(a.aliases ?? [])].some((x) => x.toLowerCase() === t.from.address.toLowerCase())); };
  // Blocked remote images (Settings › Mail): each email with some says so, above its own body, and shows them once
  // or always for its sender. `images` was noticed when the email arrived; the body is checked too.
  const blocked = (t: Message, b: MailBody | null) => !imagesShown(t) && (t.images || (!!b && hasRemote(b.html)));
  function trustSender(t: Message) {
    const a = t.from.address.toLowerCase();
    if (!a || (app.settings.imagesFrom ?? []).includes(a)) return;
    app.settings.imagesFrom = [...(app.settings.imagesFrom ?? []), a];
    settingsChanged();
    toast(tr('Images from {sender} will always show.', { sender: a }));
  }
  const reading = new Set<string>();
  async function bodyOf(id: string) {
    if (id in bodies || reading.has(id)) return;
    reading.add(id);
    try { bodies[id] = await backend.mailBody(id).catch((e) => { fail(e); return null; }); } finally { reading.delete(id); }
  }
  function toggleCard(t: Message) {
    if (opened.includes(t.id)) { opened = opened.filter((x) => x !== t.id); return; }
    opened = [...opened, t.id];
    void bodyOf(t.id);
  }
  function expandAll() {
    showAll = true;
    const others = convo.filter((x) => x.id !== sel?.id);
    opened = others.map((x) => x.id);
    for (const x of others) void bodyOf(x.id);
  }

  const SNOOZE: [string, () => Date][] = [
    [msg('Later today'), () => { const d = new Date(); d.setHours(Math.max(d.getHours() + 3, 18), 0, 0, 0); return d; }],
    [msg('Tomorrow morning'), () => { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); return d; }],
    [msg('This weekend'), () => { const d = new Date(); d.setDate(d.getDate() + ((6 - d.getDay() + 7) % 7 || 7)); d.setHours(9, 0, 0, 0); return d; }],
    [msg('Next week'), () => { const d = new Date(); d.setDate(d.getDate() + ((8 - d.getDay()) % 7 || 7)); d.setHours(8, 0, 0, 0); return d; }],
  ];
  async function snooze(m: Message, when: Date) {
    snoozeOpen = false;
    const it = await newItem({ kind: 'task', icon: 'task', title: tr('Email: {subject}', { subject: m.subject }), date: keyOf(when), start: when.getHours() * 60 + when.getMinutes(), end: when.getHours() * 60 + when.getMinutes() + 15, fromEmail: true, notes: tr('Snoozed email from {sender}', { sender: m.from.name || m.from.address }), space: acct(m.account)?.space ?? null });
    await saveItem(it);
    await mailDo([m.id], `snooze:${when.getTime()}`, tr('Snoozed until {when}. It is on your calendar.', { when: whenText(when, { weekday: 'short', hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }) }));
  }
  // AI (docs/features/31-ai.md): only suggestions; nothing changes without a click.
  let aiBusy = $state(false);
  let aiOut = $state<{ id: string; text: string; found: AiFound[] } | null>(null);
  async function aiCall<T>(kind: 'summary' | 'reply' | 'dates', m: Message, note = ''): Promise<T | null> {
    aiBusy = true;
    try { return await aiRun(kind, m.id, () => backend.aiEmail(kind, m.id, note) as Promise<T>, undefined, note); } catch (e) { fail(e); return null; } finally { aiBusy = false; }
  }
  async function aiSummary(m: Message) { const t = await aiCall<string>('summary', m); if (t) aiOut = { id: m.id, text: t, found: [] }; }
  async function aiDates(m: Message) { const f = await aiCall<AiFound[]>('dates', m); if (f) aiOut = { id: m.id, text: '', found: f }; }
  /** Opens a reply with an AI draft at the top, for the person to read and change. */
  function replyWith(m: Message, t: string) {
    replyTo(m, 'reply');
    if (app.compose) app.compose = { ...app.compose, html: `<p>${t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\n/g, '<br>')}</p>${app.compose.html}` };
    toast(tr('The draft is in the reply. Read it and change it before you send.'));
  }
  async function aiReply(m: Message, note = '') {
    const t = await aiCall<string>('reply', m, note);
    if (!t) return;
    replyNote = '';
    noteOpen = false;
    replyWith(m, t);
  }
  /** A reply that offers free times from the calendar. */
  async function aiSlots(m: Message) {
    aiBusy = true;
    try { const t = await aiRun('slots', m.id, () => backend.aiDo('slots', m.id, '')); if (t) replyWith(m, t); } catch (e) { fail(e); } finally { aiBusy = false; }
  }

  // Reply ideas under an email: on their own with Suggest as I write (after the first time), else on a click.
  const ideaCache = new Map<string, AiQuick>();
  let ideas = $state<{ id: string; q: AiQuick } | null>(null);
  let ideasBusy = $state(false);
  let replyNote = $state('');
  async function loadIdeas(m: Message, auto = false) {
    const hit = ideaCache.get(m.id);
    if (hit) { ideas = { id: m.id, q: hit }; return; }
    if (ideasBusy) return;
    ideasBusy = true;
    try {
      const q = auto ? await backend.aiDo('quick', m.id, '') : await aiRun('quick', m.id, () => backend.aiDo('quick', m.id, ''));
      if (q) { ideaCache.set(m.id, q); if (app.mail.sel === m.id) ideas = { id: m.id, q }; }
    } catch (e) { if (!auto) fail(e); } finally { ideasBusy = false; }
  }
  $effect(() => {
    const m = sel;
    if (m && m.folder !== 'sent' && m.folder !== 'drafts' && aiAuto('quick')) untrack(() => void loadIdeas(m, true));
  });
  function openQuick(text?: string) {
    if (text !== undefined) quick = text;
    qOpen = true;
    requestAnimationFrame(() => document.getElementById('qr')?.focus());
  }
  function openNote() { noteOpen = true; requestAnimationFrame(() => document.getElementById('aiNote')?.focus()); }

  // What needs me: unread inbox email marked by what it needs; on its own with Suggest as I write.
  let marks = $state<Record<string, AiMark>>({});
  let triBusy = $state(false);
  let needsOnly = $state(false);
  let triaged = '';
  const unreadKey = $derived(app.mail.folder === 'inbox' ? app.mail.list.filter((m) => m.unread).map((m) => m.id).sort().join() : '');
  const needCount = $derived(app.mail.list.filter((m) => marks[m.id]?.need === 'reply' || marks[m.id]?.need === 'act').length);
  // Its button is only in the inbox, with AI on: elsewhere it could not be turned off. It stays on when the
  // last email that needs you goes. Otherwise, the whole inbox would show, and Mark all as read would mean all of it.
  const needsOn = $derived(needsOnly && app.mail.folder === 'inbox' && app.settings.aiOn);
  const shown = $derived(needsOn ? app.mail.list.filter((m) => marks[m.id]?.need === 'reply' || marks[m.id]?.need === 'act') : app.mail.list);
  // The list comes a page at a time (docs/features/14-mail-accounts-and-reading.md): the next
  // page loads as the end of the list comes near. The observer is made again for each page
  // (reading the list makes this attachment run again), and reports once the rows are laid
  // out: a page that fills the view stops there; one that does not loads the next.
  function nearEnd(node: HTMLElement) {
    void app.mail.list.length;
    const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) void loadMoreMail(); }, { rootMargin: '0px 0px 600px 0px' });
    seen.observe(node);
    return () => seen.disconnect();
  }
  // What needs me reads the newest unread email from the database, not the page showing: pages
  // load until every email it marked is listed, so the count and the filter see them all.
  // At most 1000 rows, so a mark on an email since moved away never loads the whole inbox.
  $effect(() => {
    if (app.mail.folder !== 'inbox' || !app.mail.more || app.mail.list.length >= 1000) return;
    const listed = new Set(app.mail.list.map((m) => m.id));
    if (Object.entries(marks).some(([id, x]) => (x.need === 'reply' || x.need === 'act') && !listed.has(id))) untrack(() => void loadMoreMail());
  });
  // Selecting emails (docs/features/16-mail-organizing.md): a check box over each avatar; the bar acts on every one picked.
  let picked = $state<string[]>([]);
  let lastPick = '';
  $effect(() => { void listKey; untrack(() => { picked = []; lastPick = ''; }); });
  function pick(id: string, range: boolean) {
    const ids = shown.map((x) => x.id), a = ids.indexOf(lastPick), b = ids.indexOf(id);
    if (range && a >= 0 && b >= 0) {
      const [from, to] = a < b ? [a, b] : [b, a];
      picked = [...new Set([...chosen, ...ids.slice(from, to + 1)])];
    } else picked = chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id];
    lastPick = id;
  }
  /** Those still in the list: an email hidden by "need you", or moved away, is not acted on. */
  const chosen = $derived.by(() => { const now = new Set(shown.map((x) => x.id)); return picked.filter((id) => now.has(id)); });
  const allPicked = $derived(shown.length > 0 && shown.every((x) => chosen.includes(x.id)));
  /** Move to (V): a folder of the email's mailbox. Emails of several mailboxes go to a folder every one has. */
  function moveTo(ids: string[]) {
    const all = app.mail.list.filter((m) => ids.includes(m.id)).concat(sel && ids.includes(sel.id) && !app.mail.list.includes(sel) ? [sel] : []);
    const accounts = [...new Set(all.map((m) => m.account))], folders = [...new Set(all.map((m) => m.folder))];
    if (!all.length) return;
    app.dialog = { kind: 'moveto', ids, account: accounts.length === 1 ? accounts[0] : '', folder: folders.length === 1 ? folders[0] : '' };
    if (ids === chosen) picked = [];
  }
  /** Dragging emails onto a folder of the pane: those picked, or the one dragged. */
  function dragStart(e: DragEvent, m: { id: string }) {
    const ids = chosen.includes(m.id) ? chosen : [m.id];
    app.mail.drag = { ids, accounts: [...new Set(app.mail.list.filter((x) => ids.includes(x.id)).map((x) => x.account))] };
    e.dataTransfer?.setData('text/plain', `${ids.length} ${ids.length === 1 ? 'email' : 'emails'}`);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }
  async function bulk(action: string, said?: string) {
    const ids = chosen;
    picked = [];
    await mailDo(ids, action, said);
  }
  // The counts know whole folders only. In a list with chips or a search, and in Starred and Snoozed,
  // unread email may also be on a page not shown yet.
  const counted = $derived(!app.mail.chips.length && !app.mail.q.trim() && !['starred', 'snoozed', ''].includes(app.mail.folder));
  const anyUnread = $derived(shown.some((x) => x.unread) || (!needsOn && (counted ? (app.mail.counts[app.mail.folder] ?? 0) > 0 : app.mail.more)));
  // The line under the filters: What needs me, also while emails are selected, and Mark all as read.
  const needsHere = $derived(app.settings.aiOn && app.mail.folder === 'inbox');
  const markHere = $derived(!chosen.length && (!!app.mail.marking || (anyUnread && !['files', 'followups', 'scheduled'].includes(app.mail.folder))));
  const markingText = $derived(!app.mail.marking ? '' : app.mail.marking.total ? tr('Marking {done} of {total}…', { done: app.mail.marking.done, total: app.mail.marking.total }) : tr('Marking…'));
  // Also for what happens outside this view, such as which email opens after one is archived.
  $effect(() => { mailShown.ids = () => shown.map((x) => x.id); return () => { mailShown.ids = null; }; });
  const shownUnread = $derived(shown.filter((x) => x.unread).map((x) => x.id));
  /** How many emails Mark all as read takes without asking: about a page, which can be looked through. */
  const ASK_FROM = 50;
  /** With "need you" on, only the emails it shows; else all the list holds, after a question when that is more than is seen. */
  function readAll() {
    if (needsOn) return markAllRead(shownUnread);
    const count = counted ? (app.mail.counts[app.mail.folder] ?? 0) : app.mail.more ? null : shownUnread.length;
    return markAllRead(null, count === null || count > ASK_FROM ? { name: title, count } : null);
  }
  // An email with no words of its own and nothing drawn (a report that is only an attachment) shows no empty frame.
  function blank(b: MailBody): boolean {
    if (b.text.trim()) return false;
    if (/<(img|table|svg|video|picture)\b/i.test(b.html)) return false;
    return !(new DOMParser().parseFromString(b.html, 'text/html').body.textContent ?? '').trim();
  }

  async function triage(auto = false) {
    if (triBusy) return;
    triBusy = true;
    triaged = unreadKey;
    try {
      const got = auto ? await backend.aiDo('triage', null, '') : await aiRun('triage', null, () => backend.aiDo('triage', null, ''));
      if (got) { marks = { ...marks, ...Object.fromEntries(got.map((x) => [x.id, x])) }; if (!auto) { if (got.some((x) => x.need === 'reply' || x.need === 'act')) needsOnly = true; else toast(tr('Nothing in your unread email needs you.')); } }
    } catch (e) { if (!auto) fail(e); } finally { triBusy = false; }
  }
  $effect(() => {
    const key = unreadKey;
    if (key && key !== triaged && aiAuto('triage') && key.split(',').some((id) => !marks[id])) untrack(() => void triage(true));
  });
  const NEED_LABEL: Record<string, string> = { reply: msg('Needs a reply'), act: msg('To do') };

  // Ask your mail: a question typed in the search box.
  const question = $derived(app.settings.aiOn && /\S+\s+\S+\s+\S+/.test(app.mail.q) && (/\?\s*$/.test(app.mail.q) || /^\s*(who|what|when|where|why|how|did|does|do|is|are|was|were|which|has|have|can)\b/i.test(app.mail.q)));
  let asked = $state<{ q: string; a: AiAnswer } | null>(null);
  let askBusy = $state(false);
  async function askMail() {
    const q = app.mail.q.trim();
    if (!q || askBusy) return;
    askBusy = true;
    try { const a = await aiRun('askmail', null, () => backend.aiDo('askmail', null, q), undefined, q); if (a) asked = { q, a }; } catch (e) { fail(e); } finally { askBusy = false; }
  }

  async function addFound(f: AiFound) {
    try {
      const it = await newItem({ title: f.title, date: f.date, start: f.start, end: f.end ?? (f.start !== null ? f.start + 60 : null), kind: f.kind === 'due' ? 'task' : 'event', ...(f.kind === 'due' ? { icon: 'task' as const } : {}) });
      await saveItem(it, f.kind === 'due' ? tr('Added “{title}” to your tasks.', { title: f.title }) : tr('Added “{title}” to your calendar.', { title: f.title }));
    } catch (e) { fail(e); }
  }
  async function invite(m: Message, answer: 'yes' | 'maybe' | 'no') {
    try {
      await backend.mailInvite(m.id, answer);
      await refresh(); await loadMail();
      const title = m.suggestion?.title ?? '';
      toast(answer === 'no' ? tr('Declined “{title}”.', { title }) : answer === 'yes' ? tr('Accepted “{title}”. It is on your calendar.', { title }) : tr('Said maybe to “{title}”. It is on your calendar.', { title }));
    } catch (e) { fail(e); }
  }
  async function unsubscribe(m: Message) {
    try {
      toast(await backend.mailUnsubscribe(m.id));
      // It is archived, where it can have another ID: what is shown would act on the old one.
      if (app.mail.sel === m.id) { app.mail.sel = null; app.mail.open = null; app.mail.body = null; }
      await loadMail();
    } catch (e) { fail(e); }
  }
  async function toTask(m: Message) {
    try { await backend.mailToTask(m.id); await refresh(); await loadMail(); toast(tr('Added “Reply: {subject}” to today’s tasks.', { subject: m.subject })); } catch (e) { fail(e); }
  }
  async function addSuggestion(m: Message) {
    const s = m.suggestion; if (!s) return;
    const it = await newItem({ title: s.title, date: s.date, start: s.start, end: s.end, location: s.location, kind: s.kind === 'due' ? 'task' : 'event', icon: s.kind === 'reservation' && /flight/i.test(s.title) ? 'travel' : s.kind === 'due' ? 'task' : 'meet', fromEmail: true, space: acct(m.account)?.space ?? null });
    const saved = await saveItem(it, s.kind === 'due' ? tr('Added “{title}” to your tasks.', { title: s.title }) : tr('Added “{title}” to your calendar.', { title: s.title }));
    if (saved) await mailDo([m.id], 'read');
  }
  async function quickSend(m: Message) {
    if (!quick.trim()) return;
    const { sendMail } = await import('../lib/state.svelte');
    await sendMail({ account: m.account, to: m.from.address, cc: '', subject: m.subject.startsWith('Re:') ? m.subject : `Re: ${m.subject}`, html: `<p>${quick.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\n/g, '<br>')}</p>`, inReplyTo: m.messageId, sendAt: null, files: [], calendar: null });
    quick = '';
    qOpen = false;
  }



  /** Why is this here? › Move to People: this email now, and the sender's next ones by a rule (docs/features/16-mail-organizing.md). */
  async function toPeople(m: Message) {
    const was = m.stack, before = app.settings.mailRules, own = ruleFor(m, before);
    // The person's own rule for this sender is changed, not added to.
    const rules = own && own.field === 'from' ? before.map((r) => (r === own ? { ...r, then: 'stack:people' } : r)) : [...before, peopleRule(m)];
    try {
      await backend.mailAction([m.id], 'stack:people');
      app.settings.mailRules = rules;
      settingsChanged();
      await loadMail();
      toast(tr('Moved to People. New email from {sender} goes there too.', { sender: m.from.name || m.from.address }), { action: tr('Undo'), fn: () => {
        app.settings.mailRules = before;
        settingsChanged();
        void backend.mailAction([m.id], `stack:${was}`).then(loadMail).catch(fail);
      } });
    } catch (e) { fail(e); }
  }
  /** Print (Ctrl+P): the email open in the reader on paper, with its images as the reader shows them (docs/features/14-mail-accounts-and-reading.md). */
  function printMail(m: Message) {
    const b = app.mail.body;
    if (!b || app.mail.sel !== m.id) return;
    const date = new Date(m.date).toLocaleString(langNow(), { dateStyle: 'full', timeStyle: 'short' });
    printDoc(m.subject || tr('Email from {sender}', { sender: m.from.name || m.from.address }), emailPage(m, b, { from: tr('From'), to: tr('To'), cc: tr('Cc'), date: tr('Date') }, date), imagesShown(m));
  }
  /** An image or PDF opens in the preview (with the email's others); any other file in its app (docs/features/19-attachments.md). */
  function openAttachment(id: string, list: Attachment[], at: Attachment) {
    if (previewable(at)) app.dialog = { kind: 'preview', id, list, index: at.index };
    else void backend.mailAttachment(id, at.index).catch(fail);
  }
  /**
   * Block: the sender's email goes to Spam, this email and theirs in the list now, and their next
   * ones by a rule (Settings › Mail › Rules), with Undo (docs/features/16-mail-organizing.md).
   */
  async function block(m: Message) {
    const address = m.from.address.toLowerCase(), who = m.from.name || m.from.address, before = app.settings.mailRules;
    const ids = [...new Set([m.id, ...app.mail.list.filter((x) => x.from.address.toLowerCase() === address && x.folder !== 'spam' && !mine(x)).map((x) => x.id)])];
    // A rule of the person's own for this sender is replaced, not added to.
    const rule: MailRule = { field: 'from', contains: address, then: 'spam', name: tr('Block {sender}', { sender: who }) };
    try {
      const moved = await backend.mailAction(ids, 'spam');
      app.settings.mailRules = [...before.filter((r) => !(r.field === 'from' && r.contains.trim().toLowerCase() === address)), rule];
      settingsChanged();
      if (app.mail.sel && ids.includes(app.mail.sel)) { app.mail.sel = null; app.mail.body = null; }
      await loadMail();
      toast(tr('Blocked {sender}. Their email goes to Spam.', { sender: who }), { stays: true, action: msg('Undo'), fn: () => {
        app.settings.mailRules = before;
        settingsChanged();
        void backend.mailMoveBack(moved).then(loadMail).catch(fail);
      } });
    } catch (e) { fail(e); await loadMail(); }
  }
  /** The less used actions of an email, behind the ⋯ of the reading pane and in the right-click menu of the list. */
  function lessUsed(m: Message): MenuAction[] {
    return [
      { text: m.unread ? tr('Mark read') : tr('Mark unread'), icon: 'unread', key: 'U', run: () => void mailDo([m.id], m.unread ? 'read' : 'unread', m.unread ? undefined : tr('Marked unread.')) },
      { text: m.pinned ? tr('Unpin') : tr('Pin to the top of the list'), icon: 'pin', run: () => void mailDo([m.id], m.pinned ? 'unpin' : 'pin') },
      { text: m.muted ? tr('Unmute') : tr('Mute this conversation'), icon: 'mute', run: () => void mailDo([m.id], m.muted ? 'unmute' : 'mute', m.muted ? undefined : tr('Muted. No notifications from this conversation.')) },
      { text: m.tasked ? tr('Task added') : tr('Make a task from this email'), icon: m.tasked ? 'check' : 'task', off: m.tasked, run: () => void toTask(m) },
    ];
  }
  const canBlock = (m: Message) => !!m.from.address && !mine(m) && m.folder !== 'spam';
  function moreOf(m: Message): MenuAction[] {
    const more: MenuAction[] = [
      { text: tr('Reply all'), icon: 'replyall', key: 'A', run: () => replyTo(m, 'replyall') },
      { text: tr('Forward'), icon: 'forward', key: 'F', run: () => replyTo(m, 'forward') },
      ...lessUsed(m),
    ];
    if (app.settings.aiOn && m.protection !== 'encrypted') more.push({ text: tr('Find dates'), icon: 'spark', off: aiBusy, run: () => void aiDates(m) });
    more.push({ text: tr('Print'), icon: 'print', key: 'Ctrl+P', off: !app.mail.body, run: () => printMail(m) });
    if (m.folder !== 'sent' && m.folder !== 'drafts' && m.from.address) more.push({ text: personOf(m.from.address) ? tr('Open in Contacts') : tr('Add to Contacts'), icon: 'person', run: () => void openPerson(m.from.name, m.from.address) });
    if (canBlock(m)) more.push({ text: tr('Block sender'), icon: 'spam', danger: true, run: () => void block(m) });
    return more;
  }
  /** Right-click in the list: the email under the pointer, or all that are picked when it is one of them. */
  function rowMenu(e: MouseEvent, m: Message) {
    const many = chosen.length > 1 && chosen.includes(m.id) ? shown.filter((x) => chosen.includes(x.id)) : null;
    if (many) {
      const n = emails(many.length), unread = many.some((x) => x.unread), stars = many.every((x) => x.starred);
      openMenu(e, n, [
        { text: tr('Archive'), icon: 'archive', key: 'E', run: () => void bulk('archive', tr('Archived {emails}.', { emails: n })) },
        { text: tr('Delete'), icon: 'trash', key: '#', run: () => void bulk('trash', tr('Deleted {emails}.', { emails: n })) },
        { text: tr('Move to'), icon: 'folder', key: 'V', run: () => moveTo(chosen) },
        { text: unread ? tr('Mark read') : tr('Mark unread'), icon: 'unread', key: 'U', line: true, run: () => void bulk(unread ? 'read' : 'unread') },
        { text: stars ? tr('Remove star') : tr('Star'), icon: 'starO', key: 'S', run: () => void bulk(stars ? 'unstar' : 'star') },
      ]);
      return;
    }
    const about = m.subject || tr('(no subject)'), del: MenuAction = { text: tr('Delete'), icon: 'trash', key: '#', run: () => void mailDo([m.id], 'trash', tr('Moved to Trash.')) };
    if (m.folder === 'drafts') { openMenu(e, about, [{ text: tr('Open'), icon: 'draft', run: () => void openRow(m) }, del]); return; }
    const answer = (mode: 'reply' | 'replyall' | 'forward') => async () => { await openMail(m.id); replyTo(m, mode); };
    openMenu(e, about, [
      { text: tr('Reply'), icon: 'reply', key: 'R', run: () => void answer('reply')() },
      { text: tr('Reply all'), icon: 'replyall', key: 'A', run: () => void answer('replyall')() },
      { text: tr('Forward'), icon: 'forward', key: 'F', run: () => void answer('forward')() },
      { text: tr('Archive'), icon: 'archive', key: 'E', line: true, run: () => void mailDo([m.id], 'archive', tr('Archived.')) },
      del,
      { text: tr('Move to'), icon: 'folder', key: 'V', run: () => moveTo([m.id]) },
      { text: m.starred ? tr('Remove star') : tr('Star'), icon: 'starO', key: 'S', line: true, run: () => void mailDo([m.id], m.starred ? 'unstar' : 'star') },
      ...lessUsed(m),
      ...(canBlock(m) ? [{ text: tr('Block sender'), icon: 'spam', danger: true, line: true, run: () => void block(m) }] : []),
    ]);
  }

  function keys(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'p' && app.nav === 'mail' && !app.palette && !app.compose && !app.dialog) {
      e.preventDefault();
      if (sel) printMail(sel);
      return;
    }
    // Esc clears a selection of emails, also from its check boxes.
    if (e.key === 'Escape' && chosen.length && app.nav === 'mail' && !app.palette && !app.compose && !app.dialog) { e.preventDefault(); picked = []; return; }
    if (app.nav !== 'mail' || app.palette || app.compose || app.dialog || app.menu || typing(e.target) || e.ctrlKey || e.altKey || e.metaKey) return;
    // Only among the emails that show: opening one marks it as read.
    const list = shown, i = list.findIndex((m) => m.id === app.mail.sel);
    const m = sel;
    const k = e.key;
    if (k === 'j' || k === 'ArrowDown') { const n = list[i + 1] ?? list[0]; if (n) void openMail(n.id); e.preventDefault(); }
    else if (k === 'k' || k === 'ArrowUp') { const n = list[i - 1]; if (n) void openMail(n.id); e.preventDefault(); }
    else if (k === 'c') { newMail(); e.preventDefault(); }
    // With emails selected, the keys of the bar change those, not the open one.
    else if (chosen.length && ['e', '#', 'Delete', 's', 'u', 'v'].includes(k)) {
      const all = shown.filter((x) => chosen.includes(x.id));
      if (k === 'v') { moveTo(chosen); e.preventDefault(); }
      else if (k === 'e') void bulk('archive', tr('Archived {emails}.', { emails: emails(all.length) }));
      else if (k === 's') void bulk(all.every((x) => x.starred) ? 'unstar' : 'star');
      else if (k === 'u') void bulk(all.some((x) => x.unread) ? 'read' : 'unread');
      else void bulk('trash', tr('Deleted {emails}.', { emails: emails(all.length) }));
    }
    else if (!m) return;
    else if (k === 'e') void mailDo([m.id], 'archive', tr('Archived.'));
    else if (k === '#' || k === 'Delete') void mailDo([m.id], 'trash', tr('Moved to Trash.'));
    else if (k === 's') void mailDo([m.id], m.starred ? 'unstar' : 'star');
    else if (k === 'u') void mailDo([m.id], m.unread ? 'read' : 'unread');
    else if (k === 'v') { moveTo([m.id]); e.preventDefault(); }
    else if (k === 'r') { replyTo(m, 'reply'); e.preventDefault(); }
    else if (k === 'a') { replyTo(m, 'replyall'); e.preventDefault(); }
    else if (k === 'f') { replyTo(m, 'forward'); e.preventDefault(); }
    else if (k === 'h') snoozeOpen = !snoozeOpen;
  }
</script>

<svelte:window onkeydown={keys} />

{#if !mailAccounts().length}
  <div class="mailempty">
    <div>
      <Icon name="inbox" size={40} />
      <h2>{tr('No mailboxes yet')}</h2>
      <p>{tr('Mail reads any IMAP mailbox (Fastmail, iCloud, Yahoo, your own server) sorted into your spaces, with attachments, Undo send and email to task. Gmail and Outlook arrive with their sign-in.')}</p>
      <button class="btn primary" onclick={() => { app.section = 'accounts'; app.nav = 'settings'; app.dialog = { kind: 'account' }; }}>{tr('Add a mailbox')}</button>
    </div>
  </div>
{:else}
  <MailPane open={paneOpen} onpick={() => (paneOpen = false)} onopen={() => (paneOpen = true)} />

  <div class="mlistcol">
    <Tip id="mail" style="margin:8px 10px 0" text={tr('Press ? for the keyboard shortcuts. Ctrl+Shift+B folds the folder pane to icons.')} />
    <div class="mlist-h">
      <div class="ttl"><button class="btn ghost icon sm folders-btn" aria-label={tr('Folders')} title={tr('Folders')} aria-expanded={paneOpen} onclick={() => (paneOpen = !paneOpen)}><Icon name="folder" size={16} /></button><h2>{title}</h2><button class="btn ghost icon sm" class:spin={checking} title={tr('Refresh: check for new mail')} aria-label={tr('Refresh')} aria-busy={checking} disabled={checking} onclick={checkMail}><Icon name="refresh" size={15} /></button><button class="btn primary sm" onclick={() => newMail()}><Icon name="draft" size={13} />{tr('New mail')}</button></div>
      <div class="qwrap">
        <label class="search"><Icon name="search" size={14} /><span class="sr">{tr('Search mail')}</span><input bind:this={qInput} bind:value={app.mail.q} oninput={() => { search(); suggestPeople(); }} onkeydown={searchKeys} onfocus={() => (qFocus = true)} onblur={() => setTimeout(() => { qFocus = false; qSug = null; }, 150)} role="combobox" aria-autocomplete="list" aria-expanded={!!qSug} aria-controls="qSug" aria-activedescendant={qSug ? `qSug${qSug.i}` : undefined} placeholder={app.settings.aiOn ? tr('Search all mail, or ask a question') : tr('Search all mail')} autocomplete="off" /></label>
        {#if qSug}
          <div class="sugs" id="qSug" role="listbox" aria-label={tr('People')} in:pop>
            {#each qSug.list as s, i (s.address)}<div id="qSug{i}" role="option" tabindex="-1" aria-selected={qSug.i === i} class="sug" onmousedown={(e) => { e.preventDefault(); takePerson(s); }}><b>{s.name || s.address}</b><small>{s.address}{s.person ? ' · ' + tr('Contacts') : ''}</small></div>{/each}
          </div>
        {:else if qFocus && !app.mail.q}
          <div class="sugs qhelp" aria-label={tr('Search words')} role="group" in:pop>
            <small>{tr('Search words')}</small>
            {#each SEARCH_HELP as [w, about] (w)}<button type="button" onmousedown={(e) => { e.preventDefault(); offerWord(w); }}><code>{w}</code><span>{tr(about)}</span></button>{/each}
          </div>
        {/if}
      </div>
      {#if app.mail.q.trim() && !question}
        <div class="qchips" aria-label={tr('Search')}>
          {#each searchChips as c (c.i)}<span class="chip" aria-pressed="true">{c.t}<button class="qx" aria-label={tr('Remove {word}', { word: c.t })} title={tr('Remove')} onclick={() => dropWord(c.i)}>×</button></span>{/each}
          {#if app.mail.list.length}<button class="btn ghost sm" onclick={saveSearch}><Icon name="add" size={13} />{tr('Save search')}</button>{/if}
        </div>
      {/if}
      {#if question}<button class="aiaskmail" disabled={askBusy} onclick={askMail}><Icon name="spark" size={14} /><span>{askBusy ? tr('Reading your email…') : tr('Ask AI: {question}', { question: app.mail.q.trim() })}</span><span class="grow"></span><span class="kbd">{tr('Enter')}</span></button>{/if}
      {#if chosen.length}
        <div class="bulk" role="toolbar" aria-label={tr('Selected emails')}>
          <input type="checkbox" class="mpick-all" aria-label={allPicked ? tr('Select none') : tr('Select all')} checked={allPicked} indeterminate={!allPicked} onchange={() => (picked = allPicked ? [] : shown.map((x) => x.id))} />
          <span class="bulk-n" role="status">{tr('{n} selected', { n: chosen.length })}</span><span class="grow"></span>
          <button class="btn ghost icon" title={tr('Mark read')} aria-label={tr('Mark read')} onclick={() => bulk('read')}><Icon name="check" size={15} /></button>
          <button class="btn ghost icon" title={tr('Mark unread')} aria-label={tr('Mark unread')} onclick={() => bulk('unread')}><Icon name="unread" size={15} /></button>
          <button class="btn ghost icon" title={tr('Star')} aria-label={tr('Star')} onclick={() => bulk('star')}><Icon name="starO" size={15} /></button>
          <button class="btn ghost icon" title={tr('Archive')} aria-label={tr('Archive')} onclick={() => bulk('archive', tr('Archived {emails}.', { emails: emails(chosen.length) }))}><Icon name="archive" size={15} /></button>
          <button class="btn ghost icon" title={tr('Delete')} aria-label={tr('Delete')} onclick={() => bulk('trash', tr('Deleted {emails}.', { emails: emails(chosen.length) }))}><Icon name="trash" size={15} /></button>
          <button class="btn ghost icon" title={tr('Move to (V)')} aria-label={tr('Move to')} onclick={() => moveTo(chosen)}><Icon name="folder" size={15} /></button>
          <button class="btn ghost sm" onclick={() => (picked = [])}>{tr('Cancel')}</button>
        </div>
      {:else}
        <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center">{#each CHIPS as [k, l] (k)}<button class="chip" aria-pressed={app.mail.chips.includes(k)} onclick={() => chip(k)}>{tr(l)}</button>{/each}</div>
      {/if}
      {#if needsHere || markHere}
        <div class="mlist-act">
          {#if needsHere}{#if needCount || needsOn}<button class="btn sm" aria-pressed={needsOn} onclick={() => (needsOnly = !needsOn)}><Icon name="spark" size={13} />{trn(needCount, '{n} needs you', '{n} need you')}</button>{:else}<button class="btn ghost sm" disabled={triBusy} onclick={() => triage()}><Icon name="spark" size={13} />{triBusy ? tr('Sorting…') : tr('What needs me')}</button>{/if}{/if}
          <span class="grow"></span>
          {#if markHere && app.mail.marking}<span class="btn ghost sm spin marking" role="status"><Icon name="refresh" size={13} />{markingText}</span>{:else if markHere}<button class="btn ghost sm" disabled={!mailListed()} title={needsOn ? tr('Marks only the emails showing') : tr('Marks every unread email in {folder}', { folder: title })} onclick={readAll}><Icon name="check" size={13} />{needsOn ? tr('Mark {n} as read', { n: shownUnread.length }) : tr('Mark all as read')}</button>{/if}
        </div>
      {/if}
    </div>
    <div class="mlist" role="list" aria-label={tr('Messages')}>
      {#key listKey}<div class="mpage">
      {#if app.mail.folder === 'followups'}
        {#each followShown as f (f.id)}
          <div class="orow frow" role="listitem" in:rise={{ y: -8 }}>
            <span class="av" style="--c:{f.state === 'due' ? 'var(--warn)' : f.state === 'replied' ? 'var(--free)' : 'var(--accent)'}">{initials(f.to[0] ?? '?')}</span>
            <span style="min-width:0">
              <span class="l1"><span class="from">{tr('To: {people}', { people: f.to.join(', ') })}</span><span class="tm">{rel(f.sent)}</span></span>
              <span class="subj">{f.subject}</span>
              <span class="ost" class:bad={f.state === 'due'}>{f.state === 'due' ? tr('No reply yet. The reminder was for {when}.', { when: when(f.due) }) : f.state === 'replied' ? tr('They replied.') : tr('Reminds you on {when} if no reply comes.', { when: when(f.due) })}</span>
              <span class="oact">
                {#if f.state !== 'replied'}<button class="btn sm" onclick={() => writeFollowUp(f)}>{tr('Write a follow-up')}</button>{/if}
                <button class="btn ghost sm" onclick={() => followDone(f.id)}>{f.state === 'replied' ? tr('Remove') : tr('Done')}</button>
              </span>
            </span>
          </div>
        {:else}<p class="empty">{tr('Nothing waiting. In a new email, choose a reminder next to Send, and the email shows here until someone replies.')}</p>{/each}
      {:else if app.mail.folder === 'files'}
        {#each app.mail.list.flatMap((m) => m.attachments.map((a) => ({ m, a }))) as { m, a } (m.id + a.index)}
          {@const sp = acct(m.account)?.space}
          <button class="msg file {sp ? 'sp-' + sp : ''}" aria-current={app.mail.sel === m.id} onclick={() => { void openMail(m.id); openAttachment(m.id, m.attachments, a); }}><span class="av ft">{ext(a.name)}</span><span style="min-width:0"><span class="l1"><span class="from">{a.name}</span><span class="tm">{rel(m.date)}</span></span><span class="snip">{tr('{size} · from {sender} · {subject}', { size: size(a.size), sender: m.from.name || m.from.address, subject: m.subject })}</span></span></button>
        {:else}<div class="empty" style="padding:24px">{tr('No attachments here.')}</div>{/each}
      {:else}
        {#if outboxHere.length && !app.mail.q.trim()}
          <section class="obox" aria-label={app.mail.folder === 'scheduled' ? tr('Scheduled') : tr('Waiting to send')}>
            {#if app.mail.folder !== 'scheduled'}<h3>{tr('Waiting to send')}</h3>{/if}
            {#each outboxHere as o (o.id)}
              {@const d = draftOf(o)}
              <div class="orow" in:rise={{ y: -8 }}>
                <span class="av" style="--c:var(--accent)">{initials(o.recipients[0] ?? tr('You'))}</span>
                <span style="min-width:0">
                  <span class="l1"><span class="from">{tr('To: {people}', { people: o.recipients.join(', ') || tr('(no one)') })}</span></span>
                  <span class="subj">{d.subject || tr('(No subject)')}</span>
                  <span class="ost" class:bad={!!o.error} role={o.error ? 'alert' : undefined}>{outStatus(o)}</span>
                  <span class="oact">
                    {#if o.error || scheduled(o)}<button class="btn sm" onclick={() => sendOutboxNow(o.id)}>{tr('Send now')}</button>{/if}
                    <button class="btn ghost sm" onclick={() => editOutbox(o.id)}>{tr('Edit')}</button>
                  </span>
                </span>
              </div>
            {/each}
          </section>
        {:else if !['sent', 'scheduled'].includes(app.mail.folder) && failing}
          <div class="banner" role="alert" style="--c:var(--danger);margin:8px 14px"><span class="ic"><Icon name="sent" size={18} /></span><div class="tx"><b>{trn(failing, '{n} email is not sent yet', '{n} emails are not sent yet')}</b><span>{tr('TimeStack tries again each minute.')}</span></div><button class="btn sm" onclick={showOutbox}>{tr('Show')}</button></div>
        {/if}
        {#if asked && asked.q === app.mail.q.trim()}
          <div class="banner aibox askmail" role="status" style="--c:var(--accent)"><span class="ic"><Icon name="spark" size={18} /></span><div class="tx">
            <span class="aitext">{asked.a.answer}</span>
            {#each asked.a.sources as s (s.id)}<button class="aisrc" onclick={() => openSource(s)}><Icon name="inbox" size={13} /><b>{s.subject}</b><small>{s.from} · {rel(s.date)}</small></button>{/each}
            <small>{tr('Written by AI from your email. Check it before you rely on it.')}</small></div><button class="btn ghost sm" aria-label={tr('Close')} onclick={() => (asked = null)}>×</button></div>
        {/if}
        {#each shown as m (m.id)}
          {@const sp = acct(m.account)?.space}{@const out = m.folder === 'sent' || m.folder === 'drafts'}
          <div class="mrow" role="listitem" draggable="true" ondragstart={(e) => dragStart(e, m)} ondragend={() => (app.mail.drag = null)} oncontextmenu={(e) => rowMenu(e, m)} class:picked={chosen.includes(m.id)} class:picking={chosen.length > 0} animate:flip in:rise={{ y: -8 }} out:rise={{ x: -24, y: 0, out: true }}>
          <input type="checkbox" class="mpick" aria-label={tr('Select the email from {sender}: {subject}', { sender: m.from.name || m.from.address, subject: m.subject })} checked={chosen.includes(m.id)} onclick={(e) => pick(m.id, e.shiftKey)} />
          <button class="msg {sp ? 'sp-' + sp : ''} {m.unread ? 'unread' : ''} {m.muted ? 'muted' : ''}" aria-current={app.mail.sel === m.id} onclick={() => openRow(m)}>
            <span class="av">{initials(out ? (m.to[0]?.name || m.to[0]?.address || tr('You')) : (m.from.name || m.from.address))}</span>
            <span style="min-width:0"><span class="l1"><span class="from">{out ? tr('To: {people}', { people: m.to.map((c) => c.name || c.address).join(', ') }) : (m.from.name || m.from.address)}</span><span class="tm">{rel(m.date)}</span></span>
              <span class="subj">{subjectOf(m)}</span><span class="snip">{m.snippet}</span>
              <span class="tags">
                {#if m.protection === 'encrypted'}<span class="pill" style="--c:var(--accent)"><Icon name="lock" size={11} /> {tr('Encrypted')}</span>{:else if m.protection === 'signed'}<span class="pill"><Icon name="shield" size={11} /> {tr('Signed')}</span>{/if}
                {#if NEED_LABEL[marks[m.id]?.need ?? '']}<span class="pill need" style="--c:var(--accent)" title={marks[m.id].why}><Icon name="spark" size={11} /> {tr(NEED_LABEL[marks[m.id].need])}{marks[m.id].why ? ': ' + marks[m.id].why : ''}</span>{/if}
                {#if app.space === 'all' && sp}<span class="pill sp-{sp}">{acct(m.account)?.name}</span>{/if}
                {#if m.suggestion}<span class="pill" style="--c:var(--free)"><Icon name="cal" size={11} /> {m.suggestion.kind === 'invite' ? tr('Invitation') : m.suggestion.kind === 'due' ? tr('Due {date}', { date: dateText(parseKey(m.suggestion.date), { month: 'short', day: 'numeric' }) }) : m.suggestion.title}</span>{/if}
                {#if m.pinned}<span class="pill" style="--c:var(--accent)"><Icon name="pin" size={11} /> {tr('Pinned')}</span>{/if}
                {#if m.muted}<span class="pill"><Icon name="mute" size={11} /> {tr('Muted')}</span>{/if}
                {#if m.attachments.length}<span class="pill"><Icon name="clip" size={11} /> {m.attachments.length}</span>{/if}
                {#if m.starred}<span class="pill" style="--c:var(--warn)"><Icon name="starO" size={11} /> {tr('Starred')}</span>{/if}
                {#if m.snoozed && m.snoozed > Date.now()}<span class="pill" style="--c:var(--shared)"><Icon name="snooze" size={11} /> {new Date(m.snoozed).toLocaleString(langNow(), { weekday: 'short', hour: 'numeric' })}</span>{/if}
              </span></span></button>
          </div>
        {:else}{#if !(asked && asked.q === app.mail.q.trim()) && !(app.mail.folder === 'scheduled' && outboxHere.length)}<p class="empty">{needsOn ? tr('Nothing here needs you now. To see all email, choose “0 need you”.') : !spaceMailIds().length ? tr('No mailbox belongs to {space}.', { space: spaceName(app.space) }) : app.mail.q.trim() ? tr('No email has all of these words.') : app.mail.folder === 'inbox' ? tr('Inbox zero. Enjoy it.') : app.mail.folder === 'scheduled' ? tr('Nothing is scheduled. In a new email, choose Send later beside Send.') : tr('Nothing here.')}</p>{/if}{/each}
        {#if app.mail.more && !needsOn}<div class="more" {@attach nearEnd}><button class="btn sm ghost" onclick={() => void loadMoreMail()}>{tr('Show more')}</button></div>{/if}
      {/if}
      </div>{/key}
    </div>
  </div>

  <div class="mread">
    {#if !sel}
      <div class="empty" style="margin:auto"><Icon name="inbox" size={28} /><p>{tr('Pick an email to read it here.')}</p></div>
    {:else}
      {@const m = sel}{@const out = m.folder === 'sent' || m.folder === 'drafts'}
      <div class="mread-bar" {@attach fitRow(4)}>
        <button class="btn ghost sm back-btn" title={tr('Back to the list')} aria-label={tr('Back to the list')} onclick={() => { app.mail.sel = null; app.mail.open = null; app.mail.body = null; }}><Icon name="back" size={15} /></button>
        <button class="btn ghost sm" title={tr('Archive (E)')} aria-label={tr('Archive')} onclick={() => mailDo([m.id], 'archive', tr('Archived.'))}><Icon name="archive" size={15} /><span class="lbl">{tr('Archive')}</span></button>
        <button class="btn ghost sm" title={tr('Delete (#)')} aria-label={tr('Delete')} onclick={() => mailDo([m.id], 'trash', tr('Moved to Trash.'))}><Icon name="trash" size={15} /><span class="lbl">{tr('Delete')}</span></button>
        <button class="btn ghost sm" title={tr('Move to (V)')} aria-label={tr('Move to')} onclick={() => moveTo([m.id])}><Icon name="folder" size={15} /><span class="lbl">{tr('Move to')}</span></button>
        <span style="position:relative"><button class="btn ghost sm" title={tr('Snooze (H)')} aria-label={tr('Snooze')} aria-expanded={snoozeOpen} onclick={() => (snoozeOpen = !snoozeOpen)}><Icon name="snooze" size={15} /><span class="lbl">{tr('Snooze')}</span></button>
          {#if snoozeOpen}<div class="menu" role="menu" style="position:absolute;top:34px;left:0" in:pop out:fade={{ out: true }}>{#each SNOOZE as [label, when] (label)}{@const d = when()}<button role="menuitem" onclick={() => snooze(m, d)}>{tr(label)}<span>{d.toLocaleString(langNow(), { weekday: 'short', hour: 'numeric', minute: '2-digit' })}</span></button>{/each}</div>{/if}</span>
        <button class="btn ghost sm" title={tr('Star (S)')} aria-label={m.starred ? tr('Starred') : tr('Star')} aria-pressed={m.starred} onclick={() => mailDo([m.id], m.starred ? 'unstar' : 'star')}><Icon name="starO" size={15} /><span class="lbl">{m.starred ? tr('Starred') : tr('Star')}</span></button>
        <span class="grow"></span>
        {#if m.unsubscribe}<button class="btn ghost sm give" title={tr('Unsubscribe')} onclick={() => unsubscribe(m)}><span>{tr('Unsubscribe')}</span></button>{/if}
        {#if app.settings.aiOn && m.protection !== 'encrypted'}<button class="btn ghost sm" disabled={aiBusy} aria-label={tr('Summarize')} title={tr('Summarize')} onclick={() => aiSummary(m)}><Icon name="spark" size={14} /><span class="lbl2">{tr('Summarize')}</span></button><button class="btn ghost sm" disabled={aiBusy} aria-label={tr('Draft reply')} title={tr('Draft reply')} onclick={() => aiReply(m)}><Icon name="draft" size={14} /><span class="lbl2">{tr('Draft reply')}</span></button>{/if}
        <button class="btn sm" title={tr('Reply (R)')} aria-label={tr('Reply')} onclick={() => replyTo(m, 'reply')}><Icon name="reply" size={14} /><span class="lbl2">{tr('Reply')}</span></button>
        <button class="btn ghost sm twin" title={tr('Reply all (A)')} aria-label={tr('Reply all')} onclick={() => replyTo(m, 'replyall')}><Icon name="replyall" size={14} /></button>
        <button class="btn ghost sm twin" title={tr('Forward (F)')} aria-label={tr('Forward')} onclick={() => replyTo(m, 'forward')}><Icon name="forward" size={14} /></button>
        <RowMenu about={m.subject || tr('(no subject)')} actions={moreOf(m)} />
      </div>
      {#key m.id}<div class="mread-scroll enter">
        {#snippet extras()}
            {@const why = stackWhy(m, app.settings.mailRules)}
            {#if why}
              <div class="stackwhy" role="note" aria-label={tr('Why is this here?')}><Icon name={m.stack} size={14} /><span>{why}</span><button type="button" class="linkbtn" onclick={() => toPeople(m)}>{tr('Move to People')}</button></div>
            {/if}
            {#if app.mail.body?.secure && (app.mail.body.secure.encrypted || app.mail.body.secure.signature.state !== 'none' || app.mail.body.secure.error)}
              {@const s = app.mail.body.secure}
              <div class="banner secure" role="status" style="--c:var(--{s.error || s.signature.state === 'bad' ? 'danger' : s.signature.state === 'unknown' ? 'warn' : 'free'})"><span class="ic"><Icon name={s.encrypted ? 'lock' : 'shield'} size={18} /></span>
                <div class="tx"><b>{s.error ? tr('This email could not be opened') : s.encrypted ? tr('Encrypted') : tr('Signed')}</b><span>{s.error ?? sigWord(s.signature, s.encrypted)}</span>
                  {#if s.signature.state === 'verified'}<small>{tr('Key {fingerprint}', { fingerprint: s.signature.fingerprint.replace(/(.{4})/g, '$1 ').trim() })}</small>{/if}</div>
                {#if s.error && /Settings/.test(s.error)}<button class="btn sm" onclick={() => { app.nav = 'settings'; app.section = 'mail-encryption'; }}>{tr('Settings')}</button>{/if}</div>
            {/if}
            {#if aiOut && aiOut.id === m.id}
              <div class="banner aibox" role="status" style="--c:var(--accent)"><span class="ic"><Icon name="spark" size={18} /></span><div class="tx">
                {#if aiOut.text}<span class="aitext">{aiOut.text}</span>{/if}
                {#each aiOut.found as f, i (i)}<div class="aifound"><span>{f.title} · {f.date}{f.start !== null ? ', ' + fmtT(f.start, app.settings.h12) : ''}</span><button class="btn sm" onclick={() => addFound(f)}>{f.kind === 'due' ? tr('Add task') : tr('Add to calendar')}</button></div>
                {:else}{#if !aiOut.text}<span>{tr('No dates found in this email.')}</span>{/if}{/each}
                <small>{tr('Written by AI. Check it before you rely on it.')}</small></div><button class="btn ghost sm" aria-label={tr('Close')} onclick={() => (aiOut = null)}>×</button></div>
            {/if}
            {#if m.suggestion}
              {@const s = m.suggestion}{@const match = s.uid ? app.items.find((i) => i.remote?.uid === s.uid) : undefined}{@const moved = !!match && (match.date !== s.date || match.start !== s.start)}
              <div class="banner" style="--c:var(--{s.kind === 'due' ? 'studio' : 'free'})"><span class="ic"><Icon name={s.kind === 'due' ? 'task' : /flight/i.test(s.title) ? 'travel' : 'cal'} size={18} /></span>
                <div class="tx"><b>{moved ? tr('This invitation changed') : s.kind === 'invite' ? tr('Invitation') : s.kind === 'due' ? tr('Due') : tr('Booking')} · {fmtDayKey(s.date)}{s.start !== null ? ', ' + fmtT(s.start, app.settings.h12) : ''}</b><span>{s.title}{s.location ? ' · ' + s.location : ''}{match && !moved ? ' · ' + tr('On your calendar') : ''}</span></div>
                {#if match && moved}<button class="btn primary sm" onclick={() => saveItem({ ...match, date: s.date, start: s.start, end: s.end }, tr('Moved “{title}” to the new time.', { title: s.title }))}>{tr('Update the event')}</button>
                {:else if match}<button class="btn sm" onclick={() => openItem(match.id)}>{tr('Show')}</button>
                {:else if s.kind === 'invite'}<button class="btn primary sm" onclick={() => invite(m, 'yes')}>{tr('Accept')}</button><button class="btn sm" onclick={() => invite(m, 'maybe')}>{tr('Maybe')}</button><button class="btn ghost sm" onclick={() => invite(m, 'no')}>{tr('Decline')}</button>
                {:else}<button class="btn primary sm" onclick={() => addSuggestion(m)}>{s.kind === 'due' ? tr('Add task') : tr('Add to calendar')}</button>{/if}</div>
            {/if}
        {/snippet}
        {#snippet imgbar(t: Message, b: MailBody | null)}
          {#if blocked(t, b)}
            <div class="imgbar"><Icon name="shield" size={15} /><span>{tr('Images from {sender} are blocked, so the sender can’t tell you opened this.', { sender: t.from.name || t.from.address })}</span><span class="grow"></span><button type="button" class="btn sm" onclick={() => (app.mail.images = [...app.mail.images, t.id])}>{tr('Show images')}</button>{#if t.from.address && !mine(t)}<button type="button" class="btn ghost sm" title={tr('Always show images from {sender}', { sender: t.from.address })} onclick={() => trustSender(t)}>{tr('Always show from this sender')}</button>{/if}</div>
          {/if}
        {/snippet}
        {#snippet acts(t: Message, b: MailBody | null)}
          <button type="button" class="btn ghost icon" title={tr('Reply')} aria-label={tr('Reply')} onclick={() => replyTo(t, 'reply', b)}><Icon name="reply" size={16} /></button>
          <button type="button" class="btn ghost icon" title={tr('Reply all')} aria-label={tr('Reply all')} onclick={() => replyTo(t, 'replyall', b)}><Icon name="replyall" size={16} /></button>
          <button type="button" class="btn ghost icon" title={tr('Forward')} aria-label={tr('Forward')} onclick={() => replyTo(t, 'forward', b)}><Icon name="forward" size={16} /></button>
        {/snippet}
        {#snippet atts(t: Message)}
          {@const list = t.id === m.id && app.mail.body?.secure?.encrypted ? app.mail.body.secure.attachments : t.attachments}
          {#if list.length}<div class="atts">{#each list as at (at.index)}<button class="att" onclick={() => openAttachment(t.id, list, at)}><Icon name="clip" size={14} />{at.name}<small>{size(at.size)}</small></button>{/each}</div>{/if}
        {/snippet}
        {#snippet who(t: Message, cur: boolean)}
          {@const name = mine(t) ? tr('You') : (t.from.name || t.from.address)}
          {#if cur && !mine(t) && t.from.address}
            <!-- The picture is for the mouse; the name is the button for the keyboard. -->
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <span class="av whoav" onclick={(e) => showCard(t, e.currentTarget.nextElementSibling?.querySelector('.whobtn') ?? e.currentTarget)}>{initials(name)}</span><span class="who"><span class="nm"><button type="button" class="whobtn" aria-haspopup="dialog" aria-expanded={card?.address === t.from.address} title={tr('Show their email, files and details')} onclick={(e) => showCard(t, e.currentTarget)}><b>{name}</b></button> <small>{mine(t) && t.from.name ? t.from.name + ' ' : ''}&lt;{t.from.address}&gt;</small></span><span class="to">{tr('To {people}', { people: t.to.map((c) => c.name || c.address).join(', ') })}{t.cc.length ? ' · ' + tr('Cc {people}', { people: t.cc.map((c) => c.name || c.address).join(', ') }) : ''}{cur ? ' · ' + (acct(t.account)?.name ?? '') : ''}</span></span>
          {:else}
          <span class="av">{initials(name)}</span><span class="who"><span class="nm"><b>{name}</b> <small>{mine(t) && t.from.name ? t.from.name + ' ' : ''}&lt;{t.from.address}&gt;</small></span><span class="to">{tr('To {people}', { people: t.to.map((c) => c.name || c.address).join(', ') })}{t.cc.length ? ' · ' + tr('Cc {people}', { people: t.cc.map((c) => c.name || c.address).join(', ') }) : ''}{cur ? ' · ' + (acct(t.account)?.name ?? '') : ''}</span></span>
          {/if}
        {/snippet}
        <h2>{app.mail.body?.secure?.subject ?? subjectOf(m)}</h2>
        {#if convo.length > 1}<div class="convo-bar"><span>{tr('{n} emails in this conversation', { n: convo.length })}</span>{#if view !== 'chat'}<button type="button" class="btn ghost sm" onclick={() => (allOpen ? (opened = []) : expandAll())}>{allOpen ? tr('Collapse all') : tr('Expand all')}</button>{/if}</div>{/if}
        {#if view === 'chat'}{@render extras()}{/if}
        <div class="convo convo-{view}">
        {#each rows as r, i (r.m?.id ?? 'more')}
          {#if r.more}<button type="button" class="convo-more" onclick={() => (showAll = true)}>{trn(r.more, '{n} more email', '{n} more emails')}</button>
          {:else if r.m}
            {@const t = r.m}{@const cur = t.id === m.id}{@const open = cur || opened.includes(t.id)}{@const b = bodyFor(t, m.id)}{@const sp = acct(t.account)?.space}{@const name = mine(t) ? tr('You') : (t.from.name || t.from.address)}
            {#if view === 'chat'}
              {@const prev = rows[i - 1]?.m}
              {#if !prev || dayOf(prev.date) !== dayOf(t.date)}<div class="cv-day">{dayLabel(t.date)}</div>{/if}
              <div class="cv-msg {sp ? 'sp-' + sp : ''}" class:me={mine(t)} class:cur>
                {#if !mine(t)}<span class="av">{initials(name)}</span>{/if}
                <div class="cv-col">
                  {#if !b || ownText(b)}<div class="cv-bubble">{b ? ownText(b) : t.snippet}</div>{/if}
                  {@render atts(t)}
                  <div class="cv-meta"><span>{name} · {timeOf(t.date)}</span>{@render acts(t, b)}<button type="button" class="btn ghost sm" aria-expanded={asEmail.includes(t.id)} onclick={() => (asEmail = toggleIn(asEmail, t.id))}>{asEmail.includes(t.id) ? tr('Close the email') : tr('Open as email')}</button></div>
                  {#if asEmail.includes(t.id)}{#if b}{@render imgbar(t, b)}<MailFrame html={b.html} text={b.text} images={imagesShown(t)} fold={convo[0]?.id !== t.id} title={tr('Email from {sender}', { sender: t.from.name || t.from.address })} min={60} />{:else}<div class="sk-lines" role="status" aria-label={tr('Opening the email')}><i></i><i></i></div>{/if}{/if}
                </div>
              </div>
            {:else if !open}
              <button type="button" class="convo-row {sp ? 'sp-' + sp : ''}" aria-expanded="false" onclick={() => toggleCard(t)}><span class="av">{initials(name)}</span><b>{name}</b><span class="tsnip">{t.snippet || t.attachments.map((x) => x.name).join(', ')}</span><small>{rel(t.date)}</small></button>
            {:else}
              {@const plain = view === 'stacked' && dark && !!b && !designed(b.html) && !lit.includes(t.id)}
              <article class="convo-msg {sp ? 'sp-' + sp : ''}" class:cur>
                <div class="convo-head">
                  {#if cur}<div class="convo-who">{@render who(t, true)}</div>
                  {:else}<button type="button" class="convo-who" aria-expanded="true" title={tr('Fold this email')} onclick={() => toggleCard(t)}>{@render who(t, false)}</button>{/if}
                  <span class="tm">{fullDate(t.date)}</span>
                  {#if view === 'stacked' && dark && b && !designed(b.html)}<button type="button" class="btn ghost icon" aria-pressed={lit.includes(t.id)} title={lit.includes(t.id) ? tr('Show in the colors of TimeStack') : tr('Show on white, as sent')} aria-label={lit.includes(t.id) ? tr('Show in the colors of TimeStack') : tr('Show on white, as sent')} onclick={() => (lit = toggleIn(lit, t.id))}><Icon name="sun" size={16} /></button>{/if}
                  {#if view === 'stacked'}{@render acts(t, b)}{/if}
                </div>
                {#if cur}{@render extras()}{/if}
                <div class="convo-body">
                  {#if b && blank(b)}{:else if b}{@render imgbar(t, b)}<MailFrame html={b.html} text={b.text} images={imagesShown(t)} fold={convo[0]?.id !== t.id} {plain} title={tr('Email from {sender}', { sender: t.from.name || t.from.address })} min={cur && convo.length === 1 && !plain ? 240 : 40} />
                  {:else}<div class="sk-lines" role="status" aria-label={tr('Opening the email')}><i></i><i></i><i></i></div>{/if}
                  {@render atts(t)}
                </div>
                {#if view === 'cards'}<div class="convo-foot"><button type="button" class="btn sm" onclick={() => replyTo(t, 'reply', b)}><Icon name="reply" size={14} />{tr('Reply')}</button><button type="button" class="btn sm" onclick={() => replyTo(t, 'replyall', b)}><Icon name="replyall" size={14} />{tr('Reply all')}</button><button type="button" class="btn sm" onclick={() => replyTo(t, 'forward', b)}><Icon name="forward" size={14} />{tr('Forward')}</button></div>{/if}
              </article>
            {/if}
          {/if}
        {/each}
        </div>
        {#if !out}
          {@const ai = app.settings.aiOn && m.protection !== 'encrypted'}
          <div class="aireplies" role="group" aria-label={tr('Reply')}>
            {#if ai}
              {#if ideas?.id === m.id}
                {#each ideas.q.replies as r (r)}<button class="btn sm" onclick={() => openQuick(r)}>{r}</button>{/each}
                {#if ideas.q.meeting}<button class="btn sm" disabled={aiBusy} onclick={() => aiSlots(m)}><Icon name="cal" size={13} />{tr('Offer my free times')}</button>{/if}
              {:else}<button class="btn ghost sm" disabled={ideasBusy} onclick={() => loadIdeas(m)}><Icon name="spark" size={13} />{ideasBusy ? tr('Thinking…') : tr('Reply ideas')}</button>{/if}
            {/if}
            {#if !qOpen}<button class="btn ghost sm" onclick={() => openQuick()}><Icon name="reply" size={13} />{tr('Quick reply')}</button>{/if}
            {#if ai}
              {#if noteOpen}<input id="aiNote" class="sinput" aria-label={tr('What to reply')} placeholder={aiBusy ? tr('Writing…') : tr('Tell AI what to reply, such as: say no politely')} bind:value={replyNote} disabled={aiBusy} onblur={() => { if (!replyNote.trim() && !aiBusy) noteOpen = false; }} onkeydown={(e) => { if (e.key === 'Enter' && replyNote.trim()) { e.preventDefault(); void aiReply(m, replyNote.trim()); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); replyNote = ''; noteOpen = false; } }} />
              {:else}<button class="btn ghost sm" disabled={aiBusy} onclick={openNote}><Icon name="spark" size={13} />{tr('Tell AI what to reply')}</button>{/if}
            {/if}
          </div>
          {#if qOpen}
            <!-- With reply ideas loaded, the first shows in gray in the empty box; Tab puts it in. -->
            {@const idea = (app.settings.aiOpening ?? true) && ideas?.id === m.id && !quick ? (ideas.q.replies[0] ?? '') : ''}
            <div class="qreply" in:rise={{ y: 8 }}><label class="sr" for="qr">{tr('Quick reply')}</label><textarea id="qr" rows="2" bind:value={quick} aria-describedby={idea ? 'qrTab' : undefined} placeholder={idea || tr('Reply to {name}…', { name: (m.from.name || m.from.address).split(' ')[0] })} onkeydown={(e) => { if (idea && e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.altKey) { e.preventDefault(); quick = idea; } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); qOpen = false; } }}></textarea>{#if idea}<span class="kbd qtab" id="qrTab" title={tr('Tab puts in the suggested reply')}>{tr('Tab')}</span>{/if}<button class="btn ghost sm" onclick={() => (qOpen = false)}>{tr('Cancel')}</button><button class="btn primary sm" disabled={!quick.trim()} onclick={() => quickSend(m)}>{tr('Send')}</button></div>
          {/if}
        {/if}
      </div>{/key}
    {/if}
  </div>
{/if}
{#if card}<PersonCard name={card.name} address={card.address} anchor={card.anchor} onclose={() => (card = null)} />{/if}
