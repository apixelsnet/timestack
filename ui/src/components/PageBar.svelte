<script lang="ts">
  // What a page with a list is for, and the button that adds to it (docs/features/11-design.md).
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  interface Props {
    text: string; add: string; off?: boolean;
    /** Why the button is off, when the page does not say so. */
    why?: string;
    onadd: () => void;
    /** A standard button, where another one is the primary. */
    plain?: boolean;
    /** A second, standard button before it. */
    children?: Snippet;
  }
  let { text, add, off = false, why, onadd, plain = false, children }: Props = $props();
</script>

<div class="pagebar">{#if text}<p>{text}</p>{/if}<div class="pbtns">{@render children?.()}<button type="button" class="btn" class:primary={!plain} disabled={off} title={off ? why : undefined} onclick={onadd}><Icon name="add" size={14} />{add}</button></div></div>
