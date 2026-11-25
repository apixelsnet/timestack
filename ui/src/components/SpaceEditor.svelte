<script lang="ts">
  // The spaces list: add, rename, color, order (drag the handle, or arrow keys on it), delete
  // with Undo, and whether other spaces show as busy. Shared by Settings › Spaces and the
  // first-start setup; every change saves at once. Feature docs: docs/features/09-spaces.md, docs/features/35-first-start-setup.md
  import Icon from './Icon.svelte';
  import { tick } from 'svelte';
  import { app, settingsChanged, saveSpace, toast, fail, saveUi } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { applyLook } from '../lib/look';
  import { PALETTE } from '../lib/settings-index';
  import type { Space } from '../lib/types';

  const changed = () => settingsChanged();

  /** Names offered with one click under Add a space, minus the ones already there. */
  const IDEAS = ['Health', 'Family', 'School', 'Side project', 'Finances', 'Volunteering'];
  const ideas = $derived(IDEAS.filter((n) => !app.spaces.some((s) => s.name.toLowerCase() === n.toLowerCase())));

  let pick = $state<string | null>(null);
  let newName = $state('');
  let spaceMsg = $state('');
  async function putSpace(s: Space) { try { await saveSpace(s); } catch (e) { fail(e); } }
  function setColor(s: Space, c: string) { void putSpace({ ...s, color: c.toUpperCase() }); }
  /** Puts the spaces in a new order, saves it and tells screen readers where the space went. */
  async function reorder(list: Space[], moved: Space) {
    app.spaces = list;
    live = `${moved.name} moved to position ${list.findIndex((x) => x.id === moved.id) + 1} of ${list.length}.`;
    await backend.reorderSpaces(list.map((x) => x.id)).catch(fail);
  }
  async function move(s: Space, dir: number) {
    const i = app.spaces.findIndex((x) => x.id === s.id), j = i + dir;
    if (i < 0 || j < 0 || j >= app.spaces.length) return;
    const list = [...app.spaces]; [list[i], list[j]] = [list[j], list[i]];
    await reorder(list, s);
    await tick();
    document.querySelector<HTMLElement>(`[data-grip="${s.id}"]`)?.focus();
  }

  // Drag to reorder: the row follows the pointer and the others slide aside to show where it lands.
  // Positions are kept in the scroll container's content coordinates, and the container scrolls
  // when the pointer nears its top or bottom edge, so a long list or a small window still works.
  type Drag = { id: string; from: number; to: number; dy: number; y0: number; tops: number[]; mids: number[]; step: number };
  let drag = $state<Drag | null>(null);
  let live = $state('');
  let group: HTMLElement;
  let scroller: HTMLElement = document.documentElement;
  let pointerY = 0;
  let frame = 0;
  function scrollParent(el: HTMLElement): HTMLElement {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const o = getComputedStyle(p).overflowY;
      if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) return p;
    }
    return document.documentElement;
  }
  function gripDown(e: PointerEvent, i: number, s: Space) {
    if (e.button !== 0 || drag) return;
    pick = null; spaceMsg = '';
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    scroller = scrollParent(group);
    pointerY = e.clientY;
    drag = { id: s.id, from: i, to: i, dy: 0, y0: e.clientY + scroller.scrollTop, tops: [], mids: [], step: 0 };
    frame = requestAnimationFrame(edgeScroll);
  }
  function follow() {
    if (!drag) return;
    if (!drag.tops.length) {
      // Measured on the first move, after any open color or hours panel has closed.
      const top = scroller.scrollTop;
      const r = [...group.querySelectorAll<HTMLElement>(':scope > .spacerow')].map((x) => x.getBoundingClientRect());
      drag.tops = r.map((x) => x.top + top);
      drag.mids = r.map((x) => x.top + top + x.height / 2);
      drag.step = r[drag.from].height + (r.length > 1 ? r[1].top - r[0].bottom : 0);
    }
    const { tops, mids, from } = drag;
    drag.dy = Math.min(Math.max(pointerY + scroller.scrollTop - drag.y0, tops[0] - tops[from]), tops[tops.length - 1] - tops[from]);
    const center = mids[from] + drag.dy;
    drag.to = mids.filter((m, k) => k !== from && m < center).length;
  }
  function edgeScroll() {
    if (!drag) return;
    const box = scroller === document.documentElement ? { top: 0, bottom: innerHeight } : scroller.getBoundingClientRect();
    const edge = 48, near = Math.min(pointerY - box.top, box.bottom - pointerY);
    if (near < edge) {
      const before = scroller.scrollTop;
      scroller.scrollTop += Math.sign(pointerY - (box.top + box.bottom) / 2) * Math.ceil((edge - Math.max(near, 0)) / 4);
      if (scroller.scrollTop !== before) follow();
    }
    frame = requestAnimationFrame(edgeScroll);
  }
  function gripMove(e: PointerEvent) {
    if (!drag) return;
    pointerY = e.clientY;
    follow();
  }
  function endDrag() { cancelAnimationFrame(frame); drag = null; }
  function gripUp() {
    if (!drag) return;
    const { from, to } = drag;
    endDrag();
    if (to === from) return;
    const list = [...app.spaces], [s] = list.splice(from, 1);
    list.splice(to, 0, s);
    void reorder(list, s);
  }
  function gripKey(e: KeyboardEvent, s: Space) {
    if (e.key === 'Escape' && drag) { endDrag(); return; }
    if (drag) return;
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); void move(s, e.key === 'ArrowUp' ? -1 : 1); }
  }
  /** How far a row sits from its place while a row is dragged. */
  function shift(i: number) {
    if (!drag) return 0;
    if (i === drag.from) return drag.dy;
    if (drag.from < drag.to && i > drag.from && i <= drag.to) return -drag.step;
    if (drag.to < drag.from && i >= drag.to && i < drag.from) return drag.step;
    return 0;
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
    await putSpace({ id: slug(n), name: n, color, schedule: [null, null, null, null, null, null, null], hold: false, goalHours: null });
    newName = ''; spaceMsg = '';
    toast(`Added ${n}. Move calendars into it under Accounts.`);
  }
  async function delSpace(s: Space) {
    if (app.spaces.length <= 1) { spaceMsg = `${s.id}|Keep at least one space.`; return; }
    const order = app.spaces.map((x) => x.id);
    try {
      await backend.deleteSpace(s.id);
      app.spaces = app.spaces.filter((x) => x.id !== s.id);
      if (pick === s.id) pick = null;
      if (app.space === s.id) { app.space = 'all'; saveUi(); }
      applyLook();
      toast(`Deleted ${s.name}. Its events now show under All.`, { action: 'Undo', fn: () => { void undoDelete(s, order); } });
    } catch (e) { fail(e); }
  }
  async function undoDelete(s: Space, order: string[]) {
    try {
      await saveSpace(s);
      const list = [...app.spaces].sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
      app.spaces = list;
      await backend.reorderSpaces(list.map((x) => x.id));
    } catch (e) { fail(e); }
  }
