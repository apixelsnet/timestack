<script lang="ts">
  // Copies in other calendars (docs/features/24-live-sync.md, 25-busy-holds-and-export.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import Icon from '../../components/Icon.svelte';
  import PageBar from '../../components/PageBar.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import { app, settingsChanged, spaceName } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const copies = $derived(app.settings.mirrors);
  const can = $derived(app.accounts.some((a) => a.kind === 'google' || a.kind === 'microsoft' || a.kind === 'caldav'));
  const account = (id: string) => app.accounts.find((a) => a.id === id)?.name ?? tr('account removed');
</script>

<PageBar text={tr('See a space’s events on your phone, or block the time in another calendar. Copies update after every sync.')} add="New copy" off={!can} onadd={() => { app.dialog = { kind: 'copy' }; }} />
{#if !can}<div class="notyet" style="margin:0 0 16px"><Icon name="info" size={14} /><span>{tr('Add a Google, Microsoft or CalDAV account to create copies.')}</span></div>{/if}
{#if copies.length}
  <div class="glist">
    {#each copies as m (m.id)}
      {@const name = `${m.kind === 'live' ? 'Live sync' : 'Busy holds'} · ${spaceName(m.space)}`}
      <div class="srow"><div class="tx"><b>{name}</b><span>{m.kind === 'live' ? tr('Event details') : tr('Busy times only')} → {m.name} ({account(m.account)})</span></div><div class="ctl">
        <RowMenu about={name} actions={[{ text: tr('Stop copying'), danger: true, run: () => { app.settings.mirrors = copies.filter((x) => x.id !== m.id); settingsChanged(); } }]} /></div></div>
    {/each}
  </div>
{:else if can}<EmptyList icon="cal" title={tr('No copies yet')} text={tr('Create one to see a space on your phone, or to show others when you are busy without sharing details.')} />{/if}
