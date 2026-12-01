<script lang="ts">
  // Where backups are saved (docs/features/29-storage-backup-and-import.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { HELP } from '../../lib/help';
  import { app, settingsChanged, settingsSaved } from '../../lib/state.svelte';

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

<FormDialog title="Backup folder" submit="Save changes" working="Saving…" {busy} onsubmit={save} onclose={close}>
  <label class="ff"><span>Folder</span><input class="sinput" aria-label="Backup folder" spellcheck="false" bind:value={dir} /><small>{HELP.backupFolder} For a shared folder, use a path such as \\server\share. Leave empty for the default folder.</small></label>
</FormDialog>
