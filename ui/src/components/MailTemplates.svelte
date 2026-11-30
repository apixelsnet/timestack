<script lang="ts">
  import SearchList from './SearchList.svelte';
  import { app, settingsChanged, toast } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { Template } from '../lib/types';

  // Saved replies (docs/features/40-templates-and-signatures.md): plain text, so a template cannot carry code.
  let open = $state<string | null>(null);
  const list = $derived(app.settings.templates ?? []);
  function update(id: string, patch: Partial<Template>) {
    app.settings.templates = list.map((t) => (t.id === id ? { ...t, ...patch } : t));
    settingsChanged();
  }
  async function add() {
    const t: Template = { id: await backend.newId(), name: 'New template', subject: '', body: 'Hi {first name},\n\n\n\nBest,\n{my name}' };
    app.settings.templates = [...list, t];
    settingsChanged();
    open = t.id;
  }
  function remove(t: Template) {
    app.settings.templates = list.filter((x) => x.id !== t.id);
    settingsChanged();
    toast(`Deleted “${t.name}”.`, { action: 'Undo', fn: () => { app.settings.templates = [...(app.settings.templates ?? []), t]; settingsChanged(); } });
  }
</script>

<div class="sgroup">
  <p class="sintro">Text you send often. In a new email, Templates puts one in. These words are filled in: {'{first name}'}, {'{name}'} (of the first person in To), {'{my name}'}, {'{date}'}, {'{day}'} and {'{subject}'}.</p>
  <div class="srow"><div class="tx"><b>New template</b></div><div class="ctl"><button class="btn" onclick={add}>New template</button></div></div>
  <SearchList items={list} key={(t) => t.id} texts={(t) => [t.name, t.subject]} noun={['template', 'templates']} none="No templates yet. Add one here, or save the email you are writing with Templates › Save this email as a template." keep={(t) => t.id === open}>
  {#snippet row(t: Template)}
    <div class="srow"><div class="tx"><b>{t.name}</b><span>{t.subject || t.body.split('\n')[0]}</span></div><div class="ctl"><button class="btn ghost sm" aria-expanded={open === t.id} onclick={() => (open = open === t.id ? null : t.id)}>{open === t.id ? 'Close' : 'Edit'}</button><button class="btn ghost sm" onclick={() => remove(t)}>Delete</button></div></div>
    {#if open === t.id}
      <div class="tedit">
        <label>Name<input class="sinput" maxlength="80" value={t.name} onchange={(e) => update(t.id, { name: e.currentTarget.value.trim() || 'Template' })} /></label>
        <label>Subject<input class="sinput" maxlength="300" placeholder="Left as it is when empty" value={t.subject} onchange={(e) => update(t.id, { subject: e.currentTarget.value })} /></label>
        <label>Text<textarea class="sinput" rows="6" maxlength="20000" value={t.body} onchange={(e) => update(t.id, { body: e.currentTarget.value })}></textarea></label>
      </div>
    {/if}
  {/snippet}
  </SearchList>
</div>

<style>
  .tedit{display:flex; flex-direction:column; gap:8px; padding:4px 14px 14px}
  .tedit label{display:flex; flex-direction:column; gap:4px; font-size:12.5px; color:var(--muted); font-weight:600}
  .tedit textarea{font-family:inherit; resize:vertical}
</style>
