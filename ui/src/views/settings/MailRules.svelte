<script lang="ts">
  // Rules for new email (docs/features/16-mail-organizing.md).
  import { tick } from 'svelte';
  import EmptyList from '../../components/EmptyList.svelte';
  import Icon from '../../components/Icon.svelte';
  import PageBar from '../../components/PageBar.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { actionText, isOn, ruleName, setOn, whenText } from '../../lib/mailrules';
  import { Sortable } from '../../lib/sortable.svelte';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';
  import type { MailRule } from '../../lib/types';
  import { tr, trn } from '../../lib/i18n.svelte';

  // Up to this many, all rules show, so they can be dragged.
  const SHOWN = 8;
  const list = $derived(app.settings.mailRules.map((r, i) => ({ r, i })));
  const drags = $derived(list.length > 1 && list.length <= SHOWN);
  let live = $state('');
  const set = (rules: MailRule[]) => { app.settings.mailRules = rules; settingsChanged(); };
  const open = (at: number | null) => { app.dialog = { kind: 'rule', at }; };
  function place(from: number, to: number) {
    if (to < 0 || to >= list.length) return;
    const rules = [...app.settings.mailRules], [r] = rules.splice(from, 1);
    rules.splice(to, 0, r);
    set(rules);
    live = tr('{rule} moved to position {n} of {total}.', { rule: ruleName(r), n: to + 1, total: rules.length });
  }
  const sort = new Sortable('.srow', place);
  async function gripKey(e: KeyboardEvent, i: number) {
    const dir = sort.key(e);
    if (!dir || i + dir < 0 || i + dir >= list.length) return;
    place(i, i + dir);
    await tick();
    document.getElementById(`rule-grip-${i + dir}`)?.focus();
  }
  function remove(i: number) {
    const r = app.settings.mailRules[i];
    set(app.settings.mailRules.filter((_, j) => j !== i));
    toast(tr('Deleted “{name}”.', { name: ruleName(r) }), { action: tr('Undo'), fn: () => { const rules = [...app.settings.mailRules]; rules.splice(i, 0, r); set(rules); } });
  }
</script>

<PageBar text={tr('Organize new mail as it arrives. Rules run from top to bottom. If several choose a category, the last one applies.')} add="New rule" onadd={() => open(null)} />
<span class="sr" aria-live="polite">{live}</span>
{#snippet rule({ r, i }: (typeof list)[number])}
  <div class="srow" class:off={!isOn(r)} class:lifted={sort.drag?.from === i} class:sliding={sort.drag && sort.drag.from !== i} style:transform={sort.drag ? `translateY(${sort.shift(i)}px)` : null}>
    {#if drags}<button type="button" class="grip" id="rule-grip-{i}" aria-label={tr('Reorder {rule}', { rule: ruleName(r) })} title={tr('Drag, or press the Up and Down arrow keys')} onpointerdown={(e) => sort.down(e, i, String(i))} onpointermove={sort.move} onpointerup={sort.up} onpointercancel={sort.cancel} onkeydown={(e) => gripKey(e, i)}><Icon name="grip" size={14} /></button>{/if}
    <div class="tx"><b>{ruleName(r)}</b><span>{r.name ? `${whenText(r)} → ` : ''}{actionText(r)}</span></div>
    <div class="ctl">
      <input type="checkbox" class="switch" role="switch" checked={isOn(r)} aria-label={tr('Use {rule}', { rule: ruleName(r) })} onchange={(e) => set(app.settings.mailRules.map((x, j) => (j === i ? setOn(x, e.currentTarget.checked) : x)))} />
      <RowMenu about={ruleName(r)} actions={[{ text: tr('Edit'), run: () => open(i) }, { text: tr('Move up'), off: i === 0, run: () => place(i, i - 1) }, { text: tr('Move down'), off: i === list.length - 1, run: () => place(i, i + 1) }, { text: 'Delete', danger: true, run: () => remove(i) }]} />
    </div>
  </div>
{/snippet}
{#if !list.length}
  <EmptyList icon="filter" title={tr('No rules yet')} text={tr('Create a rule to move, archive, star or delete mail by its sender or subject.')} />
{:else if list.length <= SHOWN}
  <div class="glist" bind:this={sort.group}>{#each list as item (item.i)}{@render rule(item)}{/each}</div>
{:else}
  <SearchList items={list} key={(x) => String(x.i)} texts={(x) => [ruleName(x.r), x.r.contains, actionText(x.r)]} count={(n) => trn(n, '{n} rule', '{n} rules')} label={tr('Search rules')} none="" grouped row={rule} />
{/if}
