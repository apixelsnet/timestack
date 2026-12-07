<script lang="ts">
  // Move to: the folders of the emails' mailbox, with a search from 9 folders on.
  // Feature doc: docs/features/16-mail-organizing.md
  import FormDialog from './FormDialog.svelte';
  import Icon from './Icon.svelte';
  import { app, mailDo } from '../lib/state.svelte';

  const d = app.dialog?.kind === 'moveto' ? app.dialog : null;
  const account = app.accounts.find((a) => a.id === d?.account);
  // Folders every mailbox has; with one mailbox, its own folders too.
  const STANDARD = [['inbox', 'Inbox', 'inbox'], ['archive', 'Archive', 'archive'], ['spam', 'Spam', 'spam'], ['trash', 'Trash', 'trash']] as const;
  const choices = [
    ...STANDARD.map(([id, name, icon]) => ({ id: id as string, name: name as string, icon: icon as string, depth: 0 })),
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
    void mailDo(d.ids, action, `Moved ${emails} to ${c.name}.`);
  }
</script>

{#if d}
  <FormDialog title="Move to" intro={account ? `${emails} from ${account.name}` : `${emails} from several mailboxes. Folders of your own show when the emails are from one mailbox.`} submit="Move" ready={!!to} onsubmit={move} onclose={close}>
    {#if choices.length > 8}
      <label class="ff"><span>Find a folder</span><input class="sinput" type="search" bind:value={q} placeholder="Receipts" /></label>
    {/if}
    <div class="opts movelist" role="radiogroup" aria-label="Folders">
      {#each shown as c (c.id)}
        <div class="opt" style="padding-left:{12 + c.depth * 20}px"><label><input type="radio" name="moveto" value={c.id} bind:group={to} /><Icon name={c.icon} size={16} /><span>{c.name}</span></label></div>
      {:else}
        <p class="opt">No folder is named like that.</p>
      {/each}
    </div>
  </FormDialog>
{/if}
