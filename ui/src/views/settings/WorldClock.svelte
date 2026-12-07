<script lang="ts">
  // World clocks (docs/features/42-world-clock.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import PageBar from '../../components/PageBar.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import { zoneName } from '../../lib/time';
  import { tr, langNow } from '../../lib/i18n.svelte';

  type Clock = { zone: string; label: string };
  const clocks = $derived((app.settings.clocks ?? []) as Clock[]);
  const set = (list: Clock[]) => { app.settings.clocks = list; settingsChanged(); };
  const open = (at: number | null) => { app.dialog = { kind: 'clock', at }; };
  /** The time now in a zone; a zone the system does not know (from an imported settings file) shows a dash. */
  const timeIn = (zone: string) => { try { return new Date().toLocaleTimeString(langNow(), { timeZone: zone, hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }); } catch { return '—'; } };
  function remove(i: number) {
    const c = clocks[i];
    set(clocks.filter((_, j) => j !== i));
    toast(tr('Removed {name}.', { name: c.label || zoneName(c.zone) }), { action: tr('Undo'), fn: () => { const list = [...clocks]; list.splice(i, 0, c); set(list.slice(0, 12)); } });
  }
</script>

<PageBar text={tr('Compare local times on Today. Add up to 12 clocks.')} add="Add clock" off={clocks.length >= 12} onadd={() => open(null)} />
{#if clocks.length}
  <div class="glist">
    {#each clocks as c, i (i)}
      <div class="srow"><div class="tx"><b>{c.label || zoneName(c.zone)}</b>{#if c.label}<span>{zoneName(c.zone)}</span>{/if}</div><div class="ctl"><span class="ctime">{timeIn(c.zone)}</span>
        <RowMenu about={c.label || zoneName(c.zone)} actions={[{ text: tr('Edit'), run: () => open(i) }, { text: tr('Remove'), danger: true, run: () => remove(i) }]} /></div></div>
    {/each}
  </div>
{:else}<EmptyList icon="globe" title={tr('No clocks yet')} text={tr('Add the cities where you work or travel to see their local time at a glance.')} />{/if}

<style>
  .ctime{font-size:14px; font-variant-numeric:tabular-nums}
</style>
