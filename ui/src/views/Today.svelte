<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import Ring from '../components/Ring.svelte';
  import {
    app, spaceOf, spaceName, inSpace, calById, freeToday, planTask, toggleDone, openItem, startFocus, endFocus, settingsChanged,
    habitWeek, habitStreak, logHabit, planHabit, daysTo, focusMinutesThisWeek, focusStreak, weekStartKey, newItem, loadMail, openMail, replyTo, aiRun, fail,
  } from '../lib/state.svelte';
  import { DOWL, MONL, fmtDur, fmtT, fmtClock, fmtDayKey, parseKey, addKey } from '../lib/time';
  import type { Item } from '../lib/types';
  import { backend } from '../lib/backend';

  const h12 = $derived(app.settings.h12);
  const t = (m: number) => fmtT(m, h12);
  const visible = (it: Item) => calById(it.calendar)?.visible !== false && inSpace(spaceOf(it)) && it.notes !== 'Held by TimeStack';
  const list = $derived(app.items.filter((it) => it.date <= app.today && (it.endDate ?? it.date) >= app.today && visible(it)));
  const timed = $derived(list.filter((it) => it.start !== null && it.end !== null).sort((a, b) => (a.start ?? 0) - (b.start ?? 0) || (a.end ?? 0) - (b.end ?? 0)));
  const allDay = $derived(list.filter((it) => it.start === null && it.kind !== 'task'));
  const tasks = $derived(list.filter((it) => it.kind === 'task'));
  const done = $derived(timed.filter((it) => it.kind !== 'task' && (it.end ?? 0) <= app.now).length + tasks.filter((x) => x.done).length);
  const total = $derived(timed.filter((it) => it.kind !== 'task').length + tasks.length);
  const gaps = $derived(freeToday(timed));
  const freeMin = $derived(gaps.reduce((a, g) => a + g.to - g.from, 0));
  const next = $derived(timed.find((it) => (it.end ?? 0) > app.now));
  const greet = $derived(app.now < 720 ? 'Good morning' : app.now < 1080 ? 'Good afternoon' : 'Good evening');
  const d = $derived(parseKey(app.today));

  type Row = { kind: 'now' } | { kind: 'free'; from: number; to: number; sug?: Item } | { kind: 'stack'; from: number; to: number; items: Item[] } | { kind: 'item'; it: Item; close?: number };
  let open = $state<number[]>([]);
  const rows = $derived.by(() => {
    const groups: { from: number; to: number; items: Item[] }[] = [];
    for (const it of timed) {
      const g = groups[groups.length - 1];
      if (g && (it.start ?? 0) < g.to) { g.items.push(it); g.to = Math.max(g.to, it.end ?? 0); } else groups.push({ from: it.start ?? 0, to: it.end ?? 0, items: [it] });
    }
    const evs: { at: number; row: Row[] }[] = [];
    for (const g of groups) {
      if (g.items.length > 1 && !open.includes(g.from)) evs.push({ at: g.from, row: [{ kind: 'stack', ...g }] });
      else evs.push({ at: g.from, row: g.items.map((it, i) => ({ kind: 'item', it, close: i === 0 && g.items.length > 1 ? g.from : undefined }) as Row) });
    }
    const work = (from: number) => from < 1080 && d.getDay() >= 1 && d.getDay() <= 5;
    for (const f of gaps) {
      const len = f.to - f.from;
      const sug = tasks.find((x) => !x.done && x.start === null && (x.estimate ?? 0) > 0 && (x.estimate ?? 0) <= len && (work(f.from) ? spaceOf(x) === 'work' : spaceOf(x) !== 'work'))
        ?? tasks.find((x) => !x.done && x.start === null && (x.estimate ?? 0) > 0 && (x.estimate ?? 0) <= len);
      evs.push({ at: f.from + 0.01, row: [{ kind: 'free', from: f.from, to: f.to, sug }] });
    }
    evs.push({ at: app.now - 0.01, row: [{ kind: 'now' }] });
    return evs.sort((a, b) => a.at - b.at).flatMap((e) => e.row);
  });

  // focus card
  const openTasks = $derived(tasks.filter((x) => !x.done));
  let focusOn = $state('');
  // habits, countdowns, balance
  const habits = $derived(app.habits.filter((h) => inSpace(h.space)));
  const countdowns = $derived(app.countdowns.filter((c) => inSpace(c.space)).map((c) => ({ ...c, n: daysTo(c.date) })).filter((c) => c.n >= 0));
  const ws = $derived(weekStartKey(app.today));
  const weekItems = $derived(app.items.filter((it) => it.date >= ws && it.date < addKey(ws, 7) && it.start !== null && it.kind !== 'task'));
  const hours = $derived(app.spaces.map((s) => {
    const mine = weekItems.filter((it) => spaceOf(it) === s.id);
    const planned = mine.reduce((a, it) => a + ((it.end ?? 0) - (it.start ?? 0)), 0) / 60;
    const sofar = mine.filter((it) => it.date < app.today || (it.date === app.today && (it.end ?? 0) <= app.now)).reduce((a, it) => a + ((it.end ?? 0) - (it.start ?? 0)), 0) / 60;
    return { s, planned, sofar, goal: s.goalHours ?? 0 };
  }));
  const maxH = $derived(Math.max(1, ...hours.map((h) => Math.max(h.planned, h.sofar))));
  const tasksDoneWeek = $derived(app.items.filter((it) => it.kind === 'task' && it.done && it.date >= ws && it.date <= app.today).length);
  const eventsDone = $derived(weekItems.filter((it) => it.date < app.today || (it.date === app.today && (it.end ?? 0) <= app.now)).length);

  // AI (docs/features/31-ai.md)
  let question = $state('');
  let answer = $state('');
  let asking = $state(false);
  async function ask(q: string) {
    asking = true;
    try { const a = await aiRun(q.trim() ? 'ask' : 'brief', null, () => backend.aiPlans(q)); if (a) answer = a; } catch (e) { fail(e); } finally { asking = false; }
  }
  async function addHabit() {
    const id = (await newItem({})).id;
    app.dialog = { kind: 'habit', habit: { id, title: '', space: app.space !== 'all' ? app.space : (app.spaces[0]?.id ?? ''), perWeek: 3, minutes: 30, done: [] } };
  }
  async function addCountdown() {
    const id = (await newItem({})).id;
    app.dialog = { kind: 'countdown', countdown: { id, title: '', date: addKey(app.today, 14), space: app.space !== 'all' ? app.space : (app.spaces[0]?.id ?? '') } };
  }
