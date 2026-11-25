<script lang="ts">
  // The spaces list: add, rename, color, active hours, weekly goal, hold, order, delete, and how
  // switching behaves. Shared by Settings › Spaces and the first-start setup; every change saves
  // at once. Feature docs: docs/features/09-spaces.md, docs/features/35-first-start-setup.md
  import Icon from './Icon.svelte';
  import { app, settingsChanged, saveSpace, activeSpaceNow, toast, fail, saveUi } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { applyLook } from '../lib/look';
  import { PALETTE } from '../lib/settings-index';
  import { DOWL, DOW, fmtT, halfHours, nowMinutes } from '../lib/time';
  import { SCHEDULE_PRESETS, schedulePreset, presetOf } from '../lib/presets';
  import type { HourRange, Schedule, Space } from '../lib/types';

  const S = $derived(app.settings);
  const t = (m: number) => fmtT(m, app.settings.h12);
  const changed = () => settingsChanged();

  const dayOrder = $derived([0, 1, 2, 3, 4, 5, 6].map((i) => (i + app.settings.weekStart) % 7));
  const fmtH = (m: number) => (m === 1440 ? 'midnight' : t(m));
  const rangeTxt = (r: HourRange) => (r.from === 0 && r.to === 1440 ? 'all day' : `${fmtH(r.from)} to ${fmtH(r.to)}`);
  function summary(s: Schedule) {
    const p = SCHEDULE_PRESETS.find(([k]) => JSON.stringify(schedulePreset(k)) === JSON.stringify(s));
    if (p) return p[1];
    const groups: { r: HourRange; days: number[] }[] = [];
    let last: { r: HourRange; days: number[] } | null = null;
    for (const d of dayOrder) {
      const r = s[d];
      if (!r) { last = null; continue; }
      if (last && last.r.from === r.from && last.r.to === r.to) last.days.push(d); else { last = { r, days: [d] }; groups.push(last); }
    }
    return groups.map((g) => (g.days.length > 2 ? `${DOW[g.days[0]]}–${DOW[g.days[g.days.length - 1]]}` : g.days.map((d) => DOW[d]).join(', ')) + ' ' + rangeTxt(g.r)).join(' · ');
  }

  /** Names offered with one click under Add a space, minus the ones already there. */
  const IDEAS = ['Health', 'Family', 'School', 'Side project', 'Finances', 'Volunteering'];
  const ideas = $derived(IDEAS.filter((n) => !app.spaces.some((s) => s.name.toLowerCase() === n.toLowerCase())));

  let pick = $state<string | null>(null);
  let sched = $state<string | null>(null);
  let newName = $state('');
  let spaceMsg = $state('');
  async function putSpace(s: Space) { try { await saveSpace(s); } catch (e) { fail(e); } }
  function setColor(s: Space, c: string) { void putSpace({ ...s, color: c.toUpperCase() }); }
  function setDay(s: Space, d: number, on: boolean) { const sc = [...s.schedule]; sc[d] = on ? { from: 540, to: 1080 } : null; void putSpace({ ...s, schedule: sc }); }
  function setFrom(s: Space, d: number, v: number) { const sc = [...s.schedule], r = sc[d]; if (!r) return; sc[d] = { from: v, to: Math.max(r.to, v + 30) }; void putSpace({ ...s, schedule: sc }); }
  function setTo(s: Space, d: number, v: number) { const sc = [...s.schedule], r = sc[d]; if (!r) return; sc[d] = { from: Math.min(r.from, v - 30), to: v }; void putSpace({ ...s, schedule: sc }); }
  function copyDay(s: Space, d: number) { const r = s.schedule[d]; if (!r) return; void putSpace({ ...s, schedule: s.schedule.map((x) => (x ? { ...r } : null)) }); }
  async function move(s: Space, dir: number) {
    const i = app.spaces.findIndex((x) => x.id === s.id), j = i + dir;
    if (j < 0 || j >= app.spaces.length) return;
    const list = [...app.spaces]; [list[i], list[j]] = [list[j], list[i]];
    app.spaces = list;
    await backend.reorderSpaces(list.map((x) => x.id)).catch(fail);
  }
  async function rename(s: Space, name: string) {
    const n = name.trim();
    if (!n) { spaceMsg = `${s.id}|A space needs a name.`; return; }
    if (app.spaces.some((x) => x.id !== s.id && x.name.toLowerCase() === n.toLowerCase())) { spaceMsg = `${s.id}|Another space is called ${n}.`; return; }
    spaceMsg = '';
    await putSpace({ ...s, name: n });
  }
  function slug(name: string) {
    const base = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'space';
    let id = base, i = 2;
    while (app.spaces.some((x) => x.id === id) || ['all', 'shared', 'mine', 'free'].includes(id)) id = `${base}-${i++}`;
    return id;
  }
  async function addSpace(name = newName) {
    const n = name.trim();
    if (!n) { spaceMsg = 'add|Type a name first.'; return; }
    if (app.spaces.some((x) => x.name.toLowerCase() === n.toLowerCase())) { spaceMsg = `add|There is already a space called ${n}.`; return; }
    const used = new Set(app.spaces.map((s) => s.color.toUpperCase()));
    const color = PALETTE.find((c) => !used.has(c)) ?? PALETTE[0];
    await putSpace({ id: slug(n), name: n, color, schedule: schedulePreset('none'), hold: false, goalHours: null });
    newName = ''; spaceMsg = '';
    toast(`Added ${n}. Move calendars into it under Accounts.`);
  }
  async function delSpace(s: Space) {
    if (app.spaces.length <= 1) { spaceMsg = `${s.id}|Keep at least one space.`; return; }
    try {
      await backend.deleteSpace(s.id);
      app.spaces = app.spaces.filter((x) => x.id !== s.id);
      if (app.space === s.id) { app.space = 'all'; saveUi(); }
      applyLook();
      toast(`Deleted ${s.name}. Its events now show under All.`);
    } catch (e) { fail(e); }
  }
  const act = $derived(activeSpaceNow());
