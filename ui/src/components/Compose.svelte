<script lang="ts">
  import { tr, msg, trn, around } from '../lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { app, mailAccounts, sendMail, freeTimesText, fail, addressesOf, aiRun, toast, profileFor, edgesFor, settingsChanged, loadMail } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { AiDraft, DraftIn, KeySource, PersonSuggestion, SigProfile } from '../lib/types';
  import { blocks, fillTemplate } from '../lib/mailtools';
  import { rise, pop, fade, MS } from '../lib/motion';
  import Icon from './Icon.svelte';
  import { keyOf, pad } from '../lib/time';

  // Feature doc: docs/features/15-mail-writing.md; AI in it: docs/features/31-ai.md
  const c = app.compose!;
  let body = $state<HTMLDivElement>();
  let to = $state<HTMLInputElement>();
  let form = $state<HTMLFormElement>();
  let laterOpen = $state(false);
  let remOpen = $state(false);
  let err = $state('');
  /** The message box, kept for the last save after Compose closes. */
  let bodyEl: HTMLDivElement | undefined;
  onMount(() => {
    bodyEl = body;
    if (body) body.innerHTML = c.html;
    (c.to ? body : to)?.focus();
    // A reply starts in the body: offer an opening at once.
    if (c.to) schedule();
    document.addEventListener('selectionchange', selChanged);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('selectionchange', selChanged);
      // Closed another way (another email opened in its place): what was written stays in Drafts.
      if (!done) void saveDraft();
    };
  });

  // ---------------------------------------------------------------- drafts (docs/features/15-mail-writing.md)
  // What is written is kept in Drafts on this PC: a moment after each change, and when Compose closes.
  // Sending or discarding it removes the draft. Attachments are not kept in a draft.
  const SAVE_AFTER_MS = 2000;
  let dirty = false;
  /** Sent or discarded: nothing more to save. */
  let done = false;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let saveChain: Promise<void> = Promise.resolve();
  let saved = $state<'' | 'saving' | 'saved'>(c.draftId ? 'saved' : '');
  function changed() {
    dirty = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void saveDraft(), SAVE_AFTER_MS);
  }
  /** The message as written, with its signature marks (so they can be swapped later) and without a suggestion. */
  function written(): string {
    const el = body ?? bodyEl;
    if (!el) return c.html;
    const copy = el.cloneNode(true) as HTMLElement;
    copy.querySelectorAll('.ghost').forEach((e) => e.remove());
    return copy.innerHTML;
  }
  /** One save at a time, so a new draft is made once. */
  function saveDraft(): Promise<void> {
    clearTimeout(saveTimer);
    saveChain = saveChain.then(async () => {
      if (done || !dirty) return;
      c.html = written();
      // Nothing written yet (a reply opened and closed): no draft.
      if (!c.draftId && !c.to.trim() && !c.cc.trim() && !c.subject.trim() && !ownText(bodyEl)) return;
      dirty = false;
      saved = 'saving';
      try {
        const snap = $state.snapshot(c) as DraftIn & { draftId?: string };
        c.draftId = await backend.mailDraftSave(snap.draftId ?? null, { ...snap, files: [], fromName: app.settings.senderNames?.[c.account] ?? '' });
        saved = 'saved';
        if (app.mail.folder === 'drafts') void loadMail();
      } catch {
        // Tried again at the next change or on closing.
        saved = '';
        dirty = true;
      }
    });
    return saveChain;
  }
  /** Closes Compose; what was written stays in Drafts. */
  async function close() {
    sug = null;
    await saveDraft();
    done = true;
    app.compose = null;
    if (c.draftId) toast(tr('Saved to Drafts.'));
  }
  async function discard() {
    done = true;
    clearTimeout(saveTimer);
    app.compose = null;
    // A save on its way finishes first, so its draft is the one removed.
    await saveChain;
    if (!c.draftId) return;
    await backend.mailDraftDelete(c.draftId).catch(fail);
    toast(tr('Draft discarded.'));
    void loadMail();
  }

  // From lists every address of every mailbox: "<account id> <address>"; its own address sends as `from: ''`.
  const ownOf = (id: string) => app.accounts.find((a) => a.id === id)?.user ?? '';
  const fromValue = $derived(`${c.account} ${c.from || ownOf(c.account)}`);
  function pickFrom(v: string) {
    const [account, address] = v.split(' ');
    c.account = account;
    c.from = address === ownOf(account) ? '' : address;
    // Each address can have its own signature (Settings › Mail › Signatures).
    // The new address's own header, signature and footer, or none: never the last address's details.
    profileId = profileFor(c.account, c.from, !!c.reply)?.id ?? '';
    swapBlocks(edgesFor(c.account, c.from, !!c.reply));
    changed();
  }

  /** The message as it is sent: without a suggestion still showing, and without the marks on its signature blocks. */
  function html() { hideGhost(); return sentMentions((body?.innerHTML ?? '').replace(/\sdata-ts="(header|sig|footer|quote)"/g, '')); }

  // ---------------------------------------------------------------- signatures, header and footer (docs/features/40-templates-and-signatures.md)
  const profiles = $derived(app.settings.sigProfiles ?? []);
  let profileId = $state(profileFor(c.account, c.from ?? '', !!c.reply)?.id ?? '');
  /** Puts a profile's header, signature and footer in place of the ones in the email. */
  function swapProfile(p: SigProfile | null) { swapBlocks(blocks(p, !!c.reply)); }
  function swapBlocks(b: { header: string; sig: string; footer: string }) {
    if (!body) return;
    const quote = body.querySelector('[data-ts="quote"]');
    for (const part of ['header', 'sig', 'footer'] as const) {
      const old = body.querySelector(`[data-ts="${part}"]`);
      const tmp = document.createElement('div');
      tmp.innerHTML = b[part];
      const next = tmp.firstElementChild;
      if (old && next) old.replaceWith(next);
      else if (old) old.remove();
      else if (next) {
        if (part === 'header') body.prepend(next);
        else if (part === 'sig') { const f = body.querySelector('[data-ts="footer"]'); if (f) f.before(next); else if (quote) quote.before(next); else body.append(next); }
        else { const s = body.querySelector('[data-ts="sig"]'); if (s) s.after(next); else if (quote) quote.before(next); else body.append(next); }
      }
    }
  }
  function pickProfile(id: string) { profileId = id; swapProfile(profiles.find((x) => x.id === id) ?? null); }

  // ---------------------------------------------------------------- templates
  let tplOpen = $state(false);
  let tplName = $state<string | null>(null);
  /** The first recipient, for {first name} and {name}. */
  function firstTo(): { name: string; address: string } | null {
    const first = c.to.split(/[,;]/)[0]?.trim();
    if (!first) return null;
    const m = /^(.*)<([^>]+)>$/.exec(first);
    return m ? { name: m[1].trim().replace(/^"|"$/g, ''), address: m[2].trim() } : { name: '', address: first };
  }
  let caretAt: Range | null = null;
  function useTemplate(id: string) {
    tplOpen = false;
    const t = (app.settings.templates ?? []).find((x) => x.id === id);
    if (!t || !body) return;
    const myName = app.settings.senderNames?.[c.account] || profiles.find((x) => x.id === profileId)?.fullName || '';
    const out = fillTemplate(t, firstTo(), myName, c.subject);
    if (!c.subject.trim() && out.subject) c.subject = out.subject;
    body.focus();
    if (caretAt && body.contains(caretAt.startContainer)) place(caretAt);
    else { const r = document.createRange(); const first = body.querySelector('[data-ts="header"]')?.nextSibling ?? body.firstChild; if (first) r.setStart(first, 0); else r.setStart(body, 0); r.collapse(true); place(r); }
    document.execCommand('insertHTML', false, out.html);
    toast(tr('Added “{name}”.', { name: t.name }));
  }
  /** The email's own text, for a template: without the signature blocks and the quote. */
  function ownText(el: HTMLElement | undefined = body): string {
    if (!el) return '';
    const copy = el.cloneNode(true) as HTMLElement;
    copy.querySelectorAll('[data-ts], .ghost').forEach((e) => e.remove());
    copy.querySelectorAll('br').forEach((b) => b.replaceWith('\n'));
    copy.querySelectorAll('p,div,li').forEach((e) => e.append('\n'));
    return (copy.textContent ?? '').replace(/\n{3,}/g, '\n\n').trim();
  }
  async function saveTemplate() {
    const name = (tplName ?? '').trim();
    if (!name) return;
    const text = ownText();
    if (!text) { toast(tr('Write the text of the template first.')); return; }
    app.settings.templates = [...(app.settings.templates ?? []), { id: await backend.newId(), name, subject: c.subject.trim(), body: text }];
    settingsChanged();
    tplName = null;
    tplOpen = false;
    toast(tr('Saved “{name}” as a template.', { name }));
  }

  // ---------------------------------------------------------------- address suggestions (docs/features/38-contacts.md)
  let sug = $state<{ field: 'to' | 'cc'; list: PersonSuggestion[]; i: number } | null>(null);
  let sugTimer: ReturnType<typeof setTimeout> | undefined;
  const lastPart = (v: string) => v.split(/[,;]/).pop()?.trim() ?? '';
  function suggestFor(field: 'to' | 'cc') {
    clearTimeout(sugTimer);
    const part = lastPart(field === 'to' ? c.to : c.cc);
    if (part.length < 1 || /<.*>/.test(part)) { sug = null; return; }
    sugTimer = setTimeout(async () => {
      const list = await backend.peopleSuggest(part).catch(() => []);
      sug = list.length ? { field, list, i: 0 } : null;
    }, 120);
  }
  function takeSuggestion(s: PersonSuggestion) {
    if (!sug) return;
    const field = sug.field;
    const v = field === 'to' ? c.to : c.cc;
    const keep = v.includes(',') || v.includes(';') ? v.slice(0, Math.max(v.lastIndexOf(','), v.lastIndexOf(';')) + 1) + ' ' : '';
    const entry = s.name && s.name !== s.address ? `${s.name.replace(/[<>",;]/g, '')} <${s.address}>` : s.address;
    const next = `${keep}${entry}, `.replace(/^\s+/, '');
    if (field === 'to') c.to = next; else c.cc = next;
    sug = null;
    changed();
  }
  function sugKeys(e: KeyboardEvent) {
    if (!sug) return;
    if (e.key === 'ArrowDown') { e.preventDefault(); sug.i = (sug.i + 1) % sug.list.length; }
    else if (e.key === 'ArrowUp') { e.preventDefault(); sug.i = (sug.i - 1 + sug.list.length) % sug.list.length; }
    else if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); takeSuggestion(sug.list[sug.i]); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); sug = null; }
  }

  // ---------------------------------------------------------------- @mentions (docs/features/15-mail-writing.md)
  // @ and a name in the message: the same people as To. The one chosen is a chip in the text
  // and goes to To, unless they are in To or Cc already; taking the chip out leaves them there.
  let mention = $state<{ list: PersonSuggestion[]; i: number; top: number; left: number } | null>(null);
  let mentionAt: { node: Text; start: number; end: number } | null = null;
  let mentionTimer: ReturnType<typeof setTimeout> | undefined;
  function mentionCheck() {
    clearTimeout(mentionTimer);
    const r = caret();
    if (!r || !r.collapsed || r.startContainer.nodeType !== Node.TEXT_NODE) { mention = null; return; }
    const node = r.startContainer as Text;
    const m = /(?:^|[\s(\u00a0])@([\p{L}\p{N}._'-]{1,40})$/u.exec(node.data.slice(0, r.startOffset));
    if (!m) { mention = null; return; }
    const word = m[1];
    mentionAt = { node, start: r.startOffset - word.length - 1, end: r.startOffset };
    const at = r.getClientRects()[0] ?? (node.parentElement ?? body)?.getBoundingClientRect();
    mentionTimer = setTimeout(async () => {
      const list = await backend.peopleSuggest(word).catch(() => []);
      const box = form?.getBoundingClientRect();
      if (!list.length || !box || !at || mentionAt?.node !== node) { mention = null; return; }
      mention = { list: list.slice(0, 6), i: 0, top: at.bottom - box.top + 4, left: Math.max(12, Math.min(at.left - box.left, box.width - 312)) };
    }, 120);
  }
  function takeMention(s: PersonSuggestion) {
    const at = mentionAt;
    mention = null; mentionAt = null;
    if (!at || !body?.contains(at.node)) return;
    const r = document.createRange();
    r.setStart(at.node, at.start); r.setEnd(at.node, Math.min(at.end, at.node.length));
    r.deleteContents();
    const chip = document.createElement('span');
    chip.className = 'mention'; chip.contentEditable = 'false'; chip.dataset.mention = s.address;
    chip.textContent = `@${s.name || s.address}`;
    r.insertNode(chip);
    const space = document.createTextNode('\u00a0');
    chip.after(space);
    const after = document.createRange(); after.setStartAfter(space); after.collapse(true);
    body.focus(); place(after);
    if (!addressesIn(`${c.to},${c.cc}`).includes(s.address.toLowerCase())) {
      const before = c.to;
      const entry = s.name && s.name !== s.address ? `${s.name.replace(/[<>",;]/g, '')} <${s.address}>` : s.address;
      c.to = c.to.trim() ? `${c.to.replace(/[\s,;]+$/, '')}, ${entry}` : entry;
      const first = !app.settings.mentionSeen;
      if (first) { app.settings.mentionSeen = true; settingsChanged(); }
      toast(first ? tr('Added {name} to To. Mentioning someone adds them to To; taking out the mention leaves them there.', { name: s.name || s.address }) : tr('Added {name} to To.', { name: s.name || s.address }), { action: tr('Undo'), fn: () => { c.to = before; changed(); } }, first ? 8000 : 4500);
    }
    changed();
  }
  /** Keys while people to mention are listed; true when the key was theirs. */
  function mentionKeys(e: KeyboardEvent): boolean {
    if (!mention) return false;
    if (e.key === 'ArrowDown') { e.preventDefault(); mention.i = (mention.i + 1) % mention.list.length; return true; }
    if (e.key === 'ArrowUp') { e.preventDefault(); mention.i = (mention.i - 1 + mention.list.length) % mention.list.length; return true; }
    if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); takeMention(mention.list[mention.i]); return true; }
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); mention = null; return true; }
    return false;
  }
  /** A mention as it is sent: bold, with a mailto: link, so it reads well in any mail app. */
  function sentMentions(html: string): string {
    if (!html.includes('data-mention')) return html;
    const tmp = document.createElement('div');
    tmp.innerHTML = html;
    tmp.querySelectorAll<HTMLElement>('span.mention[data-mention]').forEach((el) => {
      const b = document.createElement('b'), a = document.createElement('a');
      a.href = `mailto:${el.dataset.mention}`; a.textContent = el.textContent ?? '';
      b.append(a); el.replaceWith(b);
    });
    return tmp.innerHTML;
  }

  // ---------------------------------------------------------------- follow-up and encryption (docs/features/39-follow-ups.md, 43-encrypted-email.md)
  const FOLLOW = [0, 1, 2, 3, 7, 14];
  /** A reminder's time as the bell shows it: 2 days, 1 week. */
  const follow = (d: number) => (d % 7 === 0 ? trn(d / 7, '{n} week', '{n} weeks') : trn(d, '{n} day', '{n} days'));
  const addressesIn = (v: string) => v.split(/[,;]/).map((x) => (/<([^>]+)>/.exec(x)?.[1] ?? x).trim().toLowerCase()).filter((x) => x.includes('@'));
  let pgp = $state<{ own: boolean; list: [string, KeySource][] }>({ own: false, list: [] });
  let encTouched = false;
  let keyTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const sender = (c.from || ownOf(c.account)).toLowerCase();
    const list = addressesIn(`${c.to},${c.cc}`);
    clearTimeout(keyTimer);
    keyTimer = setTimeout(async () => {
      const [own, found] = await backend.pgpRecipients(sender, list).catch(() => [false, []] as [boolean, [string, KeySource][]]);
      pgp = { own, list: found };
      const all = found.length > 0 && found.every(([, s]) => s !== 'none');
      if (!encTouched && app.settings.pgpAuto) c.encrypt = all;
      if (c.encrypt && !all) c.encrypt = false;
      if (c.sign && !own) c.sign = false;
    }, 250);
  });
  const missing = $derived(pgp.list.filter(([, s]) => s === 'none').map(([a]) => a));
  const fromMail = $derived(pgp.list.filter(([, s]) => s === 'autocrypt').map(([a]) => a));
  const canEncrypt = $derived(pgp.list.length > 0 && missing.length === 0);
  const cmd = (name: string, value?: string) => { document.execCommand(name, false, value); body?.focus(); };
  function link() { const url = prompt(tr('Link address')); if (url && /^(https?:|mailto:)/.test(url)) cmd('createLink', url); }
  function insertFree() { body?.focus(); document.execCommand('insertText', false, freeTimesText()); }
  async function attach(e: Event) {
    const files = (e.target as HTMLInputElement).files;
    if (!files) return;
    for (const f of Array.from(files)) {
      if (f.size > 20 * 1048576) { err = tr('{name} is larger than 20 MB.', { name: f.name }); continue; }
      c.files = [...c.files, { name: f.name, mime: f.type || 'application/octet-stream', data: Array.from(new Uint8Array(await f.arrayBuffer())) }];
    }
  }
  async function send(at: number | null) {
    sug = null;
    if (!/@/.test(c.to + c.cc)) { err = tr('Add at least one recipient.'); return; }
    // No draft save starts now, and one on its way finishes, so the draft sent is the one removed.
    done = true;
    clearTimeout(saveTimer);
    await saveChain;
    c.html = html();
    c.sendAt = at;
    await sendMail({ ...c }).catch(fail);
    // Not sent (an error is showing): Compose stays open, and drafts are kept again.
    if (app.compose) done = false;
  }
  const LATER: [string, () => Date][] = [
    [msg('In 1 hour'), () => new Date(Date.now() + 3600_000)],
    [msg('Tomorrow at 8:00'), () => { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); return d; }],
    [msg('Monday at 8:00'), () => { const d = new Date(); d.setDate(d.getDate() + ((8 - d.getDay()) % 7 || 7)); d.setHours(8, 0, 0, 0); return d; }],
  ];
  // Send later at a time of your own: the picker starts an hour from now, rounded up to 15 minutes.
  let pick = $state<{ date: string; time: string } | null>(null);
  let pickErr = $state('');
  function openPick() {
    const d = new Date(Math.ceil((Date.now() + 3600_000) / 900_000) * 900_000);
    pick = { date: keyOf(d), time: `${pad(d.getHours())}:${pad(d.getMinutes())}` };
    pickErr = '';
  }
  function closeLater() { laterOpen = false; pick = null; pickErr = ''; }
  function sendAtPicked() {
    if (!pick?.date || !pick.time) { pickErr = tr('Choose a date and a time.'); return; }
    const at = new Date(`${pick.date}T${pick.time}`).getTime();
    if (!Number.isFinite(at)) { pickErr = tr('Choose a date and a time.'); return; }
    if (at < Date.now() + 60_000) { pickErr = tr('Choose a time at least a minute from now.'); return; }
    closeLater();
    void send(at);
  }
  /** Enter schedules instead of sending the form now; Escape closes the picker, not Compose. */
  function pickKeys(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); sendAtPicked(); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeLater(); }
  }
  function keys(e: KeyboardEvent) { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void send(null); } }

  // ---------------------------------------------------------------- AI (docs/features/31-ai.md)
  // Suggestions: after a pause at the end of a line, the words that may come next show in gray
  // after the cursor; Tab puts them in, any other key or click drops them. Write with AI: type /
  // at the start of a line (or use the toolbar button), describe what to write, and the answer
  // goes where the / was. Both read the text around the cursor and nothing else.
  const BLOCK = /^(P|DIV|LI|BLOCKQUOTE|UL|OL|H[1-6]|TR|PRE)$/;
  const SUGGEST_AFTER_MS = 600;

  function caret(): Range | null {
    const sel = getSelection();
    if (!body || !sel?.rangeCount) return null;
    const r = sel.getRangeAt(0);
    return body.contains(r.startContainer) ? r : null;
  }
  function place(r: Range) { const sel = getSelection(); sel?.removeAllRanges(); sel?.addRange(r); }

  /** The message's plain text before and after a point: lines from <br> and blocks, no gray suggestion. */
  function split(r: Range): [string, string] {
    let before = '';
    let after = '';
    let past = false;
    const put = (s: string) => { if (past) after += s; else before += s; };
    const line = () => { if (past) { if (!after.endsWith('\n')) after += '\n'; } else if (before && !before.endsWith('\n')) before += '\n'; };
    const walk = (n: Node) => {
      if (n.nodeType === Node.TEXT_NODE) {
        const d = (n as Text).data.replace(/ /g, ' ');
        if (n === r.startContainer) { before += d.slice(0, r.startOffset); past = true; after += d.slice(r.startOffset); } else put(d);
        return;
      }
      if (!(n instanceof HTMLElement) || n.dataset.ghost !== undefined) return;
      // Your details (header, signature, footer) are not sent to AI.
      if (n.dataset.ts && n.dataset.ts !== 'quote') return;
      if (n.tagName === 'BR') { put('\n'); return; }
      const block = n !== body && BLOCK.test(n.tagName);
      if (block) line();
      n.childNodes.forEach((child, i) => { if (n === r.startContainer && i === r.startOffset) past = true; walk(child); });
      if (n === r.startContainer && r.startOffset >= n.childNodes.length) past = true;
      if (block) line();
    };
    if (body) walk(body);
    return [before, after];
  }
  const draftOf = (before: string, after: string, instruction = ''): AiDraft => ({ account: c.account, to: c.to, subject: c.subject, before, after, instruction });

  // Suggestions.
  const suggestOn = $derived(app.settings.aiOn && app.settings.aiSuggest);
  const openingOn = $derived(app.settings.aiOn && (app.settings.aiOpening ?? true));
  /** An opening may come without a key press: its text was shown once, or Show what will be sent is off. */
  const openingAuto = () => !app.settings.aiPreview || (app.settings.aiSeen ?? []).includes('opening');
  let ghost = $state('');
  /** The gray text is "Suggest how to begin": Tab asks for the opening (and shows what it sends, once). */
  let ghostAsk = false;
  let ghostEl: HTMLSpanElement | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  let inFlight = false;
  let again = false;

  function hideGhost() { ghostEl?.remove(); ghostEl = null; ghost = ''; ghostAsk = false; }
  /** Drops any suggestion, and any answer still on its way. */
  function drop() { seq++; clearTimeout(timer); hideGhost(); }

  /**
   * Where a suggestion may show: a collapsed cursor at the end of a line, after a space or
   * punctuation; or at the start of an empty email that has a subject or answers one, for an opening.
   */
  function suggestPoint(): [Range, string, string] | null {
    const r = caret();
    if (!r || !r.collapsed || ask) return null;
    const [before, after] = split(r);
    if (after.split('\n')[0].trim()) return null;
    if (!before.trim()) return openingOn && (c.subject.trim() || after.trim()) ? [r, before, after] : null;
    if (!suggestOn || before.trim().length < 2 || !/[\s.,!?;:]$/.test(before)) return null;
    return [r, before, after];
  }
  function schedule() {
    clearTimeout(timer);
    if (suggestOn || openingOn) timer = setTimeout(() => void suggest(), SUGGEST_AFTER_MS);
  }
  async function suggest(asked = false) {
    const at = suggestPoint();
    if (!at) return;
    const opening = !at[1].trim();
    if (opening && !asked && !openingAuto()) { showGhost(tr('Suggest how to begin'), true); return; }
    if (inFlight) { again = true; return; }
    const d = draftOf(at[1], at[2]);
    if (opening && !openingAuto()) {
      // The first opening shows what it sends; the window takes the focus, so the cursor is put back after.
      const keep = at[0].cloneRange();
      if (!(await aiRun('opening', null, async () => true, d))) { body?.focus(); return; }
      body?.focus();
      place(keep);
    }
    const mine = ++seq;
    inFlight = true;
    try {
      const s = await backend.aiDraft('suggest', d);
      if (mine === seq && s) showGhost(s);
    } catch {
      // A suggestion that fails stays quiet: writing goes on as without AI.
    } finally {
      inFlight = false;
      if (again) { again = false; schedule(); }
    }
  }
  function showGhost(text: string, askFirst = false) {
    const r = caret();
    if (!r || !r.collapsed) return;
    ghostAsk = askFirst;
    const g = document.createElement('span');
    g.className = 'ghost';
    g.dataset.ghost = '';
    g.contentEditable = 'false';
    g.setAttribute('aria-hidden', 'true');
    g.append(text);
    const k = document.createElement('span');
    k.className = 'kbd';
    k.textContent = 'Tab';
    g.append(k);
    const n = r.startContainer;
    if (n.nodeType === Node.TEXT_NODE) {
      if (r.startOffset < (n as Text).length) return;
      n.parentNode?.insertBefore(g, n.nextSibling);
    } else n.insertBefore(g, n.childNodes[r.startOffset] ?? null);
    place(r);
    ghostEl = g;
    ghost = text;
  }

  function bodyKeys(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (mentionKeys(e)) return;
    if (ghostEl && e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      if (ghostAsk) { drop(); void suggest(true); return; }
      const text = ghost;
      drop();
      body?.focus();
      document.execCommand('insertText', false, text);
      return;
    }
    if (ghostEl && e.key === 'Escape') { e.preventDefault(); drop(); return; }
    if (!['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) drop();
  }
  function bodyInput(e: Event) {
    const ie = e as InputEvent;
    if (ie.isComposing) return;
    if (ie.inputType === 'insertText' && ie.data === '/' && app.settings.aiOn) {
      const r = caret();
      if (r) { const [before] = split(r); if (/(^|\n)\/$/.test(before)) { openAsk(true); return; } }
    }
    if (ie.inputType.startsWith('insert')) schedule();
    mentionCheck();
  }

  // Write with AI.
  let ask = $state<{ top: number; slash: boolean } | null>(null);
  let askText = $state('');
  let asking = $state(false);
  let askInput = $state<HTMLInputElement>();
  let askAt: Range | null = null;

  function openAsk(slash: boolean) {
    drop();
    let r = caret();
    if (!r && body) { r = document.createRange(); r.setStart(body, 0); r.collapse(true); }
    if (!r || !body || !form) return;
    askAt = r.cloneRange();
    const box = form.getBoundingClientRect();
    const area = body.getBoundingClientRect();
    const rects = r.getClientRects();
    const at = rects.length ? rects[rects.length - 1] : (r.startContainer instanceof Element ? r.startContainer : r.startContainer.parentElement ?? body).getBoundingClientRect();
    const below = Math.max(at.bottom, area.top + 24) + 6;
    const top = below + 48 > area.bottom ? Math.max(area.top, at.top - 54) : below;
    ask = { top: top - box.top, slash };
    askText = '';
    requestAnimationFrame(() => askInput?.focus());
  }
  function closeAsk(back: boolean) {
    ask = null;
    askText = '';
    if (back && askAt) { body?.focus(); place(askAt); }
    askAt = null;
  }
  const esc = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  async function write() {
    const instruction = askText.trim();
    if (!instruction || !askAt || asking || !ask) return;
    const slash = ask.slash;
    let [before, after] = split(askAt);
    if (slash && before.endsWith('/')) before = before.slice(0, -1);
    const draft = draftOf(before, after, instruction);
    asking = true;
    try {
      const text = await aiRun('write', null, () => backend.aiDraft('write', draft), draft);
      if (text === null || !askAt) return;
      body?.focus();
      place(askAt);
      const n = askAt.startContainer;
      if (slash && n.nodeType === Node.TEXT_NODE && (n as Text).data[askAt.startOffset - 1] === '/') document.execCommand('delete');
      document.execCommand('insertHTML', false, esc(text).replace(/\n/g, '<br>'));
      closeAsk(false);
      toast(tr('The text is in your email. Read it and change it before you send.'));
    } catch (e) {
      fail(e);
    } finally {
      asking = false;
    }
  }
  // Rewrite: selecting text in the message shows changes to make to it, right above it.
  /** "Ctrl+Enter to send", cut where the keys go. */
  const sendHint = $derived(around(tr('{keys} to send'), 'keys'));
  const REWRITES: [string, string][] = [[msg('Shorter'), 'make it shorter'], [msg('More formal'), 'make it more formal'], [msg('Friendlier'), 'make it friendlier'], [msg('Fix spelling'), 'fix only spelling and grammar']];
  let rw = $state<{ top: number } | null>(null);
  let rwText = $state('');
  let rwBusy = $state(false);
  let rwInput = $state<HTMLInputElement>();
  let rwAt: Range | null = null;
  function selChanged() {
    if (rwBusy || !app.settings.aiOn || !body || !form || (rwInput && document.activeElement === rwInput)) return;
    const sel = getSelection();
    const r = sel?.rangeCount ? sel.getRangeAt(0) : null;
    if (!r || r.collapsed || !body.contains(r.commonAncestorContainer) || !r.toString().trim()) { rw = null; return; }
    const box = form.getBoundingClientRect();
    const area = body.getBoundingClientRect();
    const at = r.getBoundingClientRect();
    rwAt = r.cloneRange();
    const above = at.top - 46;
    rw = { top: (above >= area.top ? above : at.bottom + 6) - box.top };
  }
  /** The plain text of a selection, with its line breaks. */
  function plain(r: Range): string {
    const walk = (n: Node): string => {
      if (n.nodeType === Node.TEXT_NODE) return (n as Text).data.replace(/\u00a0/g, ' ');
      if (n instanceof HTMLElement && n.tagName === 'BR') return '\n';
      const inner = Array.from(n.childNodes).map(walk).join('');
      return n instanceof HTMLElement && BLOCK.test(n.tagName) ? `${inner}\n` : inner;
    };
    return walk(r.cloneContents()).replace(/\n+$/, '');
  }
  async function rewrite(how: string) {
    if (!rwAt || rwBusy) return;
    const draft = { ...draftOf('', '', how), selection: plain(rwAt) };
    rwBusy = true;
    try {
      const text = await aiRun('rewrite', null, () => backend.aiDraft('rewrite', draft), draft);
      if (text === null || !rwAt) return;
      body?.focus();
      place(rwAt);
      document.execCommand('insertHTML', false, esc(text).replace(/\n/g, '<br>'));
      rw = null;
      rwText = '';
      toast(tr('Changed by AI. Ctrl+Z puts it back.'));
    } catch (e) {
      fail(e);
    } finally {
      rwBusy = false;
    }
  }
  function rememberCaret() { const r = caret(); if (r) caretAt = r.cloneRange(); }
  function rwKeys(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); if (rwText.trim()) void rewrite(rwText.trim()); }
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); rw = null; if (rwAt) { body?.focus(); place(rwAt); } }
  }

  function askKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) { e.preventDefault(); void write(); }
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeAsk(true); }
  }
