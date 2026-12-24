<script lang="ts">
  import { onMount } from 'svelte';
  import { keepFocus } from '../lib/focus';
  import Icon from './Icon.svelte';
  import GuestsField from './GuestsField.svelte';
  import { app, saveItem, deleteItem, spaceOf } from '../lib/state.svelte';
  import { scrim, dialog } from '../lib/motion';
  import { fmtT } from '../lib/time';
  import { ICONS, NO_INVITES, type Item, type Scope } from '../lib/types';
  import { repeatChoices, describeRule } from '../lib/recur';
  import { checkedLink, jitsiLink } from '../lib/mailtools';
  import { tr, trn, msg } from '../lib/i18n.svelte';

  // Feature doc: docs/features/20-event-editing-and-quick-add.md
  const start = app.editor as Item;
  // One from Tasks can be on a day the calendar has not read.
  const isNew = !app.items.some((i) => i.id === start.id) && !app.openTasks.some((i) => i.id === start.id || i.id === start.series) && !start.updated;
  const writable = app.calendars.filter((c) => !c.readOnly && c.source !== 'ics');
  // One time of an event that repeats at Google or Microsoft: this time alone, or every time.
  const repeatsOn = start.remote?.recurring ?? false;
  const startCal = app.calendars.find((c) => c.id === start.calendar);
  /** Times of a series at a CalDAV server are changed there. */
  const timeOfSeries = repeatsOn && (startCal?.source === 'google' || startCal?.source === 'microsoft');
  let scope = $state<Scope>('one');
  let it = $state<Item>({ ...start, tags: [...start.tags], meeting: start.meeting ?? '', meetingNew: start.meetingNew ?? null, travel: start.travel ?? null, guests: (start.guests ?? []).map((g) => ({ ...g })), organizer: start.organizer ?? '' });
  // Guests (docs/features/45-guests.md): only where the calendar's server sends the invitations.
  const cal = $derived(app.calendars.find((c) => c.id === it.calendar));
  const list = (g: Item['guests']) => (g ?? []).map((x) => x.address).sort().join();
  const guestsChanged = $derived(list(it.guests) !== list(start.guests));
  /** A time from Find a time: the event keeps its length. */
  function pick(date: string, s: number) {
    const len = it.start !== null && it.end !== null && it.end > it.start ? it.end - it.start : app.settings.evLen;
    allDay = false; it.date = date; it.endDate = null; it.start = s; it.end = Math.min(s + len, 1440);
  }
  // Meeting links (docs/features/41-meeting-links-and-travel.md): a Google calendar makes Meet links, a Microsoft one Teams links.
  const source = $derived(app.calendars.find((c) => c.id === it.calendar)?.source ?? 'local');
  let linkOpen = $state(false);
  const TRAVEL = [0, 5, 10, 15, 20, 30, 45, 60, 90, 120];
  let allDay = $state(start.start === null);
  let err = $state('');
  let title = $state<HTMLInputElement>();
  onMount(() => title?.focus());
  const heading = $derived(it.kind === 'task' ? (isNew ? tr('New task') : tr('Edit task')) : it.kind === 'focus' ? (isNew ? tr('New focus time') : tr('Edit focus time')) : isNew ? tr('New event') : tr('Edit event'));
  const createText = $derived(it.kind === 'task' ? tr('Create task') : it.kind === 'focus' ? tr('Create focus time') : tr('Create event'));
  const savedTo = $derived(app.calendars.find((c) => c.id === it.calendar)?.name);

  const steps = Array.from({ length: 97 }, (_, i) => i * 15);
  const t = (m: number) => (m === 1440 ? tr('midnight') : fmtT(m, app.settings.h12));
  const conflicts = $derived(allDay || it.kind === 'task' ? [] : app.items.filter((o) => o.id !== it.id && o.date === it.date && o.start !== null && o.end !== null && (o.start ?? 0) < (it.end ?? 0) && (o.end ?? 0) > (it.start ?? 0)));

  async function save() {
    if (!it.title.trim()) { err = tr('Give it a title.'); return; }
    const out: Item = { ...it, title: it.title.trim() };
    if (allDay) { out.start = null; out.end = null; }
    else {
      out.start = out.start ?? 540; out.end = out.end ?? out.start + app.settings.evLen;
      if ((out.end ?? 0) <= (out.start ?? 0)) { err = tr('It must end after it starts.'); return; }
    }
    if (out.endDate && out.endDate <= out.date) out.endDate = null;
    if ((out.meeting ?? '').trim() && !checkedLink(out.meeting ?? '')) { err = tr('The meeting link must be one web address starting with https://.'); return; }
    out.meeting = checkedLink(out.meeting ?? '');
    if (out.meeting) out.meetingNew = null;
    // A new event with a place starts with the travel time of Settings › Calendar.
    const td = Math.min(600, Math.max(0, Number(app.settings.travelDefault) || 0));
    if (isNew && out.travel == null && out.location.trim() && td > 0) out.travel = td;
    if (allDay || out.kind === 'task') out.travel = null;
    if (out.kind === 'task') out.icon = 'task'; else if (out.kind === 'focus' && out.icon === 'meet') out.icon = 'focus';
    if (guestsChanged && !out.organizer && !cal?.invites) { err = tr(NO_INVITES); return; }
    // Says who emails the guests: the calendar's server, never TimeStack.
    const server = cal?.source === 'google' ? 'Google' : cal?.source === 'microsoft' ? 'Outlook' : tr('The calendar’s server');
    const before = new Set((start.guests ?? []).map((g) => g.address));
    const added = (out.guests ?? []).filter((g) => !before.has(g.address)).length;
    const invited = guestsChanged && !out.organizer ? ' ' + (added ? tr('{server} will email the invitations.', { server }) : tr('{server} will tell the people taken off.', { server })) : '';
    const said = isNew ? tr('Added “{title}”.', { title: out.title }) : timeOfSeries && scope === 'all' ? tr('Changed every “{title}”.', { title: out.title }) : invited ? tr('Saved “{title}”.', { title: out.title }) : undefined;
    app.editor = null;
    await saveItem(out, said ? said + invited : '', timeOfSeries ? scope : undefined);
    if (!isNew) app.cal.sel = out.id;
  }
  async function remove() { app.editor = null; if (start.series || timeOfSeries) app.dialog = { kind: 'delete', item: start }; else await deleteItem(start); }
