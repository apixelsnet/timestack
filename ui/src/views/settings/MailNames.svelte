<script lang="ts">
  // Your name and signatures (docs/features/40-templates-and-signatures.md).
  import SigProfiles from '../../components/SigProfiles.svelte';
  import { app, settingsChanged } from '../../lib/state.svelte';

  const S = $derived(app.settings);
  const changed = () => settingsChanged();
</script>

<div class="sgroup"><h3>Your name</h3>
  <p class="sintro">Shown with your address on email you send. Email with a name is less often taken for spam.</p>
  {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.user}</span></div><div class="ctl"><input class="sinput" maxlength="80" aria-label="Your name for {a.name}" placeholder="Such as Alex Morgan" value={S.senderNames?.[a.id] ?? ''} onchange={(e) => { app.settings.senderNames = { ...(S.senderNames ?? {}), [a.id]: (e.target as HTMLInputElement).value.trim() }; changed(); }} /></div></div>
  {:else}<p class="sintro">Add a mailbox under Accounts to set your name.</p>{/each}
</div>
<SigProfiles />
<div class="sgroup"><h3>Plain-text signature</h3>
  <p class="sintro">A few lines for new email from an address without a signature above.</p>
  {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.user}</span></div><div class="ctl"><textarea class="ssig" rows="2" aria-label="Signature for {a.name}" placeholder="No signature" value={S.sigs[a.id] ?? ''} onchange={(e) => { app.settings.sigs = { ...S.sigs, [a.id]: (e.target as HTMLTextAreaElement).value }; changed(); }}></textarea></div></div>
  {:else}<p class="sintro">Add a mailbox under Accounts to set its signature.</p>{/each}
</div>
