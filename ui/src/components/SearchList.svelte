<script lang="ts" module>
  /**
   * Whether a text contains the words searched for, in any case. With * (any characters) or
   * ? (one character), the whole text has to match, such as *@example.com.
   */
  export function matches(query: string, text: string): boolean {
    const q = query.trim().toLowerCase(), t = text.toLowerCase();
    if (!/[*?]/.test(q)) return t.includes(q);
    // Goes back only to the last *, so no search can make it slow, as one made into a RegExp could.
    let i = 0, j = 0, star = -1, from = 0;
    while (i < t.length) {
      if (q[j] === '*') { star = j++; from = i; }
      else if (j < q.length && (q[j] === '?' || q[j] === t[i])) { i++; j++; }
      else if (star >= 0) { j = star + 1; i = ++from; }
      else return false;
    }
    while (q[j] === '*') j++;
    return j === q.length;
  }
</script>

<script lang="ts" generics="T">
  // A list that can get long: a search with wildcards, and 50 rows at a time.
  // Feature doc: docs/features/03-window-shell.md
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    items: T[];
    key: (item: T) => string;
    /** The texts a search looks in. */
    texts: (item: T) => string[];
    /** What one item is called, and several. */
    noun: [string, string];
    /** A search with wildcards that fits these items. */
    example?: string;
    /** Said when there are no items. */
    none: string;
    row: Snippet<[T]>;
    /** An item that always shows, such as one being changed. */
    keep?: (item: T) => boolean;
    /** Search also in a short list. */
    always?: boolean;
    /** One list with lines between its rows, not a card for each. */
    grouped?: boolean;
  }
  let { items, key, texts, noun, example = '*word*', none, row, keep = () => false, always = false, grouped = false }: Props = $props();

  const PAGE = 50, SHORT = 8;
  const hint = $props.id();
  let q = $state('');
  let limit = $state(PAGE);
  const found = $derived(items.filter((x) => texts(x).some((t) => matches(q, t))));
  const shown = $derived.by(() => {
    const some = new Set(found.slice(0, limit));
    return items.filter((x) => some.has(x) || keep(x));
  });
  const many = (n: number) => `${n.toLocaleString('en-US')} ${n === 1 ? noun[0] : noun[1]}`;
</script>

{#if items.length}
  {#if always || items.length > SHORT || q}
  <div class="slist">
    <div class="lsearch"><Icon name="search" size={14} /><input class="sinput" type="search" placeholder="Search {noun[1]}" aria-label="Search {noun[1]}" aria-describedby={hint} autocomplete="off" spellcheck="false" bind:value={q} oninput={() => (limit = PAGE)} /></div>
    <span role="status">{q.trim() ? `${found.length.toLocaleString('en-US')} of ${many(items.length)}` : many(items.length)}</span>
  </div>
  <p class="sintro" id={hint}>Use * for any characters and ? for one character, such as {example}.</p>
  {/if}
  <div class={grouped && shown.length ? 'glist' : 'plain'}>{#each shown as item (key(item))}{@render row(item)}{:else}<p class="sintro">Nothing matches “{q.trim()}”.</p>{/each}</div>
  {#if found.length > limit}<div><button class="btn" onclick={() => (limit += PAGE)}>Show more</button></div>{/if}
{:else}<p class="sintro">{none}</p>{/if}

<style>
  .plain{display:contents}
  .slist{display:flex; align-items:center; gap:12px; flex-wrap:wrap}
  .lsearch{position:relative; flex:1; min-width:200px; max-width:420px}
  .lsearch :global(svg){position:absolute; inset-inline-start:10px; top:50%; translate:0 -50%; color:var(--faint); pointer-events:none}
  .lsearch input{width:100%; padding-inline-start:32px}
  .slist [role=status]{color:var(--muted); font-size:12.5px; font-variant-numeric:tabular-nums}
  .slist + .sintro{margin:4px 0 8px; font-size:12.5px}
</style>
