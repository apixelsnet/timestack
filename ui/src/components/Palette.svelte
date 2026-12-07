<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { app, mailGo, quickAdd, openQuick, openItem, startFocus, settingsChanged, spaceName, spaceOf, saveUi, aiRun, newItem, saveItem, fail, toast } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { SET_INDEX, SECTION_NAME } from '../lib/settings-index';
  import { fmtDayKey, fmtT } from '../lib/time';
  import type { Item, QuickAdd } from '../lib/types';

  let input = $state<HTMLInputElement>();
  let q = $state(app.palette === 'quick' ? app.quickPrefill : '');
  let sel = $state(0);
  let found = $state<Item[]>([]);
  let preview = $state<QuickAdd | null>(null);
  let seq = 0;

  onMount(() => input?.focus());
  const t = (m: number) => fmtT(m, app.settings.h12);
  const close = () => { app.palette = null; };
  const isDark = () => { const a = document.documentElement.getAttribute('data-theme'); return a ? a === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches; };
  const nav = (n: typeof app.nav) => () => { app.nav = n; };

  type Cmd = { g: string; t: string; sub: string; icon: string; sp?: string; run: () => void };
  const cmds = $derived.by((): Cmd[] => {
    const s = q.trim().toLowerCase(), has = (x: string) => !s || x.toLowerCase().includes(s), out: Cmd[] = [];
    const acts: [string, string, string, () => void][] = [
      ['New event or task', 'Quick add', 'task', () => openQuick('')],
      [`Start a ${app.settings.focusMin}-minute focus`, 'Focus timer', 'focus', () => { app.nav = 'today'; startFocus(app.settings.focusMin, ''); }],
      ['Go to Today', 'Go to', 'sun', nav('today')], ['Go to Calendar', 'Go to', 'cal', nav('calendar')], ['Go to Mail', 'Go to', 'inbox', nav('mail')], ['Open Settings', 'Go to', 'gear', nav('settings')],
      [`Switch to ${isDark() ? 'light' : 'dark'} theme`, 'Appearance', 'palette', () => { app.settings.theme = isDark() ? 'light' : 'dark'; settingsChanged(); }],
      ['Week view', 'Calendar', 'cal', () => { app.nav = 'calendar'; app.cal.view = 'week'; saveUi(); }],
      ['Month view', 'Calendar', 'cal', () => { app.nav = 'calendar'; app.cal.view = 'month'; saveUi(); }],
      ...app.spaces.map((sp): [string, string, string, () => void] => [`Switch to ${sp.name}`, 'Space', 'layers', () => { app.space = sp.id; saveUi(); }]),
      ['Show all spaces', 'Space', 'layers', () => { app.space = 'all'; saveUi(); }],
    ];
    acts.filter((a) => has(a[0] + ' ' + a[1])).slice(0, s ? 6 : 9).forEach((a) => out.push({ g: 'Actions', t: a[0], sub: a[1], icon: a[2], run: a[3] }));
    // Saved searches (docs/features/10-filters-and-lenses.md).
    (app.settings.savedSearches ?? []).filter((x) => has(`${x.name} ${x.query}`)).slice(0, s ? 5 : 3)
      .forEach((x) => out.push({ g: 'Saved searches', t: x.name, sub: x.query, icon: 'search', run: () => { app.nav = 'mail'; app.mail.q = ''; mailGo(`search:${x.id}`); } }));
    if (s) {
      found.slice(0, 6).forEach((it) => out.push({ g: it.kind === 'task' ? 'Tasks' : 'Events', t: it.title, sub: fmtDayKey(it.date) + (it.start !== null ? ' · ' + t(it.start) : ''), icon: it.kind === 'task' ? 'task' : it.icon, sp: spaceOf(it), run: () => openItem(it.id) }));
      SET_INDEX.filter(([l]) => l.toLowerCase().includes(s)).slice(0, 5).forEach(([l, sec]) => out.push({ g: 'Settings', t: l.split(',')[0], sub: SECTION_NAME[sec], icon: 'gear', run: () => { app.section = sec; app.setq = ''; app.nav = 'settings'; } }));
    }
    return out;
  });

  $effect(() => {
    const text = q.trim(), mine = ++seq;
    if (app.palette === 'cmd') {
      if (!text) { found = []; return; }
      backend.searchItems(text).then((r) => { if (mine === seq) found = r; }).catch(() => {});
    } else {
      if (!text) { preview = null; return; }
      backend.parseQuick(text).then((p) => { if (mine === seq) preview = p; }).catch(() => {});
    }
  });

  function run(i: number) {
    const c = cmds[i], text = q.trim();
    close();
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
        <input bind:this={input} bind:value={q} oninput={() => (sel = 0)} onkeydown={key} role="combobox" aria-expanded="true" aria-controls="cmdlist" aria-activedescendant={cmds.length ? 'ci' + sel : undefined} placeholder="Search events, tasks, settings, or type a command" autocomplete="off" /></div>
      <div class="cmdlist" id="cmdlist" role="listbox">
        {#each cmds as c, i (c.g + c.t + i)}
          {#if i === 0 || cmds[i - 1].g !== c.g}<div class="cg">{c.g}</div>{/if}
          <button type="button" class="ci {c.sp ? 'sp sp-' + c.sp : ''}" role="option" id="ci{i}" aria-selected={i === sel} onclick={() => run(i)} onmousemove={() => (sel = i)}><span class="ico"><Icon name={c.icon} size={15} /></span><span class="t">{c.t}</span><small>{c.sub}</small></button>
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
      <div class="hints"><span>Try: <b>focus write RFC tomorrow 9:00 2h #work</b> · <b>task call the bank fri #life</b> · <b>Tokyo dec 3 all day</b>{#if app.settings.aiOn} · <b>lunch with Sam every other Friday at Café Luna</b> · <span class="kbd">Ctrl</span>+<span class="kbd">Enter</span> reads anything with AI{/if}</span></div>
    </div>
  {/if}
</div>
