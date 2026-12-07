<script lang="ts">
  // Restoring a backup (docs/features/29-storage-backup-and-import.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { backend } from '../../lib/backend';
  import { app, fail, fileSize } from '../../lib/state.svelte';
  import type { BackupStatus } from '../../lib/types';
  import { tr, trn } from '../../lib/i18n.svelte';

  type Backup = BackupStatus['files'][number];
  let bk = $state<BackupStatus | null>(null);
  async function load() { try { bk = await backend.backupStatus(); } catch (e) { fail(e); } }
  // Read again when the window closes.
  $effect(() => { if (!app.dialog) void load(); });
</script>

<p class="sintro">{tr('Restore settings, spaces, habits, countdowns and TimeStack’s own events and tasks. To bring back calendars and mail, add their accounts again.')}</p>
{#snippet row(f: Backup)}<div class="srow bkrow"><div class="tx"><b>{f.name}</b><span>{fileSize(f.bytes)}</span></div><div class="ctl"><button type="button" class="btn" aria-label={tr('Restore {name}', { name: f.name })} onclick={() => { app.dialog = { kind: 'restore', path: f.path, name: f.name }; }}>{tr('Restore')}</button></div></div>{/snippet}
{#if !bk}<p class="sintro">{tr('Looking in the backup folder…')}</p>
{:else if bk.files.length}<SearchList items={bk.files} key={(f) => f.path} texts={(f) => [f.name]} count={(n) => trn(n, '{n} backup', '{n} backups')} label={tr('Search backups')} example="*2026-11*" none="" grouped {row} />
{:else}<EmptyList icon="backup" title={tr('No backups in this folder')} text={tr('On a new PC, go back to Backup and restore and choose the folder that has your backups.')} />{/if}
