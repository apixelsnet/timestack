<script lang="ts">
  // A new OpenPGP key for one of your addresses (docs/features/43-encrypted-email.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { addressesOf, app, toast } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const addresses = app.dialog?.kind === 'keynew' ? app.dialog.addresses : [];
  let address = $state(addresses[0] ?? '');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function create() {
    busy = true; err = '';
    try {
      const made = address, acc = app.accounts.find((a) => addressesOf(a).some((x) => x.toLowerCase() === made));
      await backend.pgpCreate(made, (acc && app.settings.senderNames?.[acc.id]) || '');
      close();
      toast(tr('Created a key for {address}. Save a copy of it somewhere safe.', { address: made }));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The key could not be created.'); } finally { busy = false; }
  }
</script>

<FormDialog title={tr('Create key')} submit={tr('Create key')} working={tr('Creating…')} {busy} ready={!!address} {err} onsubmit={create} onclose={close}>
  <label class="ff"><span>{tr('Address')}</span><select class="ssel" aria-label={tr('Address for the new key')} bind:value={address}>{#each addresses as a (a)}<option value={a}>{a}</option>{/each}</select><small>{tr('Each address has its own key.')}</small></label>
</FormDialog>
