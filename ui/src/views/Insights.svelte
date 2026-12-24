<script lang="ts">
  // Insights: one week's hours per space, planned and done, focus,
  // meeting load, tasks, habits and a short review.
  // Feature docs: docs/features/27-insights.md; records, milestones and the mosaic: docs/features/37-progress.md
  import Icon from '../components/Icon.svelte';
  import { app, spaceOf, weekStartKey, inRange, overdueTasks, moveToToday, restDays, progressIn, fmtUnit, spaceById, aiRun, fail } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { addKey, parseKey, fmtDur, dateText, dowLong, dowNarrow, fmtDay } from '../lib/time';
  import { tr, trn } from '../lib/i18n.svelte';
  import { weekInsights } from '../lib/insights';
  import type { Item } from '../lib/types';
  import Trends from '../components/Trends.svelte';
  import { records, milestones, tilesByDay, daySpace, GROUP_NAME, type Group, type Milestone, type Tile } from '../lib/progress';

  // The week shown changes once its items are read: those near today are, an older week is asked for,
  // so its figures are never the zeros of a week not read yet.
  let offset = $state(0);
  const thisWeek = $derived(weekStartKey(app.today));
  let week = $state<{ ws: string; items: Item[] | null }>({ ws: weekStartKey(app.today), items: null });
  let weekSeq = 0;
  $effect(() => {
    const ws = addKey(thisWeek, offset * 7), end = addKey(ws, 6), mine = ++weekSeq;
    // Read again after a change here or a sync.
    void app.items;
    if (inRange(ws, end)) { week = { ws, items: null }; return; }
    backend.itemsBetween(ws, end).then((items) => { if (mine === weekSeq) week = { ws, items }; }).catch((e: unknown) => { if (mine === weekSeq) fail(e); });
  });
  const ws = $derived(week.ws);
  const w = $derived(weekInsights({ items: week.items ?? app.items, overdue: overdueTasks(), spaces: app.spaces, habits: app.habits, focusLog: app.focusLog, spaceOf, weekStart: ws, today: app.today, now: app.now, rest: restDays() }));
  const label = (k: string) => dateText(parseKey(k), { month: 'short', day: 'numeric' });
  const hrs = (min: number) => (min ? fmtDur(min) : tr('{h} h', { h: 0 }));
  const maxSpace = $derived(Math.max(60, ...w.spaces.map((s) => s.planned)));
  const maxFocus = $derived(Math.max(30, ...w.focusByDay));
  const maxMeet = $derived(Math.max(60, ...w.meetings.byDay));
  const plannedAll = $derived(w.spaces.reduce((a, s) => a + s.planned, 0));
  const review = $derived.by(() => {
    const out: string[] = [];
    for (const s of w.spaces.filter((s) => s.planned)) out.push(tr('{space}: {planned} planned, {done} done.', { space: s.name, planned: hrs(s.planned), done: hrs(s.done) }));
    out.push(trn(w.tasks.done, '{n} task done; {overdue} overdue.', '{n} tasks done; {overdue} overdue.', { overdue: w.tasks.overdue.length }));
    if (w.meetings.count) out.push(plannedAll
      ? trn(w.meetings.count, '{n} meeting took {length}, {share}% of planned time.', '{n} meetings took {length}, {share}% of planned time.', { length: hrs(w.meetings.minutes), share: Math.round((100 * w.meetings.minutes) / plannedAll) })
      : trn(w.meetings.count, '{n} meeting took {length}.', '{n} meetings took {length}.', { length: hrs(w.meetings.minutes) }));
    out.push(w.focusTotal ? tr('{length} of focus time.', { length: hrs(w.focusTotal) }) : tr('No focus time yet.'));
    return out;
  });

  // Weekly review with AI (docs/features/31-ai.md): a few sentences from the week's figures.
  let aiReview = $state<{ ws: string; text: string } | null>(null);
  let reviewing = $state(false);
  async function writeReview() {
    reviewing = true;
    const week = ws;
    try { const t = await aiRun('review', null, () => backend.aiDo('review', null, week), undefined, week); if (t) aiReview = { ws: week, text: t }; } catch (e) { fail(e); } finally { reviewing = false; }
  }

  // ---------------- progress (docs/features/37-progress.md)
  const P = $derived(app.settings);
  const showRecords = $derived(P.progress && P.records && app.progressReady);
  const showMosaic = $derived(P.progress && P.mosaic && app.progressReady);
  const pin = $derived(progressIn());
  const recs = $derived(showRecords ? records(pin) : []);
  const stones = $derived(showRecords ? milestones(pin) : []);
  const GROUP_ICON: Record<Group, string> = { 'focus-hours': 'focus', 'focus-sessions': 'check', 'focus-streak': 'repeat', tasks: 'task', 'habit-weeks': 'star', 'habit-days': 'sun' };
  /** Each group: the milestones earned, then the next one to aim for. */
  const shelves = $derived((Object.keys(GROUP_NAME) as Group[]).map((g) => {
    const all = stones.filter((m) => m.group === g);
    return { g, earned: all.filter((m) => m.earned), next: all.find((m) => !m.earned) ?? null };
  }).filter((x) => x.earned.length || x.next));
  const longDay = (k: string) => dateText(parseKey(k), { month: 'short', day: 'numeric', year: 'numeric' });
  const earnedLabel = (m: Milestone) => tr('{name}, earned {date}', { name: m.name, date: longDay(m.earned ?? '') });
  const nextLabel = (m: Milestone) => tr('{have} of {goal}', { have: Math.floor(m.have * 10) / 10, goal: fmtUnit(m.goal, m.unit) });

  const tiles = $derived(showMosaic ? tilesByDay(pin) : new Map<string, Tile[]>());
  const color = (space: string) => (spaceById(space) ? `var(--sp-${space})` : 'var(--accent)');
  const tileCount = (l: Tile[], k: Tile['kind']) => l.filter((t) => t.kind === k).length;
  const dayTitle = (k: string) => {
    const l = tiles.get(k) ?? [], d = parseKey(k);
    const parts: string[] = [];
    const focus = tileCount(l, 'focus'), tasks = tileCount(l, 'task'), habits = tileCount(l, 'habit');
    if (focus) parts.push(trn(focus, '{n} focus block', '{n} focus blocks'));
    if (tasks) parts.push(trn(tasks, '{n} task', '{n} tasks'));
    if (habits) parts.push(trn(habits, '{n} habit', '{n} habits'));
    return tr('{date}: {tiles}', { date: fmtDay(d), tiles: parts.length ? parts.join(', ') : tr('nothing yet') });
  };
  /** 26 weeks up to the week shown, oldest first; days after today stay empty. */
  const yearWeeks = $derived(Array.from({ length: 26 }, (_, i) => addKey(ws, (i - 25) * 7)));
  const mosaicSpaces = $derived(app.spaces.filter((s) => [...tiles.values()].some((l) => l.some((t) => t.space === s.id))));
