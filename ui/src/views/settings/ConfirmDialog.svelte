<script lang="ts">
  // Asks before something that cannot be put back (docs/features/11-design.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { app } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const d = app.dialog?.kind === 'confirm' ? app.dialog : null;
  let busy = $state(false);
  let err = $state('');
  const close = () => { app.dialog = null; };
  async function run() {
    if (!d) return;
    busy = true; err = '';
    try { await d.run(); close(); } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('That did not work. Nothing else was changed.'); } finally { busy = false; }
  }
</script>

{#if d}
  <FormDialog title={d.title} intro={d.about} submit={d.button} working={d.working} danger {busy} {err} onsubmit={run} onclose={close}>
    <p class="callout">{d.text}</p>
  </FormDialog>
{/if}
