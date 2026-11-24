<script lang="ts">
  // Insights: one week's balance against goals, planned and done, focus,
  // meeting load, tasks, habits and a short review.
  // Feature doc: docs/features/27-insights.md
  import Icon from '../components/Icon.svelte';
  import { app, spaceOf, weekStartKey, saveItem } from '../lib/state.svelte';
  import { addKey, parseKey, fmtDur, DOW, MON } from '../lib/time';
  import { weekInsights } from '../lib/insights';

  let offset = $state(0);
  const ws = $derived(addKey(weekStartKey(app.today), offset * 7));
  const w = $derived(weekInsights({ items: app.items, spaces: app.spaces, habits: app.habits, focusLog: app.focusLog, spaceOf, weekStart: ws, today: app.today, now: app.now }));
  const label = (k: string) => { const d = parseKey(k); return `${MON[d.getMonth()]} ${d.getDate()}`; };
  const hrs = (min: number) => (min ? fmtDur(min) : '0 h');
  const maxSpace = $derived(Math.max(60, ...w.spaces.map((s) => Math.max(s.planned, s.goal))));
  const maxFocus = $derived(Math.max(30, ...w.focusByDay));
  const maxMeet = $derived(Math.max(60, ...w.meetings.byDay));
  const plannedAll = $derived(w.spaces.reduce((a, s) => a + s.planned, 0));
  const review = $derived.by(() => {
    const out: string[] = [];
    for (const s of w.spaces.filter((s) => s.goal)) {
      const pct = Math.round((100 * s.planned) / s.goal);
      out.push(`${s.name}: ${hrs(s.planned)} planned against a ${hrs(s.goal)} goal (${pct}%)${s.planned < s.goal ? `, ${hrs(s.goal - s.planned)} short` : ''}.`);
    }
    out.push(`${w.tasks.done} ${w.tasks.done === 1 ? 'task' : 'tasks'} done; ${w.tasks.overdue.length} overdue.`);
    if (w.meetings.count) out.push(`${w.meetings.count} ${w.meetings.count === 1 ? 'meeting' : 'meetings'} took ${hrs(w.meetings.minutes)}${plannedAll ? `, ${Math.round((100 * w.meetings.minutes) / plannedAll)}% of planned time` : ''}.`);
    out.push(w.focusTotal ? `${hrs(w.focusTotal)} of focus time.` : 'No focus time yet.');
    return out;
  });
</script>

