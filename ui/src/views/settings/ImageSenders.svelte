<script lang="ts">
  // The senders whose images always show (docs/features/14-mail-accounts-and-reading.md).
  import Icon from '../../components/Icon.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';

  const senders = $derived([...new Set(app.settings.imagesFrom ?? [])].sort());
  function set(list: string[]) { app.settings.imagesFrom = list; settingsChanged(); }
  function remove(a: string) {
    set((app.settings.imagesFrom ?? []).filter((x) => x !== a));
    toast(`Images from ${a} are blocked again.`, { action: 'Undo', fn: () => set([...new Set([...(app.settings.imagesFrom ?? []), a])]) });
  }
</script>

<p class="sintro">To add a sender, choose Always show from this sender above one of their emails. A sender can tell when you open an email whose images show.</p>
<div class="sgroup">
  {#if !app.settings.blockImages}<div class="notyet"><Icon name="info" size={14} /><span>Block remote images is off, so images show from every sender.</span></div>{/if}
  <SearchList items={senders} key={(a) => a} texts={(a) => [a]} noun={['sender', 'senders']} example="*@example.com" none="No senders yet.">
    {#snippet row(a: string)}<div class="srow"><div class="tx"><b>{a}</b></div><div class="ctl"><button class="btn ghost sm" aria-label="Block images from {a} again" onclick={() => remove(a)}>Remove</button></div></div>{/snippet}
  </SearchList>
</div>
