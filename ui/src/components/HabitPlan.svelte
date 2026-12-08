<script lang="ts">
  // Plan a habit: suggested times to change or leave out, and what is planned already.
  // Feature doc: docs/features/23-habits.md
  import { onMount } from 'svelte';
  import { keepFocus } from '../lib/focus';
  import { app, addSessions, aiRun, busySpans, deleteItem, habitIn, habitItems } from '../lib/state.svelte';
  import { ahead, habitTimes, type HabitTimes, type Slot } from '../lib/habits';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { fmtT, parseKey } from '../lib/time';
  import type { Item } from '../lib/types';
  import Icon from './Icon.svelte';
  import { tr, trn, langNow } from '../lib/i18n.svelte';

  interface Row { on: boolean; date: string; time: string }
  const h = app.dialog?.kind === 'plan' ? app.dialog.habit : null;
  let items = $state<Item[] | null>(null);
  let times = $state<HabitTimes | null>(null);
  let rows = $state<Row[]>([]);
  let asking = $state(false);
  let note = $state('');
  let busy = $state(false);
  let err = $state('');
  /** Raised when the times change, so an answer to an earlier question is not used. */
  let turn = 0;

  const planned = $derived(h && items ? ahead(habitIn(h, items)) : []);
  const chosen = $derived(rows.filter((r) => r.on));
  const close = () => { turn++; app.dialog = null; };
  const said = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : tr('That did not work.'));
  const day = (k: string) => parseKey(k).toLocaleDateString(langNow(), { weekday: 'long', month: 'short', day: 'numeric' });
  const hm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
  const minutes = (t: string) => { const [a, b] = t.split(':').map(Number); return a * 60 + b; };
  const toRows = (list: Slot[]): Row[] => list.map((s) => ({ on: true, date: s.date, time: hm(s.start) }));
  const several = $derived([...new Set(planned.map((it) => it.date).filter((d, i, all) => all.indexOf(d) !== i))]);

  /** What is wrong with a time you chose: `stop` when it cannot be added, else only said. */
  function problem(r: Row): { text: string; stop: boolean } | null {
    if (!h || !items || !r.on) return null;
    if (!r.date || !r.time) return { text: tr('Choose a day and a time.'), stop: true };
    const from = minutes(r.time), to = from + h.minutes;
    if (r.date < app.today || (r.date === app.today && from <= app.now)) return { text: tr('This time has passed.'), stop: true };
    if (to > 1440) return { text: tr('This ends after midnight.'), stop: true };
    if (rows.some((x) => x !== r && x.on && x.date === r.date) || planned.some((it) => it.date === r.date)) return { text: tr('Another session is on this day.'), stop: false };
    const on = items.filter((it) => it.date === r.date && it.start !== null && !(it.kind === 'task' && it.done));
    return busySpans(on).some((b) => b.from < to && from < b.to) ? { text: tr('Something else is at this time.'), stop: false } : null;
  }

  async function suggest() {
    if (!h) return;
    const mine = ++turn;
    asking = false; note = ''; err = '';
    try {
      const list = await habitItems();
      if (mine !== turn) return;
      items = list;
      times = habitTimes(habitIn(h, list));
      rows = toRows(times?.pick ?? []);
    } catch (e) { if (mine === turn) err = said(e); return; }
    // The times above stay when AI is off, is not asked, or does not answer.
    if (!times || !app.settings.aiOn || times.options.length <= times.pick.length) return;
    const { options, pick } = times;
    const asked = JSON.stringify({ need: pick.length, planned: planned.map((it) => ({ date: it.date, start: it.start })), options: options.map(({ date, start, load }) => ({ date, start, load })) });
    asking = true;
    try {
      const got = await aiRun('habit', h.id, () => backend.aiDo('habit', h.id, asked), undefined, asked);
      if (mine !== turn) return;
      if (got) { rows = toRows(got.pick.map((i) => options[i])); note = `${tr('Chosen by AI.')} ${got.why}`.trim(); }
    } catch (e) {
      if (mine === turn) note = tr('AI did not choose: {error} These times come from your calendar.', { error: said(e) });
    } finally { if (mine === turn) asking = false; }
  }
  onMount(() => { void suggest(); });

  /** Your own changes stay, whatever AI answers later. */
  function changed() { turn++; asking = false; note = ''; }
  async function remove(it: Item) { await deleteItem(it); await suggest(); }
  async function add() {
    if (!h) return;
    changed();
    busy = true; err = '';
    const left = await addSessions(h, chosen.map((r) => ({ date: r.date, start: minutes(r.time) })));
    busy = false;
    if (!left) { close(); return; }
    err = trn(chosen.length, '{left} of {n} could not be added. Look at the ones planned before you try again.', '{left} of {n} could not be added. Look at the ones planned before you try again.', { left });
    items = await habitItems().catch(() => items);
    rows = rows.map((r) => (planned.some((it) => it.date === r.date && it.start === minutes(r.time)) ? { ...r, on: false } : r));
  }
