<script lang="ts">
  // Guests of an event, their answers, and when they are free. Guests are only for calendars
  // whose server sends the invitations and records the answers; TimeStack never sends them.
  // Free/busy is asked only while the event window is open with guests in it, and only start
  // and end times come back, never titles.
  // Feature doc: docs/features/45-guests.md
  import { backend } from '../lib/backend';
  import { app, personOf } from '../lib/state.svelte';
  import { addKey, fmtDayKey, fmtT, parseKey, todayKey } from '../lib/time';
  import { ANSWERS as ANSWER, NO_INVITES, type Calendar, type FreeBusy, type Guest, type PersonSuggestion } from '../lib/types';
  import { tr } from '../lib/i18n.svelte';

  let { guests = $bindable(), calendar, organizer, date, start, end, space, itemId, onpick }: {
    guests: Guest[]; calendar: Calendar | undefined; organizer: string; date: string; start: number | null; end: number | null;
    space: string; itemId: string; onpick: (date: string, start: number) => void;
  } = $props();

  const DAYS = 7;

  const theirs = $derived(!!organizer);
  const can = $derived(!!calendar?.invites && !theirs);
  const label = (g: Guest) => g.name || personOf(g.address)?.name || g.address;
  const isAddress = (a: string) => /^[^\s@<>,;"]+@[^\s@<>,;"]+\.[^\s@<>,;"]+$/.test(a);

  // ------------------------------------------------------------ adding and removing
  let text = $state('');
  let sug = $state<{ list: PersonSuggestion[]; i: number } | null>(null);
  let sugTimer: ReturnType<typeof setTimeout> | undefined;
  function typed() {
    clearTimeout(sugTimer);
    const q = text.trim();
    if (q.length < 2) { sug = null; return; }
    sugTimer = setTimeout(async () => {
      const list = (await backend.peopleSuggest(q).catch(() => [])).filter((s) => !guests.some((g) => g.address === s.address.toLowerCase())).slice(0, 6);
      sug = list.length && text.trim() === q ? { list, i: 0 } : null;
    }, 120);
  }
  function add(address: string, name = '') {
    const a = address.trim().toLowerCase();
    if (!isAddress(a) || guests.some((g) => g.address === a)) return;
    guests = [...guests, { address: a, name: name.trim(), answer: 'none' }];
    // A typed address gets the name Contacts or mail has for it.
    if (!name.trim()) void backend.peopleSuggest(a).then((l) => {
      const s = l.find((x) => x.address.toLowerCase() === a && x.name && x.name !== x.address);
      if (s) guests = guests.map((g) => (g.address === a && !g.name ? { ...g, name: s.name } : g));
    }).catch(() => {});
  }
  /** Adds what was typed: the suggestion picked, or each address in it. */
  function take(s?: PersonSuggestion) {
    if (s) add(s.address, s.name);
    else for (const a of text.split(/[\s,;]+/)) add(a.replace(/^.*<|>$/g, ''));
    text = ''; sug = null;
  }
  function keys(e: KeyboardEvent) {
    if (sug && e.key === 'ArrowDown') { e.preventDefault(); sug.i = (sug.i + 1) % sug.list.length; }
    else if (sug && e.key === 'ArrowUp') { e.preventDefault(); sug.i = (sug.i - 1 + sug.list.length) % sug.list.length; }
    else if (sug && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); sug = null; }
    else if ((e.key === 'Enter' || e.key === ',' || e.key === ';' || (e.key === 'Tab' && sug)) && text.trim()) { e.preventDefault(); take(sug?.list[sug.i]); }
    else if (e.key === 'Backspace' && !text && guests.length) guests = guests.slice(0, -1);
  }
  const remove = (g: Guest) => (guests = guests.filter((x) => x !== g));

  // ------------------------------------------------------------ free/busy
  let fb = $state<FreeBusy | null>(null);
  let fbErr = $state('');
  let asked = 0;
  $effect(() => {
    const cal = calendar?.id, on = can, addrs = guests.map((g) => g.address), day = date;
    if (!cal || !on || !addrs.length || !day) { fb = null; return; }
    const n = ++asked;
    const timer = setTimeout(async () => {
      try { const r = await backend.freeBusy(cal, addrs, day, DAYS); if (n === asked) { fb = r; fbErr = ''; } }
      catch (e) { if (n === asked) { fb = null; fbErr = String(e instanceof Error ? e.message : e); } }
    }, 300);
    return () => clearTimeout(timer);
  });

  /** A guest's busy times on day `k`, in minutes from midnight. */
  function busyOn(busy: [number, number][], k: string): { from: number; to: number }[] {
    const d0 = parseKey(k).getTime(), d1 = parseKey(addKey(k, 1)).getTime();
    return busy.filter(([s, e]) => e > d0 && s < d1).map(([s, e]) => ({ from: Math.max(0, Math.round((s - d0) / 60000)), to: Math.min(1440, Math.round((e - d0) / 60000)) }));
  }
  /** Your active hours on day `k`: the space's hours, or 9 to 5 on weekdays. */
  function hoursOn(k: string): { from: number; to: number } | null {
    const wd = parseKey(k).getDay();
    const sched = app.spaces.find((s) => s.id === space)?.schedule;
    if (sched) return sched[wd] ?? null;
    return wd === 0 || wd === 6 ? null : { from: 9 * 60, to: 17 * 60 };
  }
  const len = $derived(start !== null && end !== null && end > start ? end - start : Number(app.settings.evLen) || 30);
  const shared = $derived(fb ? fb.people.filter((p) => p.busy) : []);
  const notShared = $derived(fb ? fb.people.filter((p) => !p.busy) : []);
  const span = $derived.by(() => {
    const h = hoursOn(date) ?? { from: 8 * 60, to: 18 * 60 };
    const from = Math.min(h.from, start ?? h.from), to = Math.max(h.to, end ?? h.to);
    return { from: Math.floor(from / 60) * 60, to: Math.max(Math.floor(from / 60) * 60 + 60, Math.ceil(to / 60) * 60) };
  });
  const pct = (m: number) => `${((Math.min(Math.max(m, span.from), span.to) - span.from) / (span.to - span.from)) * 100}%`;
  const wide = (a: number, b: number) => `${(Math.max(0, Math.min(b, span.to) - Math.max(a, span.from)) / (span.to - span.from)) * 100}%`;
  const nameOf = (address: string) => { const g = guests.find((x) => x.address === address); return g ? label(g) : address; };

  /** The next three times, within your active hours, when you and every guest who shares free/busy are free. */
  const times = $derived.by(() => {
    if (!fb || !shared.length) return [];
    const out: { date: string; start: number }[] = [];
    const now = new Date(), today = todayKey(), nowMin = now.getHours() * 60 + now.getMinutes();
    for (let d = 0; d < DAYS && out.length < 3; d++) {
      const k = addKey(date, d), open = hoursOn(k);
      if (!open || k < today) continue;
      const busy = [
        ...shared.flatMap((p) => busyOn(p.busy ?? [], k)),
        ...app.items.filter((o) => o.id !== itemId && o.date === k && o.start !== null && o.end !== null && o.kind !== 'task').map((o) => ({ from: o.start ?? 0, to: o.end ?? 0 })),
      ];
      for (let m = Math.ceil(open.from / 30) * 30; m + len <= open.to && out.length < 3; m += 30) {
        if ((k === today && m < nowMin) || (k === date && m === start)) continue;
        if (!busy.some((b) => b.from < m + len && b.to > m)) out.push({ date: k, start: m });
      }
    }
    return out;
  });
  const busyText = (b: { from: number; to: number }[]) => (b.length ? tr('busy {times}', { times: b.map((x) => tr('{from} to {to}', { from: fmtT(x.from, app.settings.h12), to: fmtT(x.to, app.settings.h12) })).join(', ') }) : tr('free all day'));
