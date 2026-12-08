<script lang="ts">
  // When automatic replies are sent, and what they say (docs/features/16-mail-organizing.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { setReplies } from '../../lib/replies';
  import { app } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  const o = app.settings.ooo;
  let from = $state(o.from);
  let to = $state(o.to);
  let msg = $state(o.msg);
  const wrong = $derived(!!from && !!to && to < from);
  const close = () => { app.dialog = null; };
  function save() {
    void setReplies({ from, to, msg });
    close();
  }
</script>

<FormDialog title={tr('Automatic replies')} submit={tr('Save changes')} ready={!wrong && !!msg.trim()} onsubmit={save} onclose={close}>
  <div class="ffrow even">
    <label class="ff"><span>{tr('First day')}</span><input type="date" class="sinput" aria-label={tr('Away from')} bind:value={from} /></label>
    <label class="ff"><span>{tr('Last day')}</span><input type="date" class="sinput" aria-label={tr('Away until')} bind:value={to} /></label>
  </div>
  {#if wrong}<p class="callout err-text" role="alert">{tr('The last day is before the first day.')}</p>
  {:else}<p class="hint">{tr('Without a first day, replies start when you turn them on. Without a last day, they go on until you turn them off.')}</p>{/if}
  <label class="ff"><span>{tr('Message')}</span><textarea class="sinput" rows="5" aria-label={tr('Automatic reply message')} bind:value={msg}></textarea></label>
</FormDialog>

<style>
  .hint{margin:-8px 0 0; color:var(--muted); font-size:12px}
</style>