</script>

{#if h}
<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget && !busy) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="hpT" style="width:min(560px,100%)">
    <div class="modal-h"><div><h3 id="hpT">Plan {h.title}</h3><p>{h.minutes} minutes, {h.perWeek === 1 ? 'once' : `${h.perWeek} times`} a week. Nothing is added until you choose Add.</p></div></div>
    <div class="modal-b">
      {#if !items}
        {#if !err}<p class="callout" role="status">{tr('Looking at your calendar…')}</p>{/if}
      {:else}
        {#if rows.length && times}
          <div class="hplan" role="group" aria-label={tr('Suggested times')}>
            <b>{times.week > app.today ? tr('Next week') : tr('This week')}</b>
            {#each rows as r, i (i)}
              {@const p = problem(r)}
              <div class="hrow">
                <input type="checkbox" bind:checked={r.on} onchange={changed} disabled={busy} aria-label="Add session {i + 1}, {r.date ? day(r.date) : tr('no day')}" />
                <span class="hday">{r.date ? parseKey(r.date).toLocaleDateString(langNow(), { weekday: 'short' }) : ''}</span>
                <input class="sinput" type="date" min={app.today} bind:value={r.date} oninput={changed} disabled={busy || !r.on} aria-label="Day of session {i + 1}" />
                <input class="sinput" type="time" step="300" bind:value={r.time} oninput={changed} disabled={busy || !r.on} aria-label="Time of session {i + 1}" />
                {#if p}<small class:err-text={p.stop} role="status">{p.text}</small>{/if}
              </div>
            {/each}
            {#if times.pick.length < times.need}<p class="sintro">Only {times.pick.length} of {times.need} fit: the other days have a session or no free time.</p>{/if}
          </div>
        {:else if !err}<p class="callout">{planned.length ? tr('This week and next are planned, or have no free time.') : trn(h.minutes, 'No free {n} minute on another day, this week or next.', 'No free {n} minutes on another day, this week or next.')}</p>{/if}
        {#if asking}<p class="callout" role="status">{tr('AI is looking at these free times. You can already add the times above.')}</p>
        {:else if note}<p class="callout" role="status">{note}</p>{/if}
        {#if planned.length}
          <div class="hplan" role="group" aria-label={tr('Planned already')}>
            <b>{tr('Planned already')}</b>
            {#if several.length}<p class="sintro">More than one session is on {several.map(day).join(' and ')}. Each day counts once. Remove the ones you do not want.</p>{/if}
            {#each planned as it (it.id)}
              <div class="hrow"><Icon name="cal" size={14} /><span class="hwhen">{day(it.date)}, {fmtT(it.start ?? 0, app.settings.h12)}</span>
                {#if it.series || it.remote}<small>{tr('Change it in Calendar')}</small>{:else}<button class="btn ghost sm" disabled={busy} aria-label="Remove the session on {day(it.date)} at {fmtT(it.start ?? 0, app.settings.h12)}" onclick={() => remove(it)}>{tr('Remove')}</button>{/if}</div>
            {/each}
          </div>
        {/if}
      {/if}
      {#if err}<p class="callout" role="alert">{err}</p>{/if}
    </div>
    <div class="modal-f">
      <button class="btn" onclick={close} disabled={busy}>{tr('Cancel')}</button>
      {#if rows.length}<button class="btn primary" onclick={add} disabled={busy || !chosen.length || chosen.some((r) => problem(r)?.stop)}>{busy ? tr('Adding…') : `Add ${chosen.length} ${chosen.length === 1 ? 'session' : 'sessions'}`}</button>{/if}
    </div>
  </div>
</div>
{/if}

<style>
  .hplan{display:flex; flex-direction:column; gap:8px; font-size:13px}
  .hplan .sintro{margin:0; font-size:12.5px}
  .hrow{display:flex; align-items:center; gap:10px; flex-wrap:wrap}
  .hrow input[type=checkbox]{accent-color:var(--accent); width:16px; height:16px; margin:0}
  .hday{width:32px; color:var(--muted)}
  .hwhen{flex:1}
  .hrow small{color:var(--muted); font-size:12px}
  .hrow small.err-text{color:var(--danger)}
</style>
