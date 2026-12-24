<script lang="ts">
  import { tick } from 'svelte';
  import { ahead, needIn, toAsk, type Ask } from '../lib/habits';
  import Icon from '../components/Icon.svelte';
  import Tip from '../components/Tip.svelte';
  import { i18n, tr, trn, around } from '../lib/i18n.svelte';
  import Ring from '../components/Ring.svelte';
  import Companion from '../components/Companion.svelte';
  import {
    app, spaceOf, spaceName, inSpace, calById, freeToday, planTask, toggleDone, openItem, startFocus, pauseFocus, addFocus, endFocus, overdueTasks, moveToToday, settingsChanged,
    habitWeek, habitStreaks, logHabit, skipAsk, habitIn, daysTo, focusMinutesThisWeek, focusStreak, weekStartKey, newItem, loadMail, openMail, replyTo, aiRun, fail,
    celebrating, saveUi, refresh, openMenu, toast, toastMore, signInAgain, tasksOf, cheer, onlyThis, startBreak, saveItem, companionKind, companionPose, companionStage, companionColor,
  } from '../lib/state.svelte';
  import { itemMenu } from '../lib/item-menu';
  import { dateText, timeText, fmtDur, fmtT, fmtClock, fmtDayKey, parseKey, addKey } from '../lib/time';
  import type { Account, AiPlanned, Countdown, Habit, Item, Message } from '../lib/types';
  import { backend } from '../lib/backend';
  import { flip, rise, fade, check, still, SETTLE } from '../lib/motion';
  import { joinLink, joinLabel } from '../lib/mailtools';

  // ---------------- countdowns (docs/features/07-today.md)
  /** The last days of a countdown have the color of its space and a dot for each day. */
  const WEEK = 7;
  /** What the day itself says: how far its event is, when one today has its name. */
  function dayText(c: Countdown): string {
    const same = app.items.filter((i) => i.date === c.date && i.title === c.title && i.start !== null);
    const it = same.find((i) => spaceOf(i) === c.space) ?? same[0];
    if (!it || it.start === null) return tr('It’s today');
    if (it.done) return tr('Done');
    const end = it.end ?? it.start;
    if (app.now < it.start) return tr('Starts in {length}, at {time}', { length: fmtDur(it.start - app.now), time: fmtT(it.start, app.settings.h12) });
    if (app.now < end) return tr('Now, until {time}', { time: fmtT(end, app.settings.h12) });
    return tr('Ended at {time}', { time: fmtT(end, app.settings.h12) });
  }

  /** Takes an email off the card at once. Its server can take a while, and Undo waits for it. */
  function markRead(m: Message) {
    app.mail.needs = app.mail.needs.filter((x) => x.id !== m.id);
    const done = backend.mailAction([m.id], 'read').catch(fail).then(loadMail);
    toast(tr('Marked as read.'), { action: tr('Undo'), fn: () => { void done.then(() => backend.mailAction([m.id], 'unread')).then(loadMail).catch(fail); } });
  }

  // World clocks (docs/features/42-world-clock.md): the time now in each zone of Settings › Calendar.
  let clockNow = $state(Date.now());
  // Accounts whose task changes wait for a new sign-in (docs/features/21-tasks.md). Not now asks again tomorrow.
  const LATER = 'timestack-renew-later';
  let later = $state((() => { try { return localStorage.getItem(LATER) ?? ''; } catch { return ''; } })());
  const renewAsk = $derived(later === app.today ? [] : app.accounts.filter((a) => a.renew === 'tasks' && !a.error));
  let renewing = $state<string[]>([]);
  async function renewNow(a: Account) {
    if (renewing.includes(a.id)) return;
    renewing = [...renewing, a.id];
    try { await signInAgain(a); } finally { renewing = renewing.filter((x) => x !== a.id); }
  }
  function renewLater() {
    later = app.today;
    try { localStorage.setItem(LATER, app.today); } catch { /* private mode: asks again next time */ }
  }
  $effect(() => { const id = setInterval(() => (clockNow = Date.now()), 20_000); return () => clearInterval(id); });
  function clockText(zone: string): { time: string; day: string } {
    try {
      const d = new Date(clockNow);
      const time = timeText(d, { timeZone: zone, hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 });
      const there = d.toLocaleDateString('en-CA', { timeZone: zone });
      const here = d.toLocaleDateString('en-CA');
      const day = there === here ? tr('Today') : there > here ? tr('Tomorrow') : tr('Yesterday');
      return { time, day };
    } catch { return { time: '—', day: tr('Unknown time zone') }; }
  }

  const h12 = $derived(app.settings.h12);
  const t = (m: number) => fmtT(m, h12);
  const visible = (it: Item) => calById(it.calendar)?.visible !== false && inSpace(spaceOf(it)) && it.notes !== 'Held by TimeStack';
  const list = $derived(app.items.filter((it) => it.date <= app.today && (it.endDate ?? it.date) >= app.today && visible(it)));
  const timed = $derived(list.filter((it) => it.start !== null && it.end !== null).sort((a, b) => (a.start ?? 0) - (b.start ?? 0) || (a.end ?? 0) - (b.end ?? 0)));
  const allDay = $derived(list.filter((it) => it.start === null && it.kind !== 'task'));
  const tasks = $derived(list.filter((it) => it.kind === 'task'));
  // Done tasks are below the open ones. One that was just checked off is struck through in its place first.
  let fresh = $state<string[]>([]);
  const low = (x: Item) => x.done && !fresh.includes(x.id);
  const settledTasks = $derived([...tasks.filter((x) => !low(x)), ...tasks.filter(low)]);
  function checkOff(x: Item) {
    if (!x.done && !still()) {
      fresh = [...fresh, x.id];
      setTimeout(() => void settle(x.id), SETTLE);
    }
    void toggleDone(x);
  }
  async function settle(id: string) {
    const at = document.activeElement;
    fresh = fresh.filter((f) => f !== id);
    await tick();
    // A row that moves in the page loses the focus.
    if (at instanceof HTMLElement && at.isConnected && document.activeElement === document.body) at.focus({ preventScroll: true });
  }
  const done = $derived(timed.filter((it) => it.kind !== 'task' && (it.end ?? 0) <= app.now).length + tasks.filter((x) => x.done).length);
  const total = $derived(timed.filter((it) => it.kind !== 'task').length + tasks.length);
  const gaps = $derived(freeToday(timed));
  const freeMin = $derived(gaps.reduce((a, g) => a + g.to - g.from, 0));
  const next = $derived(timed.find((it) => (it.end ?? 0) > app.now));
  const greet = $derived(app.now < 720 ? tr('Good morning') : app.now < 1080 ? tr('Good afternoon') : tr('Good evening'));
  // The numbers of the summary are bold inside their sentence.
  const left = $derived(around(tr('{n} left today')));
  const free = $derived(around(tr('{n} free')));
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

  const rowKey = (r: Row) => (r.kind === 'now' ? 'now' : r.kind === 'free' ? `free|${r.to}` : r.kind === 'stack' ? `stack|${r.from}` : r.it.id);
  const rowClass = (r: Row) => (r.kind === 'now' ? 'nowrow' : r.kind === 'free' ? '' : r.kind === 'stack' ? (r.to <= app.now ? 'past' : '') : (r.it.end ?? 0) <= app.now ? 'past' : '');

  // Tasks of earlier days, at the top of the card: the latest three, or all (docs/features/21-tasks.md).
  const FEW = 3;
  const overdue = $derived(overdueTasks().filter(visible));
  let allOverdue = $state(false);
  let moved = $state(false);
  async function bringBack(list: Item[]) {
    moved = true;
    try { await moveToToday(list); } finally { moved = false; }
  }
  const canChange = (it: Item) => !calById(it.calendar)?.readOnly;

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
    return { s, planned, sofar };
  }));
  const maxH = $derived(Math.max(1, ...hours.map((h) => Math.max(h.planned, h.sofar))));
  const tasksDoneWeek = $derived(app.items.filter((it) => it.kind === 'task' && it.done && it.date >= ws && it.date <= app.today).length);
  const eventsDone = $derived(weekItems.filter((it) => it.date < app.today || (it.date === app.today && (it.end ?? 0) <= app.now)).length);

  // Closing the day (docs/features/37-progress.md): from the chosen time, what got done and the open tasks to move.
  const closeAt = $derived(app.settings.progress && /^\d{2}:\d{2}$/.test(app.settings.dayClose) ? Number(app.settings.dayClose.slice(0, 2)) * 60 + Number(app.settings.dayClose.slice(3)) : null);
  const closing = $derived(closeAt !== null && app.now >= closeAt && app.dayClosed !== app.today);
  const tomorrow = $derived(addKey(app.today, 1));
  const firstTomorrow = $derived(app.items.filter((it) => it.date === tomorrow && it.start !== null && it.kind !== 'task' && visible(it)).sort((a, b) => (a.start ?? 0) - (b.start ?? 0))[0]);
  const habitsToday = $derived(habits.filter((h) => h.done.includes(app.today)).length);
  let moving = $state(false);
  function closeDay() { app.dayClosed = app.today; saveUi(); }
  async function moveOpen() {
    moving = true;
    const n = openTasks.length;
    try {
      for (const x of openTasks) await backend.saveItem($state.snapshot({ ...x, date: tomorrow }), onlyThis(x));
      await refresh();
      toast(trn(n, 'Moved {n} task to tomorrow.', 'Moved {n} tasks to tomorrow.'));
    } catch (e) { fail(e); } finally { moving = false; }
  }

  // The ring fills: a short pulse and a word, once a day, when everything left today is done.
  let wasFull: boolean | null = null;
  let pulse = $state(false);
  let cheered = '';
  $effect(() => {
    const full = total > 0 && done === total;
    if (wasFull === false && full && cheered !== app.today) cheer();
    if (wasFull === false && full && cheered !== app.today && celebrating()) {
      cheered = app.today;
      pulse = true;
      setTimeout(() => (pulse = false), 900);
      toastMore(tr('Everything for today is done.'));
    }
    wasFull = full;
  });

  // AI (docs/features/31-ai.md)
  let question = $state('');
  let answer = $state('');
  let asking = $state(false);
  async function ask(q: string) {
    asking = true;
    try { const a = await aiRun(q.trim() ? 'ask' : 'brief', null, () => backend.aiPlans(q)); if (a) answer = a; } catch (e) { fail(e); } finally { asking = false; }
  }
  // Plan my day: the AI places open tasks in today's free time; nothing moves until Plan these.
  let plan = $state<AiPlanned[] | null>(null);
  let planning = $state(false);
  async function planDay() {
    planning = true;
    try { const p = await aiRun('plan', null, () => backend.aiDo('plan', null, '')); if (p) plan = p; } catch (e) { fail(e); } finally { planning = false; }
  }
  async function acceptPlan() {
    const list = plan ?? [];
    plan = null;
    let n = 0;
    for (const p of list) {
      const task = app.items.find((i) => i.id === p.id);
      if (task && (await saveItem({ ...task, date: app.today, start: p.start, end: p.end }, undefined, onlyThis(task)))) n++;
    }
    toast(trn(n, 'Planned {n} task into today.', 'Planned {n} tasks into today.'));
  }
  /** "3-week streak", with the best one too once it is longer (progress features on). */
  function streakText(h: Habit) {
    const s = habitStreaks(h);
    const streak = h.perWeek >= 7 ? trn(s.current, '{n}-day streak', '{n}-day streak') : trn(s.current, '{n}-week streak', '{n}-week streak');
    return app.settings.progress && s.best > s.current ? tr('{streak} · best {n}', { streak, n: s.best }) : streak;
  }
  const editHabit = (h: Habit) => { app.dialog = { kind: 'habit', habit: { ...h, done: [...h.done] } }; };
  /** "next Wed 18:30": the next session on the calendar. */
  function nextText(next: Item | undefined): string {
    if (!next) return '';
    const time = fmtT(next.start ?? 0, app.settings.h12);
    if (next.date === app.today) return ' · ' + tr('next today {time}', { time });
    if (next.date === addKey(app.today, 1)) return ' · ' + tr('next tomorrow {time}', { time });
    return ' · ' + tr('next {date} {time}', { date: fmtDayKey(next.date), time });
  }
  /** "Your 15:00 session has ended. Did you do it?": a day of a habit that is not logged. */
  function askText(a: Ask): string {
    const at = a.item?.start != null ? fmtT(a.item.start, app.settings.h12) : '';
    if (a.date === app.today) return tr('Your {time} session has ended. Did you do it?', { time: at });
    return a.item ? tr("Yesterday's {time} session is not logged.", { time: at }) : tr('Yesterday is not logged.');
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

<div class="todaypage">
  <div class="hero">
    <div style="flex:1;min-width:0">
      <div class="hi">{greet} · {app.space === 'all' ? tr('All spaces') : spaceName(app.space)}</div>
      <h2>{dateText(d, { weekday: 'long', month: 'long', day: 'numeric' })}</h2>
      <div class="sum">
        <span>{left[0]}<b>{(total - done).toLocaleString(i18n.lang)}</b>{left[1]}</span><span>{free[0]}<b>{fmtDur(freeMin)}</b>{free[1]}</span>
        {#each allDay as a (a.id)}<span>{a.title}</span>{/each}
      </div>
    </div>
    {#if companionKind()}<div class="pal"><Companion kind={companionKind() ?? 'cat'} pose={companionPose()} scale={5} stage={companionStage()} color={companionColor()} /></div>{/if}
    <div class="ring" class:pulse><Ring p={total ? done / total : 0} /><div class="lbl"><div><b>{done}/{total}</b><span>{tr('done')}</span></div></div></div>
  </div>
  <Tip id="today" style="grid-column:1/-1" text={tr('Press {key} to add an event or task in plain words, such as “lunch fri 12:30”. Press ? for every shortcut.', { key: app.settings.keys.quick })} />

  <div class="col">
    {#if closing}
      <div class="card dayclose" role="region" aria-label={tr('Close the day')} in:rise={{ y: -6 }}>
        <h3><Icon name="sun" size={15} />{tr('Close the day')}<span class="grow"></span><button class="btn ghost sm" onclick={closeDay}>{tr('Done for today')}</button></h3>
        <div class="wins">
          <div class="win"><b>{tasks.filter((x) => x.done).length}</b><span>{tr('tasks done')}</span></div>
          <div class="win"><b>{fmtDur(app.focusLog[app.today] ?? 0)}</b><span>{tr('focus time')}</span></div>
          <div class="win"><b>{habitsToday}</b><span>{trn(habitsToday, 'habit logged', 'habits logged')}</span></div>
          <div class="win"><b>{timed.filter((it) => it.kind !== 'task' && (it.end ?? 0) <= app.now).length}</b><span>{tr('events behind you')}</span></div>
        </div>
        <div class="dcfoot">
          {#if openTasks.length}<span>{trn(openTasks.length, 'One task is still open.', '{n} tasks are still open.')}</span><button class="btn sm" disabled={moving} onclick={moveOpen}>{tr('Move to tomorrow')}</button>
          {:else}<span>{tr('No open tasks left today.')}</span>{/if}
        </div>
        <p class="note">{firstTomorrow ? tr('Tomorrow starts at {time} with {title}.', { time: t(firstTomorrow.start ?? 0), title: firstTomorrow.title }) : tr('Nothing at a set time tomorrow.')}</p>
      </div>
    {/if}
    {#if next}
      {@const sp = spaceOf(next)}
      {@const mins = (next.start ?? 0) - app.now}
      <div class="next sp-{sp}">
        <div class="ico"><Icon name={next.icon} size={20} /></div>
        <div style="flex:1;min-width:160px">
          <div class="k">{(next.start ?? 0) <= app.now ? tr('Happening now') : mins < 60 ? tr('Up next · in {n} min', { n: mins }) : tr('Up next · at {time}', { time: t(next.start ?? 0) })}</div>
          <div class="t">{next.title}</div>
          <div class="w">{t(next.start ?? 0)}–{t(next.end ?? 0)} · {spaceName(sp)}{next.location ? ' · ' + next.location : ''}{next.travel && (next.start ?? 0) > app.now ? ' · ' + tr('leave at {time}', { time: t(Math.max(0, (next.start ?? 0) - next.travel)) }) : ''}</div>
        </div>
        {#if joinLink(next)}{@const j = joinLink(next) ?? ''}<button class="btn primary" title={j} onclick={() => backend.openUrl(j).catch(fail)}><Icon name="call" size={14} />{joinLabel(j)}</button>{/if}
        <button class="btn" onclick={() => openItem(next.id)}>{tr('Details')}</button>
      </div>
    {/if}

    <div class="card focuscard">
      {#if app.focus.on}
        <h3><Icon name={app.focus.rest ? 'sun' : 'focus'} size={15} />{app.focus.rest ? tr('Break') : tr('Focus')}{app.focus.label ? ' · ' + app.focus.label : ''}</h3>
        <div class="fbig"><b>{fmtClock(app.focus.left)}</b><div class="fbar"><i style="transform:scaleX({1 - app.focus.left / app.focus.total})"></i></div></div>
        <div class="facts">
          <button class="btn" onclick={pauseFocus}>{app.focus.paused ? tr('Resume') : tr('Pause')}</button>
          <button class="btn" onclick={() => addFocus(5)}>{tr('+5 minutes')}</button>
          <button class="btn ghost" onclick={endFocus}>{app.focus.rest ? tr('End the break') : tr('Stop')}</button>
        </div>
      {:else}
        <h3><Icon name="focus" size={15} />{tr('Focus timer')}<span class="grow"></span>{#if app.focusLog[app.today]}<small class="cmuted">{tr('{length} today', { length: fmtDur(app.focusLog[app.today]) })}</small>{/if}</h3>
        <div class="fset">
          <select class="ssel" bind:value={focusOn} aria-label={tr('What you will work on')}><option value="">{tr('Anything')}</option>{#each openTasks as x (x.id)}<option value={x.title}>{x.title}</option>{/each}</select>
          <div class="seg" role="group" aria-label={tr('Length')}>{#each [25, 50, 90] as m (m)}<button type="button" aria-pressed={app.settings.focusMin === m} onclick={() => { app.settings.focusMin = m; settingsChanged(); }}>{tr('{n} min', { n: m })}</button>{/each}</div>
          <button class="btn primary" onclick={() => startFocus(app.settings.focusMin, focusOn)}>{tr('Start')}</button>
        </div>
        {#if app.focus.offer}{@const n = app.focus.offer}<div class="facts"><button class="btn" onclick={() => startBreak(n)}><Icon name="sun" size={14} />{tr('{n}-minute break', { n })}</button></div>{/if}
        <p class="fnote">{tr('Keeps time for one thing; the minutes count toward your week.')}</p>
      {/if}
    </div>

    <div class="card">
      <h3><Icon name="sun" size={15} />{tr('Your day')}<span class="grow"></span><button class="btn ghost sm" onclick={() => (app.nav = 'calendar')}>{tr('Open calendar')}</button></h3>
      <div class="tl">
        {#if timed.length || gaps.length}
          <!-- Rows keep their identity: when the time line passes an item, or a stack opens or closes, rows slide to their new place. -->
          {#each rows as r (rowKey(r))}
            <div class="tl-row {rowClass(r)}" animate:flip in:rise={{ y: -6 }} out:fade={{ out: true }}>
            {#if r.kind === 'now'}
              <div class="tl-time">{t(app.now)}</div><div class="tl-rail"><i></i></div><div class="nowline"></div>
            {:else if r.kind === 'free'}
              {@const len = r.to - r.from}
              <div class="tl-time">{t(r.from)}</div><div class="tl-rail sp-free"><i></i></div>
                <div class="free"><b>{r.from <= app.now + 1 ? tr('Free until {time}', { time: t(r.to) }) : r.to >= 1320 && r.from >= 1020 ? tr('Free evening') : tr('Free {length}', { length: fmtDur(len) })}</b><span>{len >= 90 ? tr('A good stretch for deep work.') : len >= 60 ? tr('Room for one thing that matters.') : tr('A short breather.')}</span>
                  {#if r.sug}{@const sug = r.sug}<span class="grow"></span><button class="btn sm tint sp-free" onclick={() => planTask(sug, r.from)}>{tr('Plan “{title}”', { title: sug.title })}</button>{/if}
                </div>
            {:else if r.kind === 'stack'}
              {@const sp = spaceOf(r.items[0])}
              <div class="tl-time">{t(r.from)}</div><div class="tl-rail sp-{sp}"><i></i></div>
                <button class="tl-card stack sp-{sp}" onclick={() => (open = [...open, r.from])}><span class="hd"><span class="ic"><Icon name="meet" size={16} /></span><span class="meta"><span class="tt">{trn(r.items.length, 'Stack · {n} items', 'Stack · {n} items')}</span><br /><span class="ww">{t(r.from)}–{t(r.to)} · {tr('back to back')}</span></span><span class="pill" style="--c:var(--sp-{sp})">{tr('Open')}</span></span><span class="lst">{#each r.items as it (it.id)}<span>{t(it.start ?? 0)} {it.title}</span>{/each}</span></button>
            {:else}
              {@const it = r.it}{@const sp = spaceOf(it)}{@const past = (it.end ?? 0) <= app.now}
              <div class="tl-time">{t(it.start ?? 0)}</div><div class="tl-rail sp-{sp}"><i></i></div>
                <button class="tl-card sp-{sp}" oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))} onclick={() => openItem(it.id)}><span class="ic"><Icon name={past ? 'check' : it.icon} size={16} /></span><span class="meta"><span class="tt">{it.title}</span><br /><span class="ww">{t(it.start ?? 0)}–{t(it.end ?? 0)} · {spaceName(sp)}{it.location ? ' · ' + it.location : ''}</span></span>{#if r.close !== undefined}{@const c = r.close}<span class="pill" role="button" tabindex="0" style="--c:var(--sp-{sp})" onclick={(e) => { e.stopPropagation(); open = open.filter((x) => x !== c); }} onkeydown={() => {}}>{tr('Close stack')}</span>{/if}</button>
            {/if}
            </div>
          {/each}
        {:else}
          <p class="empty" style="padding:12px">{tr('Nothing scheduled in this space today.')}</p>
        {/if}
      </div>
    </div>

    {#if app.settings.clocks?.length}
      <div class="card"><h3><Icon name="globe" size={15} />{tr('World clock')}<span class="grow"></span><button class="btn ghost sm" onclick={() => { app.nav = 'settings'; app.section = 'cal-clocks'; }}>{tr('Change')}</button></h3>
        <div class="clocks">{#each app.settings.clocks as c (c.zone + c.label)}{@const v = clockText(c.zone)}<div class="clock"><b>{v.time}</b><span>{c.label || c.zone.split('/').pop()?.replace(/_/g, ' ')}</span><small>{v.day}</small></div>{/each}</div>
      </div>
    {/if}
    {#if countdowns.length || true}
      <div class="card"><h3><Icon name="snooze" size={15} />{tr('Countdowns')}<span class="grow"></span><button class="btn ghost sm" onclick={addCountdown}>{tr('Add')}</button></h3>
        {#each countdowns as c (c.id)}
          <div class="cdown sp-{c.space}" class:cd-week={c.n <= WEEK} class:cd-today={c.n === 0}>
            <div class="n">{#if c.n === 0}<Icon name="star" size={20} /><span>{tr('Today')}</span>{:else}<b>{c.n.toLocaleString(i18n.lang)}</b><span>{trn(c.n, 'day', 'days')}</span>{/if}</div>
            <div class="tx"><b>{c.title}</b><span>{c.n === 0 ? `${dayText(c)} · ${spaceName(c.space)}` : `${c.n === 1 ? tr('Tomorrow') : fmtDayKey(c.date)} · ${spaceName(c.space)}`}</span>
              {#if c.n <= WEEK}<span class="hdots" aria-hidden="true">{#each Array.from({ length: WEEK }, (_, i) => i) as i (i)}<i class={i < WEEK - c.n ? 'on' : ''}></i>{/each}</span>{/if}</div>
            <button class="btn ghost sm" onclick={() => (app.dialog = { kind: 'countdown', countdown: { ...c } })}>{tr('Edit')}</button></div>
        {:else}<p class="empty" style="padding:12px">{tr('Count down to a trip, a launch or a deadline.')}</p>{/each}
      </div>
    {/if}
  </div>

  <div class="col">
    <div class="card">
      <h3><Icon name="task" size={15} />{tr('Tasks for today')}<span class="grow"></span><button class="btn ghost sm" onclick={() => (app.nav = 'tasks')}>{tr('All tasks')}</button>{#if app.settings.aiOn && openTasks.some((x) => x.start === null)}<button class="btn ghost sm" disabled={planning} onclick={planDay}><Icon name="spark" size={13} />{planning ? tr('Planning…') : tr('Plan my day')}</button>{/if}<small style="font-weight:600;color:var(--faint)">{tr('{done} of {total}', { done: tasks.filter((x) => x.done).length, total: tasks.length })}</small></h3>
      {#each renewAsk as a (a.id)}
        <div class="hask top" role="status" in:rise><span>{tr('Sign in to {account} again so the changes you make to tasks reach {service}. Until then, they wait on this PC.', { account: a.user || a.name, service: tasksOf(a) })}</span>
          <button class="btn primary sm" disabled={renewing.includes(a.id)} aria-label={tr('Sign in again: {name}', { name: a.user || a.name })} onclick={() => renewNow(a)}>{renewing.includes(a.id) ? tr('Signing in…') : tr('Sign in again')}</button>
          <button class="btn ghost sm" aria-label={tr('Not now: {name}', { name: a.user || a.name })} onclick={renewLater}>{tr('Not now')}</button></div>
      {/each}
      {#if overdue.length}
        <div class="late" role="group" aria-label={tr('Overdue')}>
          <div class="lateh"><b>{tr('Overdue')}</b><small>{overdue.length.toLocaleString(i18n.lang)}</small><span class="grow"></span>{#if overdue.filter(canChange).length > 1}<button class="btn ghost sm" disabled={moved} onclick={() => bringBack(overdue.filter(canChange))}>{tr('Move all to today')}</button>{/if}</div>
          {#each allOverdue ? overdue : overdue.slice(0, FEW) as x (x.id)}
            <div class="laterow" animate:flip out:fade={{ out: true }}><button class="task sp-{spaceOf(x)}" aria-pressed="false" oncontextmenu={(e) => openMenu(e, x.title, itemMenu(x))} onclick={() => toggleDone(x, true)}><span class="box"></span><span class="tt">{x.title}</span><small>{fmtDayKey(x.date)}</small></button>{#if canChange(x)}<button class="btn ghost sm" disabled={moved} aria-label={tr('Move to today: {title}', { title: x.title })} onclick={() => bringBack([x])}>{tr('Move to today')}</button>{/if}</div>
          {/each}
          {#if overdue.length > FEW}<button class="btn ghost sm more" aria-expanded={allOverdue} onclick={() => (allOverdue = !allOverdue)}>{allOverdue ? tr('Show fewer') : tr('Show all {n}', { n: overdue.length })}</button>{/if}
        </div>
      {/if}
      {#each settledTasks as x (x.id)}
        <button class="task sp-{spaceOf(x)} {x.done ? 'done' : ''}" aria-pressed={x.done} animate:flip oncontextmenu={(e) => openMenu(e, x.title, itemMenu(x))} onclick={() => checkOff(x)}><span class="box">{#if x.done}<span class="mark" in:check><Icon name="check" size={12} /></span>{/if}</span><span class="tt"><span data-strike>{x.title}</span></span><small>{x.start !== null ? t(x.start) : x.fromEmail ? tr('from email') : x.estimate ? fmtDur(x.estimate) : ''}</small></button>
      {:else}<p class="empty" style="padding:12px">{tr('Nothing due in this space today. Press {key} and type “task …”.', { key: app.settings.keys.quick })}</p>{/each}
      {#if plan}
        <div class="aiplan" role="region" aria-label={tr('Suggested plan')} in:rise={{ y: -6 }}>
          {#each plan as p (p.id)}<div class="prow"><b>{t(p.start)}–{t(p.end)}</b><span>{p.title}</span></div>{/each}
          <div class="pacts"><button class="btn primary sm" onclick={acceptPlan}>{tr('Plan these')}</button><button class="btn ghost sm" onclick={() => (plan = null)}>{tr('Not now')}</button><span class="grow"></span><small class="aifoot">{tr('Suggested by AI. Nothing moves until you choose Plan these.')}</small></div>
        </div>
      {/if}
    </div>

    <div class="card"><h3><Icon name="repeat" size={15} />{tr('Habits')}<span class="grow"></span><button class="btn ghost sm" onclick={addHabit}>{tr('New habit')}</button></h3>
      {#each habits as h (h.id)}
        {@const n = habitWeek(h)}{@const daily = h.perWeek >= 7}{@const today = h.done.includes(app.today)}
        {@const ask = toAsk(habitIn(h, app.items), (k) => app.habitSkips.includes(k))}
        {#if daily}
          <div class="habit sp-{h.space}"><button class="hbox" aria-pressed={today} aria-label={tr('Done today: {title}', { title: h.title })} title={today ? tr('Done today. Click to take it back.') : tr('Mark as done today')} onclick={() => logHabit(h)}>{#if today}<span class="mark" in:check><Icon name="check" size={12} /></span>{/if}</button><div class="hn"><b>{h.title}</b><span>{tr('Every day')} · {streakText(h)}</span></div><button class="btn ghost sm" aria-label={tr('Edit {title}', { title: h.title })} onclick={() => editHabit(h)}>{tr('Edit')}</button></div>
        {:else}
          {@const coming = ahead(habitIn(h, app.items))}
          <div class="habit sp-{h.space}"><button class="hbox" aria-pressed={today} aria-label={tr('Log {title} today', { title: h.title })} title={today ? tr('Done today. Click to take it back.') : tr('Mark as done today')} onclick={() => logHabit(h)}>{#if today}<span class="mark" in:check><Icon name="check" size={12} /></span>{/if}</button>
            <div class="hn"><b>{h.title}</b><span><span class="hdots">{#each Array.from({ length: h.perWeek }, (_, i) => i) as i (i)}<i class={i < n ? 'on' : ''}></i>{/each}</span>{tr('{n} of {total} this week', { n, total: h.perWeek })} · {streakText(h)}{nextText(coming[0])}</span></div>
            <span class="hbtns"><button class="btn ghost sm" aria-label={tr('Edit {title}', { title: h.title })} onclick={() => editHabit(h)}>{tr('Edit')}</button>{#if n >= h.perWeek}<small class="cmuted">{tr('Done this week')}</small>{:else}<button class="btn sm" onclick={() => (app.dialog = { kind: 'plan', habit: h })}>{needIn(h, coming, weekStartKey(app.today)) ? tr('Plan') : tr('Planned')}</button>{/if}</span></div>
        {/if}
        {#if ask}
          <div class="hask sp-{h.space}" role="status" in:rise><span>{askText(ask)}</span>
            <button class="btn primary sm" aria-label={ask.date === app.today ? tr('Done: {title}', { title: h.title }) : tr('Log yesterday: {title}', { title: h.title })} onclick={() => logHabit(h, ask.date)}>{ask.date === app.today ? tr('Done') : tr('Log yesterday')}</button>
            <button class="btn ghost sm" aria-label={ask.date === app.today ? tr('Not today: {title}', { title: h.title }) : tr('Skip: {title}', { title: h.title })} onclick={() => skipAsk(ask.key)}>{ask.date === app.today ? tr('Not today') : tr('Skip')}</button></div>
        {/if}
      {:else}<p class="empty" style="padding:12px">{tr('“Gym 3 times a week”: name it, and TimeStack finds the time.')}</p>{/each}
    </div>

    <div class="card"><h3><Icon name="mail" size={15} />{tr('Email that needs you')}<span class="grow"></span><button class="btn ghost sm" onclick={() => (app.nav = 'mail')}>{tr('Open mail')}</button></h3>
      {#each app.mail.needs as m (m.id)}
        {@const a = app.accounts.find((x) => x.id === m.account)}
        <div class="fe"><div class="row1"><span class="dot {a?.space ? 'sp-' + a.space : ''}"></span><b>{m.from.name || m.from.address}</b><span>{a?.name}</span></div><div class="s">{m.subject}</div>
          <div class="acts"><button class="btn sm ghost" onclick={() => { app.nav = 'mail'; app.mail.folder = 'inbox'; app.mail.acct = null; void loadMail().then(() => openMail(m.id)).catch(fail); }}>{tr('Open')}</button>{#if m.needsReply}<button class="btn sm ghost" onclick={() => { void openMail(m.id).then(() => replyTo(m, 'reply')); }}>{tr('Reply')}</button>{/if}<button class="btn sm ghost" onclick={() => markRead(m)}>{tr('Mark as read')}</button></div></div>
      {:else}<p class="empty" style="padding:12px">{app.accounts.some((a) => a.mail) ? tr('All caught up.') : tr('No mailbox yet. Unread email that needs you shows here once one is connected.')}</p>{/each}
    </div>

    <div class="card">
      <h3><Icon name="focus" size={15} />{tr('This week')}</h3>
      <div class="pa"><div class="pkey"><span><i class="pl"></i>{tr('Planned')}</span><span><i class="ac"></i>{tr('Done so far')}</span></div>
          {#each hours.filter((h) => h.planned) as h (h.s.id)}<div class="row sp-{h.s.id}"><span><span class="dot"></span> {h.s.name}</span><span class="bars"><i class="pl" style="width:{(100 * h.planned) / maxH}%"></i><i class="ac" style="width:{(100 * h.sofar) / maxH}%"></i></span><small>{tr('{done} of {total}', { done: fmtDur(h.sofar * 60), total: fmtDur(h.planned * 60) })}</small></div>{/each}
          {#if !hours.some((h) => h.planned)}<p class="empty" style="padding:12px">{tr('Nothing planned this week yet.')}</p>{/if}
          <p class="note">{tr('Done so far counts events that have ended.')}</p></div>
    </div>

    {#if app.settings.aiOn}
      <div class="card aiask"><h3><Icon name="spark" size={15} />{tr('Ask about your plans')}</h3>
        <form class="askrow" onsubmit={(e) => { e.preventDefault(); void ask(question); }}>
          <input class="sinput" aria-label={tr('Question about your plans')} placeholder={tr('When am I free on Thursday?')} bind:value={question} />
          <button class="btn" disabled={asking || !question.trim()}>{tr('Ask')}</button>
          <button type="button" class="btn ghost" disabled={asking} onclick={() => ask('')}>{tr('Write my brief')}</button>
        </form>
        {#if answer}<p class="answer" role="status">{answer}</p><small class="aifoot">{tr('Written by AI from your calendar and tasks.')}</small>{/if}
      </div>
    {/if}
    <div class="card"><h3><Icon name="star" size={15} />{tr('Wins this week')}</h3>
      <div class="wins">
        <div class="win"><b>{tasksDoneWeek}</b><span>{tr('tasks done')}</span></div>
        <div class="win"><b>{fmtDur(focusMinutesThisWeek())}</b><span>{tr('focus time')}</span></div>
        <div class="win"><b>{trn(focusStreak(), '{n} day', '{n} days')}</b><span>{tr('focus streak')}</span></div>
        <div class="win"><b>{eventsDone}</b><span>{tr('events behind you')}</span></div>
      </div>
    </div>
  </div>
</div>

<style>
  .clocks{display:grid; grid-template-columns:repeat(auto-fill, minmax(120px, 1fr)); gap:8px; padding:4px 2px}
  .clock{display:flex; flex-direction:column; gap:1px; padding:8px 10px; border:1px solid var(--line); border-radius:8px}
  .clock b{font-size:20px; font-weight:600; font-variant-numeric:tabular-nums}
  .clock span{font-size:13px; color:var(--fg)}
  .clock small{font-size:12px; color:var(--faint)}
</style>