</script>

<svelte:window onkeydown={keys} />

<form class="compose" autocomplete="off" bind:this={form} in:rise={{ y: 24, duration: MS.slow }} out:rise={{ y: 16, out: true }} oninput={changed} onchange={changed} onsubmit={(e) => { e.preventDefault(); void send(null); }}>
  <div class="compose-h"><b>{tr(c.title)}</b><span class="grow"></span><span style="font-size:11.5px;color:var(--faint)">{sendHint[0]}<span class="kbd">{tr('Ctrl')}</span>+<span class="kbd">{tr('Enter')}</span>{sendHint[1]}</span><button type="button" class="btn ghost icon" aria-label={tr('Close')} title={tr('Close and keep in Drafts')} onclick={close}>✕</button></div>
  <div class="cf"><label for="cFrom">{tr('From')}</label><select id="cFrom" value={fromValue} onchange={(e) => pickFrom(e.currentTarget.value)}>{#each mailAccounts() as a (a.id)}{#each addressesOf(a) as addr (addr)}<option value={`${a.id} ${addr}`}>{a.name} · {addr}</option>{/each}{/each}</select></div>
  <div class="cf ac"><label for="cTo">{tr('To')}</label><input id="cTo" bind:this={to} bind:value={c.to} placeholder={tr('Name or address')} role="combobox" aria-autocomplete="list" aria-expanded={sug?.field === 'to'} aria-controls="cSug" aria-activedescendant={sug?.field === 'to' ? `cSug${sug.i}` : undefined} oninput={() => suggestFor('to')} onkeydown={sugKeys} onblur={() => setTimeout(() => { if (sug?.field === 'to') sug = null; }, 150)} />
    {#if sug?.field === 'to'}{@render sugList()}{/if}</div>
  <div class="cf ac"><label for="cCc">{tr('Cc')}</label><input id="cCc" bind:value={c.cc} role="combobox" aria-autocomplete="list" aria-expanded={sug?.field === 'cc'} aria-controls="cSug" aria-activedescendant={sug?.field === 'cc' ? `cSug${sug.i}` : undefined} oninput={() => suggestFor('cc')} onkeydown={sugKeys} onblur={() => setTimeout(() => { if (sug?.field === 'cc') sug = null; }, 150)} />
    {#if sug?.field === 'cc'}{@render sugList()}{/if}</div>
  {#snippet sugList()}
    <div class="sugs" id="cSug" role="listbox" aria-label={tr('Suggestions')} in:pop>
      {#each sug?.list ?? [] as s, i (s.address)}<div id="cSug{i}" role="option" tabindex="-1" aria-selected={sug?.i === i} class="sug" onmousedown={(e) => { e.preventDefault(); takeSuggestion(s); }}><b>{s.name || s.address}</b><small>{s.address}{s.person ? ' · ' + tr('Contacts') : ''}</small></div>{/each}
    </div>
  {/snippet}
  <div class="cf"><label for="cSubj">{tr('Subject')}</label><input id="cSubj" bind:value={c.subject} /></div>
  <div class="ctools"><button type="button" aria-label={tr('Bold')} onclick={() => cmd('bold')}><b>B</b></button><button type="button" aria-label={tr('Italic')} onclick={() => cmd('italic')}><i>I</i></button><button type="button" onclick={() => cmd('insertUnorderedList')}>{tr('• List')}</button><button type="button" onclick={link}>{tr('Link')}</button>
    <span class="tplwrap"><button type="button" aria-expanded={tplOpen} onmousedown={rememberCaret} onclick={() => { tplOpen = !tplOpen; tplName = null; }}>{tr('Templates')}</button>
      {#if tplOpen}<div class="menu" role="menu" style="position:absolute;top:30px;left:0;min-width:220px" in:pop out:fade={{ out: true }}>
        {#each app.settings.templates ?? [] as t (t.id)}<button type="button" role="menuitem" onclick={() => useTemplate(t.id)}>{t.name}</button>{:else}<span class="tplnone">{tr('No templates yet.')}</span>{/each}
        <div class="msep" role="separator"></div>
        {#if tplName === null}<button type="button" role="menuitem" onclick={() => (tplName = c.subject)}>{tr('Save this email as a template…')}</button>
        {:else}<div class="tplsave"><input class="sinput" aria-label={tr('Template name')} placeholder={tr('Template name')} bind:value={tplName} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void saveTemplate(); } if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); tplName = null; } }} /><button type="button" class="btn primary sm" onclick={saveTemplate}>{tr('Save')}</button></div>{/if}
      </div>{/if}</span>
    {#if profiles.length}<select class="sigsel" aria-label={tr('Signature')} value={profileId} onchange={(e) => pickProfile(e.currentTarget.value)}><option value="">{tr('No signature')}</option>{#each profiles as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>{/if}
    <span class="grow"></span>{#if app.settings.aiOn}<button type="button" class="aiwrite" onmousedown={(e) => e.preventDefault()} onclick={() => openAsk(false)}><Icon name="spark" size={13} />{tr('Write with AI')}</button>{/if}<button type="button" onclick={insertFree}>{tr('Insert free times')}</button></div>
  <div class="cbody" id="cBody" bind:this={body} contenteditable="true" role="textbox" tabindex="0" aria-multiline="true" aria-label={tr('Message')} data-ph={app.settings.aiOn ? tr('Write your message, or type / to have AI write it') : tr('Write your message')} onkeydown={bodyKeys} oninput={bodyInput} onmousedown={drop} onfocus={schedule} onblur={drop}></div>
  <span class="sr" aria-live="polite">{ghost ? tr('Suggestion: {text} Press Tab to accept it.', { text: ghost.trim() }) : ''}</span>
  {#if mention}
    <div class="sugs msugs" id="mSug" role="listbox" aria-label={tr('People to mention')} style:top="{mention.top}px" style:left="{mention.left}px" in:pop>
      {#each mention.list as s, i (s.address)}<div id="mSug{i}" role="option" tabindex="-1" aria-selected={mention.i === i} class="sug" onmousedown={(e) => { e.preventDefault(); takeMention(s); }}><b>{s.name || s.address}</b><small>{s.address}{s.person ? ' · ' + tr('Contacts') : ''}</small></div>{/each}
    </div>
  {/if}
  {#if rw}
    <div class="airewrite" style="top:{rw.top}px" role="group" aria-label={tr('Change the selected text')} in:pop out:fade={{ out: true }}>
      <Icon name="spark" size={14} />
      {#each REWRITES as [label, how] (label)}<button type="button" class="btn ghost sm" disabled={rwBusy} onmousedown={(e) => e.preventDefault()} onclick={() => rewrite(how)}>{tr(label)}</button>{/each}
      <input bind:this={rwInput} bind:value={rwText} aria-label={tr('How to change it')} placeholder={rwBusy ? tr('Changing…') : tr('Or say how…')} disabled={rwBusy} onkeydown={rwKeys} />
    </div>
  {/if}
  {#if ask}
    <div class="aicompose" style="top:{ask.top}px" role="group" aria-label={tr('Write with AI')} in:pop out:fade={{ out: true }}>
      <Icon name="spark" size={14} />
      <input bind:this={askInput} bind:value={askText} aria-label={tr('What to write')} placeholder={tr('Describe what to write, such as: say Friday works and ask where to meet')} disabled={asking} onkeydown={askKeys} />
      <button type="button" class="btn primary sm" disabled={asking || !askText.trim()} onclick={write}>{asking ? tr('Writing…') : tr('Write')}</button>
      <button type="button" class="btn ghost sm" aria-label={tr('Cancel')} disabled={asking} onclick={() => closeAsk(true)}>✕</button>
    </div>
  {/if}
  {#if c.encrypt || (pgp.list.length && missing.length && missing.length < pgp.list.length)}
    <div class="encline" role="status">{#if c.encrypt}<Icon name="lock" size={12} />{(app.settings.pgpHideSubject ?? true) ? tr('Encrypted to {people}; the subject shows as “...”.', { people: pgp.list.length === 1 ? pgp.list[0][0] : trn(pgp.list.length, '{n} person', '{n} people') }) : tr('Encrypted to {people}; the subject stays readable.', { people: pgp.list.length === 1 ? pgp.list[0][0] : trn(pgp.list.length, '{n} person', '{n} people') })}{#if fromMail.length} {tr('The key of {people} came with their email and was not checked by you.', { people: fromMail.join(', ') })}{/if}{:else}{tr('No key for {people}, so this email cannot be encrypted.', { people: missing.join(', ') })}{/if}</div>
  {/if}
  {#if c.files.length}<div class="atts" style="padding:0 12px">{#each c.files as f, i (i)}<span class="att">{f.name}<button type="button" class="btn ghost sm" aria-label={tr('Remove {name}', { name: f.name })} onclick={() => (c.files = c.files.filter((_, j) => j !== i))}>✕</button></span>{/each}</div>{/if}
  <div class="cfoot">
    <span class="sendgrp">
      <button type="submit" class="btn primary">{tr('Send')}</button><button type="button" class="btn primary more" aria-label={tr('Send later')} title={tr('Send later')} aria-haspopup="menu" aria-expanded={laterOpen} onclick={() => { remOpen = false; if (laterOpen) closeLater(); else laterOpen = true; }}><Icon name="chevron" size={14} /></button>
      {#if laterOpen && !pick}<div class="menu up" role="menu" aria-label={tr('Send later')} style="position:absolute;bottom:36px;left:0" in:pop out:fade={{ out: true }}>
        <span class="mhead">{tr('Send later')}</span>
        {#each LATER as [label, when] (label)}<button type="button" role="menuitem" onclick={() => { closeLater(); void send(when().getTime()); }}>{tr(label)}</button>{/each}
        <div class="msep" role="separator"></div>
        <button type="button" role="menuitem" onclick={openPick}>{tr('Choose a date and time…')}</button>
      </div>{/if}
      {#if laterOpen && pick}<div class="lpick" role="group" aria-label={tr('Send at a date and time')} in:pop out:fade={{ out: true }}>
        <b>{tr('Send at')}</b>
        <div class="lrow">
          <input type="date" class="sinput" aria-label={tr('Send on')} min={keyOf(new Date())} bind:value={pick.date} onkeydown={pickKeys} oninput={() => (pickErr = '')} />
          <input type="time" class="sinput" aria-label={tr('Send at time')} bind:value={pick.time} onkeydown={pickKeys} oninput={() => (pickErr = '')} />
        </div>
        {#if pickErr}<span class="err-text" role="alert">{pickErr}</span>{/if}
        <div class="lrow end"><button type="button" class="btn sm" onclick={() => { pick = null; pickErr = ''; }}>{tr('Back')}</button><button type="button" class="btn primary sm" onclick={sendAtPicked}>{tr('Schedule')}</button></div>
      </div>{/if}
    </span>
    <label class="btn ghost icon" title={tr('Attach files')} style="cursor:pointer"><Icon name="clip" size={16} /><span class="sr">{tr('Attach files')}</span><input type="file" multiple hidden onchange={attach} /></label>
    <span class="remwrap"><button type="button" class="btn ghost" class:icon={!c.followUp} aria-pressed={!!c.followUp} aria-haspopup="menu" aria-expanded={remOpen} aria-label={c.followUp ? tr('Remind me if no reply: {time}', { time: follow(c.followUp) }) : tr('Remind me if no reply')} title={tr('Remind me if no reply')} onclick={() => { closeLater(); remOpen = !remOpen; }}><Icon name="bell" size={16} />{#if c.followUp}{follow(c.followUp)}{/if}</button>
      {#if remOpen}<div class="menu up" role="menu" aria-label={tr('Remind me if no reply')} style="position:absolute;bottom:36px;left:0" in:pop out:fade={{ out: true }}>
        <span class="mhead">{tr('Remind me if no reply')}</span>
        {#each FOLLOW as d (d)}{@const l = d ? tr('In {time}', { time: follow(d) }) : tr('Off')}<button type="button" role="menuitemradio" aria-checked={(c.followUp ?? 0) === d} onclick={() => { c.followUp = d || null; remOpen = false; changed(); }}>{l}{#if (c.followUp ?? 0) === d}<Icon name="check" size={14} />{/if}</button>{/each}
      </div>{/if}</span>
    <button type="button" class="btn ghost icon lockbtn" aria-pressed={!!c.encrypt} aria-label={tr('Encrypt')} disabled={!canEncrypt && !c.encrypt} title={canEncrypt ? tr('Encrypt: only the recipients can read it') : missing.length ? tr('No key for {people}', { people: missing.join(', ') }) : tr('Encrypt: add recipients first')} onclick={() => { encTouched = true; c.encrypt = !c.encrypt; changed(); }}><Icon name="lock" size={16} /></button>
    {#if pgp.own}<button type="button" class="btn ghost icon lockbtn" aria-pressed={!!c.sign} aria-label={tr('Sign')} title={tr('Sign with your key')} onclick={() => { c.sign = !c.sign; changed(); }}><Icon name="shield" size={16} /></button>{/if}
    <span class="grow err-text" role="alert">{err}</span>
    {#if saved}<span class="dstate" role="status">{saved === 'saving' ? tr('Saving…') : tr('Saved to Drafts')}</span>{/if}
    <button type="button" class="btn ghost icon" aria-label={tr('Discard')} title={tr('Discard')} onclick={discard}><Icon name="trash" size={16} /></button>
  </div>
</form>

<style>
  .msep{height:1px; background:var(--line); margin:4px 2px}
  .ac{position:relative}
  .sugs{position:absolute; top:100%; inset-inline-start:56px; inset-inline-end:12px; z-index:30; background:var(--surface); border:1px solid var(--line); border-radius:8px; box-shadow:var(--shadow); padding:4px; max-height:260px; overflow:auto}
  .sug{display:flex; flex-direction:column; padding:6px 9px; border-radius:4px; cursor:pointer}
  .msugs{inset-inline-end:auto; width:300px}
  .cbody :global(.mention){color:var(--accent); font-weight:600; white-space:nowrap}
  .sug[aria-selected="true"],.sug:hover{background:var(--sunken)}
  .sug b{font-size:13px; font-weight:600}
  .sug small{font-size:12px; color:var(--muted)}
  .tplwrap{position:relative}
  .tplnone{display:block; padding:6px 10px; font-size:12.5px; color:var(--faint)}
  .tplsave{display:flex; gap:6px; padding:4px}
  .tplsave .sinput{flex:1; min-width:0}
  .sigsel{border:1px solid var(--line); border-radius:4px; background:var(--surface); color:var(--fg); font-size:12.5px; padding:2px 6px; max-width:160px}
  .sendgrp{position:relative; display:inline-flex}
  .sendgrp > .btn:first-child{border-radius:var(--r-sm) 0 0 var(--r-sm)}
  .sendgrp .more{border-radius:0 var(--r-sm) var(--r-sm) 0; border-inline-start-color:var(--accent-hover); padding:6px 6px}
  .remwrap{position:relative}
  .mhead{padding:4px 10px 6px; font-size:11.5px; font-weight:600; color:var(--faint)}
  .dstate{font-size:12px; color:var(--faint)}
  .lockbtn[aria-pressed="true"]{color:var(--accent); border-color:var(--accent)}
  .remwrap .btn[aria-pressed="true"]{color:var(--accent)}
  .encline{display:flex; gap:6px; align-items:center; padding:4px 12px; font-size:12px; color:var(--muted)}
  .lpick{position:absolute; bottom:36px; inset-inline-start:0; z-index:25; transform-origin:bottom left; background:var(--surface); border:1px solid var(--line); border-radius:8px; box-shadow:var(--shadow); padding:12px; display:flex; flex-direction:column; gap:8px; min-width:260px}
  .lpick b{font-size:13px}
  .lrow{display:flex; gap:6px}
  .lrow.end{justify-content:flex-end}
  .lrow .sinput{flex:1; min-width:0}
</style>
