<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  // Feature doc: docs/features/12-command-palette.md
  import { app, mailGo, quickAdd, openQuick, openItem, startFocus, settingsChanged, spaceName, spaceOf, saveUi, aiRun, newItem, saveItem, fail, toast, newMail, openPerson, openMail, loadMail, spaceMailIds, ensureRange, reloadData, settingsSaved } from '../lib/state.svelte';
  import { STACKS, SPACE_LISTS, TOOL_LISTS } from './MailPane.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { SET_INDEX, SECTION_NAME } from '../lib/settings-index';
  import { reportUrl, tr, msg } from '../lib/i18n.svelte';
  import { find } from '../lib/match';
  import { describeRule } from '../lib/recur';
  import type { CalView } from '../lib/state.svelte';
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
    { text: 'Lunch with Ana fri 12:30 #life', about: msg('An event on Friday at 12:30, in Life') },
    { text: 'focus write RFC tomorrow 9:00 2h #work', about: msg('Two hours of focus time tomorrow') },
    { text: 'task call the bank fri #life', about: msg('A task due on Friday') },
    { text: 'Tokyo dec 3 all day', about: msg('An all-day event') },
    { text: 'gym every monday 7-8am', about: msg('Every Monday from 7 to 8 AM') },
    { text: 'lunch with Sam every other Friday at Café Luna', about: msg('Read with AI: repeats and places'), ai: true },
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
  /** `id`: the command among the recent ones, the same in every language. `k`: the shortcut shown on the right. */
  type Cmd = { g: string; t: string; sub: string; icon: string; sp?: string; k?: string; id?: string; run: () => void };
  /** An action: its English text (its id), its group, icon, what it does, its shortcut, and the places of its text. */
  type Act = [string, string, string, () => void, string?, Record<string, string | number>?];
  async function syncAll() {
    toast(tr('Syncing every account now…'));
    try {
      const problems = await backend.syncNow();
      await reloadData();
      toast(problems.join(' ') || tr('Everything is up to date.'));
    } catch (e) { fail(e); }
  }
  const calendar = (view: CalView) => () => { app.nav = 'calendar'; app.cal.view = view; saveUi(); void ensureRange(); };
  const cmds = $derived.by((): Cmd[] => {
    const s = q.trim(), out: Cmd[] = [];
    const keys = app.settings.keys;
    const acts: Act[] = [
      [msg('New event or task'), msg('Quick add'), 'task', () => openQuick(''), keys.quick],
      [msg('New email'), msg('Mail'), 'mail', () => newMail(), app.nav === 'mail' ? 'C' : undefined],
      [msg('Keyboard shortcuts'), msg('Help'), 'keyboard', () => { app.dialog = { kind: 'shortcuts' }; }, '?'],
      [msg('What’s new'), msg('Help'), 'spark', () => { app.dialog = { kind: 'whatsnew' }; }],
      [msg('Report a translation problem'), msg('Help'), 'globe', () => { void backend.openUrl(reportUrl(app.nav === 'settings' ? `Settings › ${SECTION_NAME[app.section] ?? app.section}` : app.nav.charAt(0).toUpperCase() + app.nav.slice(1))).catch(fail); }],
      [msg('Start a {n}-minute focus'), msg('Focus timer'), 'focus', () => { app.nav = 'today'; startFocus(app.settings.focusMin, ''); }, undefined, { n: app.settings.focusMin }],
      [msg('Go to Today'), msg('Go to'), 'sun', nav('today')], [msg('Go to Calendar'), msg('Go to'), 'cal', nav('calendar')], [msg('Go to Tasks'), msg('Go to'), 'tasks', nav('tasks')], [msg('Go to Mail'), msg('Go to'), 'inbox', nav('mail')],
      [msg('Go to Contacts'), msg('Go to'), 'people', nav('contacts')], [msg('Go to Insights'), msg('Go to'), 'chart', nav('insights')], [msg('Open Settings'), msg('Go to'), 'gear', nav('settings')],
      [isDark() ? msg('Switch to light theme') : msg('Switch to dark theme'), msg('Appearance'), 'palette', () => { app.settings.theme = isDark() ? 'light' : 'dark'; settingsChanged(); }],
      [msg('Day view'), msg('Calendar'), 'cal', calendar('day')], [msg('Week view'), msg('Calendar'), 'cal', calendar('week')],
      [msg('Month view'), msg('Calendar'), 'cal', calendar('month')], [msg('Agenda view'), msg('Calendar'), 'cal', calendar('agenda')],
      [msg('Print the calendar'), msg('Calendar'), 'print', () => { app.nav = 'calendar'; app.cal.print = true; }],
      ...(app.accounts.length ? [[msg('Sync now'), msg('Accounts'), 'repeat', () => void syncAll()] as Act] : []),
      ...(app.settings.appLock ? [[msg('Lock now'), msg('App lock'), 'lock', () => { void settingsSaved().then(() => backend.lockNow()).catch(fail); }] as Act] : []),
      ...app.spaces.map((sp): Act => [msg('Switch to {space}'), msg('Space'), 'layers', () => { app.space = sp.id; saveUi(); }, undefined, { space: sp.name }]),
      [msg('Show all spaces'), msg('Space'), 'layers', () => { app.space = 'all'; saveUi(); }, '0'],
      [msg('Fold the folder pane'), msg('Mail'), 'folder', () => { app.nav = 'mail'; app.settings.mailPaneNarrow = !app.settings.mailPaneNarrow; settingsChanged(); }, 'Ctrl+Shift+B'],
    ];
    const idOf = (a: Act) => (a[5]?.space ? `${a[0]}|${a[5].space}` : a[0]);
    const act = (a: Act): Cmd => ({ g: tr('Actions'), t: tr(a[0], a[5]), sub: tr(a[1]), icon: a[2], run: a[3], k: a[4], id: idOf(a) });
    if (!s) {
      const last = recent.map((r) => acts.find((a) => idOf(a) === r)).filter((a) => !!a).slice(0, 3);
      last.forEach((a) => out.push({ ...act(a), g: tr('Recent') }));
      acts.filter((a) => !last.includes(a)).slice(0, 9 - last.length).forEach((a) => out.push(act(a)));
    }
    // Mail folders: the inbox, its stacks, the lists of the space, and folders of your own.
    const lists: [string, string, string, string | null][] = !s ? [] : [['inbox', app.space === 'all' ? tr('All inboxes') : tr('{space} inbox', { space: spaceName(app.space) }), 'inbox', null],
      ...STACKS.map(([id, label, icon]): [string, string, string, null] => [`stack:${id}`, tr(label), icon, null]),
      ...[...SPACE_LISTS, ...TOOL_LISTS].map((l): [string, string, string, null] => [l.id, tr(l.label), l.icon, null]),
      ...app.mail.own.filter((o) => spaceMailIds().includes(o.account)).map((o): [string, string, string, string] => [o.id, o.name, 'folder', o.account])];
    // Every word typed, in any order, in the language showing or in English; with a mistake only when nothing matches.
    const search = (loose: boolean) => ({
      acts: s ? find(s, acts, (a) => `${tr(a[0], a[5])} ${tr(a[1])} ${a[0]} ${a[1]}`, loose) : [],
      saved: find(s, app.settings.savedSearches ?? [], (x) => `${x.name} ${x.query}`, loose),
      lists: find(s, lists, (l) => l[1], loose),
      settings: s ? find(s, SET_INDEX, ([l, sec]) => `${l} ${SECTION_NAME[sec]} ${tr(l.split(',')[0])} ${tr(SECTION_NAME[sec])}`, loose) : [],
    });
    let hits = search(false);
    if (s && !hits.acts.length && !hits.saved.length && !hits.lists.length && !hits.settings.length) hits = search(true);
    hits.acts.slice(0, 6).forEach((a) => out.push(act(a)));
    // Saved searches (docs/features/10-filters-and-lenses.md).
    hits.saved.slice(0, s ? 5 : 3)
      .forEach((x) => out.push({ g: tr('Saved searches'), t: x.name, sub: x.query, icon: 'search', run: () => { app.nav = 'mail'; app.mail.q = ''; mailGo(`search:${x.id}`); } }));
    if (s) {
      hits.lists.slice(0, 5).forEach(([id, label, icon, acct]) => out.push({ g: tr('Mail folders'), t: label,
        sub: acct ? (app.accounts.find((a) => a.id === acct)?.name ?? tr('Mail')) : tr('Mail'), icon, run: toMail(id, acct) }));
      people.slice(0, 4).forEach((p) => out.push({ g: tr('People'), t: p.name || p.address, sub: p.name ? p.address : tr('Contact'), icon: 'person', run: () => void openPerson(p.name, p.address) }));
      emailsFound.slice(0, 4).forEach((m) => out.push({ g: tr('Emails'), t: m.subject || tr('(No subject)'), sub: m.from.name || m.from.address, icon: 'mail', run: () => void showEmail(m) }));
      found.slice(0, 6).forEach((it) => out.push({ g: it.kind === 'task' ? tr('Tasks') : tr('Events'), t: it.title, sub: fmtDayKey(it.date) + (it.start !== null ? ' · ' + t(it.start) : ''), icon: it.kind === 'task' ? 'task' : it.icon, sp: spaceOf(it), run: () => openItem(it.id) }));
      hits.settings.slice(0, 6).forEach(([l, sec]) => out.push({ g: tr('Settings'), t: tr(l.split(',')[0]), sub: tr(SECTION_NAME[sec]), icon: 'gear', run: () => { app.section = sec; app.setq = ''; app.nav = 'settings'; } }));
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
    if (c?.id) remember(c.id);
    if (c) c.run(); else if (text) openQuick(text);
  }
  // Quick add with AI (docs/features/31-ai.md): words the plain reader left in the title that say
  // when, how it repeats or where go to the AI on Enter; Ctrl+Enter sends anything.
  const WHEN = /\b(every|each|until|except|in \d+ (minutes|hours)|(first|second|third|fourth|last) (sun|mon|tue|wed|thu|fri|sat)\w*)\b/i, PLACE = /\bat \p{Lu}/u;
  const needsAi = (p: QuickAdd | null) => !!p && (WHEN.test(p.title) || PLACE.test(p.title));
  const viaAi = $derived(app.settings.aiOn && needsAi(preview));
  /** Adds what is typed; read once more, as Enter can come before the preview. */
  async function add(text: string, ai: boolean) {
    if (app.settings.aiOn && (ai || needsAi(await backend.parseQuick(text).catch(() => null)))) { void aiQuick(text); return; }
    close();
    void quickAdd(text);
  }
  async function aiQuick(text: string) {
    const space = quickSpace;
    close();
    try {
      const ev = await aiRun('quickadd', null, () => { toast(tr('Reading “{text}” with AI…', { text })); return backend.aiDo('quickadd', null, text); }, undefined, text);
      if (!ev) return;
      const end = ev.end ?? (ev.start !== null ? Math.min(ev.start + app.settings.evLen, 1440) : null);
      const it = await newItem({ title: ev.title, date: ev.date, endDate: ev.endDate, start: ev.start, end, location: ev.location, repeat: ev.repeat, kind: ev.task ? 'task' : 'event', space, ...(ev.task ? { icon: 'task' as const } : {}) });
      await saveItem(it, tr(ev.repeat ? msg('Added “{title}” on {date}, repeating.') : msg('Added “{title}” on {date}.'), { title: it.title, date: fmtDayKey(it.date) }));
    } catch (e) { fail(e); }
  }
  function key(e: KeyboardEvent) {
    if (app.palette === 'quick') {
      if (e.key === 'Enter' && q.trim()) {
        e.preventDefault();
        void add(q.trim(), e.ctrlKey);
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
    <div class="palette cmd" role="dialog" in:dialog|global aria-modal="true" aria-label={tr('Search or run a command')}>
      <div class="in"><span class="plus"><Icon name="search" size={16} /></span>
        <input bind:this={input} bind:value={q} oninput={() => (sel = 0)} onkeydown={key} role="combobox" aria-expanded="true" aria-controls="cmdlist" aria-activedescendant={cmds.length ? 'ci' + sel : undefined} placeholder={tr('Search events, email, people, folders, settings, or type a command')} autocomplete="off" /></div>
      <div class="cmdlist" id="cmdlist" role="listbox">
        {#each cmds as c, i (c.g + c.t + i)}
          {#if i === 0 || cmds[i - 1].g !== c.g}<div class="cg">{c.g}</div>{/if}
          <button type="button" class="ci {c.sp ? 'sp sp-' + c.sp : ''}" role="option" id="ci{i}" aria-selected={i === sel} onclick={() => run(i)} onmousemove={() => (sel = i)}><span class="ico"><Icon name={c.icon} size={15} /></span><span class="t">{c.t}</span><small>{c.sub}</small>{#if c.k}<span class="kbds" aria-label={tr('Shortcut: {key}', { key: c.k })}>{#each c.k.split('+') as p, j (j)}{#if j}+{/if}<span class="kbd">{p}</span>{/each}</span>{/if}</button>
        {:else}
          <div class="none">{tr('Nothing matches “{text}”. Press Enter to add it with quick add.', { text: q })}</div>
        {/each}
      </div>
      <div class="hints"><span><span class="kbd">↑</span> <span class="kbd">↓</span> {tr('to move')} · <span class="kbd">Enter</span> {tr('to run')} · <span class="kbd">Esc</span> {tr('to close')}</span></div>
    </div>
  {:else}
    <div class="palette" role="dialog" in:dialog|global aria-modal="true" aria-label={tr('Quick add')}>
      <div class="in"><span class="plus"><Icon name="spark" size={16} /></span><label class="sr" for="pin">{tr('Quick add')}</label>
        <input id="pin" bind:this={input} bind:value={q} onkeydown={key} placeholder="Lunch with Ana fri 12:30 #life" autocomplete="off" /></div>
      <div class="pv">
        {#if !preview}<span>{tr('Type what and when, in plain words.')}</span>
        {:else if viaAi}<span class="pill {quickSpace ? 'sp-' + quickSpace : ''}">{quickSpace ? spaceName(quickSpace) : tr('No space')}</span><Icon name="spark" size={14} /><span>{tr('AI reads this when you press Enter: the day, time, place and how it repeats.')}</span><span class="grow"></span><span class="kbd">Enter</span>
        {:else}
          <span class="pill {quickSpace ? 'sp-' + quickSpace : ''}">{quickSpace ? spaceName(quickSpace) : tr('No space')}</span><b>{preview.task ? tr('Task: {title}', { title: preview.title }) : preview.title || tr('New event')}</b>
          <span>{fmtDayKey(preview.date)} · {preview.start !== null ? `${t(preview.start)}–${t(Math.min(preview.start + preview.minutes, 1440))}` : preview.task ? tr('any time') : tr('all day')}</span>{#if preview.repeat}<span class="rep"><Icon name="repeat" size={13} />{describeRule(preview.repeat)}</span>{/if}<span class="grow"></span><span class="kbd">Enter</span>
        {/if}
      </div>
      {#if examples}
        <div class="qaex" role="group" aria-label={tr('Examples')}>
          {#each EXAMPLES.filter((x) => !x.ai || app.settings.aiOn) as x (x.text)}
            <button type="button" onclick={() => { q = x.text; examples = false; input?.focus(); }}><b>{x.text}</b><span>{tr(x.about)}</span></button>
          {/each}
        </div>
      {/if}
      <div class="hints"><span>{tr('Try:')} <b>focus write RFC tomorrow 9:00 2h #work</b> · <button type="button" class="linkbtn" aria-expanded={examples} onclick={() => { examples = !examples; input?.focus(); }}>{examples ? tr('Hide examples') : tr('Examples')}</button>{#if app.settings.aiOn} · <span class="kbd">Ctrl</span>+<span class="kbd">Enter</span> {tr('reads anything with AI')}{/if}</span></div>
    </div>
  {/if}
</div>
