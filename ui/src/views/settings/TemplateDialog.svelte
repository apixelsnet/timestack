<script lang="ts">
  // A new template, or a change to one (docs/features/40-templates-and-signatures.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const id = app.dialog?.kind === 'template' ? app.dialog.id : null;
  const old = (app.settings.templates ?? []).find((t) => t.id === id);
  let name = $state(old?.name ?? '');
  let subject = $state(old?.subject ?? '');
  let text = $state(old?.body ?? 'Hi {first name},\n\n\n\nBest,\n{my name}');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function save() {
    busy = true; err = '';
    try {
      const t = { id: old?.id ?? (await backend.newId()), name: name.trim(), subject, body: text };
      const list = app.settings.templates ?? [];
      app.settings.templates = old ? list.map((x) => (x.id === t.id ? t : x)) : [...list, t];
      settingsChanged();
      close();
      if (!old) toast(tr('Created “{name}”.', { name: t.name }));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The template could not be saved.'); } finally { busy = false; }
  }
</script>

<FormDialog title={old ? tr('Edit template') : tr('New template')} submit={old ? tr('Save changes') : tr('Create template')} working={tr('Saving…')} {busy} ready={!!name.trim() && !!(text.trim() || subject.trim())} {err} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('Name')}</span><input class="sinput" maxlength="80" placeholder={tr('Such as Thank you')} bind:value={name} /></label>
  <label class="ff"><span>{tr('Subject')}</span><input class="sinput" maxlength="300" aria-label={tr('Subject')} bind:value={subject} /><small>{tr('Leave empty to keep the subject of the email.')}</small></label>
  <label class="ff"><span>{tr('Text')}</span><textarea class="sinput" rows="8" maxlength="20000" aria-label={tr('Text')} bind:value={text}></textarea><small>{tr('Filled in for you: {first} and {name} of the first person in To, {mine}, {date}, {day} and {subject}.', { first: '{first name}', name: '{name}', mine: '{my name}', date: '{date}', day: '{day}', subject: '{subject}' })}</small></label>
</FormDialog>
