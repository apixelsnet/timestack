<script lang="ts">
  import { app, saveHabit, saveCountdown, fail, toast, deleteItem, reloadData } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';
  import { backend } from '../lib/backend';
  import { HELP } from '../lib/help';
  import { PARTS } from '../lib/habits';
  import Help from './Help.svelte';
  import type { Countdown, Habit } from '../lib/types';

  const d = app.dialog;
  let habit = $state<Habit | null>(d?.kind === 'habit' ? { ...d.habit, part: d.habit.part ?? 'any', done: [...d.habit.done] } : null);
  let cd = $state<Countdown | null>(d?.kind === 'countdown' ? { ...d.countdown } : null);
  const del = d?.kind === 'delete' ? d.item : null;
  // Other addresses of a mailbox (docs/features/14-mail-accounts-and-reading.md)
  const addrAcc = d?.kind === 'addresses' ? d.account : null;
  let addrText = $state(addrAcc ? (addrAcc.aliases ?? []).join('\n') : '');
  async function saveAddresses() {
    if (!addrAcc) return;
    err = ''; busy = true;
    try {
      const a = await backend.setAliases(addrAcc.id, addrText);
      await reloadData();
      const n = a.aliases?.length ?? 0;
      toast(n ? `${a.name} sends from ${n + 1} addresses.` : `${a.name} sends only from ${a.user}.`);
      close();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'That did not work.'; } finally { busy = false; }
  }
  let err = $state('');
  let busy = $state(false);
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

  // ---- accounts (docs/features/06-caldav-and-ics.md)
  type Pick = null | 'caldav' | 'ics' | 'file' | 'google' | 'microsoft' | 'imap';
  let pick = $state<Pick>(null);
  /** The screens before this one in the dialog, for Back. Opened straight on a form, it is empty. */
  let trail = $state<Pick[]>([]);
  function go(to: Pick) { trail.push(pick); pick = to; err = ''; }
  function back() { pick = trail.pop() ?? null; err = ''; }
  const SERVICES: [string, string, string][] = [
    ['icloud', 'iCloud', 'https://caldav.icloud.com/'],
    ['fastmail', 'Fastmail', 'https://caldav.fastmail.com/'],
    ['nextcloud', 'Nextcloud', 'https://'],
    ['other', 'Another CalDAV server', 'https://'],
  ];
  let service = $state('icloud');
  let url = $state('https://caldav.icloud.com/');
  let user = $state('');
  let password = $state('');
  let link = $state('');
  let linkName = $state('');
  let space = $state<string>(app.space !== 'all' ? app.space : '');
  const hint = $derived(service === 'icloud' ? 'Use an app-specific password from account.apple.com (Sign-In and Security), not your Apple Account password.'
    : service === 'fastmail' ? 'Make an app password in Fastmail under Settings › Privacy & Security.'
    : service === 'nextcloud' ? 'Your server address ends in /remote.php/dav/. An app password works best.' : 'The address of the CalDAV server.');
  function setService(s: string) { service = s; url = SERVICES.find((x) => x[0] === s)?.[2] ?? 'https://'; }

  async function addCal() {
    err = ''; busy = true;
    try {
      if (pick === 'caldav') {
        if (!user.trim() || !password) { err = 'Type the user name and the password.'; return; }
        const a = await backend.addCalDav(url.trim(), user.trim(), password, space || null);
        toast(`Added ${a.name}. Its calendars are syncing.`);
      } else if (pick === 'ics') {
        if (!link.trim()) { err = 'Paste the calendar link.'; return; }
        const a = await backend.addIcs(link.trim(), linkName.trim(), space || null);
        toast(`Subscribed to ${a.name}.`);
      }
      await reloadData();
      close();
    } catch (e) {
      err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'That did not work.';
    } finally { busy = false; }
  }
  // [key, name, incoming, outgoing, where its app password comes from]
  const MAIL: [string, string, string, string, string][] = [
    ['fastmail', 'Fastmail', 'imaps://imap.fastmail.com:993', 'smtps://smtp.fastmail.com:465', 'Make an app password in Fastmail under Settings › Privacy & Security.'],
    ['gmail', 'Gmail (app password)', 'imaps://imap.gmail.com:993', 'smtps://smtp.gmail.com:465', 'Gmail needs 2-Step Verification on, then an app password from myaccount.google.com/apppasswords. Your Google password does not work here.'],
    ['icloud', 'iCloud Mail', 'imaps://imap.mail.me.com:993', 'smtp://smtp.mail.me.com:587', 'Use an app-specific password from account.apple.com (Sign-In and Security), not your Apple Account password. For an address on your own domain, type your @icloud.com address as the sign-in name.'],
    ['yahoo', 'Yahoo Mail', 'imaps://imap.mail.yahoo.com:993', 'smtps://smtp.mail.yahoo.com:465', 'Make an app password in Yahoo under Account security.'],
    ['other', 'Another server', 'imaps://', 'smtps://', 'Use an app password where the service offers one.'],
  ];
  const mailHint = $derived(MAIL.find((x) => x[0] === mailSvc)?.[4] ?? MAIL[4][4]);
  let mailSvc = $state('fastmail');
  let mName = $state('');
  let mAddr = $state('');
  let mLogin = $state('');
  let mAliases = $state('');
  let mPw = $state('');
  let mImap = $state(MAIL[0][2]);
  let mSmtp = $state(MAIL[0][3]);
  // Opened from Settings › Import: a calendar file, or a Thunderbird mailbox to add.
  $effect(() => {
    const d = app.dialog;
    if (d?.kind !== 'account' || !d.pick && !d.mailbox) return;
    if (d.mailbox) { pick = 'imap'; mailSvc = 'other'; mName = d.mailbox.name; mAddr = d.mailbox.address; mImap = d.mailbox.imap; mSmtp = d.mailbox.smtp || mSmtp; }
    else if (d.pick) pick = d.pick;
    trail = [];
  });
  function setMail(k: string) { mailSvc = k; const s = MAIL.find((x) => x[0] === k); if (s) { mImap = s[2]; mSmtp = s[3]; } }
  function gmailInstead() { go('imap'); setMail('gmail'); }
  async function addMail() {
    err = ''; busy = true;
    try {
      if (!mAddr.includes('@') || !mPw) { err = 'Type the email address and the password.'; return; }
      const a = await backend.addImap(mName.trim(), mAddr.trim(), mLogin.trim(), mPw, mImap.trim(), mSmtp.trim(), space || null, mAliases);
      await reloadData();
      const { loadMail } = await import('../lib/state.svelte');
      await loadMail();
      toast(`Added ${a.name}. Mail is arriving.`);
      close();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'That did not work.'; } finally { busy = false; }
  }
  async function signIn() {
    if (pick !== 'google' && pick !== 'microsoft') return;
    err = ''; busy = true;
    try {
      const a = await backend.signIn(pick, space || null);
      await reloadData();
      toast(`Signed in to ${a.name}${a.user ? ` as ${a.user}` : ''}. Its calendars and mail are syncing.`);
      close();
    } catch (e) { err = typeof e === 'string' ? e : e instanceof Error ? e.message : 'Sign-in did not finish.'; } finally { busy = false; }
  }
  async function importFile(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    busy = true; err = '';
    try {
      const n = await backend.importIcs(await f.text(), space || null);
      await reloadData();
      toast(`Added ${n} ${n === 1 ? 'event' : 'events'} from ${f.name} to On this PC.`);
      close();
    } catch (x) { err = typeof x === 'string' ? x : x instanceof Error ? x.message : 'That file could not be read.'; } finally { busy = false; }
  }
  const CHOICES: [Pick, string, string][] = [
    ['google', 'Google', 'Gmail and Google Calendar'],
    ['microsoft', 'Microsoft 365 or Outlook.com', 'Outlook mail and calendar'],
    ['caldav', 'iCloud, Fastmail or another CalDAV server', 'Calendars with an app password'],
    ['ics', 'A calendar link (.ics)', 'Read-only, refreshed every hour'],
    ['file', 'A calendar file (.ics)', 'Adds its events to On this PC'],
    ['imap', 'Any other mailbox (IMAP)', 'Fastmail, Gmail, iCloud Mail, Yahoo, your own server'],
  ];
