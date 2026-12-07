<script lang="ts">
  // A new mail rule, or a change to one (docs/features/16-mail-organizing.md).
  import { onMount } from 'svelte';
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { ACTIONS, CATEGORIES, actionOf, isOn, ruleMatches, setOn } from '../../lib/mailrules';
  import { app, emails, mailAccounts, settingsChanged } from '../../lib/state.svelte';
  import type { MailRule, Message } from '../../lib/types';
  import { tr } from '../../lib/i18n.svelte';

  const at = app.dialog?.kind === 'rule' ? app.dialog.at : null;
  const old = at === null ? null : app.settings.mailRules[at];
  const first = old ? actionOf(old) : 'stack:updates';
  let name = $state(old?.name ?? '');
  let field = $state<MailRule['field']>(old?.field ?? 'from');
  let contains = $state(old?.contains ?? '');
  let action = $state(first.startsWith('stack:') ? 'stack' : first);
  let category = $state(first.startsWith('stack:') ? first.slice(6) : 'updates');
  let recent = $state<Message[] | null>(null);
  const matching = $derived((recent ?? []).filter((m) => ruleMatches(field, contains, m)));
  const close = () => { app.dialog = null; };

  onMount(() => {
    const accounts = mailAccounts().map((a) => a.id);
    if (accounts.length) void backend.mailList({ folder: 'inbox', accounts, unread: false, starred: false, files: false, plan: false, query: '', offset: 0, limit: 200 }).then((m) => { recent = m; }).catch(() => { /* the rule works without its preview */ });
  });
  function save() {
    const rule: MailRule = { field, contains: contains.trim(), then: action === 'stack' ? `stack:${category}` : action };
    if (name.trim()) rule.name = name.trim();
    const now = old && !isOn(old) ? setOn(rule, false) : rule;
    app.settings.mailRules = at === null ? [...app.settings.mailRules, now] : app.settings.mailRules.map((r, i) => (i === at ? now : r));
    settingsChanged();
    close();
  }
</script>

<FormDialog title={old ? tr('Edit rule') : tr('New rule')} submit={old ? tr('Save changes') : tr('Create rule')} ready={!!contains.trim()} onsubmit={save} onclose={close}>
  <label class="ff"><span>{tr('Name')}</span><input class="sinput" maxlength="80" placeholder={tr('Optional, such as Code reviews')} bind:value={name} /></label>
  <fieldset class="ffs"><legend>{tr('When')}</legend>
    <div class="ffrow">
      <select class="ssel" aria-label={tr('Rule field')} bind:value={field}><option value="from">{tr('Sender contains')}</option><option value="subject">{tr('Subject contains')}</option></select>
      <input class="sinput" aria-label={tr('Rule words')} maxlength="200" placeholder={field === 'from' ? tr('Name or address') : tr('Words in the subject')} bind:value={contains} />
    </div>
  </fieldset>
  <fieldset class="ffs"><legend>{tr('Then')}</legend>
    <div class="opts">
      {#each ACTIONS as [v, l] (v)}
        <div class="opt"><label><input type="radio" name="rule-action" value={v} bind:group={action} />{tr(l)}</label>
          {#if v === 'stack' && action === 'stack'}<select class="ssel" aria-label={tr('Category')} bind:value={category}>{#each CATEGORIES as [c, n] (c)}<option value={c}>{tr(n)}</option>{/each}</select>{/if}</div>
      {/each}
    </div>
  </fieldset>
  {#if recent && contains.trim()}
    <div class="callout rulepreview" role="status">
      <b>{matching.length ? (recent.length < 200 ? tr('{emails} in your inbox would match', { emails: emails(matching.length) }) : tr('{emails} in your newest 200 would match', { emails: emails(matching.length) })) : tr('No recent email matches')}</b>
      {#each matching.slice(0, 3) as m (m.id)}<span>{m.from.name || m.from.address}: {m.subject}</span>{/each}
      <span>{tr('The rule applies only to email that arrives from now on.')}</span>
    </div>
  {/if}
</FormDialog>

<style>
  .rulepreview{display:flex; flex-direction:column; gap:4px}
  .rulepreview b{color:var(--fg); font-weight:600}
  .rulepreview span{overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
</style>