</script>

<div class="sedit">
  <div class="snow">{#if act}<span class="dot sp-{act.id}"></span>{/if}<span>Right now ({DOW[new Date().getDay()]} {t(nowMinutes())}) the active hours point to <b>{act ? act.name : 'no space'}</b>.{S.autoSwitch ? '' : ' Switching is off, so you pick the space yourself.'}</span></div>
  <div class="sgroup">
    {#each app.spaces as sp, i (sp.id)}
      <div class="spacerow sp-{sp.id}">
        <button type="button" class="swatchbtn" aria-label="Change the color of {sp.name}" aria-expanded={pick === sp.id} onclick={() => (pick = pick === sp.id ? null : sp.id)}></button>
        <input class="sname" value={sp.name} aria-label="Name of {sp.name}" maxlength="24" onchange={(e) => rename(sp, (e.target as HTMLInputElement).value)} />
        <button type="button" class="schedbtn" aria-expanded={sched === sp.id} aria-label="Active hours for {sp.name}: {summary(sp.schedule)}" title="Active hours: {summary(sp.schedule)}" onclick={() => (sched = sched === sp.id ? null : sp.id)}><Icon name="snooze" size={14} /><span class="t">{summary(sp.schedule)}</span><span class="chev">{sched === sp.id ? '▲' : '▼'}</span></button>
        <span class="cnt">Goal <select class="ssel" aria-label="Weekly goal for {sp.name}" value={sp.goalHours ?? 0} onchange={(e) => putSpace({ ...sp, goalHours: Number((e.target as HTMLSelectElement).value) || null })}>{#each [0, 2, 4, 6, 8, 10, 14, 20, 25, 30, 35, 40, 45] as h (h)}<option value={h}>{h ? `${h} h a week` : 'None'}</option>{/each}</select></span>
        <span class="acts"><button type="button" class="btn ghost sm" aria-label="Move {sp.name} up" disabled={i === 0} onclick={() => move(sp, -1)}>↑</button><button type="button" class="btn ghost sm" aria-label="Move {sp.name} down" disabled={i === app.spaces.length - 1} onclick={() => move(sp, 1)}>↓</button><button type="button" class="btn ghost sm" aria-label="Delete {sp.name}" onclick={() => delSpace(sp)}>Delete</button></span>
      </div>
      {#if pick === sp.id}
        <div class="picker">{#each PALETTE as c (c)}<button type="button" class="sw" style="background:{c}" aria-label="Color {c}" aria-pressed={c.toLowerCase() === sp.color.toLowerCase()} onclick={() => setColor(sp, c)}></button>{/each}<label>Custom <input type="color" value={sp.color} onchange={(e) => setColor(sp, (e.target as HTMLInputElement).value)} /></label></div>
      {/if}
      {#if sched === sp.id}
        {@const cur = presetOf(sp.schedule)}{@const first = dayOrder.find((d) => sp.schedule[d])}
        <div class="schedpanel">
          <div class="hd"><b>Active hours for {sp.name}</b><span>Tick the days you are in {sp.name} and set the hours for each. Where two spaces overlap, the one higher in the list wins.</span></div>
          <div class="presets"><span>Start from</span>{#each SCHEDULE_PRESETS as [k, l] (k)}<button type="button" class="btn sm" aria-pressed={cur === k} onclick={() => putSpace({ ...sp, schedule: schedulePreset(k) })}>{l}</button>{/each}</div>
          <div class="days">
            {#each dayOrder as d (d)}
              {@const r = sp.schedule[d]}
              <label><input type="checkbox" checked={!!r} onchange={(e) => setDay(sp, d, (e.target as HTMLInputElement).checked)} />{DOWL[d]}</label>
              {#if r}
                <select class="ssel" aria-label="{DOWL[d]} from" value={r.from} onchange={(e) => setFrom(sp, d, Number((e.target as HTMLSelectElement).value))}>{#each halfHours(0, 1410, S.h12) as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
                <span class="to">to</span>
                <select class="ssel" aria-label="{DOWL[d]} until" value={r.to} onchange={(e) => setTo(sp, d, Number((e.target as HTMLSelectElement).value))}>{#each halfHours(30, 1440, S.h12) as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
              {:else}<span class="off">Not active</span>{/if}
            {/each}
          </div>
          {#if first !== undefined && sp.schedule.filter(Boolean).length > 1}<div><button type="button" class="btn sm" onclick={() => copyDay(sp, first)}>Use {DOWL[first]}’s hours on every ticked day</button></div>{/if}
          <div class="holdrow"><div class="tx"><b>Hold notifications outside these hours</b><span>Reminders from {sp.name} wait until its hours start.</span></div><input type="checkbox" class="switch" role="switch" checked={sp.hold} onchange={(e) => putSpace({ ...sp, hold: (e.target as HTMLInputElement).checked })} aria-label="Hold notifications" /></div>
        </div>
      {/if}
      {#if spaceMsg.startsWith(sp.id + '|')}<div class="smsg">{spaceMsg.split('|')[1]}</div>{/if}
    {/each}
    <div class="srow addrow"><div class="tx"><b>Add a space</b><span>For example Health, Family or School.</span></div><div class="ctl"><input class="sinput" placeholder="Name" maxlength="24" aria-label="New space name" bind:value={newName} onkeydown={(e) => { if (e.key === 'Enter') void addSpace(); }} /><button type="button" class="btn primary" onclick={() => addSpace()}>Add space</button></div>
      {#if ideas.length}<div class="ideas"><span>Or add</span>{#each ideas as n (n)}<button type="button" class="btn sm" aria-label="Add {n}" onclick={() => addSpace(n)}>+ {n}</button>{/each}</div>{/if}
    </div>
    {#if spaceMsg.startsWith('add|')}<div class="smsg">{spaceMsg.split('|')[1]}</div>{/if}
  </div>
  <div class="sgroup"><h3>Behavior</h3>
    <div class="srow"><div class="tx"><b>Switch spaces on a schedule</b><span>When a space’s active hours start, the title bar switches to it. You can still pick another space by hand.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.autoSwitch} onchange={changed} aria-label="Switch spaces on a schedule" /></div></div>
    <div class="srow"><div class="tx"><b>Show other spaces as busy</b><span>Inside a space, events from the others appear as gray busy time with no details.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.busyOthers} onchange={changed} aria-label="Show other spaces as busy" /></div></div>
  </div>
</div>

<style>
  .sedit{container-type:inline-size; display:flex; flex-direction:column}
  .addrow{flex-wrap:wrap}
  .ideas{flex-basis:100%; display:flex; flex-wrap:wrap; gap:6px; align-items:center}
  .ideas > span{font-size:12.5px; color:var(--muted); margin-right:4px}
  /* Narrow (the setup dialog, small windows): name and buttons on one line, hours and goal below. */
  @container (max-width:720px){
    .spacerow{grid-template-columns:30px minmax(0,1fr) auto; grid-template-areas:"sw name acts" ". sched goal"; row-gap:8px}
    .swatchbtn{grid-area:sw}
    .sname{grid-area:name}
    .schedbtn{grid-area:sched}
    .cnt{grid-area:goal}
    .acts{grid-area:acts}
    .schedpanel,.picker{padding-left:16px}
    .days{grid-template-columns:110px auto auto auto}
  }
</style>