</script>

<!-- A click outside closes only a dialog with nothing typed in it (the delete question, the account choices); a form keeps what was typed until Cancel or Escape. -->
<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget && (del || (!habit && !cd && !addrAcc && pick === null))) close(); }}>
  <div class="modal" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="dlgT" style="width:min(560px,100%)">
    {#if habit}
      <div class="modal-h"><div><h3 id="dlgT">{exists(habit.id) ? 'Edit habit' : 'New habit'}</h3><p>TimeStack finds free time for it and keeps the streak.</p></div></div>
      <div class="modal-b"><div class="form">
        <label for="h-name">Name</label><input id="h-name" class="sinput" bind:value={habit.title} placeholder="Gym" />
        <label for="h-per">How often</label><select id="h-per" class="ssel" bind:value={habit.perWeek}>{#each [1, 2, 3, 4, 5, 6, 7] as n (n)}<option value={n}>{n === 7 ? 'Every day' : `${n} ${n === 1 ? 'time' : 'times'} a week`}</option>{/each}</select>
        <label for="h-min">For</label><select id="h-min" class="ssel" bind:value={habit.minutes}>{#each [10, 15, 20, 30, 45, 60, 90] as m (m)}<option value={m}>{m} minutes</option>{/each}</select>
        <label for="h-part">Best time</label><select id="h-part" class="ssel" bind:value={habit.part}>{#each Object.entries(PARTS) as [v, p] (v)}<option value={v}>{p.name}</option>{/each}</select>
        <label for="h-sp">Space</label><select id="h-sp" class="ssel" bind:value={habit.space}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      </div></div>
    {:else if cd}
      <div class="modal-h"><div><h3 id="dlgT">{exists(cd.id) ? 'Edit countdown' : 'New countdown'}</h3><p>Days left show on Today.</p></div></div>
      <div class="modal-b"><div class="form">
        <label for="c-name">To</label><input id="c-name" class="sinput" bind:value={cd.title} placeholder="Tokyo trip" />
        <label for="c-date">Date</label><input id="c-date" type="date" class="sinput" bind:value={cd.date} />
        <label for="c-sp">Space</label><select id="c-sp" class="ssel" bind:value={cd.space}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      </div></div>
    {:else if del}
      <div class="modal-h"><div><h3 id="dlgT">Delete a repeating event</h3><p>“{del.title}” repeats.</p></div></div>
      <div class="modal-b"><p style="margin:0">Delete only this time, or every time?</p></div>
    {:else if addrAcc}
      <div class="modal-h"><div><h3 id="dlgT">Addresses of {addrAcc.name}</h3><p>Mail to all of them arrives in this mailbox; New mail and replies can send from any of them.</p></div></div>
      <div class="modal-b"><div class="form">
        <label for="ad-own">Own address</label><input id="ad-own" class="sinput" value={addrAcc.user} readonly />
        <span class="flabel"><label for="ad-list">Other addresses</label><Help about="Other addresses" text={HELP.otherAddresses} /></span><textarea id="ad-list" class="sinput" rows="8" bind:value={addrText} placeholder="hello@example.com&#10;sales@example.com"></textarea>
        <span></span><small style="color:var(--muted)">Paste as many as you like: one per line, or separated by commas. For an iCloud+ custom domain, add the addresses set up under iCloud › Custom Email Domain; others may refuse to send from an address they do not know.</small>
      </div></div>
    {:else}
      <div class="modal-h"><div><h3 id="dlgT">{pick === 'imap' ? 'Add a mailbox' : pick === 'caldav' ? 'Add a CalDAV account' : pick === 'ics' ? 'Subscribe to a calendar link' : pick === 'file' ? 'Import a calendar file' : 'Add an account'}</h3>
        <p>{pick === 'caldav' || pick === 'imap' ? 'The password is kept safe on this PC.' : pick === null ? 'Google and Microsoft open their sign-in page in your browser. Passwords and tokens are kept safe on this PC.' : pick === 'ics' ? 'Holidays, sports, school terms: anything with a .ics or webcal link.' : pick === 'file' ? 'An .ics file exported from another calendar.' : 'Sign-in opens in your browser; passwords and tokens are kept safe on this PC.'}</p></div></div>
      <div class="modal-b">
        {#if pick === null}
          {#each CHOICES as [k, name, sub] (k)}<button class="srow" style="text-align:left;cursor:pointer" onclick={() => go(k)}><div class="tx"><b>{name}</b><span>{sub}</span></div><div class="ctl">›</div></button>{/each}
        {:else if pick === 'imap'}
          <div class="form">
            <span class="flabel"><label for="m-svc">Service</label><Help about="Service" text={HELP.mailService} /></span><select id="m-svc" class="ssel" value={mailSvc} onchange={(e) => setMail((e.target as HTMLSelectElement).value)}>{#each MAIL as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
            <span class="flabel"><label for="m-name">Name</label><Help about="Name" text={HELP.mailName} /></span><input id="m-name" class="sinput" bind:value={mName} placeholder="Personal" />
            <span class="flabel"><label for="m-addr">Email address</label><Help about="Email address" text={HELP.mailAddress} /></span><input id="m-addr" class="sinput" bind:value={mAddr} autocomplete="email" placeholder="name@example.com" />
            <span class="flabel"><label for="m-login">Sign-in name</label><Help about="Sign-in name" text={HELP.mailLogin} /></span><input id="m-login" class="sinput" bind:value={mLogin} autocomplete="username" placeholder="Same as the email address" />
            <span class="flabel"><label for="m-pw">Password</label><Help about="Password" text={HELP.password} /></span><input id="m-pw" class="sinput" type="password" bind:value={mPw} autocomplete="current-password" />
            <span class="flabel"><label for="m-aliases">Other addresses</label><Help about="Other addresses" text={HELP.otherAddresses} /></span><textarea id="m-aliases" class="sinput" rows="2" bind:value={mAliases} placeholder="Optional: more addresses this mailbox sends from, one per line or separated by commas"></textarea>
            <span class="flabel"><label for="m-imap">Incoming</label><Help about="Incoming" text={HELP.mailIncoming} /></span><input id="m-imap" class="sinput" bind:value={mImap} />
            <span class="flabel"><label for="m-smtp">Outgoing</label><Help about="Outgoing" text={HELP.mailOutgoing} /></span><input id="m-smtp" class="sinput" bind:value={mSmtp} />
            <span class="flabel"><label for="m-sp">Space</label><Help about="Space" text={HELP.space} /></span><select id="m-sp" class="ssel" bind:value={space}><option value="">Shared (every space)</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
            <span></span><small style="color:var(--muted)">{mailHint} It is kept safe on this PC and sent only over an encrypted connection.</small>
          </div>
        {:else if pick === 'google' || pick === 'microsoft'}
          {#if app.providers[pick]}
            <p style="margin:0">Your browser opens {pick === 'google' ? 'Google' : 'Microsoft'}’s sign-in page. After you allow TimeStack, come back here; your calendars appear in a moment.</p>
            <div class="form"><span class="flabel"><label for="a-sp2">Space</label><Help about="Space" text={HELP.space} /></span><select id="a-sp2" class="ssel" bind:value={space}><option value="">Shared (every space)</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select></div>
          {:else}
            {#if pick === 'google'}
              <p class="callout" style="margin:0">Google sign-in is not set up in this build of TimeStack. Gmail still works as a mailbox with an app password, and a Google calendar through its secret address in iCal format (Google Calendar › Settings › your calendar › Integrate calendar) as a calendar link.</p>
              <div><button class="btn" onclick={gmailInstead}>Add Gmail with an app password</button> <button class="btn" onclick={() => go('ics')}>Add a calendar link</button></div>
            {:else}
              <p class="callout" style="margin:0">Microsoft sign-in is not set up in this build of TimeStack. Outlook.com and Microsoft 365 accept only Microsoft’s own sign-in, not a password, so their mail cannot be added another way. For the calendar, publish it in Outlook on the web (Settings › Calendar › Shared calendars › Publish a calendar) and add its ICS link here as a calendar link.</p>
              <div><button class="btn" onclick={() => go('ics')}>Add a calendar link</button></div>
            {/if}
          {/if}
        {:else}
          <div class="form">
            {#if pick === 'caldav'}
              <span class="flabel"><label for="a-svc">Service</label><Help about="Service" text={HELP.calService} /></span><select id="a-svc" class="ssel" value={service} onchange={(e) => setService((e.target as HTMLSelectElement).value)}>{#each SERVICES as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
              <span class="flabel"><label for="a-url">Server</label><Help about="Server" text={HELP.calServer} /></span><input id="a-url" class="sinput" bind:value={url} />
              <span class="flabel"><label for="a-user">User name</label><Help about="User name" text={HELP.calUser} /></span><input id="a-user" class="sinput" bind:value={user} autocomplete="username" placeholder="name@example.com" />
              <span class="flabel"><label for="a-pw">Password</label><Help about="Password" text={HELP.password} /></span><input id="a-pw" class="sinput" type="password" bind:value={password} autocomplete="current-password" />
              <span></span><small style="color:var(--muted)">{hint}</small>
            {:else if pick === 'ics'}
              <span class="flabel"><label for="a-link">Link</label><Help about="Link" text={HELP.icsLink} /></span><input id="a-link" class="sinput" bind:value={link} placeholder="https://… or webcal://…" />
              <span class="flabel"><label for="a-name">Name</label><Help about="Name" text={HELP.icsName} /></span><input id="a-name" class="sinput" bind:value={linkName} placeholder="Holidays" />
              <span></span><small style="color:var(--muted)">A private link (a secret address, a published Outlook calendar) works like a password: anyone who has it can see the calendar. TimeStack keeps it on this PC and leaves it out of error messages and logs.</small>
            {:else}
              <label for="a-file">File</label><input id="a-file" type="file" accept=".ics,text/calendar" onchange={importFile} disabled={busy} />
            {/if}
            <span class="flabel"><label for="a-sp">Space</label><Help about="Space" text={HELP.space} /></span><select id="a-sp" class="ssel" bind:value={space}><option value="">{pick === 'file' ? 'No space' : 'Shared (every space)'}</option>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
          </div>
        {/if}
      </div>
    {/if}
    <div class="modal-f">
      {#if (habit && exists(habit.id)) || (cd && exists(cd.id))}<button class="btn ghost" style="color:var(--danger)" onclick={remove}>Delete</button>{/if}
      {#if !habit && !cd && !del && !addrAcc && trail.length}<button class="btn ghost" onclick={back}>Back</button>{/if}
      <span class="grow err-text" role="alert">{err}</span>
      {#if habit || cd}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" onclick={save}>{(habit && exists(habit.id)) || (cd && exists(cd.id)) ? 'Save changes' : habit ? 'Create habit' : 'Create countdown'}</button>
      {:else if addrAcc}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" disabled={busy} onclick={saveAddresses}>Save changes</button>
      {:else if del}<button class="btn" onclick={close}>Cancel</button><button class="btn" onclick={() => { close(); void deleteItem(del, false); }}>This time</button><button class="btn primary" onclick={() => { close(); void deleteItem(del, true); }}>Every time</button>
      {:else if pick === 'caldav' || pick === 'ics'}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" disabled={busy} onclick={addCal}>{busy ? 'Connecting…' : pick === 'ics' ? 'Subscribe' : 'Add account'}</button>
      {:else if pick === 'imap'}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" disabled={busy} onclick={addMail}>{busy ? 'Connecting…' : 'Add mailbox'}</button>
      {:else if (pick === 'google' || pick === 'microsoft') && app.providers[pick]}<button class="btn" onclick={close}>Cancel</button><button class="btn primary" disabled={busy} onclick={signIn}>{busy ? 'Waiting for the browser…' : `Sign in with ${pick === 'google' ? 'Google' : 'Microsoft'}`}</button>
      {:else}<button class="btn" onclick={close}>Close</button>{/if}
    </div>
  </div>
</div>