</script>

<div class="today">
  <div class="hero">
    <div style="flex:1;min-width:0">
      <div class="hi">{greet} · {app.space === 'all' ? 'All spaces' : spaceName(app.space)}</div>
      <h2>{DOWL[d.getDay()]}, {MONL[d.getMonth()]} {d.getDate()}</h2>
      <div class="sum">
        <span><b>{total - done}</b> left today</span><span><b>{fmtDur(freeMin)}</b> free</span>
        {#each allDay as a (a.id)}<span>{a.title}</span>{/each}
      </div>
    </div>
    <div class="ring"><Ring p={total ? done / total : 0} /><div class="lbl"><div><b>{done}/{total}</b><span>done</span></div></div></div>
  </div>

  <div class="col">
    {#if next}
      {@const sp = spaceOf(next)}
      {@const mins = (next.start ?? 0) - app.now}
      <div class="next sp-{sp}">
        <div class="ico"><Icon name={next.icon} size={20} /></div>
        <div style="flex:1;min-width:160px">
          <div class="k">{(next.start ?? 0) <= app.now ? 'Happening now' : mins < 60 ? `Up next · in ${mins} min` : `Up next · at ${t(next.start ?? 0)}`}</div>
          <div class="t">{next.title}</div>
          <div class="w">{t(next.start ?? 0)}–{t(next.end ?? 0)} · {spaceName(sp)}{next.location ? ' · ' + next.location : ''}</div>
        </div>
        <button class="btn" onclick={() => openItem(next.id)}>Details</button>
      </div>
    {/if}

    <div class="card focuscard">
      {#if app.focus.on}
        <h3><Icon name="focus" size={15} />Focus{app.focus.label ? ' · ' + app.focus.label : ''}</h3>
        <div class="fbig"><b>{fmtClock(app.focus.left)}</b><div class="fbar"><i style="width:{100 * (1 - app.focus.left / app.focus.total)}%"></i></div></div>
        <div class="facts">
          <button class="btn" onclick={() => (app.focus.paused = !app.focus.paused)}>{app.focus.paused ? 'Resume' : 'Pause'}</button>
          <button class="btn" onclick={() => { app.focus.left += 300; app.focus.total += 300; }}>+5 minutes</button>
          <button class="btn ghost" onclick={() => endFocus(false)}>Stop</button>
        </div>
      {:else}
        <h3><Icon name="focus" size={15} />Focus timer<span class="grow"></span>{#if app.focusLog[app.today]}<small class="cmuted">{fmtDur(app.focusLog[app.today])} today</small>{/if}</h3>
        <div class="fset">
          <select class="ssel" bind:value={focusOn} aria-label="What you will work on"><option value="">Anything</option>{#each openTasks as x (x.id)}<option value={x.title}>{x.title}</option>{/each}</select>
          <div class="seg" role="group" aria-label="Length">{#each [25, 50, 90] as m (m)}<button type="button" aria-pressed={app.settings.focusMin === m} onclick={() => { app.settings.focusMin = m; settingsChanged(); }}>{m} min</button>{/each}</div>
          <button class="btn primary" onclick={() => startFocus(app.settings.focusMin, focusOn)}>Start</button>
        </div>
        <p class="fnote">Keeps time for one thing; the minutes count toward your week.</p>
      {/if}
    </div>

    <div class="card">
      <h3><Icon name="sun" size={15} />Your day<span class="grow"></span><button class="btn ghost sm" onclick={() => (app.nav = 'calendar')}>Open calendar</button></h3>
      <div class="tl">
        {#if timed.length || gaps.length}
          {#each rows as r, i (i)}
            {#if r.kind === 'now'}
              <div class="tl-row nowrow"><div class="tl-time">{t(app.now)}</div><div class="tl-rail"><i></i></div><div class="nowline"></div></div>
            {:else if r.kind === 'free'}
              {@const len = r.to - r.from}
              <div class="tl-row"><div class="tl-time">{t(r.from)}</div><div class="tl-rail sp-free"><i></i></div>
                <div class="free"><b>{r.from <= app.now + 1 ? `Free until ${t(r.to)}` : r.to >= 1320 && r.from >= 1020 ? 'Free evening' : `Free ${fmtDur(len)}`}</b><span>{len >= 90 ? 'A good stretch for deep work.' : len >= 60 ? 'Room for one thing that matters.' : 'A short breather.'}</span>
                  {#if r.sug}{@const sug = r.sug}<span class="grow"></span><button class="btn sm tint sp-free" onclick={() => planTask(sug, r.from)}>Plan “{sug.title}”</button>{/if}
                </div></div>
            {:else if r.kind === 'stack'}
              {@const sp = spaceOf(r.items[0])}
              <div class="tl-row {r.to <= app.now ? 'past' : ''}"><div class="tl-time">{t(r.from)}</div><div class="tl-rail sp-{sp}"><i></i></div>
                <button class="tl-card stack sp-{sp}" onclick={() => (open = [...open, r.from])}><span class="hd"><span class="ic"><Icon name="meet" size={16} /></span><span class="meta"><span class="tt">Stack · {r.items.length} items</span><br /><span class="ww">{t(r.from)}–{t(r.to)} · back to back</span></span><span class="pill" style="--c:var(--sp-{sp})">Open</span></span><span class="lst">{#each r.items as it (it.id)}<span>{t(it.start ?? 0)} {it.title}</span>{/each}</span></button></div>
            {:else}
              {@const it = r.it}{@const sp = spaceOf(it)}{@const past = (it.end ?? 0) <= app.now}
              <div class="tl-row {past ? 'past' : ''}"><div class="tl-time">{t(it.start ?? 0)}</div><div class="tl-rail sp-{sp}"><i></i></div>
                <button class="tl-card sp-{sp}" onclick={() => openItem(it.id)}><span class="ic"><Icon name={past ? 'check' : it.icon} size={16} /></span><span class="meta"><span class="tt">{it.title}</span><br /><span class="ww">{t(it.start ?? 0)}–{t(it.end ?? 0)} · {spaceName(sp)}{it.location ? ' · ' + it.location : ''}</span></span>{#if r.close !== undefined}{@const c = r.close}<span class="pill" role="button" tabindex="0" style="--c:var(--sp-{sp})" onclick={(e) => { e.stopPropagation(); open = open.filter((x) => x !== c); }} onkeydown={() => {}}>Close stack</span>{/if}</button></div>
            {/if}
          {/each}
        {:else}
          <p class="empty" style="padding:12px">Nothing scheduled in this space today.</p>
        {/if}
      </div>
    </div>

    {#if countdowns.length || true}
      <div class="card"><h3><Icon name="snooze" size={15} />Countdowns<span class="grow"></span><button class="btn ghost sm" onclick={addCountdown}>Add</button></h3>
        {#each countdowns as c (c.id)}
          <div class="cdown sp-{c.space}"><div class="n"><b>{c.n === 0 ? 'Today' : c.n}</b><span>{c.n === 0 ? '' : c.n === 1 ? 'day' : 'days'}</span></div><div class="tx"><b>{c.title}</b><span>{fmtDayKey(c.date)} · {spaceName(c.space)}</span></div>
            <button class="btn ghost sm" onclick={() => (app.dialog = { kind: 'countdown', countdown: { ...c } })}>Edit</button></div>
        {:else}<p class="empty" style="padding:12px">Count down to a trip, a launch or a deadline.</p>{/each}
      </div>
    {/if}
  </div>

  <div class="col">
    <div class="card">
      <h3><Icon name="task" size={15} />Tasks for today<span class="grow"></span><small style="font-weight:600;color:var(--faint)">{tasks.filter((x) => x.done).length} of {tasks.length}</small></h3>
      {#each tasks as x (x.id)}
        <button class="task sp-{spaceOf(x)} {x.done ? 'done' : ''}" aria-pressed={x.done} onclick={() => toggleDone(x)}><span class="box">{#if x.done}<Icon name="check" size={12} />{/if}</span><span class="tt">{x.title}</span><small>{x.start !== null ? t(x.start) : x.fromEmail ? 'from email' : x.estimate ? fmtDur(x.estimate) : ''}</small></button>
      {:else}<p class="empty" style="padding:12px">Nothing due in this space today. Press {app.settings.keys.quick} and type “task …”.</p>{/each}
    </div>

    <div class="card"><h3><Icon name="repeat" size={15} />Habits<span class="grow"></span><button class="btn ghost sm" onclick={addHabit}>New habit</button></h3>
      {#each habits as h (h.id)}
        {@const n = habitWeek(h)}{@const daily = h.perWeek >= 7}{@const today = h.done.includes(app.today)}
        {#if daily}
          <div class="habit sp-{h.space}"><button class="hbox" aria-pressed={today} aria-label="Done today: {h.title}" onclick={() => logHabit(h)}>{#if today}<Icon name="check" size={12} />{/if}</button><div class="hn"><b>{h.title}</b><span>Every day · {habitStreak(h)}-day streak</span></div><button class="btn ghost sm" onclick={() => (app.dialog = { kind: 'habit', habit: { ...h, done: [...h.done] } })}>Edit</button></div>
        {:else}
          <div class="habit sp-{h.space}"><button class="hbox" aria-pressed={today} aria-label="Log {h.title} today" onclick={() => logHabit(h)}>{#if today}<Icon name="check" size={12} />{/if}</button>
            <div class="hn"><b>{h.title}</b><span><span class="hdots">{#each Array.from({ length: h.perWeek }, (_, i) => i) as i (i)}<i class={i < n ? 'on' : ''}></i>{/each}</span>{n} of {h.perWeek} this week · {habitStreak(h)}-week streak</span></div>
            {#if n >= h.perWeek}<small class="cmuted">Done this week</small>{:else}<button class="btn sm" onclick={() => planHabit(h)}>Plan</button>{/if}</div>
        {/if}
      {:else}<p class="empty" style="padding:12px">“Gym 3 times a week”: name it, and TimeStack finds the time.</p>{/each}
    </div>

    <div class="card"><h3><Icon name="mail" size={15} />Email that needs you<span class="grow"></span><button class="btn ghost sm" onclick={() => (app.nav = 'mail')}>Open mail</button></h3>
      {#each app.mail.needs as m (m.id)}
        {@const a = app.accounts.find((x) => x.id === m.account)}
        <div class="fe"><div class="row1"><span class="dot {a?.space ? 'sp-' + a.space : ''}"></span><b>{m.from.name || m.from.address}</b><span>{a?.name}</span></div><div class="s">{m.subject}</div>
          <div class="acts"><button class="btn sm ghost" onclick={() => { app.nav = 'mail'; app.mail.folder = 'inbox'; void loadMail().then(() => openMail(m.id)); }}>Read</button>{#if m.needsReply}<button class="btn sm ghost" onclick={() => { void openMail(m.id).then(() => replyTo(m, 'reply')); }}>Reply</button>{/if}</div></div>
      {:else}<p class="empty" style="padding:12px">{app.accounts.some((a) => a.mail) ? 'All caught up.' : 'No mailbox yet. Email that needs a reply shows here once one is connected.'}</p>{/each}
    </div>

    <div class="card">
      <h3><Icon name="focus" size={15} />This week<span class="grow"></span>
        <div class="seg sm" role="group" aria-label="Show">{#each [['goals', 'Goals'], ['actual', 'Planned and done']] as [k, l] (k)}<button type="button" aria-pressed={app.settings.balTab === k} onclick={() => { app.settings.balTab = k as 'goals' | 'actual'; settingsChanged(); }}>{l}</button>{/each}</div></h3>
      {#if app.settings.balTab !== 'actual'}
        <div class="balance">
          <svg width="116" height="116" viewBox="0 0 116 116" aria-hidden="true">
            {#each hours.slice(0, 4) as h, i (h.s.id)}
              {@const r = 50 - i * 13}{@const c = 2 * Math.PI * r}{@const p = h.goal ? Math.min(h.planned / h.goal, 1) : 0}
              <circle cx="58" cy="58" {r} fill="none" style="stroke:var(--sunken)" stroke-width="9" />
              <circle cx="58" cy="58" {r} fill="none" style="stroke:var(--sp-{h.s.id})" stroke-width="9" stroke-linecap="round" stroke-dasharray={c} stroke-dashoffset={c * (1 - p)} transform="rotate(-90 58 58)" />
            {/each}
          </svg>
          <ul>{#each hours as h (h.s.id)}<li><span class="dot sp-{h.s.id}"></span>{h.s.name}<b>{Math.round(h.planned)} h {#if h.goal}<small>/ {h.goal} h</small>{/if}</b></li>{/each}</ul>
        </div>
      {:else}
        <div class="pa"><div class="pkey"><span><i class="pl"></i>Planned</span><span><i class="ac"></i>Done so far</span></div>
          {#each hours.filter((h) => h.planned) as h (h.s.id)}<div class="row sp-{h.s.id}"><span><span class="dot"></span> {h.s.name}</span><span class="bars"><i class="pl" style="width:{(100 * h.planned) / maxH}%"></i><i class="ac" style="width:{(100 * h.sofar) / maxH}%"></i></span><small>{fmtDur(h.sofar * 60)} of {fmtDur(h.planned * 60)}</small></div>{/each}
          <p class="note">Done so far counts events that have ended. Goals are set per space under Settings › Spaces.</p></div>
      {/if}
    </div>

    {#if app.settings.aiOn}
      <div class="card aiask"><h3><Icon name="spark" size={15} />Ask about your plans</h3>
        <form class="askrow" onsubmit={(e) => { e.preventDefault(); void ask(question); }}>
          <input class="sinput" aria-label="Question about your plans" placeholder="When am I free on Thursday?" bind:value={question} />
          <button class="btn" disabled={asking || !question.trim()}>Ask</button>
          <button type="button" class="btn ghost" disabled={asking} onclick={() => ask('')}>Write my brief</button>
        </form>
        {#if answer}<p class="answer" role="status">{answer}</p><small class="aifoot">Written by AI from your calendar and tasks.</small>{/if}
      </div>
    {/if}
    <div class="card"><h3><Icon name="star" size={15} />Wins this week</h3>
      <div class="wins">
        <div class="win"><b>{tasksDoneWeek}</b><span>tasks done</span></div>
        <div class="win"><b>{fmtDur(focusMinutesThisWeek())}</b><span>focus time</span></div>
        <div class="win"><b>{focusStreak()} {focusStreak() === 1 ? 'day' : 'days'}</b><span>focus streak</span></div>
        <div class="win"><b>{eventsDone}</b><span>events behind you</span></div>
      </div>
    </div>
  </div>
</div>
