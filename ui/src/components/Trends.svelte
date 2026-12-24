<script lang="ts">
  // Trends (Insights): the last 4, 8 or 12 weeks and this one side by side, a small chart for each
  // measure, or the same numbers in a table. Pointing at a week shows its values in every chart.
  // Feature doc: docs/features/27-insights.md
  import Icon from './Icon.svelte';
  import { app, fail, restDays, saveUi, spaceOf, weekStartKey } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { addKey, dateText, fmtDur, parseKey } from '../lib/time';
  import { i18n, tr, trn } from '../lib/i18n.svelte';
  import { TREND_WEEKS, trends, type TrendLine } from '../lib/insights';
  import type { Item } from '../lib/types';

  let { shown, onpick }: { /** The week the page is about. */ shown: string; onpick: (week: string) => void } = $props();

  const thisWeek = $derived(weekStartKey(app.today));

  // The longest span is read once the page shows, and again after a change here or a sync.
  let items = $state.raw<Item[] | null>(null);
  let seq = 0;
  $effect(() => {
    void app.items;
    const mine = ++seq;
    backend.itemsBetween(addKey(thisWeek, -7 * Math.max(...TREND_WEEKS)), addKey(thisWeek, 6))
      .then((list) => { if (mine === seq) items = list; })
      .catch((e: unknown) => { if (mine === seq) fail(e); });
  });
  const T = $derived(items && trends({ items, overdue: [], spaces: app.spaces, habits: app.habits, focusLog: app.focusLog, spaceOf, today: app.today, now: app.now, rest: restDays() }, app.trendWeeks, thisWeek));

  const time = (min: number) => (Math.round(min) ? fmtDur(Math.round(min)) : tr('{h} h', { h: 0 }));
  const count = (n: number) => n.toLocaleString(i18n.lang, { maximumFractionDigits: 1 });
  const label = (k: string) => dateText(parseKey(k), { month: 'short', day: 'numeric' });
  interface Chart { id: string; name: string; line: TrendLine; text: (n: number) => string; least: number }
  const charts = $derived.by((): Chart[] => !T ? [] : [
    { id: 'time', name: tr('Time in events'), line: T.time, text: time, least: 15 },
    { id: 'focus', name: tr('Focus'), line: T.focus, text: time, least: 5 },
    { id: 'meetings', name: tr('Meetings'), line: T.meetings, text: time, least: 15 },
    { id: 'tasks', name: tr('Tasks done'), line: T.tasks, text: count, least: 0.5 },
    ...(app.habits.length ? [{ id: 'habits', name: tr('Habits logged'), line: T.habits, text: count, least: 0.5 }] : []),
  ]);
  const top = (l: TrendLine) => Math.max(1, ...l.values);
  /** How the later weeks compare with those before; a tenth or less is no change. */
  function change(c: Chart, later: number): string {
    const by = c.line.change, much = Math.abs(by);
    if (much < c.least || much <= c.line.average / 10) return trn(later, 'About the same in the last {n} week', 'About the same in the last {n} weeks');
    return by > 0
      ? trn(later, '{amount} more a week in the last {n} week', '{amount} more a week in the last {n} weeks', { amount: c.text(much) })
      : trn(later, '{amount} less a week in the last {n} week', '{amount} less a week in the last {n} weeks', { amount: c.text(much) });
  }

  let at = $state<number | null>(null);
  let table = $state(false);
  const week = (i: number, t: NonNullable<typeof T>) => (t.weeks[i] === thisWeek ? tr('This week') : tr('Week of {date}', { date: label(t.weeks[i]) }));
</script>

