<script lang="ts">
  // Rules for new email (docs/features/16-mail-organizing.md).
  import Help from '../../components/Help.svelte';
  import SearchList from '../../components/SearchList.svelte';
  import { HELP } from '../../lib/help';
  import { app, settingsChanged, toast } from '../../lib/state.svelte';

  const S = $derived(app.settings);
  const changed = () => settingsChanged();
  const RULE_THEN: [string, string][] = [['archive', 'Archive it'], ['read', 'Mark it read'], ['star', 'Star it'], ['mute', 'Mute it'], ['trash', 'Delete it'], ['stack:newsletters', 'Put it in Newsletters'], ['stack:receipts', 'Put it in Receipts'], ['stack:updates', 'Put it in Updates'], ['stack:people', 'Put it in People']];
  let ruleField = $state<'from' | 'subject'>('from');
  let ruleWords = $state('');
  let ruleThen = $state('archive');
  function addRule() {
    if (!ruleWords.trim()) { toast('Type the words to look for.'); return; }
    app.settings.mailRules = [...S.mailRules, { field: ruleField, contains: ruleWords.trim(), then: ruleThen }];
    ruleWords = '';
    changed();
  }
  const then = (v: string) => RULE_THEN.find((t) => t[0] === v)?.[1] ?? v;
  const list = $derived(S.mailRules.map((r, i) => ({ r, i })));
</script>

<div class="sgroup">
  <div class="srow"><div class="tx"><b>New rule<Help about="New rule" text={HELP.newRule} /></b><span>For new email in your inboxes.</span></div><div class="ctl">
    <select class="ssel" aria-label="Rule field" bind:value={ruleField}><option value="from">Sender</option><option value="subject">Subject</option></select>
    <input class="sinput" aria-label="Rule words" placeholder="contains…" bind:value={ruleWords} />
    <select class="ssel" aria-label="Rule action" bind:value={ruleThen}>{#each RULE_THEN as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
    <button class="btn" onclick={addRule}>Add rule</button></div></div>
</div>
<div class="sgroup">
  <SearchList items={list} key={(x) => String(x.i)} texts={(x) => [x.r.contains, then(x.r.then)]} noun={['rule', 'rules']} none="No rules yet.">
    {#snippet row({ r, i }: (typeof list)[number])}<div class="srow"><div class="tx"><b>When {r.field === 'from' ? 'the sender' : 'the subject'} contains “{r.contains}”</b><span>{then(r.then)}</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.mailRules = S.mailRules.filter((_, j) => j !== i); changed(); }}>Remove</button></div></div>{/snippet}
  </SearchList>
</div>
