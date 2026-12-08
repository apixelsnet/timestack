<script lang="ts">
  // A person's recent email and files: their card in Contacts and from an email.
  // Read after the card shows, from the mail on this PC.
  // Feature doc: docs/features/38-contacts.md
  import { tr, langNow } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import { app, fail, openItem, showPersonMail } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { addKey } from '../lib/time';
  import type { Attachment, Item, Message } from '../lib/types';

  let { addresses, onleave }: { addresses: string[]; onleave?: () => void } = $props();
  const uid = $props.id();

  let recent = $state<Message[] | null>(null);
  let files = $state<{ m: Message; a: Attachment }[] | null>(null);
  const query = $derived(addresses.length ? `with:${addresses.map((a) => a.toLowerCase()).join(',')}` : '');
  $effect(() => {
    const q = query;
    if (!q) { recent = []; files = []; return; }
    void app.mail.tallies; // again when mail changes
    let gone = false;
    const base = { folder: 'all', accounts: [], starred: false, files: false, plan: false, query: q, unread: false, offset: 0 };
    void Promise.all([backend.mailList({ ...base, limit: 40 }), backend.mailList({ ...base, files: true, limit: 20 })])
      .then(([all, withFiles]) => {
        if (gone) return;
        // The newest email of each conversation.
        const seen = new Set<string>();
        recent = all.filter((m) => !seen.has(m.thread || m.id) && !!seen.add(m.thread || m.id)).slice(0, 5);
        files = withFiles.flatMap((m) => m.attachments.map((a) => ({ m, a }))).slice(0, 6);
      })
      .catch(() => { if (!gone) { recent = []; files = []; } });
    return () => { gone = true; };
  });
  // Upcoming events they are invited to, or invited you to, in the next 60 days (docs/features/45-guests.md).
  let upcoming = $state<Item[] | null>(null);
  $effect(() => {
    const mine = new Set(addresses.map((a) => a.toLowerCase()));
    void app.items; // again when events change
    let gone = false;
    void backend.itemsBetween(app.today, addKey(app.today, 60))
      .then((list) => {
        if (gone) return;
        const theirs = (i: Item) => mine.has(i.organizer ?? '') || (i.guests ?? []).some((g) => mine.has(g.address));
        upcoming = list.filter((i) => i.kind === 'event' && theirs(i)).sort((a, b) => a.date.localeCompare(b.date) || (a.start ?? -1) - (b.start ?? -1)).slice(0, 3);
      })
      .catch(() => { if (!gone) upcoming = []; });
    return () => { gone = true; };
  });
  const day = (k: string) => new Date(`${k}T00:00`).toLocaleDateString(langNow(), { weekday: 'short', month: 'short', day: 'numeric' });
  const when = (ms: number) => new Date(ms).toLocaleDateString(langNow(), { month: 'short', day: 'numeric', year: new Date(ms).getFullYear() === new Date().getFullYear() ? undefined : 'numeric' });
  const subject = (m: Message) => (m.protection === 'encrypted' && m.subject === '...' ? tr('Encrypted email') : m.subject || tr('No subject'));
  // The addresses are read first: leaving can take the card, and its props, away.
  function open(id: string | null) { const list = [...addresses]; onleave?.(); void showPersonMail(list, id); }
</script>

{#if upcoming?.length}
  <section class="pmail" aria-labelledby="{uid}-events">
    <h4 id="{uid}-events">{tr('Upcoming events')}</h4>
    {#each upcoming as e (e.id)}<button type="button" class="pm" onclick={() => { onleave?.(); openItem(e.id); }}><Icon name="cal" size={14} /><span class="ps">{e.title}</span><small>{day(e.date)}</small></button>{/each}
  </section>
{/if}
<section class="pmail" aria-labelledby="{uid}-recent">
  <h4 id="{uid}-recent">{tr('Recent email')}</h4>
  {#if recent === null}<div class="sk-lines" role="status" aria-label={tr('Reading their email')}><i></i><i></i></div>
  {:else if !recent.length}<p class="pnone">{tr('No email with them on this PC.')}</p>
  {:else}
    {#each recent as m (m.id)}<button type="button" class="pm" onclick={() => open(m.id)}><Icon name={m.folder === 'sent' ? 'sent' : 'mail'} size={14} /><span class="ps">{subject(m)}</span><small>{when(m.date)}</small></button>{/each}
    <button type="button" class="linkish pall" onclick={() => open(null)}>{tr('Show all')}</button>
  {/if}
</section>
{#if files?.length}
  <section class="pmail" aria-labelledby="{uid}-files">
    <h4 id="{uid}-files">{tr('Files')}</h4>
    {#each files as f (`${f.m.id}:${f.a.index}`)}<button type="button" class="pm" title={tr('Open {name}', { name: f.a.name })} onclick={() => backend.mailAttachment(f.m.id, f.a.index).catch(fail)}><Icon name="clip" size={14} /><span class="ps">{f.a.name}</span><small>{when(f.m.date)}</small></button>{/each}
  </section>
{/if}

<style>
  .pmail{display:flex; flex-direction:column; gap:2px}
  .pmail h4{margin:0 0 4px; font-size:12px; font-weight:600; color:var(--muted)}
  .pm{display:flex; gap:8px; align-items:center; width:100%; padding:6px 8px; border:0; border-radius:4px; background:transparent; color:var(--fg); text-align:start; font-size:13px; cursor:pointer}
  .pm:hover{background:var(--sunken)}
  .pm :global(svg){color:var(--faint); flex:none}
  .ps{flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .pm small{color:var(--faint); font-size:12px; flex:none; font-variant-numeric:tabular-nums}
  .pnone{margin:0; font-size:13px; color:var(--faint)}
  .pall{align-self:flex-start; margin:4px 8px 0; font-size:13px}
  .linkish{border:0; background:none; padding:0; color:var(--accent); cursor:pointer; font:inherit}
  .linkish:hover{text-decoration:underline}
</style>
