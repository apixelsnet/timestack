<script lang="ts">
  import { onMount } from 'svelte';
  import { app, mailAccounts, sendMail, freeTimesText, fail, addressesOf, aiRun, toast } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { AiDraft } from '../lib/types';
  import { rise, pop, fade, MS } from '../lib/motion';
  import Icon from './Icon.svelte';
  import { keyOf, pad } from '../lib/time';

  // Feature doc: docs/features/15-mail-writing.md; AI in it: docs/features/31-ai.md
  const c = app.compose!;
  let body = $state<HTMLDivElement>();
  let to = $state<HTMLInputElement>();
  let form = $state<HTMLFormElement>();
  let laterOpen = $state(false);
  let err = $state('');
  onMount(() => {
    if (body) body.innerHTML = c.html;
    (c.to ? body : to)?.focus();
    // A reply starts in the body: offer an opening at once.
    if (c.to) schedule();
    document.addEventListener('selectionchange', selChanged);
    return () => { clearTimeout(timer); document.removeEventListener('selectionchange', selChanged); };
  });

  // From lists every address of every mailbox: "<account id> <address>"; its own address sends as `from: ''`.
  const ownOf = (id: string) => app.accounts.find((a) => a.id === id)?.user ?? '';
  const fromValue = $derived(`${c.account} ${c.from || ownOf(c.account)}`);
  function pickFrom(v: string) {
    const [account, address] = v.split(' ');
    c.account = account;
    c.from = address === ownOf(account) ? '' : address;
  }

  /** The message as it is sent: without a suggestion still showing. */
  function html() { hideGhost(); return body?.innerHTML ?? ''; }
  const cmd = (name: string, value?: string) => { document.execCommand(name, false, value); body?.focus(); };
  function link() { const url = prompt('Link address'); if (url && /^(https?:|mailto:)/.test(url)) cmd('createLink', url); }
  function insertFree() { body?.focus(); document.execCommand('insertText', false, freeTimesText()); }
  async function attach(e: Event) {
    const files = (e.target as HTMLInputElement).files;
    if (!files) return;
    for (const f of Array.from(files)) {
      if (f.size > 20 * 1048576) { err = `${f.name} is larger than 20 MB.`; continue; }
      c.files = [...c.files, { name: f.name, mime: f.type || 'application/octet-stream', data: Array.from(new Uint8Array(await f.arrayBuffer())) }];
    }
  }
  async function send(at: number | null) {
    c.html = html();
    if (!/@/.test(c.to + c.cc)) { err = 'Add at least one recipient.'; return; }
    c.sendAt = at;
    await sendMail({ ...c }).catch(fail);
  }
  const LATER: [string, () => Date][] = [
    ['In 1 hour', () => new Date(Date.now() + 3600_000)],
    ['Tomorrow at 8:00', () => { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); return d; }],
    ['Monday at 8:00', () => { const d = new Date(); d.setDate(d.getDate() + ((8 - d.getDay()) % 7 || 7)); d.setHours(8, 0, 0, 0); return d; }],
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
    if (!pick?.date || !pick.time) { pickErr = 'Choose a date and a time.'; return; }
    const at = new Date(`${pick.date}T${pick.time}`).getTime();
    if (!Number.isFinite(at)) { pickErr = 'Choose a date and a time.'; return; }
    if (at < Date.now() + 60_000) { pickErr = 'Choose a time at least a minute from now.'; return; }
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
    if (opening && !asked && !openingAuto()) { showGhost('Suggest how to begin', true); return; }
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
      toast('The text is in your email. Read it and change it before you send.');
    } catch (e) {
      fail(e);
    } finally {
      asking = false;
    }
  }
  // Rewrite: selecting text in the message shows changes to make to it, right above it.
  const REWRITES: [string, string][] = [['Shorter', 'make it shorter'], ['More formal', 'make it more formal'], ['Friendlier', 'make it friendlier'], ['Fix spelling', 'fix only spelling and grammar']];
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
      toast('Changed by AI. Ctrl+Z puts it back.');
    } catch (e) {
      fail(e);
    } finally {
      rwBusy = false;
    }
  }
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

