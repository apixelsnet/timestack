<script lang="ts">
  // The spaces list: add and edit in a window, order (drag the handle, or arrow keys on it), delete
  // with Undo, and whether other spaces show as busy. Shared by Settings › Spaces and the
  // first-start setup. Feature docs: docs/features/09-spaces.md, docs/features/35-first-start-setup.md
  import Icon from './Icon.svelte';
  import PageBar from './PageBar.svelte';
  import RowMenu from './RowMenu.svelte';
  import { tick } from 'svelte';
  import { Sortable } from '../lib/sortable.svelte';
  import { app, settingsChanged, saveSpace, toast, fail, saveUi } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { applyLook } from '../lib/look';
  import type { Space } from '../lib/types';
  import { tr } from '../lib/i18n.svelte';

  let { text = '' }: { text?: string } = $props();
  const changed = () => settingsChanged();
  const open = (id: string | null) => { app.dialog = { kind: 'space', id }; };
  /** Puts the spaces in a new order, saves it and tells screen readers where the space went. */
  async function reorder(list: Space[], moved: Space) {
    app.spaces = list;
    live = tr('{name} moved to position {n} of {total}.', { name: moved.name, n: list.findIndex((x) => x.id === moved.id) + 1, total: list.length });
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

  let live = $state('');
  const sort = new Sortable('.srow', (from, to) => {
    const list = [...app.spaces], [s] = list.splice(from, 1);
    list.splice(to, 0, s);
    void reorder(list, s);
  });
  function gripKey(e: KeyboardEvent, s: Space) {
    const dir = sort.key(e);
    if (dir) void move(s, dir);
  }
  async function delSpace(s: Space) {
    if (app.spaces.length <= 1) { toast(tr('Keep at least one space.')); return; }
    const order = app.spaces.map((x) => x.id);
    try {
      await backend.deleteSpace(s.id);
      app.spaces = app.spaces.filter((x) => x.id !== s.id);
      if (app.space === s.id) { app.space = 'all'; saveUi(); }
      applyLook();
      toast(tr('Deleted {name}. Its events now show under All.', { name: s.name }), { action: tr('Undo'), fn: () => { void undoDelete(s, order); } });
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

<div>
<PageBar {text} plain={!text} add="New space" onadd={() => open(null)} />
<span id="spaces-grip-hint" class="sr">{tr('Drag to reorder, or press the Up and Down arrow keys.')}</span>
<span class="sr" aria-live="polite">{live}</span>
<div class="glist" bind:this={sort.group}>
  {#each app.spaces as sp, i (sp.id)}
    <div class="srow" class:lifted={sort.drag?.id === sp.id} class:sliding={sort.drag && sort.drag.id !== sp.id} style:transform={sort.drag ? `translateY(${sort.shift(i)}px)` : null}>
      <button type="button" class="grip" data-grip={sp.id} aria-label={tr('Reorder {name}', { name: sp.name })} aria-describedby="spaces-grip-hint" title={tr('Drag to reorder')} onpointerdown={(e) => sort.down(e, i, sp.id)} onpointermove={sort.move} onpointerup={sort.up} onpointercancel={sort.cancel} onkeydown={(e) => gripKey(e, sp)}><Icon name="grip" size={14} /></button>
      <span class="spcolor sp-{sp.id}" aria-hidden="true"></span>
      <div class="tx"><b>{sp.name}</b></div>
      <div class="ctl"><RowMenu about={sp.name} actions={[{ text: tr('Edit'), run: () => open(sp.id) }, { text: tr('Move up'), off: i === 0, run: () => void move(sp, -1) }, { text: tr('Move down'), off: i === app.spaces.length - 1, run: () => void move(sp, 1) }, { text: tr('Delete'), danger: true, run: () => void delSpace(sp) }]} /></div>
    </div>
  {/each}
</div>
<div class="sgroup" style="margin:24px 0 0"><h3>{tr('Behavior')}</h3>
  <div class="srow"><div class="tx"><b>{tr('Show other spaces as busy')}</b><span>{tr('Inside a space, events from the others appear as gray busy time with no details.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" bind:checked={app.settings.busyOthers} onchange={changed} aria-label={tr('Show other spaces as busy')} /></div></div>
</div>
</div>

<style>
  .spcolor{flex:none; width:20px; height:20px; border-radius:4px; background:var(--c)}
</style>
