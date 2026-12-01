<script lang="ts">
  // A copy of a private key, locked with a passphrase (docs/features/43-encrypted-email.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import NewPassword from '../../components/NewPassword.svelte';
  import { backend } from '../../lib/backend';
  import { app, toast } from '../../lib/state.svelte';

  const key = app.dialog?.kind === 'keycopy' ? app.dialog.key : null;
  let pass = $state('');
  let ok = $state(false);
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function save() {
    if (!key) return;
    busy = true; err = '';
    try {
      const path = await backend.pgpExport(key.id, pass);
      close();
      toast(`Saved ${path.split(/[\\/]/).pop()} to your Downloads folder, locked with your passphrase.`);
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'The copy could not be saved.'; } finally { pass = ''; busy = false; }
  }
</script>

<FormDialog title="Save a copy of the key" intro="Saves the private key for {key?.address ?? ''} to your Downloads folder. Move the file somewhere safe." submit="Save copy" working="Saving…" {busy} ready={ok} {err} onsubmit={save} onclose={close}>
  <NewPassword label="Passphrase" repeat="Repeat the passphrase" help="You need it to add the key on another PC or in another app. It cannot be reset." bind:value={pass} bind:ok />
</FormDialog>
