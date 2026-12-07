<script lang="ts" module>
  import { msg, tr, langNow, trn } from '../lib/i18n.svelte';
  /** The inbox's stacks: id, name, icon. */
  export const STACKS: [string, string, string][] = [['people', msg('People'), 'people'], ['plans', msg('Plans'), 'plans'], ['updates', msg('Updates'), 'updates'], ['newsletters', msg('Newsletters'), 'newsletters'], ['receipts', msg('Receipts'), 'receipts']];
  /** A list of the folder pane: its id, name, icon, and its color token (`--f-<tone>`). */
  export interface PaneList { id: string; label: string; icon: string; tone: string }
  /** The space's lists after its inbox and stacks. */
  export const SPACE_LISTS: PaneList[] = [
    { id: 'starred', label: msg('Starred'), icon: 'starO', tone: 'star' },
    { id: 'snoozed', label: msg('Snoozed'), icon: 'snooze', tone: 'snooze' },
    { id: 'scheduled', label: msg('Scheduled'), icon: 'schedule', tone: 'sched' },
    { id: 'drafts', label: msg('Drafts'), icon: 'draft', tone: 'draft' },
    { id: 'sent', label: msg('Sent'), icon: 'sent', tone: 'sent' },
    { id: 'archive', label: msg('Archive'), icon: 'archive', tone: 'arch' },
    { id: 'spam', label: msg('Spam'), icon: 'spam', tone: 'spam' },
    { id: 'trash', label: msg('Trash'), icon: 'trash', tone: 'trash' },
  ];
  /** Lists TimeStack makes from every folder. */
  export const TOOL_LISTS: PaneList[] = [
    { id: 'files', label: msg('Attachments'), icon: 'clip', tone: 'tool' },
    { id: 'followups', label: msg('Waiting for reply'), icon: 'bell', tone: 'tool' },
  ];
  /** The folders of one account's section. */
  export const ACCOUNT_LISTS: PaneList[] = [
    { id: 'inbox', label: msg('Inbox'), icon: 'inbox', tone: 'inbox' },
    ...SPACE_LISTS.filter((l) => ['drafts', 'sent', 'archive', 'spam', 'trash'].includes(l.id)),
  ];
  /** A total in a few characters: 812, 9,999, 12K. */
  export const shortCount = (n: number) => (n >= 10_000 ? `${Math.floor(n / 1000)}K` : n.toLocaleString(langNow()));
</script>

