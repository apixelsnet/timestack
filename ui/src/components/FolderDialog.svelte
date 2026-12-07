<script lang="ts">
  // New folder and Rename folder, for a mailbox's own folders.
  // Feature doc: docs/features/16-mail-organizing.md
  import { tr } from '../lib/i18n.svelte';
  import FormDialog from './FormDialog.svelte';
  import { app, loadMail, mailGo } from '../lib/state.svelte';
  import { backend } from '../lib/backend';

  const d = app.dialog?.kind === 'folder' ? app.dialog : null;
  const account = app.accounts.find((a) => a.id === d?.account);
  const parent = d?.parent ? app.mail.own.find((f) => f.id === d.parent && f.account === d.account) : null;
  const renaming = !!d?.id;
  let name = $state(d?.name ?? '');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function save() {
    if (!d) return;
    busy = true; err = '';
    try {
      const shown = !!d.id && app.mail.folder === d.id && app.mail.acct === d.account;
      if (d.id) await backend.mailFolderRename(d.account, d.id, name);
      else await backend.mailFolderNew(d.account, name, d.parent);
      close();
      // A renamed folder can have another ID (an IMAP path): the list follows it.
      const now = shown ? (await backend.mailFolders([d.account])).find((f) => f.parent === d.parent && f.name === name.trim()) : null;
      if (now) mailGo(now.id, d.account); else await loadMail();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('That did not work. Nothing was changed.'); } finally { busy = false; }
  }
</script>

{#if d && account}
  <FormDialog title={renaming ? tr('Rename folder') : tr('New folder')} intro={parent ? tr('In {folder}, in {account}', { folder: parent.name, account: account.name }) : tr('In {account}', { account: account.name })} submit={renaming ? tr('Save changes') : tr('Create folder')} working={renaming ? tr('Saving…') : tr('Creating…')} ready={!!name.trim() && name.trim() !== d.name} {busy} {err} onsubmit={save} onclose={close}>
    <label class="ff"><span>{tr('Name')}</span><!-- svelte-ignore a11y_autofocus --><input class="sinput" bind:value={name} maxlength="200" autofocus /><small>{account.kind === 'google' ? tr('Gmail makes it a label.') : tr('It is made on the server, so other mail apps show it too.')}</small></label>
  </FormDialog>
{/if}
