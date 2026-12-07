<script lang="ts">
  // The password that encrypts backups (docs/features/29-storage-backup-and-import.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import NewPassword from '../../components/NewPassword.svelte';
  import { backend } from '../../lib/backend';
  import { HELP } from '../../lib/help';
  import { app, toast } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const again = app.dialog?.kind === 'backuppass' && app.dialog.again;
  let password = $state('');
  let ok = $state(false);
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function save() {
    busy = true; err = '';
    try {
      await backend.backupPassword(password);
      close();
      toast(again ? tr('Backup password changed.') : tr('Backup password set.'));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The password could not be saved.'); } finally { password = ''; busy = false; }
  }
</script>

<FormDialog title={again ? tr('Change backup password') : tr('Set backup password')} submit={again ? tr('Change password') : tr('Set password')} working={tr('Saving…')} {busy} ready={ok} {err} onsubmit={save} onclose={close}>
  <NewPassword label={tr('New backup password')} repeat="Repeat the password" help={HELP.backupPassword} bind:value={password} bind:ok />
</FormDialog>
