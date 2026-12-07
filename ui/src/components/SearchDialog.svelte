<script lang="ts">
  // Save search and Edit saved search: a search kept under a name, shown in the folder pane and the command palette.
  // Feature doc: docs/features/10-filters-and-lenses.md
  import { tr } from '../lib/i18n.svelte';
  import FormDialog from './FormDialog.svelte';
  import { app, settingsChanged } from '../lib/state.svelte';
  import { parseSearch, chipText } from '../lib/searchwords';

  const d = app.dialog?.kind === 'search' ? app.dialog : null;
  const kept = d?.id ? app.settings.savedSearches.find((s) => s.id === d.id) : null;
  const said = (q: string) => parseSearch(q).map((p) => chipText(p.word) ?? `“${p.word.value}”`);
  // A new one's name starts as the search, as a person would say it.
  let name = $state(kept?.name ?? d?.name ?? said(d?.query ?? '').join(', ').slice(0, 80));
  let query = $state(kept?.query ?? d?.query ?? '');
  const understood = $derived(said(query));
  const taken = $derived(app.settings.savedSearches.some((s) => s.id !== d?.id && s.name.trim().toLowerCase() === name.trim().toLowerCase()));
  const close = () => { app.dialog = null; };
  function save() {
    const entry = { id: kept?.id ?? `s${Date.now().toString(36)}`, name: name.trim(), query: query.trim() };
    app.settings.savedSearches = kept ? app.settings.savedSearches.map((s) => (s.id === kept.id ? entry : s)) : [...app.settings.savedSearches, entry];
    settingsChanged();
    close();
  }
</script>

{#if d}
  <FormDialog title={kept ? tr('Edit saved search') : tr('Save search')} intro={tr('It shows under Searches in the folder pane and in the command palette.')} submit={kept ? tr('Save changes') : tr('Save search')} working={tr('Saving…')} ready={!!name.trim() && !!query.trim() && !taken} busy={false} err={taken ? tr('A saved search already has that name.') : ''} onsubmit={save} onclose={close}>
    <label class="ff"><span>{tr('Name')}</span><!-- svelte-ignore a11y_autofocus --><input class="sinput" bind:value={name} maxlength="80" autofocus /></label>
    <label class="ff"><span>{tr('Search')}</span><input class="sinput" bind:value={query} maxlength="500" /><small>{understood.length ? understood.join(' · ') : tr('Words, and search words such as from:, is:unread or in:archive.')}</small></label>
  </FormDialog>
{/if}
