<script lang="ts">
  // A new password or passphrase that nobody can reset, so it is typed twice (docs/features/11-design.md).
  import { tr } from '../lib/i18n.svelte';
  interface Props { label: string; repeat: string; help: string; value: string; ok: boolean }
  let { label, repeat, help, value = $bindable(), ok = $bindable() }: Props = $props();
  let again = $state('');
  $effect(() => { ok = value.length >= 8 && value === again; });
  $effect(() => { if (!value) again = ''; });
</script>

<label class="ff"><span>{label}</span><input type="password" class="sinput" autocomplete="new-password" aria-label={label} bind:value /><small>At least 8 characters. {help}</small></label>
<label class="ff"><span>{repeat}</span><input type="password" class="sinput" autocomplete="new-password" aria-label={repeat} disabled={!value} bind:value={again} />{#if again && !value.startsWith(again)}<small class="err-text" role="alert">{tr('This is not the same.')}</small>{/if}</label>
