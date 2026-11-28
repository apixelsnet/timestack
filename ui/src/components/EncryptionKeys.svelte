<script lang="ts">
  import Icon from './Icon.svelte';
  import Help from './Help.svelte';
  import Status from './Status.svelte';
  import { app, settingsChanged, toast, fail, addressesOf } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { OwnKey } from '../lib/types';

  // Encrypted email (docs/features/43-encrypted-email.md): your keys. The private part never comes to the window:
  // it is made, unlocked and sealed in Rust, and only a passphrase-locked copy is ever written out.
  let keys = $state<OwnKey[]>([]);
  let busy = $state(false);
  let newFor = $state('');
  let importText = $state('');
  let importPass = $state('');
  let importErr = $state('');
  let exportFor = $state<string | null>(null);
  let exportPass = $state('');
  let confirmDel = $state<string | null>(null);
  const mine = $derived(app.accounts.filter((a) => a.mail).flatMap((a) => addressesOf(a).map((x) => x.toLowerCase())));
  const without = $derived(mine.filter((a) => !keys.some((k) => k.address === a)));
  async function load() {
    keys = await backend.pgpKeys().catch(() => []);
    if (!newFor || !without.includes(newFor)) newFor = without[0] ?? '';
  }
  $effect(() => { void load(); });
  const fpr = (f: string) => f.replace(/(.{4})/g, '$1 ').trim();
  const S = $derived(app.settings);

  async function make() {
    if (!newFor) return;
    busy = true;
    try {
      const acc = app.accounts.find((a) => addressesOf(a).map((x) => x.toLowerCase()).includes(newFor));
      const made = newFor;
      await backend.pgpCreate(made, (acc && app.settings.senderNames?.[acc.id]) || '');
      await load();
      toast(`Made a key for ${made}. Save a copy of it somewhere safe.`);
    } catch (e) { fail(e); } finally { busy = false; }
  }
  async function importKey() {
    importErr = '';
    if (!importText.trim()) { importErr = 'Paste the private key, or open its .asc file.'; return; }
    busy = true;
    try {
      const k = await backend.pgpImport(importText, importPass);
      importText = '';
      importPass = '';
      await load();
      toast(`Added the key for ${k.address}.`);
    } catch (e) { importErr = e instanceof Error ? e.message : String(e); } finally { busy = false; }
  }
  async function openFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    if (f.size > 65536) { importErr = 'The file is larger than 64 KB.'; return; }
    importText = await f.text();
  }
  async function exportKey(k: OwnKey) {
    try {
      const path = await backend.pgpExport(k.id, exportPass);
      exportFor = null;
      exportPass = '';
      toast(`Saved ${path.split(/[\\/]/).pop()} to your Downloads folder, locked with your passphrase.`);
    } catch (e) { fail(e); }
  }
  async function copyPublic(k: OwnKey) {
    try { await navigator.clipboard.writeText(k.public); toast('Copied your public key. Send it to people who want to write to you encrypted.'); } catch { toast('The key could not be copied.'); }
  }
  async function remove(k: OwnKey) {
    try { await backend.pgpDelete(k.id); confirmDel = null; await load(); toast(`Deleted the key for ${k.address}.`); } catch (e) { fail(e); }
  }
  function set(k: 'pgpHideSubject' | 'pgpAutocrypt' | 'pgpSign' | 'pgpAuto', v: boolean) { app.settings[k] = v; settingsChanged(); }
</script>