<script lang="ts">
  // The folder pane of Mail: Favorites, the space's mail and, with two mailboxes or more, a
  // section per account; unread and total counts, and a color for each folder every mailbox has.
  // Feature doc: docs/features/14-mail-accounts-and-reading.md (design: 11-design.md)
  import Icon from './Icon.svelte';
  import RowMenu from './RowMenu.svelte';
  import { app, spaceMailIds, spaceName, mailAccounts, mailGo, mailDo, loadMail, settingsChanged, tally, searchScope } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { OutboxItem, OwnFolder, SavedSearch } from '../lib/types';

  let { open = false, onpick, onopen }: { open?: boolean; onpick?: () => void; onopen?: () => void } = $props();

  // Folded to icons, with a dot for unread: by Ctrl+Shift+B, and by itself in a window too narrow
  // for the pane, where Folders (or the first button) opens it whole as a drawer.
  let small = $state(false);
  $effect(() => {
    const mq = matchMedia('(max-width:1180px)');
    const read = () => { small = mq.matches; };
    read();
    mq.addEventListener('change', read);
    return () => mq.removeEventListener('change', read);
  });
  const narrow = $derived(!open && (app.settings.mailPaneNarrow || small));
  function unfold() {
    if (small) { onopen?.(); return; }
    app.settings.mailPaneNarrow = false;
    settingsChanged();
  }
  const RAIL = $derived([
    { id: 'inbox', label: app.space === 'all' ? tr('All inboxes') : tr('{space} inbox', { space: spaceName(app.space) }), icon: 'inbox', tone: 'inbox' },
    ...STACKS.map(([id, label, icon]) => ({ id: 'stack:' + id, label, icon, tone: 'tool' })),
    ...SPACE_LISTS, ...TOOL_LISTS,
  ]);

  const accounts = $derived(mailAccounts().filter((a) => spaceMailIds().includes(a.id)));
  const inboxName = $derived(app.space === 'all' ? tr('All inboxes') : `${spaceName(app.space)} inbox`);
  const later = (o: OutboxItem) => !o.error && o.sendAt > Date.now() + 60_000;
  const followShown = $derived(app.followUps.filter((f) => spaceMailIds().includes(f.account)));
  const dueCount = $derived(followShown.filter((f) => f.state === 'due').length);

  function count(folder: string, acct: string | null) {
    const ids = acct ? [acct] : spaceMailIds();
    let unread = 0, total = 0;
    for (const c of app.mail.tallies) if (c.folder === folder && ids.includes(c.account)) { unread += c.unread; total += c.total; }
    return { unread, total };
  }
  /** What a row shows at its end: [the number in bold, the total, what the bold number is]. */
  function nums(folder: string, acct: string | null): [number, number, string?] {
    const outbox = app.mail.outbox.filter((o) => !acct || o.account === acct);
    if (folder === 'scheduled') return [0, outbox.filter(later).length];
    if (folder === 'followups') return dueCount ? [dueCount, 0, tr('No reply yet')] : [0, followShown.length];
    if (folder === 'files' || folder === 'snoozed') return [0, 0];
    const { unread, total } = count(folder, acct);
    if (folder === 'sent') {
      const waiting = outbox.filter((o) => !later(o)).length;
      return waiting ? [waiting, 0, tr('Waiting to send')] : [0, total];
    }
    // Drafts are yours: unread means nothing there.
    if (folder === 'drafts') return [0, total];
    return [unread, total];
  }

  /** A favorite's list, or null when its account, or its folder, is gone or in another space. */
  function favorite(key: string): { list: PaneList; acct: string | null; label: string; own?: OwnFolder } | null {
    const at = key.indexOf('|'), a = at >= 0 ? key.slice(0, at) : null, f = at >= 0 ? key.slice(at + 1) : key;
    if (a) {
      const account = accounts.find((x) => x.id === a);
      const own = app.mail.own.find((o) => o.account === a && o.id === f);
      const list = own ? ownList(own) : ACCOUNT_LISTS.find((l) => l.id === f);
      return account && list ? { list, acct: a, label: `${tr(list.label)} · ${account.name}`, own } : null;
    }
    if (f === 'inbox') return { list: ACCOUNT_LISTS[0], acct: null, label: inboxName };
    const stack = STACKS.find((s) => 'stack:' + s[0] === f);
    if (stack) return { list: { id: f, label: stack[1], icon: stack[2], tone: 'tool' }, acct: null, label: stack[1] };
    const list = [...SPACE_LISTS, ...TOOL_LISTS].find((l) => l.id === f);
    return list ? { list, acct: null, label: list.label } : null;
  }
  const ownList = (o: OwnFolder): PaneList => ({ id: o.id, label: o.name, icon: 'folder', tone: 'tool' });
  const ownOf = (acct: string) => app.mail.own.filter((o) => o.account === acct);
  const favorites = $derived((app.settings.mailFavorites ?? []).map((key) => ({ key, f: favorite(key) })).filter((x) => x.f));

  function setFavorites(list: string[]) { app.settings.mailFavorites = list; settingsChanged(); }
  function menu(key: string, inFavorites: boolean, own?: OwnFolder) {
    const favs = app.settings.mailFavorites ?? [], at = favs.indexOf(key);
    const remove = { text: tr('Remove from Favorites'), run: () => setFavorites(favs.filter((k) => k !== key)) };
    const folder = own ? folderActions(own) : [];
    if (!inFavorites) return [at >= 0 ? remove : { text: tr('Add to Favorites'), run: () => setFavorites([...favs, key]) }, ...folder];
    const move = (by: number) => () => { const l = [...favs]; [l[at], l[at + by]] = [l[at + by], l[at]]; setFavorites(l); };
    return [{ text: tr('Move up'), run: move(-1), off: at <= 0 }, { text: tr('Move down'), run: move(1), off: at >= favs.length - 1 }, remove];
  }
  /** New folder in it, Rename and Delete, for a folder of your own. Delete says what each kind of server does. */
  function folderActions(o: OwnFolder) {
    const account = accounts.find((a) => a.id === o.account);
    const kind = account?.kind;
    const inside = app.mail.own.some((x) => x.account === o.account && x.parent === o.id);
    const what = kind === 'google'
      ? (inside ? tr('Gmail deletes the label “{name}” and the labels in it. Its emails stay, in Archive.', { name: o.name }) : tr('Gmail deletes the label “{name}”. Its emails stay, in Archive.', { name: o.name }))
      : kind === 'microsoft'
        ? (inside ? tr('Outlook moves “{name}”, the folders in it, and its emails to Deleted Items.', { name: o.name }) : tr('Outlook moves “{name}” and its emails to Deleted Items.', { name: o.name }))
        : inside ? tr('The server deletes “{name}”, the folders in it, and every email in it. This cannot be undone.', { name: o.name }) : tr('The server deletes “{name}” and every email in it. This cannot be undone.', { name: o.name });
    return [
      { text: tr('New folder in it'), run: () => { app.dialog = { kind: 'folder', account: o.account, id: null, parent: o.id, name: '' }; } },
      { text: tr('Rename'), run: () => { app.dialog = { kind: 'folder', account: o.account, id: o.id, parent: o.parent, name: o.name }; } },
      { text: 'Delete', danger: true, run: () => {
        app.dialog = { kind: 'confirm', title: tr('Delete “{name}”?', { name: o.name }), about: account?.name ?? '', text: what, button: tr('Delete folder'), working: tr('Deleting…'),
          run: async () => { await backend.mailFolderDelete(o.account, o.id); setFavorites((app.settings.mailFavorites ?? []).filter((k) => !k.endsWith(`|${o.id}`))); await loadMail(); } };
      } },
    ];
  }
  const newFolder = (acct: string) => { app.dialog = { kind: 'folder', account: acct, id: null, parent: null, name: '' }; };

  // Saved searches (docs/features/10-filters-and-lenses.md): their unread counts come after the pane shows,
  // and again each time the pane's counts change.
  const searches = $derived(app.settings.savedSearches ?? []);
  let searchUnread = $state<Record<string, number>>({});
  $effect(() => {
    const list = searches.map((s) => ({ id: s.id, query: s.query })), ids = spaceMailIds();
    void app.mail.tallies;
    let gone = false;
    void Promise.all(list.map(async (s) => [s.id, await backend.mailUnreadCount({ query: s.query, ...searchScope(s.query, ids) }).catch(() => 0)] as const))
      .then((r) => { if (!gone) searchUnread = Object.fromEntries(r); });
    return () => { gone = true; };
  });
  function setSearches(list: SavedSearch[]) { app.settings.savedSearches = list; settingsChanged(); }
  function searchActions(s: SavedSearch) {
    const all = searches, at = all.findIndex((x) => x.id === s.id);
    const move = (by: number) => () => { const l = [...all]; [l[at], l[at + by]] = [l[at + by], l[at]]; setSearches(l); };
    return [
      { text: tr('Edit'), run: () => { app.dialog = { kind: 'search', id: s.id }; } },
      { text: tr('Move up'), run: move(-1), off: at <= 0 },
      { text: tr('Move down'), run: move(1), off: at >= all.length - 1 },
      { text: 'Delete', danger: true, run: () => setSearches(all.filter((x) => x.id !== s.id)) },
    ];
  }

  // Emails dragged from the list onto a folder (docs/features/16-mail-organizing.md).
  let over = $state('');
  /** What dropping the emails dragged on a folder does, or null when they cannot go there. */
  function dropAction(folder: string, acct: string | null): string | null {
    const drag = app.mail.drag;
    if (!drag) return null;
    if (['inbox', 'archive', 'spam', 'trash'].includes(folder)) return !acct || drag.accounts.every((a) => a === acct) ? folder : null;
    return folder.startsWith('f:') && acct && drag.accounts.every((a) => a === acct) ? `move:${folder}` : null;
  }
  function drop(e: DragEvent, folder: string, acct: string | null, label: string) {
    const action = dropAction(folder, acct), drag = app.mail.drag;
    over = '';
    if (!action || !drag) return;
    e.preventDefault();
    app.mail.drag = null;
    const n = drag.ids.length;
    void mailDo(drag.ids, action, trn(n, 'Moved {n} email to {folder}.', 'Moved {n} emails to {folder}.', { folder: tr(label) }));
  }

  /** Sections open or folded: Favorites and the space's mail start open, accounts folded. */
  const isOpen = (id: string) => app.settings.mailPane?.[id] ?? !id.startsWith('acct:');
  function toggle(id: string) { app.settings.mailPane = { ...(app.settings.mailPane ?? {}), [id]: !isOpen(id) }; settingsChanged(); }
  function pick(folder: string, acct: string | null) { mailGo(folder, acct); onpick?.(); }
  const current = (folder: string, acct: string | null) => app.mail.folder === folder && app.mail.acct === acct;