</script>

<!-- A click outside does not close the editor, so what was typed is not lost; Cancel and Escape do. -->
<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="edT" style="width:min(560px,100%)">
    <div class="modal-h"><div><h3 id="edT">{heading}</h3><p>{start.series ? tr('This event repeats: changes apply to every time.') : timeOfSeries ? (startCal ? tr('This event repeats in {calendar}.', { calendar: startCal.name }) : tr('This event repeats in its calendar.')) : savedTo ? tr('Saved to {calendar}.', { calendar: savedTo }) : tr('Saved to this PC.')}</p></div></div>
    <div class="modal-b">
      <div class="form">
        <label for="ed-title">{tr('Title')}</label><input id="ed-title" class="sinput" bind:this={title} bind:value={it.title} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void save(); } }} />
        <span class="lbl">{tr('Type')}</span>
        <div class="seg" role="group" aria-label={tr('Type')}>{#each [['event', tr('Event')], ['task', tr('Task')], ['focus', tr('Focus')]] as [k, l] (k)}<button type="button" aria-pressed={it.kind === k} onclick={() => (it.kind = k as Item['kind'])}>{l}</button>{/each}</div>
        <label for="ed-date">{tr('Date')}</label>
        <div class="line"><input id="ed-date" type="date" class="sinput" bind:value={it.date} /><label style="display:flex;gap:6px;align-items:center;font-weight:400;color:var(--fg)"><input type="checkbox" bind:checked={allDay} />{tr('All day')}</label>
          {#if allDay}<span style="font-size:13px;color:var(--muted)">{tr('until')}</span><input type="date" class="sinput" aria-label={tr('Last day')} value={it.endDate ?? ''} onchange={(e) => (it.endDate = (e.target as HTMLInputElement).value || null)} />{/if}</div>
        {#if !allDay}
          <label for="ed-from">{tr('Time')}</label>
          <div class="line"><select id="ed-from" class="ssel" value={it.start ?? 540} onchange={(e) => { const s = Number((e.target as HTMLSelectElement).value); const len = (it.end ?? 0) - (it.start ?? 0) || app.settings.evLen; it.start = s; it.end = Math.min(s + len, 1440); }}>{#each steps.slice(0, 96) as m (m)}<option value={m}>{t(m)}</option>{/each}</select>
            <span style="font-size:13px;color:var(--muted)">{tr('to')}</span>
            <select class="ssel" aria-label={tr('End')} value={it.end ?? 570} onchange={(e) => (it.end = Number((e.target as HTMLSelectElement).value))}>{#each steps.slice(1) as m (m)}<option value={m}>{t(m)}</option>{/each}</select></div>
        {/if}
        {#if timeOfSeries}
          <span class="lbl">{tr('Change')}</span>
          <div class="seg" role="group" aria-label={tr('Change')}>{#each [['one', tr('This event')], ['all', tr('All events')]] as [k, l] (k)}<button type="button" aria-pressed={scope === k} onclick={() => (scope = k as Scope)}>{l}</button>{/each}</div>
        {:else if !start.series}
          <label for="ed-repeat">{tr('Repeat')}</label>
          <select id="ed-repeat" class="ssel" value={it.repeat ?? ''} onchange={(e) => (it.repeat = (e.target as HTMLSelectElement).value || null)} disabled={repeatsOn}>
            {#each repeatChoices(it.date) as [v, l] (v)}<option value={v}>{l}</option>{/each}
            {#if it.repeat && !repeatChoices(it.date).some(([v]) => v === it.repeat)}<option value={it.repeat}>{describeRule(it.repeat)}</option>{/if}
          </select>
        {/if}
        {#if isNew && writable.length > 1}
          <label for="ed-cal">{tr('Calendar')}</label>
          <select id="ed-cal" class="ssel" bind:value={it.calendar}>{#each writable as c (c.id)}<option value={c.id}>{c.name}{c.source !== 'local' ? ` (${c.account})` : ''}</option>{/each}</select>
        {/if}
        <label for="ed-space">{tr('Space')}</label>
        <select id="ed-space" class="ssel" value={it.space ?? ''} onchange={(e) => (it.space = (e.target as HTMLSelectElement).value || null)}><option value="">{tr('Every space')}</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
        {#if it.kind !== 'task'}
          <span class="lbl">{tr('Icon')}</span>
          <div class="line">{#each ICONS.filter((x) => x !== 'task') as name (name)}<button type="button" class="btn icon sm" aria-label={name} aria-pressed={it.icon === name} style={it.icon === name ? 'border-color:var(--accent);color:var(--accent)' : ''} onclick={() => (it.icon = name)}><Icon {name} size={14} /></button>{/each}</div>
        {:else}
          <label for="ed-est">{tr('Estimate')}</label>
          <select id="ed-est" class="ssel" value={it.estimate ?? 0} onchange={(e) => (it.estimate = Number((e.target as HTMLSelectElement).value) || null)}>{#each [0, 10, 15, 30, 45, 60, 90, 120] as m (m)}<option value={m}>{m ? trn(m, '{n} minute', '{n} minutes') : tr('None')}</option>{/each}</select>
        {/if}
        <label for="ed-where">{tr('Where')}</label><input id="ed-where" class="sinput" bind:value={it.location} />
        {#if it.kind !== 'task'}
          <label for="ed-link">{tr('Online meeting')}</label>
          <div class="line" style="position:relative">
            <input id="ed-link" class="sinput" style="flex:1" type="url" placeholder={it.meetingNew === 'meet' ? tr('Google Meet makes the link when you save') : it.meetingNew === 'teams' ? tr('Teams makes the link when you save') : tr('Paste a Zoom, Teams, Meet or other link')} bind:value={it.meeting} oninput={() => (it.meetingNew = null)} />
            <button type="button" class="btn sm" aria-expanded={linkOpen} onclick={() => (linkOpen = !linkOpen)}>{tr('Add a link')}</button>
            {#if linkOpen}<div class="menu" role="menu" style="position:absolute;top:34px;right:0;z-index:5">
              {#if source === 'google'}<button type="button" role="menuitem" onclick={() => { it.meeting = ''; it.meetingNew = 'meet'; linkOpen = false; }}>Google Meet</button>{/if}
              {#if source === 'microsoft'}<button type="button" role="menuitem" onclick={() => { it.meeting = ''; it.meetingNew = 'teams'; linkOpen = false; }}>Microsoft Teams</button>{/if}
              <button type="button" role="menuitem" onclick={() => { it.meeting = jitsiLink(); it.meetingNew = null; linkOpen = false; }}>Jitsi Meet<span>{tr('free, no account')}</span></button>
              {#if it.meeting || it.meetingNew}<button type="button" role="menuitem" onclick={() => { it.meeting = ''; it.meetingNew = null; linkOpen = false; }}>{tr('Remove the link')}</button>{/if}
            </div>{/if}
          </div>
          {#if !allDay}
            <label for="ed-travel">{tr('Travel time')}</label>
            <select id="ed-travel" class="ssel" value={it.travel ?? 0} onchange={(e) => (it.travel = Number((e.target as HTMLSelectElement).value) || null)}>{#each TRAVEL as m (m)}<option value={m}>{m ? trn(m, '{n} minute before', '{n} minutes before') : tr('None')}</option>{/each}</select>
          {/if}
        {/if}
        {#if it.kind === 'event' && it.guests}
          <GuestsField bind:guests={it.guests} calendar={cal} organizer={it.organizer ?? ''} date={it.date} start={allDay ? null : it.start} end={allDay ? null : it.end} space={spaceOf(it)} itemId={it.id} onpick={pick} />
        {/if}
        <label for="ed-notes">{tr('Notes')}</label><textarea id="ed-notes" class="sinput ssig" bind:value={it.notes}></textarea>
      </div>
      {#if conflicts.length}<p class="callout" style="margin:0">{tr(conflicts.some((c) => spaceOf(c) !== (it.space ?? '')) ? msg('Overlaps {events}, in another space.') : msg('Overlaps {events}.'), { events: conflicts.map((c) => `“${c.title}” (${t(c.start ?? 0)})`).join(', ') })}</p>{/if}
    </div>
    <div class="modal-f">
      {#if !isNew}<button class="btn ghost" style="color:var(--danger)" onclick={remove}>{tr('Delete')}</button>{/if}
      <span class="grow err-text" role="alert">{err}</span>
      <button class="btn" onclick={() => (app.editor = null)}>{tr('Cancel')}</button><button class="btn primary" onclick={save}>{isNew ? createText : tr('Save changes')}</button>
    </div>
  </div>
</div>