<div class="sgroup"><h3>Encryption</h3>
  <p class="sintro">Encrypt email with OpenPGP, so only the people it is for can read it, and sign it, so they can check it is from you. Works with Thunderbird, Proton Mail, GnuPG and Mailvelope. Your private key stays on this PC, sealed with a key kept in Windows Credential Manager.</p>
  {#each keys as k (k.id)}
    <div class="srow"><div class="tx"><b>{k.address}</b><span>Fingerprint {fpr(k.fingerprint)} · added {new Date(k.created).toLocaleDateString('en-US', { dateStyle: 'medium' })}</span></div>
      <div class="ctl"><Status tone="ok" label="Ready" />
        <button class="btn ghost sm" onclick={() => copyPublic(k)}>Copy public key</button>
        <button class="btn ghost sm" aria-expanded={exportFor === k.id} onclick={() => { exportFor = exportFor === k.id ? null : k.id; exportPass = ''; }}>Save a copy</button>
        {#if confirmDel === k.id}<button class="btn sm" style="color:var(--danger)" onclick={() => remove(k)}>Delete the key</button><button class="btn ghost sm" onclick={() => (confirmDel = null)}>Keep it</button>
        {:else}<button class="btn ghost sm" onclick={() => (confirmDel = k.id)}>Delete</button>{/if}
      </div></div>
    {#if confirmDel === k.id}<p class="callout warn">Email encrypted to this key can no longer be read here unless you add the key again. Save a copy first.</p>{/if}
    {#if exportFor === k.id}
      <div class="srow"><div class="tx"><b>Passphrase for the copy<Help about="Passphrase for the copy" text="The copy of your private key is locked with this passphrase. You need it to add the key on another PC or in another app. At least 8 characters." /></b><span>The copy is saved to your Downloads folder. Keep it somewhere safe.</span></div>
        <div class="ctl"><input type="password" class="sinput" autocomplete="new-password" aria-label="Passphrase for the copy" bind:value={exportPass} onkeydown={(e) => { if (e.key === 'Enter') void exportKey(k); }} /><button class="btn" disabled={exportPass.length < 8} onclick={() => exportKey(k)}>Save</button></div></div>
    {/if}
  {:else}<p class="sintro">No keys yet.</p>{/each}
  {#if without.length}
    <div class="srow"><div class="tx"><b>Make a key</b><span>A new key for one of your addresses. Then give your public key to the people who write to you.</span></div>
      <div class="ctl"><select class="ssel" aria-label="Address for the new key" bind:value={newFor}>{#each without as a (a)}<option value={a}>{a}</option>{/each}</select><button class="btn" disabled={busy || !newFor} onclick={make}>{busy ? 'Making…' : 'Make a key'}</button></div></div>
  {/if}
  <div class="srow col"><div class="tx"><b>Add a key you already have<Help about="Add a key you already have" text="A private key exported from GnuPG (gpg --export-secret-keys --armor), Thunderbird, Proton Mail or Mailvelope, for one of your addresses. It must be an Ed25519 and Curve25519 key (GnuPG's future-default); RSA keys are not used. TimeStack unlocks it with its passphrase once and keeps it sealed." /></b><span>Paste the private key or open its .asc file.</span></div>
    <div class="imp">
      <textarea class="sinput mono" rows="3" aria-label="Private key" placeholder="-----BEGIN PGP PRIVATE KEY BLOCK-----" bind:value={importText}></textarea>
      <div class="line"><label class="btn sm" style="cursor:pointer"><Icon name="import" size={13} />Open a file<input type="file" accept=".asc,.gpg,.key,.txt" hidden onchange={openFile} /></label>
        <input type="password" class="sinput" autocomplete="off" aria-label="Passphrase of the key" placeholder="Its passphrase, if it has one" bind:value={importPass} />
        <button class="btn" disabled={busy} onclick={importKey}>Add the key</button></div>
      {#if importErr}<small class="err-text" role="alert">{importErr}</small>{/if}
    </div></div>
  <div class="srow"><div class="tx"><b>Hide the subject</b><span>Encrypted email shows “...” as its subject to anyone in between; the real one is inside. Thunderbird and Proton show the real one.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label="Hide the subject" checked={S.pgpHideSubject ?? true} onchange={(e) => set('pgpHideSubject', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>Send my public key along</b><span>Adds your public key to email you send (Autocrypt), so people can write back encrypted. It holds only your name and address.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label="Send my public key along" checked={S.pgpAutocrypt ?? true} onchange={(e) => set('pgpAutocrypt', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>Sign email</b><span>New email starts signed when you have a key for its address.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label="Sign email" checked={S.pgpSign ?? false} onchange={(e) => set('pgpSign', e.currentTarget.checked)} /></div></div>
  <div class="srow"><div class="tx"><b>Encrypt when everyone has a key</b><span>Turns on Encrypt in a new email once every recipient has a key.</span></div><div class="ctl"><input type="checkbox" class="switch" role="switch" aria-label="Encrypt when everyone has a key" checked={S.pgpAuto ?? false} onchange={(e) => set('pgpAuto', e.currentTarget.checked)} /></div></div>
</div>

<style>
  .col{flex-direction:column; align-items:stretch}
  .imp{display:flex; flex-direction:column; gap:6px}
  .line{display:flex; gap:6px; align-items:center; flex-wrap:wrap}
  .line .sinput{flex:1; min-width:160px}
  .mono{font-family:Consolas, monospace; font-size:12px; resize:vertical}
  .callout.warn{margin:0 14px 8px}
</style>
