<script lang="ts">
  // The API key of an AI provider (docs/features/31-ai.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { HELP } from '../../lib/help';
  import { app, toast } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const d = app.dialog?.kind === 'aikey' ? app.dialog : null;
  let key = $state('');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function save() {
    if (!d) return;
    busy = true; err = '';
    try {
      await backend.aiKey(d.provider, key.trim());
      // A new key means the last check no longer counts.
      app.aiConn = app.aiConn && { ...app.aiConn, sig: '' };
      close();
      toast(tr('The key is saved.'));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The key could not be saved.'); } finally { key = ''; busy = false; }
  }
</script>

<FormDialog title={d?.again ? tr('Change API key') : tr('Add API key')} intro={d?.name ?? ''} submit={tr('Save key')} working={tr('Saving…')} {busy} ready={!!key.trim()} {err} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('API key')}</span><input type="password" class="sinput" autocomplete="off" aria-label={tr('API key')} placeholder={d?.hint ?? ''} bind:value={key} /><small>{HELP.aiKey}</small></label>
</FormDialog>
