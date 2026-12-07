<script lang="ts">
  // Where backups are saved (docs/features/29-storage-backup-and-import.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { HELP } from '../../lib/help';
  import { app, settingsChanged, settingsSaved } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const before = app.dialog?.kind === 'backupdir' ? app.dialog.dir : '';
  let dir = $state(before);
  let busy = $state(false);
  const close = () => { app.dialog = null; };
  async function save() {
    if (dir.trim() !== before) {
      busy = true;
      app.settings.backupDir = dir.trim();
      settingsChanged();
      // The page reads the backups of the new folder when this window closes.
      await settingsSaved();
    }
    close();
  }
</script>

<FormDialog title={tr('Backup folder')} submit={tr('Save changes')} working={tr('Saving…')} {busy} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('Folder')}</span><input class="sinput" aria-label={tr('Backup folder')} spellcheck="false" bind:value={dir} /><small>{tr(HELP.backupFolder)} {tr('For a shared folder, use a path such as {path}. Leave empty for the default folder.', { path: '\\\\server\\share' })}</small></label>
</FormDialog>
