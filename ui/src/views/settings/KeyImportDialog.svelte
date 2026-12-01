<script lang="ts">
  // A private key you already have (docs/features/43-encrypted-email.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import Icon from '../../components/Icon.svelte';
  import { backend } from '../../lib/backend';
  import { app, toast } from '../../lib/state.svelte';

  let text = $state('');
  let pass = $state('');
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function openFile(e: Event) {
    const input = e.target as HTMLInputElement, f = input.files?.[0];
    input.value = ''; err = '';
    if (!f) return;
    if (f.size > 65536) { err = 'The file is larger than 64 KB.'; return; }
    text = await f.text();
  }
  async function add() {
    busy = true; err = '';
    try {
      const k = await backend.pgpImport(text, pass);
      text = '';
      close();
      toast(`Imported the key for ${k.address}.`);
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'The key could not be imported.'; } finally { pass = ''; busy = false; }
  }
</script>

<FormDialog title="Import key" intro="Use a private key from GnuPG, Thunderbird, Proton Mail or Mailvelope for one of your addresses." submit="Import key" working="Importing…" {busy} ready={!!text.trim()} {err} onsubmit={add} onclose={close}>
  <div class="ff"><label for="key-text"><b>Private key</b></label><textarea id="key-text" class="sinput mono" rows="5" spellcheck="false" placeholder="-----BEGIN PGP PRIVATE KEY BLOCK-----" bind:value={text}></textarea>
    <small>Ed25519 and Curve25519 keys only (GnuPG’s future-default), not RSA. From GnuPG: <code>gpg --export-secret-keys --armor</code></small>
    <label class="btn file"><Icon name="import" size={14} />Open a file<input type="file" class="sr" accept=".asc,.gpg,.key,.txt" onchange={openFile} /></label></div>
  <label class="ff"><span>Passphrase</span><input type="password" class="sinput" autocomplete="off" aria-label="Passphrase of the key" bind:value={pass} /><small>Leave empty if the key has none. TimeStack uses it once to unlock the key, and keeps the key encrypted.</small></label>
</FormDialog>

<style>
  b{font-weight:600; font-size:13px}
  code{font-family:Consolas, monospace; white-space:nowrap}
  .mono{width:100%; font-family:Consolas, monospace; font-size:12px}
  .file{position:relative; align-self:flex-start; cursor:pointer}
  .file:focus-within{outline:2px solid var(--fg); outline-offset:1px}
</style>
