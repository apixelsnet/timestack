<script lang="ts">
  // Shows a component whose code loads the first time it is shown.
  // Feature doc: docs/features/03-window-shell.md
  import type { Component } from 'svelte';
  let { load }: { load: () => Promise<{ default: Component }> } = $props();
</script>

{#await load()}
  <p class="lazy" role="status">Loading…</p>
{:then { default: Page }}
  <Page />
{:catch}
  <div class="callout" role="alert">This page could not be opened. <button class="btn sm" onclick={() => location.reload()}>Reload the window</button></div>
{/await}

<style>
  /* Said only when it takes a while, so a page that opens at once does not flash. */
  .lazy{margin:0; padding:24px; color:var(--muted); opacity:0; animation:lazy-in 0s .4s forwards}
  @keyframes lazy-in{to{opacity:1}}
</style>