</script>

<label for="ed-guests">{tr('Guests')}</label>
<div class="guests">
  {#if guests.length}
    <ul class="glist" aria-label={tr('Guests')}>
      {#each guests as g (g.address)}
        <li class="gchip"><span class="gname" title={g.address}>{label(g)}</span><span class="gans" data-a={g.answer}>{tr(ANSWER[g.answer])}</span>{#if can}<button type="button" class="gx" aria-label={tr('Remove {name}', { name: label(g) })} onclick={() => remove(g)}>×</button>{/if}</li>
      {/each}
    </ul>
  {/if}
  {#if theirs}
    <p class="ghint">{tr('Invited by {name}. Only they can change the guests.', { name: personOf(organizer)?.name || organizer })}</p>
  {:else if !calendar?.invites}
    <input id="ed-guests" class="sinput" disabled placeholder={tr('Guests')} aria-describedby="ed-guests-why" />
    <p class="ghint" id="ed-guests-why">{tr(NO_INVITES)}</p>
    {#if guests.length}<p class="callout gwarn" role="alert">{tr('Remove the guests or pick another calendar to save.')}</p>{/if}
  {:else}
    <div class="gwrap">
      <input id="ed-guests" class="sinput" bind:value={text} oninput={typed} onkeydown={keys} onblur={() => setTimeout(() => (sug = null), 150)}
        placeholder={tr('Add people by name or email address')} autocomplete="off"
        role="combobox" aria-expanded={!!sug} aria-controls="gSug" aria-autocomplete="list" aria-activedescendant={sug ? `gSug${sug.i}` : undefined} />
      {#if sug}
        <div class="gsugs" id="gSug" role="listbox" aria-label={tr('People to invite')}>
          {#each sug.list as s, i (s.address)}<div id="gSug{i}" role="option" tabindex="-1" aria-selected={sug.i === i} class="gsug" onmousedown={(e) => { e.preventDefault(); take(s); }}><b>{s.name || s.address}</b><small>{s.address}{s.person ? ' · ' + tr('Contacts') : ''}</small></div>{/each}
        </div>
      {/if}
    </div>
    {#if guests.length}
      <div class="fb" role="group" aria-label={tr('When guests are free')}>
        {#if fbErr}<p class="ghint">{fbErr}</p>{:else if !fb}<p class="ghint">{tr('Asking when they are free…')}</p>{:else}
          <div class="fbscale" aria-hidden="true"><span>{fmtT(span.from, app.settings.h12)}</span><span>{fmtDayKey(date)}</span><span>{fmtT(span.to, app.settings.h12)}</span></div>
          {#each fb.people as p (p.address)}
            {@const b = p.busy ? busyOn(p.busy, date) : []}
            <div class="fbrow"><span class="fbname">{nameOf(p.address)}</span>
              <div class="fbbar" class:off={!p.busy} role="img" aria-label="{nameOf(p.address)}: {p.busy ? busyText(b) : tr('not shared')}">
                {#if p.busy}{#each b as x (x.from)}<span class="fbbusy" style:left={pct(x.from)} style:width={wide(x.from, x.to)}></span>{/each}{:else}<span class="fbns">{tr('Not shared')}</span>{/if}
                {#if start !== null && end !== null}<span class="fbme" style:left={pct(start)} style:width={wide(start, end)}></span>{/if}
              </div>
            </div>
          {/each}
          {#if fb.note}<p class="ghint">{fb.note}</p>{/if}
          {#if shared.length}
            <div class="fbfind" role="group" aria-label={tr('Find a time')}><span class="ghint">{tr('Find a time')}</span>
              {#if times.length}{#each times as x (x.date + x.start)}<button type="button" class="btn sm" onclick={() => onpick(x.date, x.start)}>{fmtDayKey(x.date)}, {fmtT(x.start, app.settings.h12)}</button>{/each}
              {:else}<span class="ghint">{tr('No time in the next {n} days when everyone is free.', { n: DAYS })}</span>{/if}
            </div>
            {#if notShared.length}<p class="ghint">{tr('Not counted, as they do not share when they are free: {names}.', { names: notShared.map((p) => nameOf(p.address)).join(', ') })}</p>{/if}
          {/if}
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .guests{display:flex; flex-direction:column; gap:8px; min-width:0}
  .glist{list-style:none; margin:0; padding:0; display:flex; flex-wrap:wrap; gap:6px}
  .gchip{display:inline-flex; align-items:center; gap:6px; padding:2px 4px 2px 8px; border:1px solid var(--line); border-radius:4px; font-size:12.5px; max-width:100%}
  .gname{overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .gans{color:var(--muted); font-size:11.5px; white-space:nowrap}
  .gans[data-a=declined]{color:var(--danger)}
  .gx{border:0; background:none; color:var(--muted); cursor:pointer; width:20px; height:20px; border-radius:4px; font-size:14px; line-height:1}
  .gx:hover{background:var(--sunken); color:var(--fg)}
  .ghint{margin:0; font-size:12px; color:var(--muted)}
  .gwarn{margin:0}
  .gwrap{position:relative}
  .gwrap .sinput{width:100%}
  .gsugs{position:absolute; left:0; right:0; top:calc(100% + 4px); z-index:6; padding:4px; background:var(--surface); border:1px solid var(--line-strong); border-radius:8px; box-shadow:var(--shadow)}
  .gsug{display:flex; flex-direction:column; padding:6px 9px; border-radius:4px; cursor:pointer}
  .gsug small{color:var(--muted); font-size:12px}
  .gsug[aria-selected=true], .gsug:hover{background:var(--sunken)}
  .fb{display:flex; flex-direction:column; gap:6px}
  .fbscale{display:flex; justify-content:space-between; font-size:11px; color:var(--muted); margin-left:112px}
  .fbrow{display:flex; align-items:center; gap:8px}
  .fbname{width:104px; flex:none; font-size:12px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .fbbar{position:relative; flex:1; height:16px; border-radius:2px; border:1px solid var(--line)}
  .fbbar.off{border:1px dashed var(--line-strong)}
  .fbbusy{position:absolute; top:0; bottom:0; background:var(--line-strong)}
  .fbme{position:absolute; top:-2px; bottom:-2px; border:1.5px solid var(--accent); border-radius:2px}
  .fbns{position:absolute; inset:0; display:flex; align-items:center; justify-content:center; font-size:11px; color:var(--muted)}
  .fbfind{display:flex; flex-wrap:wrap; align-items:center; gap:6px}
</style>
