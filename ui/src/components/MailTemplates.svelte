<script lang="ts">
  // Saved replies (docs/features/40-templates-and-signatures.md): plain text, so a template cannot carry code.
  import { tr, trn } from '../lib/i18n.svelte';
  import EmptyList from './EmptyList.svelte';
  import PageBar from './PageBar.svelte';
  import RowMenu from './RowMenu.svelte';
  import SearchList from './SearchList.svelte';
  import { app, settingsChanged, toast } from '../lib/state.svelte';
  import type { Template } from '../lib/types';

  const list = $derived(app.settings.templates ?? []);
  const open = (id: string | null) => { app.dialog = { kind: 'template', id }; };
  function remove(t: Template) {
    const at = list.findIndex((x) => x.id === t.id);
    app.settings.templates = list.filter((x) => x.id !== t.id);
    settingsChanged();
    toast(tr('Deleted “{name}”.', { name: t.name }), { action: tr('Undo'), fn: () => { const l = [...(app.settings.templates ?? [])]; l.splice(at, 0, t); app.settings.templates = l; settingsChanged(); } });
  }
</script>

<PageBar text={tr('Write common messages once, then add them to a new email from Templates.')} add="New template" onadd={() => open(null)} />
{#snippet row(t: Template)}
  <div class="srow"><div class="tx"><b>{t.name}</b><span>{t.subject || t.body.split('\n')[0]}</span></div><div class="ctl">
    <RowMenu about={t.name} actions={[{ text: tr('Edit'), run: () => open(t.id) }, { text: tr('Delete'), danger: true, run: () => remove(t) }]} /></div></div>
{/snippet}
{#if list.length}
  <SearchList items={list} key={(t) => t.id} texts={(t) => [t.name, t.subject]} count={(n) => trn(n, '{n} template', '{n} templates')} label={tr('Search templates')} none="" grouped {row} />
{:else}<EmptyList icon="draft" title={tr('No templates yet')} text={tr('Create one here. Or, while you write an email, choose Templates › Save this email as a template.')} />{/if}
