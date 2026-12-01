<script lang="ts">
  // The plain-text signature of a mailbox (docs/features/40-templates-and-signatures.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { app, settingsChanged } from '../../lib/state.svelte';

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

<FormDialog title="Plain-text signature" intro={account ? `${account.name} (${account.user})` : ''} submit="Save changes" ready={!!account} onsubmit={save} onclose={close}>
  <label class="ff"><span>Signature</span><textarea class="sinput" rows="5" aria-label="Signature" bind:value={text}></textarea><small>Leave empty for no signature.</small></label>
</FormDialog>
