<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  // Feature doc: docs/features/12-command-palette.md
  import { app, mailGo, quickAdd, openQuick, openItem, startFocus, settingsChanged, spaceName, spaceOf, saveUi, aiRun, newItem, saveItem, fail, toast, newMail, openPerson, openMail, loadMail, spaceMailIds } from '../lib/state.svelte';
  import { STACKS, SPACE_LISTS, TOOL_LISTS } from './MailPane.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { SET_INDEX, SECTION_NAME } from '../lib/settings-index';
  import { fmtDayKey, fmtT } from '../lib/time';
  import type { Item, Message, PersonSuggestion, QuickAdd } from '../lib/types';

  let input = $state<HTMLInputElement>();
  let q = $state(app.palette === 'quick' ? app.quickPrefill : '');
  let sel = $state(0);
  let found = $state<Item[]>([]);
  let people = $state<PersonSuggestion[]>([]);
  let emailsFound = $state<Message[]>([]);
  let examples = $state(false);
  // Quick add examples: choosing one puts it in the box, to change before Enter (docs/features/20-event-editing-and-quick-add.md).
  const EXAMPLES: { text: string; about: string; ai?: boolean }[] = [
    { text: 'Lunch with Ana fri 12:30 #life', about: 'An event on Friday at 12:30, in Life' },
    { text: 'focus write RFC tomorrow 9:00 2h #work', about: 'Two hours of focus time tomorrow' },
    { text: 'task call the bank fri #life', about: 'A task due on Friday' },
    { text: 'Tokyo dec 3 all day', about: 'An all-day event' },
    { text: 'gym 7pm', about: 'Today at 7 PM, in the space quick add uses' },
    { text: 'lunch with Sam every other Friday at Café Luna', about: 'Read with AI: repeats and places', ai: true },
  ];
  let preview = $state<QuickAdd | null>(null);
  let seq = 0;

  onMount(() => input?.focus());
  const t = (m: number) => fmtT(m, app.settings.h12);
  const close = () => { app.palette = null; };
  const isDark = () => { const a = document.documentElement.getAttribute('data-theme'); return a ? a === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches; };
  const nav = (n: typeof app.nav) => () => { app.nav = n; };

  // The commands run last, newest first, kept on this PC: they lead the list before you type.
  const RECENT_KEY = 'timestack-palette-recent';
  const recent: string[] = (() => { try { const r: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]'); return Array.isArray(r) ? r.filter((x): x is string => typeof x === 'string') : []; } catch { return []; } })();
  function remember(title: string) {
    try { localStorage.setItem(RECENT_KEY, JSON.stringify([title, ...recent.filter((x) => x !== title)].slice(0, 5))); } catch { /* private window: not kept */ }
  }
  const toMail = (folder: string, acct: string | null = null) => () => { app.nav = 'mail'; app.mail.q = ''; app.mail.chips = []; mailGo(folder, acct); saveUi(); };
  async function showEmail(m: Message) {
    app.nav = 'mail';
    Object.assign(app.mail, { folder: '', acct: null, chips: [], q: subjectQuery(q.trim()), sel: null, open: null, body: null });
    await loadMail();
    await openMail(m.id);
  }
  const subjectQuery = (text: string) => `subject:${/\s/.test(text) ? `"${text.replace(/"/g, '')}"` : text}`;

  /** `k`: the shortcut shown on the right. `keep`: remembered among the recent commands. */
  type Cmd = { g: string; t: string; sub: string; icon: string; sp?: string; k?: string; keep?: boolean; run: () => void };
  const cmds = $derived.by((): Cmd[] => {
    const s = q.trim().toLowerCase(), has = (x: string) => !s || x.toLowerCase().includes(s), out: Cmd[] = [];
    const keys = app.settings.keys;
    const acts: [string, string, string, () => void, string?][] = [
      ['New event or task', 'Quick add', 'task', () => openQuick(''), keys.quick],
      ['New email', 'Mail', 'mail', () => newMail(), app.nav === 'mail' ? 'C' : undefined],
      ['Keyboard shortcuts', 'Help', 'keyboard', () => { app.dialog = { kind: 'shortcuts' }; }, '?'],
      ['What’s new', 'Help', 'spark', () => { app.dialog = { kind: 'whatsnew' }; }],
      [`Start a ${app.settings.focusMin}-minute focus`, 'Focus timer', 'focus', () => { app.nav = 'today'; startFocus(app.settings.focusMin, ''); }],
      ['Go to Today', 'Go to', 'sun', nav('today')], ['Go to Calendar', 'Go to', 'cal', nav('calendar')], ['Go to Mail', 'Go to', 'inbox', nav('mail')], ['Open Settings', 'Go to', 'gear', nav('settings')],
      [`Switch to ${isDark() ? 'light' : 'dark'} theme`, 'Appearance', 'palette', () => { app.settings.theme = isDark() ? 'light' : 'dark'; settingsChanged(); }],
      ['Week view', 'Calendar', 'cal', () => { app.nav = 'calendar'; app.cal.view = 'week'; saveUi(); }],
      ['Month view', 'Calendar', 'cal', () => { app.nav = 'calendar'; app.cal.view = 'month'; saveUi(); }],
      ...app.spaces.map((sp): [string, string, string, () => void] => [`Switch to ${sp.name}`, 'Space', 'layers', () => { app.space = sp.id; saveUi(); }]),
      ['Show all spaces', 'Space', 'layers', () => { app.space = 'all'; saveUi(); }, '0'],
      ['Fold the folder pane', 'Mail', 'folder', () => { app.nav = 'mail'; app.settings.mailPaneNarrow = !app.settings.mailPaneNarrow; settingsChanged(); }, 'Ctrl+Shift+B'],
    ];
    const act = (a: (typeof acts)[number]): Cmd => ({ g: 'Actions', t: a[0], sub: a[1], icon: a[2], run: a[3], k: a[4], keep: true });
    if (!s) {
      const last = recent.map((r) => acts.find((a) => a[0] === r)).filter((a) => !!a).slice(0, 3);
      last.forEach((a) => out.push({ ...act(a), g: 'Recent' }));
      acts.filter((a) => !last.includes(a)).slice(0, 9 - last.length).forEach((a) => out.push(act(a)));
    } else acts.filter((a) => has(a[0] + ' ' + a[1])).slice(0, 6).forEach((a) => out.push(act(a)));
    // Saved searches (docs/features/10-filters-and-lenses.md).
    (app.settings.savedSearches ?? []).filter((x) => has(`${x.name} ${x.query}`)).slice(0, s ? 5 : 3)
      .forEach((x) => out.push({ g: 'Saved searches', t: x.name, sub: x.query, icon: 'search', run: () => { app.nav = 'mail'; app.mail.q = ''; mailGo(`search:${x.id}`); } }));
    if (s) {
      // Mail folders: the inbox, its stacks, the lists of the space, and folders of your own.
      const lists: [string, string, string, string | null][] = [['inbox', app.space === 'all' ? 'All inboxes' : `${spaceName(app.space)} inbox`, 'inbox', null],
        ...STACKS.map(([id, label, icon]): [string, string, string, null] => [`stack:${id}`, label, icon, null]),
        ...[...SPACE_LISTS, ...TOOL_LISTS].map((l): [string, string, string, null] => [l.id, l.label, l.icon, null]),
        ...app.mail.own.filter((o) => spaceMailIds().includes(o.account)).map((o): [string, string, string, string] => [o.id, o.name, 'folder', o.account])];
      lists.filter(([, label]) => label.toLowerCase().includes(s)).slice(0, 5).forEach(([id, label, icon, acct]) => out.push({ g: 'Mail folders', t: label,
        sub: acct ? (app.accounts.find((a) => a.id === acct)?.name ?? 'Mail') : 'Mail', icon, run: toMail(id, acct) }));
      people.slice(0, 4).forEach((p) => out.push({ g: 'People', t: p.name || p.address, sub: p.name ? p.address : 'Contact', icon: 'person', run: () => void openPerson(p.name, p.address) }));
      emailsFound.slice(0, 4).forEach((m) => out.push({ g: 'Emails', t: m.subject || '(No subject)', sub: m.from.name || m.from.address, icon: 'mail', run: () => void showEmail(m) }));
      found.slice(0, 6).forEach((it) => out.push({ g: it.kind === 'task' ? 'Tasks' : 'Events', t: it.title, sub: fmtDayKey(it.date) + (it.start !== null ? ' · ' + t(it.start) : ''), icon: it.kind === 'task' ? 'task' : it.icon, sp: spaceOf(it), run: () => openItem(it.id) }));
      SET_INDEX.filter(([l, sec]) => `${l} ${SECTION_NAME[sec]}`.toLowerCase().includes(s)).slice(0, 6).forEach(([l, sec]) => out.push({ g: 'Settings', t: l.split(',')[0], sub: SECTION_NAME[sec], icon: 'gear', run: () => { app.section = sec; app.setq = ''; app.nav = 'settings'; } }));
    }
    return out;
  });

  $effect(() => {
    const text = q.trim(), mine = ++seq;
    if (app.palette === 'cmd') {
      if (!text) { found = []; people = []; emailsFound = []; return; }
      backend.searchItems(text).then((r) => { if (mine === seq) found = r; }).catch(() => {});
      if (text.length < 2) { people = []; emailsFound = []; return; }
      backend.peopleSuggest(text).then((r) => { if (mine === seq) people = r; }).catch(() => {});
      backend.mailList({ folder: '', accounts: spaceMailIds(), starred: false, files: false, plan: false, query: subjectQuery(text), unread: false, offset: 0, limit: 4 })
        .then((r) => { if (mine === seq) emailsFound = r; }).catch(() => {});
    } else {
      if (!text) { preview = null; return; }
      backend.parseQuick(text).then((p) => { if (mine === seq) preview = p; }).catch(() => {});
    }
  });

  function run(i: number) {
    const c = cmds[i], text = q.trim();
    close();
    if (c?.keep) remember(c.t);
    if (c) c.run(); else if (text) openQuick(text);
  }
  // Quick add with AI (docs/features/31-ai.md): words the plain reader leaves alone (repeats,
  // places, parts of the day) go to the AI on Enter; Ctrl+Enter sends anything.
  const NEEDS_AI = /\b(every|each|daily|weekly|monthly|yearly|annually|biweekly|fortnightly|other week|until|morning|afternoon|evening|tonight|noon|midnight|weekend|next week|in \d+ (days|weeks))\b/i;
  const viaAi = $derived(app.settings.aiOn && (NEEDS_AI.test(q) || /\bat [A-Z]/.test(q)));
  async function aiQuick(text: string) {
    const space = quickSpace;
    close();
    try {
      const ev = await aiRun('quickadd', null, () => { toast(`Reading “${text}” with AI…`); return backend.aiDo('quickadd', null, text); }, undefined, text);
      if (!ev) return;
      const end = ev.end ?? (ev.start !== null ? Math.min(ev.start + app.settings.evLen, 1440) : null);
      const it = await newItem({ title: ev.title, date: ev.date, endDate: ev.endDate, start: ev.start, end, location: ev.location, repeat: ev.repeat, kind: ev.task ? 'task' : 'event', space, ...(ev.task ? { icon: 'task' as const } : {}) });
      await saveItem(it, `Added “${it.title}” on ${fmtDayKey(it.date)}${ev.repeat ? ', repeating' : ''}.`);
    } catch (e) { fail(e); }
  }
  function key(e: KeyboardEvent) {
    if (app.palette === 'quick') {
      if (e.key === 'Enter' && q.trim()) {
        e.preventDefault();
        const v = q.trim();
        if (app.settings.aiOn && (viaAi || e.ctrlKey)) { void aiQuick(v); return; }
        close();
        void quickAdd(v);
      }
      return;
    }
    const n = cmds.length;
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && n) { e.preventDefault(); sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + n) % n; }
    if (e.key === 'Enter') { e.preventDefault(); run(sel); }
  }
  const quickSpace = $derived(preview?.space ? (app.spaces.find((s) => s.id === preview?.space || s.name.toLowerCase() === preview?.space)?.id ?? null)
    : app.settings.qaSpace === 'active' ? (app.space === 'all' ? null : app.space) : app.settings.qaSpace);
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  {#if app.palette === 'cmd'}
    <div class="palette cmd" role="dialog" in:dialog|global aria-modal="true" aria-label="Search or run a command">
      <div class="in"><span class="plus"><Icon name="search" size={16} /></span>
        <input bind:this={input} bind:value={q} oninput={() => (sel = 0)} onkeydown={key} role="combobox" aria-expanded="true" aria-controls="cmdlist" aria-activedescendant={cmds.length ? 'ci' + sel : undefined} placeholder="Search events, email, people, folders, settings, or type a command" autocomplete="off" /></div>
      <div class="cmdlist" id="cmdlist" role="listbox">
        {#each cmds as c, i (c.g + c.t + i)}
          {#if i === 0 || cmds[i - 1].g !== c.g}<div class="cg">{c.g}</div>{/if}
          <button type="button" class="ci {c.sp ? 'sp sp-' + c.sp : ''}" role="option" id="ci{i}" aria-selected={i === sel} onclick={() => run(i)} onmousemove={() => (sel = i)}><span class="ico"><Icon name={c.icon} size={15} /></span><span class="t">{c.t}</span><small>{c.sub}</small>{#if c.k}<span class="kbds" aria-label="Shortcut {c.k}">{#each c.k.split('+') as p, j (j)}{#if j}+{/if}<span class="kbd">{p}</span>{/each}</span>{/if}</button>
        {:else}
          <div class="none">Nothing matches “{q}”. Press Enter to add it with quick add.</div>
        {/each}
      </div>
      <div class="hints"><span><span class="kbd">↑</span> <span class="kbd">↓</span> to move · <span class="kbd">Enter</span> to run · <span class="kbd">Esc</span> to close</span></div>
    </div>
  {:else}
    <div class="palette" role="dialog" in:dialog|global aria-modal="true" aria-label="Quick add">
      <div class="in"><span class="plus"><Icon name="spark" size={16} /></span><label class="sr" for="pin">Quick add</label>
        <input id="pin" bind:this={input} bind:value={q} onkeydown={key} placeholder="Lunch with Ana fri 12:30 #life" autocomplete="off" /></div>
      <div class="pv">
        {#if !preview}<span>Type what and when, in plain words.</span>
        {:else if viaAi}<span class="pill {quickSpace ? 'sp-' + quickSpace : ''}">{quickSpace ? spaceName(quickSpace) : 'No space'}</span><Icon name="spark" size={14} /><span>AI reads this when you press Enter: the day, time, place and how it repeats.</span><span class="grow"></span><span class="kbd">Enter</span>
        {:else}
          <span class="pill {quickSpace ? 'sp-' + quickSpace : ''}">{quickSpace ? spaceName(quickSpace) : 'No space'}</span><b>{preview.task ? 'Task: ' : ''}{preview.title || 'New event'}</b>
          <span>{fmtDayKey(preview.date)} · {preview.start !== null ? `${t(preview.start)}–${t(Math.min(preview.start + preview.minutes, 1440))}` : preview.task ? 'any time' : 'all day'}</span><span class="grow"></span><span class="kbd">Enter</span>
        {/if}
      </div>
      {#if examples}
        <div class="qaex" role="group" aria-label="Examples">
          {#each EXAMPLES.filter((x) => !x.ai || app.settings.aiOn) as x (x.text)}
            <button type="button" onclick={() => { q = x.text; examples = false; input?.focus(); }}><b>{x.text}</b><span>{x.about}</span></button>
          {/each}
        </div>
      {/if}
      <div class="hints"><span>Try: <b>focus write RFC tomorrow 9:00 2h #work</b> · <button type="button" class="linkbtn" aria-expanded={examples} onclick={() => { examples = !examples; input?.focus(); }}>{examples ? 'Hide examples' : 'Examples'}</button>{#if app.settings.aiOn} · <span class="kbd">Ctrl</span>+<span class="kbd">Enter</span> reads anything with AI{/if}</span></div>
    </div>
  {/if}
</div>
