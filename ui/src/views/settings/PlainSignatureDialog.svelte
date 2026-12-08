<script lang="ts">
  // The plain-text signature of a mailbox (docs/features/40-templates-and-signatures.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { app, settingsChanged } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const id = app.dialog?.kind === 'plainsig' ? app.dialog.account : '';
  const account = app.accounts.find((a) => a.id === id);
  let text = $state(app.settings.sigs[id] ?? '');
  const close = () => { app.dialog = null; };
  function save() {
    app.settings.sigs = { ...app.settings.sigs, [id]: text };
    settingsChanged();
    close();
  }
</script>

<FormDialog title={tr('Plain-text signature')} intro={account ? `${account.name} (${account.user})` : ''} submit={tr('Save changes')} ready={!!account} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('Signature')}</span><textarea class="sinput" rows="5" aria-label={tr('Signature')} bind:value={text}></textarea><small>{tr('Leave empty for no signature.')}</small></label>
</FormDialog>
