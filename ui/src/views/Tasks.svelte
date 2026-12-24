<script lang="ts">
  // Every open task by when it is due, and those done in the last month.
  // Feature doc: docs/features/21-tasks.md
  import Icon from '../components/Icon.svelte';
  import Tip from '../components/Tip.svelte';
  import { app, calById, canEdit, fail, inSpace, moveToToday, openMenu, quickAdd, spaceName, spaceOf, toggleDone } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { addKey, fmtDayKey, fmtDur, fmtT } from '../lib/time';
  import { i18n, tr, trn } from '../lib/i18n.svelte';
  import { editItem, itemMenu } from '../lib/item-menu';
  import { groupTasks, heldBy, WHENS, type When } from '../lib/tasks';
  import { describeRule } from '../lib/recur';
  import { check, fade, flip, rise, still, SETTLE } from '../lib/motion';
  import type { Item } from '../lib/types';

  const DAYS = 30;
  const visible = (it: Item) => inSpace(spaceOf(it)) && calById(it.calendar)?.visible !== false;
  const groups = $derived(groupTasks(app.openTasks.filter(visible), app.today));
  const open = $derived(WHENS.reduce((n, w) => n + groups[w].length, 0));
  const name = (w: When) => ({ overdue: tr('Overdue'), today: tr('Today'), tomorrow: tr('Tomorrow'), week: tr('Next 7 days'), later: tr('Later') })[w];
  const late = $derived(groups.overdue.filter(canEdit));

  let text = $state('');
  let moving = $state(false);
  async function add() {
    const t = text.trim();
    if (!t) return;
    text = '';
    await quickAdd(/^task\b/i.test(t) ? t : `task ${t}`);
  }
  async function bringBack(list: Item[]) { moving = true; await moveToToday(list); moving = false; }

  // Read when asked for, and again after a change here or a sync.
  let showDone = $state(false);
  let done = $state<Item[] | null>(null);
  let seq = 0;
  $effect(() => {
    if (!showDone) return;
    void app.items;
    const mine = ++seq;
    backend.itemsBetween(addKey(app.today, -DAYS), addKey(app.today, DAYS))
      .then((list) => { if (mine === seq) done = list.filter((it) => it.kind === 'task' && it.done && !heldBy(it)); })
      .catch((e: unknown) => { if (mine === seq) fail(e); });
  });
  const doneHere = $derived((done ?? []).filter(visible).sort((a, b) => b.date.localeCompare(a.date) || a.title.localeCompare(b.title)));

  // A task that was just checked off keeps its place for a moment, struck through.
  let ticked = $state<{ it: Item; w: When; at: number }[]>([]);
  function checkOff(it: Item, w: When, at: number) {
    if (it.done) return;
    if (!still()) {
      ticked = [...ticked, { it: { ...it, done: true }, w, at }];
      setTimeout(() => { ticked = ticked.filter((x) => x.it.id !== it.id); }, SETTLE);
    }
    void toggleDone(it, true);
  }
  function shown(w: When): Item[] {
    const mine = ticked.filter((x) => x.w === w), out = groups[w].map((x) => mine.find((m) => m.it.id === x.id)?.it ?? x);
    for (const m of mine) if (!out.some((x) => x.id === m.it.id)) out.splice(m.at, 0, m.it);
    return out;
  }

  /** The rest of the line: its space, day, time, length, how it repeats and where it came from. */
  function about(it: Item, day: boolean): string {
    const parts = [spaceName(spaceOf(it))];
    if (day) parts.push(fmtDayKey(it.date));
    if (it.start !== null) parts.push(fmtT(it.start, app.settings.h12));
    if (it.estimate) parts.push(fmtDur(it.estimate));
    if (it.repeat) parts.push(describeRule(it.repeat));
    if (it.fromEmail) parts.push(tr('from email'));
    return parts.filter(Boolean).join(' · ');
  }
</script>