<div class="ins">
  <div class="bar">
    <h2>Insights</h2><span class="sub">Week of {label(ws)} to {label(addKey(ws, 6))}</span>
    <span class="grow"></span>
    <button class="btn icon" aria-label="Previous week" onclick={() => offset--}>‹</button>
    <button class="btn" onclick={() => (offset = 0)} disabled={offset === 0}>This week</button>
    <button class="btn icon" aria-label="Next week" onclick={() => offset++}>›</button>
  </div>

  <div class="grid">
    <div class="card wide"><h3><Icon name="focus" size={15} />Balance</h3>
      <div class="key"><span><i class="pl"></i>Planned</span><span><i class="dn"></i>Done</span><span><i class="gl"></i>Goal</span></div>
      {#each w.spaces as s (s.id)}
        <div class="srow-i sp-{s.id}" data-space={s.id}>
          <span class="nm"><span class="dot"></span>{s.name}</span>
          <span class="bars">
            <i class="pl" style="width:{(100 * s.planned) / maxSpace}%"></i>
            <i class="dn" style="width:{(100 * s.done) / maxSpace}%"></i>
            {#if s.goal}<i class="gl" style="left:{(100 * s.goal) / maxSpace}%"></i>{/if}
          </span>
          <b class="num">{hrs(s.done)} <small>of {hrs(s.planned)}{s.goal ? ` · goal ${hrs(s.goal)}` : ''}</small></b>
        </div>
      {/each}
    </div>

    <div class="card"><h3><Icon name="focus" size={15} />Focus</h3>
      <div class="big"><b data-k="focus">{hrs(w.focusTotal)}</b><span>{w.focusStreak} {w.focusStreak === 1 ? 'day' : 'days'} in a row</span></div>
      <div class="cols" aria-label="Focus by day">{#each w.days as d, i (d)}<div class="c"><i style="height:{(100 * w.focusByDay[i]) / maxFocus}%" title="{w.focusByDay[i]} min"></i><span>{DOW[parseKey(d).getDay()][0]}</span></div>{/each}</div>
    </div>

    <div class="card"><h3><Icon name="meet" size={15} />Meetings</h3>
      <div class="big"><b data-k="meetings">{hrs(w.meetings.minutes)}</b><span>{w.meetings.count} {w.meetings.count === 1 ? 'meeting' : 'meetings'}{w.meetings.busiest ? ` · busiest ${DOW[parseKey(w.meetings.busiest.day).getDay()]}` : ''}</span></div>
      <div class="cols" aria-label="Meetings by day">{#each w.days as d, i (d)}<div class="c"><i class="m" style="height:{(100 * w.meetings.byDay[i]) / maxMeet}%" title="{w.meetings.byDay[i]} min"></i><span>{DOW[parseKey(d).getDay()][0]}</span></div>{/each}</div>
    </div>

    <div class="card"><h3><Icon name="task" size={15} />Tasks</h3>
      <div class="big"><b data-k="tasks">{w.tasks.done}</b><span>done · {w.tasks.open} still open this week</span></div>
      {#if w.tasks.overdue.length}
        <ul class="od">{#each w.tasks.overdue.slice(0, 5) as t (t.id)}<li><span class="tt">{t.title}</span><small>{label(t.date)}</small><button class="btn sm ghost" onclick={() => saveItem({ ...t, date: app.today }, `Moved “${t.title}” to today.`)}>Move to today</button></li>{/each}</ul>
      {:else}<p class="empty">Nothing overdue.</p>{/if}
    </div>

    <div class="card"><h3><Icon name="star" size={15} />Habits</h3>
      {#each w.habits as h (h.id)}<div class="hb"><span>{h.title}</span><b>{h.done} / {h.perWeek}</b></div>
      {:else}<p class="empty">No habits yet. Add them on Today.</p>{/each}
    </div>

    <div class="card wide"><h3><Icon name="check" size={15} />Weekly review</h3>
      <ul class="rv">{#each review as r (r)}<li>{r}</li>{/each}</ul>
    </div>
  </div>
</div>

<style>
  .ins{padding:20px 24px; display:flex; flex-direction:column; gap:16px; max-width:1100px}
  .bar{display:flex; align-items:center; gap:8px; flex-wrap:wrap}
  .bar h2{margin:0; font-size:20px; font-weight:600}
  .sub{color:var(--muted); font-size:13px; margin-left:8px}
  .grow{flex:1}
  .grid{display:grid; grid-template-columns:repeat(auto-fill, minmax(300px, 1fr)); gap:12px}
  .wide{grid-column:1 / -1}
  .key{display:flex; gap:16px; font-size:12px; color:var(--muted); margin-bottom:8px}
  .key i{display:inline-block; width:10px; height:10px; border-radius:2px; margin-right:6px; vertical-align:-1px}
  .key .pl{background:var(--sunken); border:1px solid var(--line-strong)}
  .key .dn{background:var(--accent)}
  .key .gl{width:2px; background:var(--fg)}
  .srow-i{display:grid; grid-template-columns:140px 1fr 200px; align-items:center; gap:12px; padding:6px 0}
  .nm{display:flex; align-items:center; gap:8px; font-size:14px}
  .dot{width:8px; height:8px; border-radius:50%; background:var(--c, var(--accent))}
  .bars{position:relative; height:12px; border-radius:2px; background:var(--sunken)}
  .bars i{position:absolute; left:0; top:0; bottom:0; border-radius:2px}
  .bars .pl{background:color-mix(in srgb, var(--c, var(--accent)) 35%, var(--sunken))}
  .bars .dn{background:var(--c, var(--accent))}
  .bars .gl{width:2px; top:-3px; bottom:-3px; background:var(--fg); border-radius:0}
  .num{font-size:14px; font-weight:600; text-align:right}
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
  .rv{margin:0; padding-left:18px; display:flex; flex-direction:column; gap:4px; font-size:14px}
  .empty{color:var(--muted); font-size:13px; margin:0}
</style>
