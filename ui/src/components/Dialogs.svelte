<script lang="ts">
  import { app, saveHabit, saveCountdown, fail, toast } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { Countdown, Habit } from '../lib/types';

  const d = app.dialog;
  let habit = $state<Habit | null>(d?.kind === 'habit' ? { ...d.habit, done: [...d.habit.done] } : null);
  let cd = $state<Countdown | null>(d?.kind === 'countdown' ? { ...d.countdown } : null);
  let err = $state('');
  const exists = (id: string) => (habit ? app.habits.some((h) => h.id === id) : app.countdowns.some((c) => c.id === id));
  const close = () => { app.dialog = null; };

  async function save() {
    try {
      if (habit) { if (!habit.title.trim()) { err = 'Name the habit.'; return; } await saveHabit({ ...habit, title: habit.title.trim() }); }
      if (cd) { if (!cd.title.trim()) { err = 'Name what you count down to.'; return; } await saveCountdown({ ...cd, title: cd.title.trim() }); }
      close();
    } catch (e) { fail(e); }
  }
  async function remove() {
    try {
      if (habit) { await backend.deleteHabit(habit.id); app.habits = app.habits.filter((h) => h.id !== habit?.id); toast('Habit deleted.'); }
      if (cd) { await backend.deleteCountdown(cd.id); app.countdowns = app.countdowns.filter((c) => c.id !== cd?.id); toast('Countdown deleted.'); }
      close();
    } catch (e) { fail(e); }
  }
  const PROVIDERS = [
    ['Google', 'Gmail and Google Calendar', '04-google'],
    ['Microsoft 365 or Outlook.com', 'Outlook mail and calendar', '05-microsoft'],
    ['iCloud, Fastmail or another CalDAV server', 'Calendars with an app password', '06-caldav-and-ics'],
    ['A calendar link (.ics)', 'Read-only, refreshed every hour', '06-caldav-and-ics'],
    ['Any other mailbox (IMAP)', 'Mail with an app password', '14-mail-accounts-and-reading'],
  ];
</script>

<div class="scrim" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="dlgT" style="width:min(520px,100%)">
    {#if habit}
      <div class="modal-h"><div><h3 id="dlgT">{exists(habit.id) ? 'Edit habit' : 'New habit'}</h3><p>TimeStack finds free time for it and keeps the streak.</p></div></div>
      <div class="modal-b"><div class="form">
        <label for="h-name">Name</label><input id="h-name" class="sinput" bind:value={habit.title} placeholder="Gym" />
        <label for="h-per">How often</label><select id="h-per" class="ssel" bind:value={habit.perWeek}>{#each [1, 2, 3, 4, 5, 6, 7] as n (n)}<option value={n}>{n === 7 ? 'Every day' : `${n} ${n === 1 ? 'time' : 'times'} a week`}</option>{/each}</select>
        <label for="h-min">For</label><select id="h-min" class="ssel" bind:value={habit.minutes}>{#each [10, 15, 20, 30, 45, 60, 90] as m (m)}<option value={m}>{m} minutes</option>{/each}</select>
        <label for="h-sp">Space</label><select id="h-sp" class="ssel" bind:value={habit.space}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      </div></div>
    {:else if cd}
      <div class="modal-h"><div><h3 id="dlgT">{exists(cd.id) ? 'Edit countdown' : 'New countdown'}</h3><p>Days left show on Today.</p></div></div>
      <div class="modal-b"><div class="form">
        <label for="c-name">To</label><input id="c-name" class="sinput" bind:value={cd.title} placeholder="Tokyo trip" />
        <label for="c-date">Date</label><input id="c-date" type="date" class="sinput" bind:value={cd.date} />
        <label for="c-sp">Space</label><select id="c-sp" class="ssel" bind:value={cd.space}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      </div></div>
    {:else}
      <div class="modal-h"><div><h3 id="dlgT">Add an account</h3><p>Sign-in opens in your browser; tokens are kept in Windows Credential Manager.</p></div></div>
      <div class="modal-b">
        {#each PROVIDERS as [name, sub] (name)}<div class="srow"><div class="tx"><b>{name}</b><span>{sub}</span></div><div class="ctl"><span style="font-size:12.5px;color:var(--muted)">Not in this build yet</span></div></div>{/each}
        <p class="callout" style="margin:0">Account sign-in is being built next. Until then TimeStack keeps your events on this PC, in the “On this PC” calendar.</p>
      </div>
    {/if}
    <div class="modal-f">
      {#if (habit && exists(habit.id)) || (cd && exists(cd.id))}<button class="btn ghost" style="color:var(--danger)" onclick={remove}>Delete</button>{/if}
      <span class="grow err-text" role="alert">{err}</span>
      {#if habit || cd}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" onclick={save}>Save</button>{:else}<button class="btn" onclick={close}>Close</button>{/if}
    </div>
  </div>
</div>
