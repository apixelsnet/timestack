<script lang="ts">
  // When automatic replies are sent, and what they say (docs/features/16-mail-organizing.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { setReplies } from '../../lib/replies';
  import { app } from '../../lib/state.svelte';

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

<FormDialog title="Automatic replies" submit="Save changes" ready={!wrong && !!msg.trim()} onsubmit={save} onclose={close}>
  <div class="ffrow even">
    <label class="ff"><span>First day</span><input type="date" class="sinput" aria-label="Away from" bind:value={from} /></label>
    <label class="ff"><span>Last day</span><input type="date" class="sinput" aria-label="Away until" bind:value={to} /></label>
  </div>
  {#if wrong}<p class="callout err-text" role="alert">The last day is before the first day.</p>
  {:else}<p class="hint">Without a first day, replies start when you turn them on. Without a last day, they go on until you turn them off.</p>{/if}
  <label class="ff"><span>Message</span><textarea class="sinput" rows="5" aria-label="Automatic reply message" bind:value={msg}></textarea></label>
</FormDialog>

<style>
  .hint{margin:-8px 0 0; color:var(--muted); font-size:12px}
</style>
