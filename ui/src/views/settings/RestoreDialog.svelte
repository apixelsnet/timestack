<script lang="ts">
  // The password of a backup, before it is restored (docs/features/29-storage-backup-and-import.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, reloadData, toast } from '../../lib/state.svelte';

  const file = app.dialog?.kind === 'restore' ? app.dialog : null;
  let password = $state('');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function restore() {
    if (!file) return;
    busy = true; err = '';
    try {
      const r = await backend.backupRestore(file.path, password);
      await reloadData();
      close();
      toast(`Restored ${r.items} ${r.items === 1 ? 'event or task' : 'events and tasks'}, ${r.spaces} spaces and ${r.others} habits and countdowns.`);
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'The backup could not be restored.'; } finally { password = ''; busy = false; }
  }
</script>

<FormDialog title="Restore this backup?" intro={file?.name ?? ''} submit="Restore backup" working="Restoring…" {busy} ready={!!password} {err} onsubmit={restore} onclose={close}>
  <p class="callout">What is in the backup replaces what has the same name here.</p>
  <label class="ff"><span>Backup password</span><input type="password" class="sinput" autocomplete="off" aria-label="Backup password" bind:value={password} /><small>The password this backup was made with.</small></label>
</FormDialog>
