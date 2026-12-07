<script lang="ts">
  // A new world clock, or a change to one (docs/features/42-world-clock.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { matches } from '../../components/SearchList.svelte';
  import { app, settingsChanged } from '../../lib/state.svelte';
  import { zoneName, zones } from '../../lib/time';
  import { tr } from '../../lib/i18n.svelte';

  const at = app.dialog?.kind === 'clock' ? app.dialog.at : null;
  const old = at === null ? null : (app.settings.clocks ?? [])[at];
  let q = $state('');
  let zone = $state(old?.zone ?? '');
  let label = $state(old?.label ?? '');
  const all = [...new Set([...(old ? [old.zone] : []), ...(zones().includes('UTC') ? [] : ['UTC']), ...zones()])];
  const found = $derived(all.filter((z) => z === zone || matches(q, z) || matches(q, zoneName(z))));
  const close = () => { app.dialog = null; };
  function save() {
    const clock = { zone, label: label.trim().slice(0, 40) }, list = app.settings.clocks ?? [];
    app.settings.clocks = at === null ? [...list, clock].slice(0, 12) : list.map((c, i) => (i === at ? clock : c));
    settingsChanged();
    close();
  }
</script>

<FormDialog title={old ? tr('Edit clock') : tr('Add a clock')} submit={old ? tr('Save changes') : tr('Add clock')} ready={!!zone} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('Find a time zone')}</span><input class="sinput" type="search" placeholder={tr('City or region, such as Tokyo')} autocomplete="off" bind:value={q} /></label>
  <label class="ff"><span>{tr('Time zone')}</span><select class="ssel" size="7" aria-label={tr('Clock time zone')} bind:value={zone}>{#each found as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select></label>
  <label class="ff"><span>{tr('Name')}</span><input class="sinput" maxlength="40" aria-label={tr('Clock name')} placeholder={tr('Optional, such as Tokyo office')} bind:value={label} /></label>
</FormDialog>
