<script lang="ts">
  // Saved searches: edit, order and delete them (docs/features/10-filters-and-lenses.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import Icon from '../../components/Icon.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import { parseSearch, chipText } from '../../lib/searchwords';
  import type { SavedSearch } from '../../lib/types';
  import { tr } from '../../lib/i18n.svelte';

  const list = $derived(app.settings.savedSearches ?? []);
  function set(l: SavedSearch[]) { app.settings.savedSearches = l; settingsChanged(); }
  function remove(s: SavedSearch) {
    const before = list;
    set(list.filter((x) => x.id !== s.id));
    toast(tr('Deleted the saved search “{name}”.', { name: s.name }), { action: tr('Undo'), fn: () => set(before) });
  }
  function actions(s: SavedSearch, at: number) {
    const move = (by: number) => () => { const l = [...list]; [l[at], l[at + by]] = [l[at + by], l[at]]; set(l); };
    return [
      { text: tr('Move up'), run: move(-1), off: at <= 0 },
      { text: tr('Move down'), run: move(1), off: at >= list.length - 1 },
      { text: 'Delete', danger: true, run: () => remove(s) },
    ];
  }
  const said = (q: string) => parseSearch(q).map((p) => chipText(p.word) ?? `“${p.word.value}”`).join(' · ');
</script>

<p class="sintro">{tr('A saved search looks in every folder but Spam and Trash. Saved searches show under Searches in the folder pane, with their unread emails, and in the command palette.')}</p>
<div class="sgroup">
  {#each list as s, i (s.id)}
    <div class="srow"><div class="tx"><b>{s.name}</b><span>{said(s.query)}</span></div><div class="ctl"><button type="button" class="btn" aria-label={tr('Edit {name}', { name: s.name })} onclick={() => { app.dialog = { kind: 'search', id: s.id }; }}>{tr('Edit')}</button><RowMenu about={s.name} actions={actions(s, i)} /></div></div>
  {:else}
    <EmptyList icon="search" title={tr('No saved searches yet')} text={tr('Search in Mail, then choose Save search under the search box.')} />
  {/each}
  <div class="srow"><div class="tx"><b>{tr('New saved search')}</b><span>{tr('Words, and search words such as from:, is:unread or in:archive.')}</span></div><div class="ctl"><button type="button" class="btn" onclick={() => { app.dialog = { kind: 'search', id: null, query: '' }; }}><Icon name="add" size={13} />{tr('New saved search')}</button></div></div>
</div>