</script>

<div class="sedit">
  <span id="spaces-grip-hint" class="sr">Drag to reorder, or press the Up and Down arrow keys.</span>
  <span class="sr" aria-live="polite">{live}</span>
  <div class="sgroup" bind:this={group}>
    {#each app.spaces as sp, i (sp.id)}
      <div class="spacerow sp-{sp.id}" class:lifted={drag?.id === sp.id} class:sliding={drag && drag.id !== sp.id} style:transform={drag ? `translateY(${shift(i)}px)` : null}>
        <button type="button" class="grip" data-grip={sp.id} aria-label="Reorder {sp.name}" aria-describedby="spaces-grip-hint" title="Drag to reorder" onpointerdown={(e) => gripDown(e, i, sp)} onpointermove={gripMove} onpointerup={gripUp} onpointercancel={endDrag} onkeydown={(e) => gripKey(e, sp)}><Icon name="grip" size={16} /></button>
        <button type="button" class="swatchbtn" aria-label="Change the color of {sp.name}" aria-expanded={pick === sp.id} onclick={() => (pick = pick === sp.id ? null : sp.id)}></button>
        <input class="sname" value={sp.name} aria-label="Name of {sp.name}" maxlength="24" onchange={(e) => rename(sp, (e.target as HTMLInputElement).value)} />
        <button type="button" class="btn ghost sm del" aria-label="Delete {sp.name}" title="Delete" onclick={() => delSpace(sp)}><Icon name="trash" size={14} /></button>
      </div>
      {#if pick === sp.id}
        <div class="picker">{#each PALETTE as c (c)}<button type="button" class="sw" style="background:{c}" aria-label="Color {c}" aria-pressed={c.toLowerCase() === sp.color.toLowerCase()} onclick={() => setColor(sp, c)}></button>{/each}<label>Custom <input type="color" value={sp.color} onchange={(e) => setColor(sp, (e.target as HTMLInputElement).value)} /></label></div>
      {/if}
      {#if spaceMsg.startsWith(sp.id + '|')}<div class="smsg">{spaceMsg.split('|')[1]}</div>{/if}
    {/each}
    <div class="srow addrow"><div class="tx"><b>Add a space</b><span>For example Health, Family or School.</span></div><div class="ctl"><input class="sinput" placeholder="Name" maxlength="24" aria-label="New space name" bind:value={newName} onkeydown={(e) => { if (e.key === 'Enter') void addSpace(); }} /><button type="button" class="btn primary" onclick={() => addSpace()}>Add space</button></div>
      {#if ideas.length}<div class="ideas"><span>Or add</span>{#each ideas as n (n)}<button type="button" class="btn sm" aria-label="Add {n}" onclick={() => addSpace(n)}>+ {n}</button>{/each}</div>{/if}
    </div>
    {#if spaceMsg.startsWith('add|')}<div class="smsg">{spaceMsg.split('|')[1]}</div>{/if}
  </div>
  <div class="sgroup"><h3>Behavior</h3>
    <div class="srow"><div class="tx"><b>Show other spaces as busy</b><span>Inside a space, events from the others appear as gray busy time with no details.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.busyOthers} onchange={changed} aria-label="Show other spaces as busy" /></div></div>
  </div>
</div>

<style>
  .sedit{container-type:inline-size; display:flex; flex-direction:column}
  .addrow{flex-wrap:wrap}
  .ideas{flex-basis:100%; display:flex; flex-wrap:wrap; gap:6px; align-items:center}
  .ideas > span{font-size:12.5px; color:var(--muted); margin-right:4px}
  .sr{position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); white-space:nowrap}
  .grip{display:grid; place-items:center; width:20px; height:32px; padding:0; border:0; border-radius:4px; background:none; color:var(--muted); cursor:grab; touch-action:none}
  .grip:hover{color:var(--fg); background:var(--sunken)}
  .spacerow.lifted{position:relative; z-index:2; border-color:var(--accent); box-shadow:var(--shadow); user-select:none}
  .spacerow.lifted .grip{cursor:grabbing; color:var(--fg)}
  @media (prefers-reduced-motion: no-preference){ .spacerow.sliding{transition:transform .15s ease} }
  @container (max-width:560px){ .picker{padding-left:16px} }
</style>