{#snippet row(it: Item, day: boolean, late: boolean, onbox: () => void)}
  <button type="button" class="box" aria-pressed={it.done} aria-label={it.done ? tr('Mark not done: {title}', { title: it.title }) : tr('Mark done: {title}', { title: it.title })} onclick={onbox}>{#if it.done}<span class="mark" in:check><Icon name="check" size={12} /></span>{/if}</button>
  <button type="button" class="what" disabled={!canEdit(it)} onclick={() => editItem(it)}><b data-strike>{it.title}</b><span>{about(it, day)}</span></button>
  {#if late && canEdit(it)}<button type="button" class="btn ghost sm" disabled={moving} aria-label={tr('Move to today: {title}', { title: it.title })} onclick={() => bringBack([it])}>{tr('Move to today')}</button>{/if}
{/snippet}

<div class="tasks">
  <div class="in">
    <Tip id="tasks" text={tr('Right-click a task to move it to today or tomorrow. In Calendar, drag one from the top onto a time.')} />
    <div class="head"><h2>{tr('Tasks')}</h2>{#if app.openRead}<span class="sub">{trn(open, '{n} open', '{n} open')}</span>{/if}</div>
    <form class="add" onsubmit={(e) => { e.preventDefault(); void add(); }}>
      <Icon name="add" size={16} />
      <input class="sinput" bind:value={text} aria-label={tr('Add a task')} placeholder={tr('Add a task, such as “call the bank fri”')} />
      <button class="btn" disabled={!text.trim()}>{tr('Add')}</button>
    </form>

    {#each WHENS as w (w)}
      {@const rows = shown(w)}
      {#if rows.length}
        <section class="card" class:over={w === 'overdue'} aria-label={name(w)}>
          <h3>{name(w)}<small>{groups[w].length.toLocaleString(i18n.lang)}</small><span class="grow"></span>{#if w === 'overdue' && late.length > 1}<button type="button" class="btn ghost sm" disabled={moving} onclick={() => bringBack(late)}>{tr('Move all to today')}</button>{/if}</h3>
          <ul>{#each rows as it, i (it.id)}
            <li class="sp-{spaceOf(it)}" class:done={it.done} animate:flip in:rise={{ y: 6 }} out:fade={{ out: true }} oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))}>{@render row(it, w !== 'today' && w !== 'tomorrow', w === 'overdue', () => checkOff(it, w, i))}</li>
          {/each}</ul>
        </section>
      {/if}
    {/each}
    {#if app.openRead && !open}<p class="empty none"><Icon name="check" size={20} />{tr('No open tasks here. Write one above, or make one from an email.')}</p>{/if}

    <button type="button" class="btn ghost sm more" aria-expanded={showDone} onclick={() => (showDone = !showDone)}>{showDone ? tr('Hide done tasks') : tr('Show done tasks')}</button>
    {#if showDone && done}
      <section class="card" aria-label={tr('Done')}>
        <h3>{tr('Done')}<small>{doneHere.length.toLocaleString(i18n.lang)}</small></h3>
        <ul>{#each doneHere as it (it.id)}
          <li class="done sp-{spaceOf(it)}" animate:flip out:fade={{ out: true }} oncontextmenu={(e) => openMenu(e, it.title, itemMenu(it))}>{@render row(it, true, false, () => void toggleDone(it, true))}</li>
        {:else}<li class="empty">{trn(DAYS, 'No task done in the last {n} day.', 'No task done in the last {n} days.')}</li>{/each}</ul>
      </section>
    {/if}
  </div>
</div>

<style>
  .tasks{flex:1; min-width:0; overflow:auto}
  .in{max-width:860px; margin:0 auto; padding:24px clamp(16px, 3vw, 32px) 32px; display:flex; flex-direction:column; gap:12px}
  .head{display:flex; align-items:baseline; gap:8px}
  .head h2{margin:0; font-size:20px; font-weight:600}
  .sub{font-size:13px; color:var(--muted)}
  .add{position:relative; display:flex; gap:8px}
  .add :global(svg){position:absolute; inset-inline-start:10px; top:50%; margin-top:-8px; color:var(--muted); pointer-events:none}
  .add .sinput{flex:1; min-width:0; padding-inline-start:34px}
  .card{padding:12px 16px}
  h3{display:flex; align-items:center; gap:6px; min-height:28px; margin:0 0 4px; font-size:14px; font-weight:600}
  h3 small{font-size:12px; font-weight:400; color:var(--muted)}
  .over h3{color:var(--danger)}
  .over h3 small{color:inherit}
  .grow{flex:1}
  ul{list-style:none; margin:0; padding:0}
  li{display:flex; align-items:center; gap:4px; border-radius:8px}
  li:not(.empty):hover{background:var(--sunken)}
  .box{flex:none; width:32px; height:36px; display:grid; place-items:center; border:0; padding:0; background:none; color:var(--on-color)}
  .box::before{content:""; grid-area:1/1; width:20px; height:20px; box-sizing:border-box; border:2px solid var(--c, var(--muted)); border-radius:4px}
  .box:hover::before{border-width:3px}
  .done .box::before{background:var(--c, var(--muted))}
  .mark{grid-area:1/1; z-index:1; display:grid}
  .what{flex:1; min-width:0; display:flex; flex-direction:column; align-items:flex-start; gap:1px; border:0; padding:6px 4px; background:none; color:var(--fg); text-align:start}
  .what b{max-width:100%; font-size:14px; font-weight:600; overflow-wrap:anywhere}
  .what span{font-size:12px; color:var(--muted)}
  .done .what b{color:var(--faint); text-decoration:line-through}
  li .btn{flex:none; margin-inline-end:4px}
  .more{align-self:flex-start}
  .none{display:flex; flex-direction:column; align-items:center; gap:8px; margin:0; padding:32px 12px; text-align:center}
</style>
