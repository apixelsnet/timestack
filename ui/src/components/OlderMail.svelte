<script lang="ts">
  // Download older email: what it takes for each mailbox, and which of them to download.
  // Feature doc: docs/features/29-storage-backup-and-import.md
  import { onMount } from 'svelte';
  import { keepFocus } from '../lib/focus';
  import { app, emails, fileSize, loadOlder, settingsChanged, settingsSaved, showOlder, toast, OFFLINE } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import type { OlderCost } from '../lib/types';

  const period = app.dialog?.kind === 'older' ? app.dialog.period : app.settings.offlineMail;
  const label = (OFFLINE.find(([v]) => v === period)?.[1] ?? '').toLowerCase();
  /** Opened by choosing a longer period, which is not set until something is chosen here. */
  const changes = period !== app.settings.offlineMail;
  let costs = $state<OlderCost[] | null>(null);
  let chosen = $state<string[]>([]);
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  const said = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : 'That did not work.');

  onMount(() => {
    backend.mailOlderCount(period).then((all) => { costs = all; }).catch((e) => { err = said(e); });
  });
  const can = (c: OlderCost) => c.available && !c.error && c.emails > 0;
  const picked = $derived((costs ?? []).filter((c) => can(c) && chosen.includes(c.account)));
  const total = $derived(picked.reduce((n, c) => n + c.emails, 0));
  const bytes = $derived(picked.reduce((n, c) => n + c.bytes, 0));
  const days = $derived(Math.max(0, ...picked.map((c) => c.days)));

  async function setPeriod() {
    if (!changes) return;
    app.settings.offlineMail = period;
    settingsChanged();
    await settingsSaved();
  }
  async function onlySet() {
    busy = true;
    await setPeriod();
    close();
    toast('Offline mail is changed. This did not start a download.');
  }
  async function download() {
    busy = true; err = '';
    const before = app.settings.offlineMail, accounts = picked.map((c) => c.account);
    try {
      await setPeriod();
      await backend.mailOlderStart(accounts, period);
      await loadOlder();
      close();
      toast('Older email is downloading in the background.', { action: 'Show progress', fn: showOlder });
    } catch (e) {
      err = said(e);
      if (app.settings.offlineMail !== before) { app.settings.offlineMail = before; settingsChanged(); }
    } finally { busy = false; }
  }
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget && !busy) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="omT" style="width:min(560px,100%)">
    <div class="modal-h"><div><h3 id="omT">Download older email?</h3><p>Offline mail: {label}. Choose the mailboxes whose older email you want on this PC. This starts no download until you choose Download.</p></div></div>
    <div class="modal-b">
      {#if costs}
        <div class="older" role="group" aria-label="Mailboxes">
          {#each costs as c (c.account)}
            <label class:off={!can(c)}>
              <input type="checkbox" value={c.account} bind:group={chosen} disabled={!can(c) || busy} />
              <span class="tx"><b>{c.name}</b><span>{c.address}</span></span>
              <span class="n">{#if !c.available}Not available for this mailbox{:else if c.error}Could not be counted: {c.error}{:else if !c.emails}Nothing older to download{:else}{emails(c.emails)}<br />about {fileSize(c.bytes)}{/if}</span>
            </label>
          {:else}<p class="callout">There are no mailboxes.</p>{/each}
        </div>
        {#if picked.length}
          <div class="callout cost" role="status">
            <b>What this costs: {emails(total)}</b>
            <ul>
              <li><b>Disk space:</b> about {fileSize(bytes)} on this PC, going by the size of the email already here. The search index takes more.</li>
              <li><b>Internet data:</b> about the same. Your provider can charge for it on a limited connection.</li>
              <li><b>Time:</b> {days > 1 ? `at least ${days.toLocaleString('en-US')} days` : 'up to a day, or more'}, and only while TimeStack is running. It downloads about 1 GB a day for each mailbox. Mail services limit downloads. Google, for example, allows Workspace accounts 2.5 GB a day over IMAP in all mail apps together, and can block an account for up to 24 hours above that.</li>
              <li><b>Speed:</b> searching and syncing can be slower with very much email.</li>
            </ul>
          </div>
          <p class="callout">Unread counts can go up. Older email brings no notifications or automatic replies. Your mail rules can sort or mute it, but do not archive, delete, star or mark it read. Trash, Spam and Drafts are left out. You can stop at any time in Settings › Storage; what is already downloaded stays.</p>
        {/if}
      {:else if !err}<p class="callout" role="status">Counting the older email in your mailboxes. This can take a few minutes.</p>{/if}
      {#if err}<p class="callout" role="alert">{err}</p>{/if}
    </div>
    <div class="modal-f">
      <button class="btn" onclick={close} disabled={busy}>Cancel</button>
      {#if changes}<button class="btn" onclick={onlySet} disabled={busy}>Change without downloading</button>{/if}
      <button class="btn primary" onclick={download} disabled={busy || !picked.length}>{busy ? 'Starting…' : 'Download'}</button>
    </div>
  </div>
</div>
