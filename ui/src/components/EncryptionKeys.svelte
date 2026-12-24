<script lang="ts">
  // Encrypted email (docs/features/43-encrypted-email.md): your keys. The private part never comes to the window,
  // except as text you add: it is made, unlocked and sealed in Rust, and only a copy locked with a passphrase is written out.
  import EmptyList from './EmptyList.svelte';
  import PageBar from './PageBar.svelte';
  import RowMenu from './RowMenu.svelte';
  import { app, settingsChanged, toast, addressesOf } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { OwnKey } from '../lib/types';
  import { tr, langNow } from '../lib/i18n.svelte';

  let keys = $state<OwnKey[] | null>(null);
  const mine = $derived(app.accounts.filter((a) => a.mail).flatMap((a) => addressesOf(a).map((x) => x.toLowerCase())));
  const without = $derived(mine.filter((a) => !keys?.some((k) => k.address === a)));
  // Read again when a window closes, as it may have changed them.
  $effect(() => { if (!app.dialog) void backend.pgpKeys().catch(() => []).then((k) => { keys = k; }); });
  const fpr = (f: string) => f.replace(/(.{4})/g, '$1 ').trim();
  const S = $derived(app.settings);
  function remove(k: OwnKey) {
    app.dialog = {
      kind: 'confirm', title: tr('Delete this key?'), about: k.address, button: tr('Delete key'), working: tr('Deleting…'),
      text: tr('Email encrypted to this key can no longer be read here unless you import the key again. If you do not have a copy, cancel and choose Save a copy first.'),
      run: async () => { await backend.pgpDelete(k.id); toast(tr('Deleted the key for {address}.', { address: k.address })); },
    };
  }
  async function copyPublic(k: OwnKey) {
    try { await navigator.clipboard.writeText(k.public); toast(tr('Copied your public key. Send it to people who want to write to you encrypted.')); } catch { toast(tr('The key could not be copied.')); }
  }
  function set(k: 'pgpHideSubject' | 'pgpAutocrypt' | 'pgpSign' | 'pgpAuto', v: boolean) { app.settings[k] = v; settingsChanged(); }
</script>

<PageBar text={tr('Encrypt email with OpenPGP so only its recipients can read it, and sign it so they can check it is from you. Your private keys stay on this PC, encrypted.')} add={tr('Create key')} off={!keys || !without.length} why={mine.length ? tr('Each of your addresses has a key') : tr('Add a mailbox under Accounts first')} onadd={() => { app.dialog = { kind: 'keynew', addresses: without }; }}>
  <button type="button" class="btn" onclick={() => { app.dialog = { kind: 'keyimport' }; }}>{tr('Import key')}</button>
</PageBar>
{#if keys?.length}
  <div class="glist">
    {#each keys as k (k.id)}
      <div class="srow"><div class="tx"><b>{k.address}</b><span>{tr('Fingerprint {fingerprint} · added {date}', { fingerprint: fpr(k.fingerprint), date: new Date(k.created).toLocaleDateString(langNow(), { dateStyle: 'medium' }) })}</span></div>
        <div class="ctl"><button type="button" class="btn" onclick={() => copyPublic(k)}>{tr('Copy public key')}</button>
          <RowMenu about={tr('the key for {address}', { address: k.address })} actions={[{ text: tr('Save a copy'), run: () => { app.dialog = { kind: 'keycopy', key: k }; } }, { text: tr('Delete'), danger: true, run: () => remove(k) }]} /></div></div>
    {/each}
  </div>
{:else if keys}<EmptyList icon="lock" title={tr('No keys yet')} text={tr('Create a key, then share its public part with the people who write to you. It works with Thunderbird, Proton Mail, GnuPG and Mailvelope.')} />{/if}
<div class="sgroup" style="margin-top:24px"><h3>{tr('New email')}</h3>
  <div class="srow"><div class="tx"><b>{tr('Hide the subject')}</b><span>{tr('Encrypts the real subject and shows “...” in its place. Thunderbird and Proton Mail show the real one after decryption.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label={tr('Hide the subject')} checked={S.pgpHideSubject ?? true} onchange={(e) => set('pgpHideSubject', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>{tr('Send my public key along')}</b><span>{tr('Adds your public key to email you send (Autocrypt), so people can write back encrypted. It holds only your name and address.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label={tr('Send my public key along')} checked={S.pgpAutocrypt ?? true} onchange={(e) => set('pgpAutocrypt', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>{tr('Sign email')}</b><span>{tr('New email starts signed when you have a key for its address.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label={tr('Sign email')} checked={S.pgpSign ?? false} onchange={(e) => set('pgpSign', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>{tr('Encrypt when everyone has a key')}</b><span>{tr('Turns on Encrypt in a new email once every recipient has a key.')}</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label={tr('Encrypt when everyone has a key')} checked={S.pgpAuto ?? false} onchange={(e) => set('pgpAuto', e.currentTarget.checked)} /></div></div>
</div>
