<script lang="ts">
  // Turning on the sync of an account's contacts (docs/features/38-contacts.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, contactsOf, loadPeople, reloadData, toast } from '../../lib/state.svelte';
  import { tr, trn } from '../../lib/i18n.svelte';

  const account = app.dialog?.kind === 'contacts' ? app.dialog.account : null;
  const service = account ? contactsOf(account) : '';
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function run() {
    if (!account) return;
    busy = true; err = '';
    try {
      const n = await backend.contactSyncStart(account.id);
      await Promise.all([reloadData(), loadPeople()]);
      close();
      toast(trn(n, '{n} person is in step with {service}.', '{n} people are in step with {service}.', { service }));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('Something went wrong.'); } finally { busy = false; }
  }
</script>

<FormDialog title={tr('Sync contacts')} intro={tr('People in {service} appear in Contacts, and changes on either side reach the other.', { service })} submit={tr('Sync contacts')} working={tr('Syncing…')} {busy} {err} onsubmit={run} onclose={close}>
  <ul class="facts">
    <li>{tr('Someone who is on both sides with the same email address becomes one person, with the details of both.')}</li>
    <li>{tr('Someone deleted on one side is deleted on the other too.')}</li>
    <li>{tr('Others who are already in Contacts stay on this PC only. To add one of them to {service}, edit the person and change Kept in.', { service })}</li>
    <li>{tr('Encryption keys and favorites always stay on this PC.')}</li>
  </ul>
  {#if account?.kind !== 'caldav'}<p class="callout">{tr('Your browser may open so you can sign in again and allow TimeStack to see and change your contacts.')}</p>{/if}
</FormDialog>

<style>
  .facts{margin:0; padding-inline-start:18px; display:flex; flex-direction:column; gap:8px; font-size:14px}
</style>
