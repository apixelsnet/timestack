<script lang="ts">
  // The password of a backup, before it is restored (docs/features/29-storage-backup-and-import.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, reloadData, toast } from '../../lib/state.svelte';
  import { tr, trn } from '../../lib/i18n.svelte';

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
      toast(tr('Restored {items}, {spaces} and {others}.', { items: trn(r.items, '{n} event or task', '{n} events and tasks'), spaces: trn(r.spaces, '{n} space', '{n} spaces'), others: trn(r.others, '{n} habit or countdown', '{n} habits and countdowns') }));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The backup could not be restored.'); } finally { password = ''; busy = false; }
  }
</script>

<FormDialog title={tr('Restore this backup?')} intro={file?.name ?? ''} submit={tr('Restore backup')} working={tr('Restoring…')} {busy} ready={!!password} {err} onsubmit={restore} onclose={close}>
  <p class="callout">{tr('What is in the backup replaces what has the same name here.')}</p>
  <label class="ff"><span>{tr('Backup password')}</span><input type="password" class="sinput" autocomplete="off" aria-label={tr('Backup password')} bind:value={password} /><small>{tr('The password this backup was made with.')}</small></label>
</FormDialog>
