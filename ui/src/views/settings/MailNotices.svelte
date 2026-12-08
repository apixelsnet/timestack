<script lang="ts">
  // Which new email brings a notification, by the space of its mailbox (docs/features/26-reminders.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import { MAIL_RULES } from '../../lib/notify';
  import { app, mailAccounts, settingsChanged } from '../../lib/state.svelte';
  import { tr } from '../../lib/i18n.svelte';

  // Only spaces with a mailbox. A mailbox without a space has the empty one.
  const rows = $derived([...app.spaces.map((s) => ({ id: s.id, name: s.name })), { id: '', name: 'Every space' }]
    .map((s) => ({ ...s, boxes: mailAccounts().filter((a) => (a.space ?? '') === s.id).map((a) => a.name) }))
    .filter((s) => s.boxes.length));
  function set(space: string, rule: string) {
    app.settings.mailNotify = { ...app.settings.mailNotify, [space]: rule };
    settingsChanged();
  }
</script>

<p class="sintro">{tr('Choose the email worth a notification in each space. People only leaves out newsletters, receipts, updates and plans. Muted email never brings one.')}</p>
<div class="sgroup">
  {#if rows.length}
    <div class="glist">
      {#each rows as s (s.id)}
        <div class="srow"><span class="dot {s.id ? 'sp-' + s.id : ''}"></span><div class="tx"><b>{s.name}</b><span>{s.boxes.join(', ')}</span></div><div class="ctl">
          <select class="ssel" aria-label={tr('Email notifications for {space}', { space: s.name })} value={app.settings.mailNotify[s.id] ?? 'All email'} onchange={(e) => set(s.id, e.currentTarget.value)}>{#each MAIL_RULES as [v, l] (v)}<option value={v}>{tr(l)}</option>{/each}</select></div></div>
      {/each}
    </div>
  {:else}<EmptyList icon="mail" title={tr('No mailboxes yet')} text={tr('Add one in Accounts, then choose which of its email notifies you.')} />{/if}
</div>
