<script lang="ts">
  // A new space, or a change to one (docs/features/09-spaces.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { PALETTE } from '../../lib/settings-index';
  import { app, saveSpace, toast } from '../../lib/state.svelte';
  import { tr, msg } from '../../lib/i18n.svelte';

  const id = app.dialog?.kind === 'space' ? app.dialog.id : null;
  const old = app.spaces.find((s) => s.id === id);
  /** Names offered for a new space, minus the ones already there. */
  const IDEAS = [msg('Health'), msg('Family'), msg('School'), msg('Side project'), msg('Finances'), msg('Volunteering')];
  const ideas = $derived(IDEAS.map((n) => tr(n)).filter((n) => !app.spaces.some((s) => s.name.toLowerCase() === n.toLowerCase())));

  const used = new Set(app.spaces.map((s) => s.color.toUpperCase()));
  let name = $state(old?.name ?? '');
  let color = $state(old?.color ?? PALETTE.find((c) => !used.has(c)) ?? PALETTE[0]);
  let busy = $state(false);
  let err = $state('');
  const taken = $derived(app.spaces.some((s) => s.id !== id && s.name.toLowerCase() === name.trim().toLowerCase()));
  const close = () => { app.dialog = null; };
  function slug(name: string) {
    const base = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'space';
    let id = base, i = 2;
    while (app.spaces.some((x) => x.id === id) || ['all', 'shared', 'mine', 'free'].includes(id)) id = `${base}-${i++}`;
    return id;
  }
  async function save() {
    const n = name.trim(), c = color.toUpperCase();
    busy = true; err = '';
    try {
      await saveSpace(old ? { ...old, name: n, color: c } : { id: slug(n), name: n, color: c, schedule: [null, null, null, null, null, null, null], hold: false, goalHours: null });
      close();
      if (!old) toast(tr('Added {name}. Move calendars into it under Accounts.', { name: n }));
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The space could not be saved.'); } finally { busy = false; }
  }
</script>

<FormDialog title={old ? tr('Edit space') : tr('New space')} submit={old ? tr('Save changes') : tr('Create space')} working={tr('Saving…')} {busy} ready={!!name.trim() && !taken} {err} onsubmit={save} onclose={close}>
  <div class="ff"><label for="space-name"><b>{tr('Name')}</b></label><input id="space-name" class="sinput" maxlength="24" placeholder={tr('Such as Health')} bind:value={name} />
    {#if taken}<small class="err-text" role="alert">{tr('There is already a space called {name}.', { name: name.trim() })}</small>{/if}
    {#if !old && ideas.length}<div class="ideas">{#each ideas as n (n)}<button type="button" class="btn sm" aria-pressed={name === n} onclick={() => (name = n)}>{n}</button>{/each}</div>{/if}
  </div>
  <fieldset class="ffs"><legend>{tr('Color')}</legend>
    <div class="picker">{#each PALETTE as c (c)}<button type="button" class="sw" style="background:{c}" aria-label={tr('Color {color}', { color: c })} aria-pressed={c.toLowerCase() === color.toLowerCase()} onclick={() => (color = c)}></button>{/each}<label>{tr('Custom')} <input type="color" bind:value={color} /></label></div>
  </fieldset>
</FormDialog>

<style>
  b{font-weight:600; font-size:13px}
  .ideas{display:flex; flex-wrap:wrap; gap:6px; margin-top:2px}
</style>
