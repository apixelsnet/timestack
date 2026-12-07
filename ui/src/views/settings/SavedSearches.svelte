<script lang="ts">
  // Saved searches: edit, order and delete them (docs/features/10-filters-and-lenses.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import Icon from '../../components/Icon.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import { parseSearch, chipText } from '../../lib/searchwords';
  import type { SavedSearch } from '../../lib/types';

  const list = $derived(app.settings.savedSearches ?? []);
  function set(l: SavedSearch[]) { app.settings.savedSearches = l; settingsChanged(); }
  function remove(s: SavedSearch) {
    const before = list;
    set(list.filter((x) => x.id !== s.id));
    toast(`Deleted the saved search “${s.name}”.`, { action: 'Undo', fn: () => set(before) });
  }
  function actions(s: SavedSearch, at: number) {
    const move = (by: number) => () => { const l = [...list]; [l[at], l[at + by]] = [l[at + by], l[at]]; set(l); };
    return [
      { text: 'Move up', run: move(-1), off: at <= 0 },
      { text: 'Move down', run: move(1), off: at >= list.length - 1 },
      { text: 'Delete', danger: true, run: () => remove(s) },
    ];
  }
  const said = (q: string) => parseSearch(q).map((p) => chipText(p.word) ?? `“${p.word.value}”`).join(' · ');
</script>

<p class="sintro">A saved search looks in every folder but Spam and Trash. Saved searches show under Searches in the folder pane, with their unread emails, and in the command palette.</p>
<div class="sgroup">
  {#each list as s, i (s.id)}
    <div class="srow"><div class="tx"><b>{s.name}</b><span>{said(s.query)}</span></div><div class="ctl"><button type="button" class="btn" aria-label="Edit {s.name}" onclick={() => { app.dialog = { kind: 'search', id: s.id }; }}>Edit</button><RowMenu about={s.name} actions={actions(s, i)} /></div></div>
  {:else}
    <EmptyList icon="search" title="No saved searches yet" text="Search in Mail, then choose Save search under the search box." />
  {/each}
  <div class="srow"><div class="tx"><b>New saved search</b><span>Words, and search words such as from:, is:unread or in:archive.</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'search', id: null, query: '' }; }}><Icon name="add" size={13} />New saved search</button></div></div>
</div>