<div class="card trend">
  <h3><Icon name="chart" size={15} />{tr('Trends')}<span class="grow"></span>
    <button class="btn ghost sm" onclick={() => { table = !table; at = null; }}>{table ? tr('Show as charts') : tr('Show as a table')}</button>
    <span class="seg sm" role="group" aria-label={tr('Weeks to show')}>{#each TREND_WEEKS as n (n)}<button aria-pressed={app.trendWeeks === n} onclick={() => { app.trendWeeks = n; at = null; saveUi(); }}>{trn(n, '{n} week', '{n} weeks')}</button>{/each}</span>
  </h3>
  {#if T && table}
    <div class="scroll"><table>
      <thead><tr><th scope="col">{tr('Week')}</th>{#each charts as c (c.id)}<th scope="col">{c.name}</th>{/each}</tr></thead>
      <tbody>
        {#each T.weeks as k, i (k)}
          <tr class:on={k === shown}><th scope="row"><button class="link" aria-current={k === shown ? 'true' : undefined} onclick={() => onpick(k)}>{week(i, T)}</button></th>{#each charts as c (c.id)}<td>{c.text(c.line.values[i])}</td>{/each}</tr>
        {/each}
      </tbody>
      <tfoot><tr><th scope="row">{tr('Average')}</th>{#each charts as c (c.id)}<td>{c.text(c.line.average)}</td>{/each}</tr></tfoot>
    </table></div>
  {:else if T}
    <div class="charts" role="presentation" onpointerleave={() => (at = null)}>
      {#each charts as c (c.id)}
        {@const max = top(c.line)}
        <figure data-trend={c.id}>
          <figcaption>
            <span class="name">{c.name}</span>
            <b>{c.text(at === null ? c.line.average : c.line.values[at] ?? 0)}</b>
            <span>{at === null ? tr('a week on average') : week(at, T)}</span>
          </figcaption>
          <!-- The table has the same numbers for the keyboard and screen readers. -->
          <div class="plot" class:hot={at !== null} aria-hidden="true">
            <span class="max"><small>{c.text(max === 1 && !c.line.values.some(Boolean) ? 0 : max)}</small></span>
            {#each T.weeks as k, i (k)}
              <button class="col" class:unfinished={k === thisWeek} class:at={at === i} class:on={k === shown} tabindex="-1" data-week={k} onpointerenter={() => (at = i)} onclick={() => onpick(k)}>
                <span class="up" style="height:{(100 * c.line.values[i]) / max}%">
                  {#if c.id === 'time'}{#each T.spaces.filter((s) => s.line.values[i]) as s (s.id)}<i class="sp-{s.id}" style="flex:{s.line.values[i]}"></i>{/each}{:else if c.line.values[i]}<i style="flex:1"></i>{/if}
                </span>
              </button>
            {/each}
          </div>
          <div class="ends" aria-hidden="true"><span>{label(T.weeks[0])}</span><span>{tr('This week')}</span></div>
          <p>{change(c, T.later)}</p>
          {#if c.id === 'time' && T.spaces.length}
            <ul>{#each T.spaces as s (s.id)}<li class="sp-{s.id}"><i></i><span>{s.name}</span><b>{time(at === null ? s.line.average : s.line.values[at] ?? 0)}</b></li>{/each}</ul>
          {/if}
        </figure>
      {/each}
    </div>
    <p class="note">{tr('The average leaves out this week, which is not over. Choose a week to see it above.')}</p>
  {/if}
</div>

<style>
  .card{grid-column:1 / -1}
  h3{flex-wrap:wrap}
  .grow{flex:1}
  .charts{display:grid; grid-template-columns:repeat(auto-fit, minmax(200px, 1fr)); gap:24px}
  figure{margin:0; min-width:0; display:flex; flex-direction:column}
  figcaption{display:flex; flex-direction:column; font-size:12px; color:var(--muted)}
  figcaption .name{font-size:14px; font-weight:600; color:var(--fg)}
  figcaption b{font-size:20px; font-weight:600; color:var(--fg)}
  .plot{position:relative; display:flex; height:96px; margin-top:20px; border-bottom:1px solid var(--line-strong)}
  .max{position:absolute; inset-inline:0; top:0; border-top:1px solid var(--line); pointer-events:none}
  .max small{position:absolute; inset-inline-end:0; bottom:2px; font-size:11px; color:var(--muted)}
  .col{flex:1; min-width:0; height:100%; border:0; padding:0; background:none; position:relative}
  .up{position:absolute; bottom:0; inset-inline:2px; margin:0 auto; max-width:22px; display:flex; flex-direction:column-reverse; gap:2px}
  .up i{min-height:2px; background:var(--c, var(--accent))}
  .up i:last-child{border-radius:2px 2px 0 0}
  .unfinished .up{opacity:.45}
  .hot .col:not(.at) .up{opacity:.3}
  .hot .col.at .up{opacity:1}
  .col.on::after{content:""; position:absolute; inset-inline:2px; bottom:-4px; height:2px; background:var(--fg)}
  .ends{display:flex; justify-content:space-between; margin-top:6px; font-size:11px; color:var(--muted)}
  figure p{margin:8px 0 0; font-size:12px; color:var(--muted)}
  ul{list-style:none; margin:8px 0 0; padding:0; font-size:12px}
  li{display:flex; align-items:center; gap:6px; padding:2px 0}
  li i{width:8px; height:8px; border-radius:2px; background:var(--c, var(--accent)); flex:none}
  li span{flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  li b{font-weight:600}
  .note{margin:16px 0 0; font-size:12px; color:var(--muted)}
  .scroll{overflow-x:auto}
  table{width:100%; border-collapse:collapse; font-size:13px}
  th,td{padding:6px 12px 6px 0; text-align:end; font-weight:400; white-space:nowrap; font-variant-numeric:tabular-nums; border-bottom:1px solid var(--line)}
  th:first-child{text-align:start}
  thead th{font-size:12px; color:var(--muted)}
  tfoot :is(th,td){border-bottom:0; font-weight:600}
  .on :is(th,td){font-weight:600}
  .link{border:0; padding:0; background:none; font:inherit; color:var(--fg); text-align:start}
  .link:hover{text-decoration:underline}
</style>
