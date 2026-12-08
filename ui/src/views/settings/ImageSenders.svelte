<script lang="ts">
  // Trusted senders, whose images always show (docs/features/14-mail-accounts-and-reading.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import Icon from '../../components/Icon.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import { tr, trn } from '../../lib/i18n.svelte';

  const senders = $derived([...new Set(app.settings.imagesFrom ?? [])].sort());
  function set(list: string[]) { app.settings.imagesFrom = list; settingsChanged(); }
  function remove(a: string) {
    set((app.settings.imagesFrom ?? []).filter((x) => x !== a));
    toast(tr('Images from {sender} are blocked again.', { sender: a }), { action: tr('Undo'), fn: () => set([...new Set([...(app.settings.imagesFrom ?? []), a])]) });
  }
</script>

<p class="sintro">{tr('Remote images can let a sender know when you open their mail. To trust a sender, choose Always show from this sender above one of their messages.')}</p>
<div class="sgroup">
  {#if !app.settings.blockImages}<div class="notyet"><Icon name="info" size={14} /><span>{tr('Block remote images is off, so images show from every sender.')}</span></div>{/if}
  {#if senders.length}
  <SearchList items={senders} key={(a) => a} texts={(a) => [a]} count={(n) => trn(n, '{n} sender', '{n} senders')} label={tr('Search senders')} grouped always example="*@example.com" none="">
    {#snippet row(a: string)}<div class="srow"><div class="tx"><b>{a}</b></div><div class="ctl"><button type="button" class="btn ghost" aria-label={tr('Block images from {sender} again', { sender: a })} onclick={() => remove(a)}>{tr('Remove')}</button></div></div>{/snippet}
  </SearchList>
  {:else}<EmptyList icon="mail" title={tr('No trusted senders yet')} text={tr('Senders you trust are listed here, and their images show right away.')} />{/if}
</div>
