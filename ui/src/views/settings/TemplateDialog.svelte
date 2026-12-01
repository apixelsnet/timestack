<script lang="ts">
  // A new template, or a change to one (docs/features/40-templates-and-signatures.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';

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
      if (!old) toast(`Created “${t.name}”.`);
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'The template could not be saved.'; } finally { busy = false; }
  }
</script>

<FormDialog title={old ? 'Edit template' : 'New template'} submit={old ? 'Save changes' : 'Create template'} working="Saving…" {busy} ready={!!name.trim() && !!(text.trim() || subject.trim())} {err} onsubmit={save} onclose={close}>
  <label class="ff"><span>Name</span><input class="sinput" maxlength="80" placeholder="Such as Thank you" bind:value={name} /></label>
  <label class="ff"><span>Subject</span><input class="sinput" maxlength="300" aria-label="Subject" bind:value={subject} /><small>Leave empty to keep the subject of the email.</small></label>
  <label class="ff"><span>Text</span><textarea class="sinput" rows="8" maxlength="20000" aria-label="Text" bind:value={text}></textarea><small>Filled in for you: {'{first name}'} and {'{name}'} of the first person in To, {'{my name}'}, {'{date}'}, {'{day}'} and {'{subject}'}.</small></label>
</FormDialog>