<form class="compose" autocomplete="off" bind:this={form} in:rise={{ y: 24, duration: MS.slow }} out:rise={{ y: 16, out: true }} onsubmit={(e) => { e.preventDefault(); void send(null); }}>
  <div class="compose-h"><b>{c.title}</b><span class="grow"></span><span style="font-size:11.5px;color:var(--faint)"><span class="kbd">Ctrl</span>+<span class="kbd">Enter</span> send</span><button type="button" class="btn ghost icon" aria-label="Close" onclick={() => { c.html = html(); app.compose = null; }}>✕</button></div>
  <div class="cf"><label for="cFrom">From</label><select id="cFrom" value={fromValue} onchange={(e) => pickFrom(e.currentTarget.value)}>{#each mailAccounts() as a (a.id)}{#each addressesOf(a) as addr (addr)}<option value={`${a.id} ${addr}`}>{a.name} · {addr}</option>{/each}{/each}</select></div>
  <div class="cf"><label for="cTo">To</label><input id="cTo" bind:this={to} bind:value={c.to} placeholder="Name or address" /></div>
  <div class="cf"><label for="cCc">Cc</label><input id="cCc" bind:value={c.cc} /></div>
  <div class="cf"><label for="cSubj">Subject</label><input id="cSubj" bind:value={c.subject} /></div>
  <div class="ctools"><button type="button" aria-label="Bold" onclick={() => cmd('bold')}><b>B</b></button><button type="button" aria-label="Italic" onclick={() => cmd('italic')}><i>I</i></button><button type="button" onclick={() => cmd('insertUnorderedList')}>• List</button><button type="button" onclick={link}>Link</button><span class="grow"></span>{#if app.settings.aiOn}<button type="button" class="aiwrite" onmousedown={(e) => e.preventDefault()} onclick={() => openAsk(false)}><Icon name="spark" size={13} />Write with AI</button>{/if}<button type="button" onclick={insertFree}>Insert free times</button></div>
  <div class="cbody" id="cBody" bind:this={body} contenteditable="true" role="textbox" tabindex="0" aria-multiline="true" aria-label="Message" data-ph={app.settings.aiOn ? 'Write your message, or type / to have AI write it' : 'Write your message'} onkeydown={bodyKeys} oninput={bodyInput} onmousedown={drop} onfocus={schedule} onblur={drop}></div>
  <span class="sr" aria-live="polite">{ghost ? `Suggestion: ${ghost.trim()} Press Tab to accept it.` : ''}</span>
  {#if rw}
    <div class="airewrite" style="top:{rw.top}px" role="group" aria-label="Change the selected text" in:pop out:fade={{ out: true }}>
      <Icon name="spark" size={14} />
      {#each REWRITES as [label, how] (label)}<button type="button" class="btn ghost sm" disabled={rwBusy} onmousedown={(e) => e.preventDefault()} onclick={() => rewrite(how)}>{label}</button>{/each}
      <input bind:this={rwInput} bind:value={rwText} aria-label="How to change it" placeholder={rwBusy ? 'Changing…' : 'Or say how…'} disabled={rwBusy} onkeydown={rwKeys} />
    </div>
  {/if}
  {#if ask}
    <div class="aicompose" style="top:{ask.top}px" role="group" aria-label="Write with AI" in:pop out:fade={{ out: true }}>
      <Icon name="spark" size={14} />
      <input bind:this={askInput} bind:value={askText} aria-label="What to write" placeholder="Describe what to write, such as: say Friday works and ask where to meet" disabled={asking} onkeydown={askKeys} />
      <button type="button" class="btn primary sm" disabled={asking || !askText.trim()} onclick={write}>{asking ? 'Writing…' : 'Write'}</button>
      <button type="button" class="btn ghost sm" aria-label="Cancel" disabled={asking} onclick={() => closeAsk(true)}>✕</button>
    </div>
  {/if}
  {#if c.files.length}<div class="atts" style="padding:0 12px">{#each c.files as f, i (i)}<span class="att">{f.name}<button type="button" class="btn ghost sm" aria-label="Remove {f.name}" onclick={() => (c.files = c.files.filter((_, j) => j !== i))}>✕</button></span>{/each}</div>{/if}
  <div class="cfoot">
    <button type="submit" class="btn primary">Send</button>
    <span style="position:relative"><button type="button" class="btn" aria-expanded={laterOpen} onclick={() => (laterOpen ? closeLater() : (laterOpen = true))}>Send later</button>
      {#if laterOpen && !pick}<div class="menu up" role="menu" style="position:absolute;bottom:36px;left:0" in:pop out:fade={{ out: true }}>
        {#each LATER as [label, when] (label)}<button type="button" role="menuitem" onclick={() => { closeLater(); void send(when().getTime()); }}>{label}</button>{/each}
        <div class="msep" role="separator"></div>
        <button type="button" role="menuitem" onclick={openPick}>Choose a date and time…</button>
      </div>{/if}
      {#if laterOpen && pick}<div class="lpick" role="group" aria-label="Send at a date and time" in:pop out:fade={{ out: true }}>
        <b>Send at</b>
        <div class="lrow">
          <input type="date" class="sinput" aria-label="Send on" min={keyOf(new Date())} bind:value={pick.date} onkeydown={pickKeys} oninput={() => (pickErr = '')} />
          <input type="time" class="sinput" aria-label="Send at time" bind:value={pick.time} onkeydown={pickKeys} oninput={() => (pickErr = '')} />
        </div>
        {#if pickErr}<span class="err-text" role="alert">{pickErr}</span>{/if}
        <div class="lrow end"><button type="button" class="btn sm" onclick={() => { pick = null; pickErr = ''; }}>Back</button><button type="button" class="btn primary sm" onclick={sendAtPicked}>Schedule</button></div>
      </div>{/if}</span>
    <label class="btn ghost" style="cursor:pointer">Attach<input type="file" multiple hidden onchange={attach} /></label>
    <span class="grow err-text" role="alert">{err}</span>
    <button type="button" class="btn ghost" onclick={() => (app.compose = null)}>Discard</button>
  </div>
</form>

<style>
  .msep{height:1px; background:var(--line); margin:4px 2px}
  .lpick{position:absolute; bottom:36px; left:0; z-index:25; transform-origin:bottom left; background:var(--surface); border:1px solid var(--line); border-radius:8px; box-shadow:var(--shadow); padding:12px; display:flex; flex-direction:column; gap:8px; min-width:260px}
  .lpick b{font-size:13px}
  .lrow{display:flex; gap:6px}
  .lrow.end{justify-content:flex-end}
  .lrow .sinput{flex:1; min-width:0}
</style>
