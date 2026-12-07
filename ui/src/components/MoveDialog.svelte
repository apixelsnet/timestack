<script lang="ts">
  // Move to: the folders of the emails' mailbox, with a search from 9 folders on.
  // Feature doc: docs/features/16-mail-organizing.md
  import { tr, msg } from '../lib/i18n.svelte';
  import FormDialog from './FormDialog.svelte';
  import Icon from './Icon.svelte';
  import { app, mailDo } from '../lib/state.svelte';

  const d = app.dialog?.kind === 'moveto' ? app.dialog : null;
  const account = app.accounts.find((a) => a.id === d?.account);
  // Folders every mailbox has; with one mailbox, its own folders too.
  const STANDARD = [['inbox', msg('Inbox'), 'inbox'], ['archive', msg('Archive'), 'archive'], ['spam', msg('Spam'), 'spam'], ['trash', msg('Trash'), 'trash']] as const;
  const choices = [
    ...STANDARD.map(([id, name, icon]) => ({ id: id as string, name: tr(name), icon: icon as string, depth: 0 })),
    ...(account ? app.mail.own.filter((f) => f.account === account.id).map((f) => ({ id: f.id, name: f.name, icon: 'folder', depth: f.depth })) : []),
  ].filter((c) => c.id !== d?.folder);
  let q = $state('');
  let to = $state('');
  const shown = $derived(q.trim() ? choices.filter((c) => c.name.toLowerCase().includes(q.trim().toLowerCase())) : choices);
  const n = d?.ids.length ?? 0;
  const emails = `${n} ${n === 1 ? 'email' : 'emails'}`;
  const close = () => { app.dialog = null; };
  function move() {
    const c = choices.find((x) => x.id === to);
    if (!d || !c) return;
    close();
    const action = ['inbox', 'archive', 'spam', 'trash'].includes(c.id) ? c.id : `move:${c.id}`;
    void mailDo(d.ids, action, tr('Moved {emails} to {folder}.', { emails, folder: c.name }));
  }
</script>

{#if d}
  <FormDialog title={tr('Move to')} intro={account ? tr('{emails} from {account}', { emails, account: account.name }) : tr('{emails} from several mailboxes. Folders of your own show when the emails are from one mailbox.', { emails })} submit={tr('Move')} ready={!!to} onsubmit={move} onclose={close}>
    {#if choices.length > 8}
      <label class="ff"><span>{tr('Find a folder')}</span><input class="sinput" type="search" bind:value={q} placeholder={tr('Receipts')} /></label>
    {/if}
    <div class="opts movelist" role="radiogroup" aria-label={tr('Folders')}>
      {#each shown as c (c.id)}
        <div class="opt" style="padding-left:{12 + c.depth * 20}px"><label><input type="radio" name="moveto" value={c.id} bind:group={to} /><Icon name={c.icon} size={16} /><span>{c.name}</span></label></div>
      {:else}
        <p class="opt">{tr('No folder is named like that.')}</p>
      {/each}
    </div>
  </FormDialog>
{/if}