</script>

{#snippet counts(folder: string, acct: string | null)}
  {@const [u, t, why] = nums(folder, acct)}
  {@const total = app.settings.folderCounts === 'unread' ? 0 : t}
  <small class="n" title={why} aria-hidden="true">{#if u}<b>{tally(u)}</b>{/if}{#if total}<span class="tot">{u ? ' / ' : ''}{shortCount(total)}</span>{/if}</small>
  {#if u || total}<span class="sr">{[u ? (why ? `${u.toLocaleString(langNow())} · ${why}` : tr('{n} unread', { n: u })) : '', total ? tr('{n} in all', { n: total }) : ''].filter(Boolean).join(', ')}</span>{/if}
{/snippet}

{#snippet row(list: PaneList, acct: string | null, label: string, key: string, inFavorites = false, sub = false, own: OwnFolder | undefined = undefined)}
  <!-- Dropping emails is for the mouse; the keyboard has Move to (V). -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="frow" class:over={over === key}
    ondragover={(e) => { if (dropAction(list.id, acct)) { e.preventDefault(); over = key; } }}
    ondragleave={() => { if (over === key) over = ''; }}
    ondrop={(e) => drop(e, list.id, acct, label)}>
    <button class="fold" class:sub aria-pressed={current(list.id, acct)} style="--fc:var(--f-{list.tone}){own && !inFavorites ? `;--depth:${own.depth}` : ''}" class:own={own && !inFavorites} onclick={() => pick(list.id, acct)}><Icon name={list.icon} size={16} /><span class="fl">{tr(label)}</span>{@render counts(list.id, acct)}</button>
    <RowMenu about={label} actions={menu(key, inFavorites, own)} />
  </div>
{/snippet}

{#snippet owned(acct: string)}
  {#each ownOf(acct) as o (o.id)}{@render row(ownList(o), acct, o.name, `${acct}|${o.id}`, false, false, o)}{/each}
  <button class="fold addacct newfolder" onclick={() => newFolder(acct)}><Icon name="add" size={14} />{tr('New folder')}</button>
{/snippet}

{#snippet head(id: string, title: string, sub?: string)}
  <button class="fhead" aria-expanded={isOpen(id)} aria-controls="pane-{id}" onclick={() => toggle(id)}><Icon name="chevron" size={12} /><span class="fl">{title}{#if sub}<small>{sub}</small>{/if}</span></button>
{/snippet}

<svelte:window onkeydown={(e) => { if (open && e.key === 'Escape') onpick?.(); }} />
{#if narrow}
<aside class="mnav folded" aria-label={tr('Folders')}>
  <button type="button" class="fold railbtn" title={small ? tr('Show the folders') : tr('Show folder names (Ctrl+Shift+B)')} aria-label={small ? tr('Show the folders') : tr('Show folder names')} onclick={unfold}><Icon name="chevron" size={14} /></button>
  {#each RAIL as l, i (l.id)}
    {@const u = nums(l.id, null)[0]}
    {#if i === 1 || i === 1 + STACKS.length || i === 1 + STACKS.length + SPACE_LISTS.length}<hr />{/if}
    <button type="button" class="fold" class:dot={u > 0} aria-pressed={current(l.id, null)} style="--fc:var(--f-{l.tone})" title={u ? `${tr(l.label)}: ${tr('{n} unread', { n: u })}` : tr(l.label)} onclick={() => pick(l.id, null)}><Icon name={l.icon} size={16} /><span class="sr">{tr(l.label)}{u ? ', ' + tr('{n} unread', { n: u }) : ''}</span></button>
  {/each}
</aside>
{:else}
<aside class="mnav" class:open aria-label={tr('Folders')}>
  {#if favorites.length}
    <div class="fsec">
      {@render head('favorites', tr('Favorites'))}
      <div id="pane-favorites">{#if isOpen('favorites')}
        {#each favorites as { key, f } (key)}{#if f}{@render row(f.list, f.acct, f.label, key, true, false, f.own)}{/if}{/each}
      {/if}</div>
    </div>
  {/if}
  {#if searches.length}
    <div class="fsec">
      {@render head('searches', tr('Searches'))}
      <div id="pane-searches">{#if isOpen('searches')}
        {#each searches as s (s.id)}
          {@const n = searchUnread[s.id] ?? 0}
          <div class="frow">
            <button class="fold" aria-pressed={current(`search:${s.id}`, null)} style="--fc:var(--f-tool)" title={s.query} onclick={() => pick(`search:${s.id}`, null)}><Icon name="search" size={16} /><span class="fl">{s.name}</span>{#if n}<small class="n" aria-hidden="true"><b>{n >= 1000 ? '999+' : tally(n)}</b></small><span class="sr">{n >= 1000 ? tr('more than 999 unread') : tr('{n} unread', { n })}</span>{/if}</button>
            <RowMenu about={s.name} actions={searchActions(s)} />
          </div>
        {/each}
      {/if}</div>
    </div>
  {/if}
  <div class="fsec">
    {@render head('space', app.space === 'all' ? tr('All accounts') : spaceName(app.space))}
    <div id="pane-space">{#if isOpen('space')}
      {@render row(ACCOUNT_LISTS[0], null, inboxName, 'inbox')}
      {#each STACKS as [id, label, icon] (id)}{@render row({ id: 'stack:' + id, label, icon, tone: 'tool' }, null, label, 'stack:' + id, false, true)}{/each}
      {#each SPACE_LISTS as l (l.id)}{@render row(l, null, l.label, l.id)}{/each}
      {#each TOOL_LISTS as l (l.id)}{@render row(l, null, l.label, l.id)}{/each}
      <!-- With one mailbox, its folders of your own are here, as there is no section for it. -->
      {#if accounts.length === 1}{@render owned(accounts[0].id)}{/if}
    {/if}</div>
  </div>
  {#if accounts.length > 1}
    {#each accounts as a (a.id)}
      <div class="fsec {a.space ? 'sp-' + a.space : ''}">
        {@render head('acct:' + a.id, a.name, a.user)}
        {#if a.error}<p class="ferr">{a.error}</p>{/if}
        <div id="pane-acct:{a.id}">{#if isOpen('acct:' + a.id)}
          {#each ACCOUNT_LISTS as l (l.id)}{@render row(l, a.id, l.label, `${a.id}|${l.id}`)}{/each}
          {@render owned(a.id)}
        {/if}</div>
      </div>
    {/each}
  {:else if accounts[0]?.error}
    <p class="ferr">{accounts[0].name}: {accounts[0].error}</p>
  {/if}
  <button class="fold addacct" onclick={() => { app.section = 'accounts'; app.nav = 'settings'; app.dialog = { kind: 'account' }; }}><Icon name="add" size={14} />{tr('Add account')}</button>
</aside>
{/if}
