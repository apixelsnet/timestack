<script lang="ts">
  // The space each calendar belongs to (docs/features/09-spaces.md).
  import SearchList from '../../components/SearchList.svelte';
  import { backend } from '../../lib/backend';
  import { app, fail, spaceName } from '../../lib/state.svelte';
  import type { Calendar } from '../../lib/types';
  import { tr, trn } from '../../lib/i18n.svelte';

  const from = (c: Calendar) => (c.source === 'local' ? tr('TimeStack, on this PC') : `${c.account} · ${c.source === 'ics' ? 'link, read-only' : c.source}`);
  function move(c: Calendar, space: string) {
    c.space = space || null;
    backend.saveCalendar($state.snapshot(c) as Calendar).catch(fail);
  }
</script>

<p class="sintro">{tr('Choose the space where each calendar’s events appear. Shared calendars appear in every space.')}</p>
<div class="sgroup">
  <SearchList items={app.calendars} key={(c) => c.id} texts={(c) => [c.name, from(c), c.space ? spaceName(c.space) : '']} count={(n) => trn(n, '{n} calendar', '{n} calendars')} label={tr('Search calendars')} none={tr('No calendars yet.')} grouped>
    {#snippet row(c: Calendar)}<div class="srow"><span class="dot {c.space ? 'sp-' + c.space : ''}" style={c.color && !c.space ? `--c:${c.color}` : ''}></span><div class="tx"><b>{c.name}</b><span>{from(c)}</span></div><div class="ctl">
      {#if c.source === 'local'}<span style="color:var(--muted);font-size:12.5px">{tr('Each event keeps the space it was added in')}</span>{:else}<select class="ssel" aria-label={tr('Space for {name}', { name: c.name })} value={c.space ?? ''} onchange={(e) => move(c, e.currentTarget.value)}><option value="">{tr('Shared (every space)')}</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>{/if}</div></div>{/snippet}
  </SearchList>
</div>
