<script lang="ts">
  // Restoring a backup (docs/features/29-storage-backup-and-import.md).
  import Icon from '../../components/Icon.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { backend } from '../../lib/backend';
  import { fail, fileSize, reloadData, toast } from '../../lib/state.svelte';
  import type { BackupStatus } from '../../lib/types';

  type Backup = BackupStatus['files'][number];
  let bk = $state<BackupStatus | null>(null);
  let pw2 = $state('');
  let restoring = $state('');
  async function loadBackups() { try { bk = await backend.backupStatus(); } catch (e) { fail(e); } }
  void loadBackups();
  async function restore(path: string) {
    try {
      const r = await backend.backupRestore(path, pw2);
      restoring = ''; pw2 = '';
      await reloadData();
      toast(`Restored ${r.items} ${r.items === 1 ? 'event or task' : 'events and tasks'}, ${r.spaces} spaces and ${r.others} habits and countdowns.`);
      await loadBackups();
    } catch (e) { fail(e); }
  }
</script>

<div class="sgroup">
  <div class="provnote"><Icon name="shield" size={14} /><span>Restoring puts back settings, spaces, habits, countdowns and TimeStack’s own events and tasks, over the ones with the same names. Add your accounts again to bring back their calendars and mail.</span></div>
  {#if bk}
    <SearchList items={bk.files} key={(f) => f.path} texts={(f) => [f.name]} noun={['backup', 'backups']} example="*2026-11*" none="No backups in this folder. On a new PC, set the folder in Backup and restore to where your backups are, then come back here." keep={(f) => f.path === restoring}>
      {#snippet row(f: Backup)}<div class="srow bkrow"><div class="tx"><b>{f.name}</b><span>{fileSize(f.bytes)}</span></div><div class="ctl">
        {#if restoring === f.path}<input type="password" class="sinput" aria-label="Password for {f.name}" placeholder="Backup password" bind:value={pw2} /><button class="btn primary" onclick={() => restore(f.path)}>Restore</button><button class="btn ghost" onclick={() => (restoring = '')}>Cancel</button>
        {:else}<button class="btn" onclick={() => { restoring = f.path; pw2 = ''; }}>Restore…</button>{/if}</div></div>{/snippet}
    </SearchList>
  {:else}<p class="sintro">Looking in the backup folder…</p>{/if}
</div>
