<script lang="ts">
  // Importing open tasks (docs/features/21-tasks.md).
  import FormDialog from '../../components/FormDialog.svelte';
  import { backend } from '../../lib/backend';
  import { app, reloadData, spaceName, toast } from '../../lib/state.svelte';
  import { tr, trn } from '../../lib/i18n.svelte';

  const accounts = app.accounts.filter((a) => a.kind === 'google' || a.kind === 'microsoft');
  let from = $state(accounts[0]?.id ?? 'todoist');
  let token = $state('');
  let space = $state(app.spaces[0]?.id ?? '');
  let busy = $state(false);
  let err = $state('');
  const todoist = $derived(from === 'todoist');
  const close = () => { app.dialog = null; };
  async function run() {
    busy = true; err = '';
    try {
      const r = await backend.importTasks(todoist ? null : from, todoist ? token.trim() : null, space || null);
      await reloadData();
      close();
      const kept = todoist ? '' : ' ' + tr('They stay in step from now on.');
      toast(r.added === 0 && r.skipped === 0 ? tr('No open tasks to import.') + kept : (r.skipped ? tr('Imported {tasks} into {space}; {n} were here already.', { tasks: trn(r.added, '{n} task', '{n} tasks'), space: spaceName(space), n: r.skipped }) : tr('Imported {tasks} into {space}.', { tasks: trn(r.added, '{n} task', '{n} tasks'), space: spaceName(space) })) + kept);
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('The tasks could not be imported.'); } finally { token = ''; busy = false; }
  }
</script>

<FormDialog title={tr('Import tasks')} intro={tr('Import your open tasks. Tasks from Google Tasks and Microsoft To Do then stay in step: changes here go there, and theirs come here when the account syncs. Tasks from Todoist come in once; if you import again, only new ones are added.')} submit={tr('Import tasks')} working={tr('Importing…')} {busy} ready={!todoist || !!token.trim()} {err} onsubmit={run} onclose={close}>
  <label class="ff"><span>{tr('From')}</span><select class="ssel" aria-label={tr('Import from')} bind:value={from}>{#each accounts as a (a.id)}<option value={a.id}>{a.kind === 'google' ? 'Google Tasks' : 'Microsoft To Do'} ({a.user})</option>{/each}<option value="todoist">Todoist</option></select>
    {#if !accounts.length}<small>{tr('To import from Google Tasks or Microsoft To Do, add that account first.')}</small>{/if}
    {#if !todoist}<small>{tr('Uses the sign-in of this account. If it was added before tasks stayed in step, sign in again first. New tasks from it go to the space below. To stop, choose Stop syncing tasks in the account’s menu.')}</small>{/if}</label>
  {#if todoist}<label class="ff"><span>{tr('Todoist API token')}</span><input class="sinput" type="password" autocomplete="off" aria-label={tr('Todoist API token')} bind:value={token} /><small>{tr('In Todoist, open Settings › Integrations › Developer. TimeStack uses the token once and does not keep it.')}</small></label>{/if}
  <label class="ff"><span>{tr('Add to space')}</span><select class="ssel" aria-label={tr('Import into space')} bind:value={space}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></label>
</FormDialog>