</script>

<div class="ins">
  <div class="bar">
    <h2>{tr('Insights')}</h2><span class="sub">{tr('Week of {from} to {to}', { from: label(ws), to: label(addKey(ws, 6)) })}</span>
    <span class="grow"></span>
    <button class="btn icon" aria-label={tr('Previous week')} onclick={() => offset--}>‹</button>
    <button class="btn" onclick={() => (offset = 0)} disabled={offset === 0}>{tr('This week')}</button>
    <button class="btn icon" aria-label={tr('Next week')} onclick={() => offset++}>›</button>
  </div>

  <div class="grid">
    <div class="card wide"><h3><Icon name="focus" size={15} />{tr('Balance')}</h3>
      <div class="key"><span><i class="pl"></i>{tr('Planned')}</span><span><i class="dn"></i>{tr('Done')}</span></div>
      {#each w.spaces as s (s.id)}
        <div class="srow-i sp-{s.id}" data-space={s.id}>
          <span class="nm"><span class="dot"></span>{s.name}</span>
          <span class="bars">
            <i class="pl" style="width:{(100 * s.planned) / maxSpace}%"></i>
            <i class="dn" style="width:{(100 * s.done) / maxSpace}%"></i>
          </span>
          <b class="num">{hrs(s.done)} <small>{tr('of {total}', { total: hrs(s.planned) })}</small></b>
        </div>
      {/each}
    </div>

    <div class="card"><h3><Icon name="focus" size={15} />{tr('Focus')}</h3>
      <div class="big"><b data-k="focus">{hrs(w.focusTotal)}</b><span>{trn(w.focusStreak, '{n} day in a row', '{n} days in a row')}</span></div>
      <div class="cols" aria-label={tr('Focus by day')}>{#each w.days as d, i (d)}<div class="c"><i style="height:{(100 * w.focusByDay[i]) / maxFocus}%" title={tr('{n} min', { n: w.focusByDay[i] })}></i><span>{dowNarrow(parseKey(d).getDay())}</span></div>{/each}</div>
    </div>

    <div class="card"><h3><Icon name="meet" size={15} />{tr('Meetings')}</h3>
      <div class="big"><b data-k="meetings">{hrs(w.meetings.minutes)}</b><span>{trn(w.meetings.count, '{n} meeting', '{n} meetings')}{w.meetings.busiest ? ' · ' + tr('busiest {day}', { day: dowLong(parseKey(w.meetings.busiest.day).getDay()) }) : ''}</span></div>
      <div class="cols" aria-label={tr('Meetings by day')}>{#each w.days as d, i (d)}<div class="c"><i class="m" style="height:{(100 * w.meetings.byDay[i]) / maxMeet}%" title={tr('{n} min', { n: w.meetings.byDay[i] })}></i><span>{dowNarrow(parseKey(d).getDay())}</span></div>{/each}</div>
    </div>

    <div class="card"><h3><Icon name="task" size={15} />{tr('Tasks')}</h3>
      <div class="big"><b data-k="tasks">{w.tasks.done}</b><span>{tr('done · {n} still open this week', { n: w.tasks.open })}</span></div>
      {#if w.tasks.overdue.length}
        <ul class="od">{#each w.tasks.overdue.slice(0, 5) as t (t.id)}<li><span class="tt">{t.title}</span><small>{label(t.date)}</small><button class="btn sm ghost" onclick={() => moveToToday([t])}>{tr('Move to today')}</button></li>{/each}</ul>
      {:else}<p class="empty">{tr('Nothing overdue.')}</p>{/if}
    </div>

    <div class="card"><h3><Icon name="star" size={15} />{tr('Habits')}</h3>
      {#each w.habits as h (h.id)}<div class="hb"><span>{h.title}</span><b>{h.done} / {h.perWeek}</b></div>
      {:else}<p class="empty">{tr('No habits yet. Add them on Today.')}</p>{/each}
    </div>

    <div class="card wide"><h3><Icon name="check" size={15} />{tr('Weekly review')}{#if app.settings.aiOn}<span class="grow"></span><button class="btn ghost sm" disabled={reviewing} onclick={writeReview}><Icon name="spark" size={13} />{reviewing ? tr('Writing…') : tr('Write it with AI')}</button>{/if}</h3>
      {#if aiReview && aiReview.ws === ws}<p class="aireview" role="status">{aiReview.text}</p><small class="aifoot">{tr('Written by AI from this week’s figures.')}</small>{/if}
      <ul class="rv">{#each review as r (r)}<li>{r}</li>{/each}</ul>
    </div>

    <Trends shown={ws} onpick={(k) => (offset = Math.round((parseKey(k).getTime() - parseKey(thisWeek).getTime()) / 604_800_000))} />

    {#if showMosaic}
      <div class="card wide mosaic"><h3><Icon name="layers" size={15} />{tr('Mosaic')}</h3>
        <p class="hint">{tr('A tile for every 25 minutes of focus, every task done and every habit logged, in its space’s color.')}</p>
        <div class="quilt" aria-label={tr('This week’s tiles')}>
          {#each w.days as d (d)}
            {@const l = tiles.get(d) ?? []}
            <div class="qcol" title={dayTitle(d)} data-day={d} data-tiles={l.length}>
              <div class="qstack">{#each l.slice(0, 24) as t, i (i)}<i style="background:{color(t.space)}"></i>{/each}{#if l.length > 24}<small>+{l.length - 24}</small>{/if}</div>
              <span>{dowNarrow(parseKey(d).getDay())}</span>
            </div>
          {/each}
        </div>
        <div class="year" role="img" aria-label={tr('Half a year of days, each in the color of the space that had the most tiles')}>
          {#each yearWeeks as wk (wk)}
            <div class="ywk">{#each Array.from({ length: 7 }, (_, i) => addKey(wk, i)) as d (d)}
              {@const l = d <= app.today ? tiles.get(d) ?? [] : []}
              <i class:later={d > app.today} style={l.length ? `background:${color(daySpace(l))}` : ''} title={d <= app.today ? dayTitle(d) : ''}></i>
            {/each}</div>
          {/each}
        </div>
        {#if mosaicSpaces.length}<div class="key">{#each mosaicSpaces as s (s.id)}<span><i style="background:var(--sp-{s.id})"></i>{s.name}</span>{/each}</div>{/if}
      </div>
    {/if}

    {#if showRecords}
      <div class="card wide"><h3><Icon name="chart" size={15} />{tr('Records')}</h3>
        <div class="recs">
          {#each recs as r (r.id)}
            <div class="rec" data-record={r.id}><span>{r.name}</span><b>{fmtUnit(r.value, r.unit)}</b><small>{r.when ? (r.week ? tr('Week of {date}', { date: label(r.when) }) : label(r.when)) : ''}</small></div>
          {:else}<p class="empty">{tr('Your bests show here as you focus, finish tasks and keep habits.')}</p>{/each}
        </div>
      </div>

      <div class="card wide"><h3><Icon name="star" size={15} />{tr('Milestones')}</h3>
        {#each shelves as sh (sh.g)}
          <div class="shelf">
            <span class="gname">{tr(GROUP_NAME[sh.g])}</span>
            <ul class="mstones">
              {#each sh.earned as m (m.id)}<li class="mstone on" aria-label={earnedLabel(m)} title={earnedLabel(m)}><span class="medal"><Icon name={GROUP_ICON[sh.g]} size={18} /></span><b>{m.name}</b><small>{label(m.earned ?? '')}</small></li>{/each}
              {#if sh.next}{@const m = sh.next}<li class="mstone" aria-label={tr('Next: {name}, {progress}', { name: m.name, progress: nextLabel(m) })}><span class="medal"><Icon name={GROUP_ICON[sh.g]} size={18} /></span><b>{m.name}</b><small>{nextLabel(m)}</small></li>{/if}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .ins{flex:1; min-width:0; overflow:auto; padding:20px clamp(16px, 3vw, 48px); display:flex; flex-direction:column; gap:16px}
  .bar{display:flex; align-items:center; gap:8px; flex-wrap:wrap}
  .bar h2{margin:0; font-size:20px; font-weight:600}
  .sub{color:var(--muted); font-size:13px; margin-inline-start:8px}
  .grow{flex:1}
  .grid{display:grid; grid-template-columns:repeat(auto-fill, minmax(300px, 1fr)); gap:12px}
  .wide{grid-column:1 / -1}
  .key{display:flex; gap:16px; font-size:12px; color:var(--muted); margin-bottom:8px}
  .key i{display:inline-block; width:10px; height:10px; border-radius:2px; margin-inline-end:6px; vertical-align:-1px}
  .key .pl{background:var(--sunken); border:1px solid var(--line-strong)}
  .key .dn{background:var(--accent)}
  .srow-i{display:grid; grid-template-columns:140px 1fr 200px; align-items:center; gap:12px; padding:6px 0}
  .nm{display:flex; align-items:center; gap:8px; font-size:14px}
  .dot{width:8px; height:8px; border-radius:50%; background:var(--c, var(--accent))}
  .bars{position:relative; height:12px; border-radius:2px; background:var(--sunken)}
  .bars i{position:absolute; inset-inline-start:0; top:0; bottom:0; border-radius:2px}
  .bars .pl{background:color-mix(in srgb, var(--c, var(--accent)) 35%, var(--sunken))}
  .bars .dn{background:var(--c, var(--accent))}
  .num{font-size:14px; font-weight:600; text-align:end}
  .num small{font-weight:400; color:var(--muted); font-size:12px}
  .big{display:flex; flex-direction:column; gap:2px; margin-bottom:12px}
  .big b{font-size:28px; font-weight:600; line-height:1.1}
  .big span{color:var(--muted); font-size:13px}
  .cols{display:grid; grid-template-columns:repeat(7, 1fr); gap:6px; height:80px; align-items:end}
  .c{display:flex; flex-direction:column; align-items:center; gap:4px; height:100%; justify-content:flex-end}
  .c i{width:100%; max-width:22px; min-height:2px; border-radius:2px; background:var(--accent)}
  .c i.m{background:var(--work)}
  .c span{font-size:11px; color:var(--muted)}
  .od{list-style:none; margin:0; padding:0; display:flex; flex-direction:column; gap:6px}
  .od li{display:flex; align-items:center; gap:8px; font-size:13px}
  .od .tt{flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .od small{color:var(--muted)}
  .hb{display:flex; justify-content:space-between; padding:4px 0; font-size:14px}
  .rv{margin:0; padding-inline-start:18px; display:flex; flex-direction:column; gap:4px; font-size:14px}
  .empty{color:var(--muted); font-size:13px; margin:0}

  .hint{margin:0 0 12px; color:var(--muted); font-size:13px}
  .quilt{display:grid; grid-template-columns:repeat(7, 1fr); gap:8px; margin-bottom:16px}
  .qcol{display:flex; flex-direction:column; align-items:center; gap:4px}
  .qstack{display:flex; flex-wrap:wrap-reverse; align-content:flex-start; gap:2px; width:46px; min-height:46px}
  .qstack i{width:10px; height:10px; border-radius:2px}
  .qstack small{font-size:11px; color:var(--muted)}
  .qcol span{font-size:11px; color:var(--muted)}
  .year{display:flex; gap:3px; overflow-x:auto; padding-bottom:4px}
  .ywk{display:grid; grid-template-rows:repeat(7, 12px); gap:3px}
  .ywk i{width:12px; height:12px; border-radius:2px; background:var(--sunken)}
  .ywk i.later{background:transparent; border:1px dashed var(--line)}
  .mosaic .key{margin:10px 0 0}
  .recs{display:grid; grid-template-columns:repeat(auto-fill, minmax(260px, 1fr)); column-gap:32px}
  .rec{display:grid; grid-template-columns:1fr auto; column-gap:12px; padding:6px 0; border-bottom:1px solid var(--line); font-size:14px}
  .rec b{text-align:end}
  .rec small{grid-column:1 / -1; color:var(--muted); font-size:12px}
  .shelf{display:grid; grid-template-columns:160px 1fr; gap:12px; padding:10px 0; border-bottom:1px solid var(--line)}
  .shelf:last-child{border-bottom:0}
  .gname{font-size:14px; font-weight:600; padding-top:10px}
  .mstones{list-style:none; margin:0; padding:0; display:flex; flex-wrap:wrap; gap:8px}
  .mstone{display:grid; grid-template-columns:40px auto; grid-template-rows:auto auto; column-gap:8px; align-items:center; padding:6px 10px 6px 6px; border-radius:8px; border:1px solid var(--line); min-width:180px}
  .mstone .medal{grid-row:1 / 3; width:40px; height:40px; border-radius:8px; display:grid; place-items:center; background:var(--sunken); color:var(--muted); border:1px dashed var(--line-strong)}
  .mstone.on .medal{background:var(--accent); color:var(--on-accent, #fff); border:0}
  .mstone b{font-size:13px; font-weight:600}
  .mstone small{font-size:12px; color:var(--muted)}
  @media (max-width: 700px){ .shelf{grid-template-columns:1fr} .gname{padding-top:0} }
</style>
