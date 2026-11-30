<script lang="ts">
  // World clocks (docs/features/42-world-clock.md).
  import { app, settingsChanged } from '../../lib/state.svelte';
  import { zoneName, zones } from '../../lib/time';

  const S = $derived(app.settings);
  const changed = () => settingsChanged();
  /** The time now in a zone; a zone the system does not know (from an imported settings file) shows a dash. */
  const timeIn = (zone: string) => { try { return new Date().toLocaleTimeString('en-US', { timeZone: zone, hour: 'numeric', minute: '2-digit', hour12: app.settings.h12 }); } catch { return '—'; } };
  let clockZone = $state('Europe/London');
  let clockLabel = $state('');
  function addClock() {
    if (!zones().includes(clockZone) && clockZone !== 'UTC') return;
    app.settings.clocks = [...(app.settings.clocks ?? []), { zone: clockZone, label: clockLabel.trim().slice(0, 40) }];
    clockLabel = '';
    changed();
  }
</script>

<div class="sgroup">
  <p class="sintro">Clocks for the places you work with, on Today.</p>
  {#each S.clocks ?? [] as c, i (i)}<div class="srow"><div class="tx"><b>{c.label || zoneName(c.zone)}</b><span>{zoneName(c.zone)} · {timeIn(c.zone)}</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.clocks = (S.clocks ?? []).filter((_, j) => j !== i); changed(); }}>Remove</button></div></div>{/each}
  <div class="srow"><div class="tx"><b>Add a clock</b></div><div class="ctl"><select class="ssel" aria-label="Clock time zone" bind:value={clockZone}>{#each zones() as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</select><input class="sinput" maxlength="40" aria-label="Clock name" placeholder="Name, such as Office" bind:value={clockLabel} /><button class="btn" disabled={(S.clocks ?? []).length >= 12} onclick={addClock}>Add</button></div></div>
</div>
