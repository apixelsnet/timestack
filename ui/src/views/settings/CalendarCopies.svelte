<script lang="ts">
  // Copies in other calendars (docs/features/24-live-sync.md, 25-busy-holds-and-export.md).
  import Help from '../../components/Help.svelte';
  import Icon from '../../components/Icon.svelte';
  import { backend } from '../../lib/backend';
  import { HELP } from '../../lib/help';
  import { app, fail, settingsChanged, spaceName, toast } from '../../lib/state.svelte';

  const S = $derived(app.settings);
  const changed = () => settingsChanged();
  const copyAccounts = $derived(app.accounts.filter((a) => a.kind === 'google' || a.kind === 'microsoft' || a.kind === 'caldav'));
  let copyKind = $state<'live' | 'busy'>('live');
  let copySpace = $state(app.spaces[0]?.id ?? '');
  let copyTarget = $state('');
  let copyBusy = $state(false);
  const copyTargets = $derived.by((): [string, string][] => {
    const out: [string, string][] = [];
    for (const a of copyAccounts) {
      if (copyKind === 'live' && a.kind !== 'caldav') out.push([`new:${a.id}`, `New “TimeStack · ${spaceName(copySpace)}” at ${a.name} (${a.user})`]);
      for (const c of app.calendars.filter((c) => c.id.startsWith(a.id + ':') && !c.readOnly)) out.push([`cal:${a.id}:${c.remote}`, `${c.name} (${a.name})`]);
    }
    return out;
  });
  $effect(() => { if (!copyTargets.some(([v]) => v === copyTarget)) copyTarget = copyTargets[0]?.[0] ?? ''; });
  async function startCopy() {
    if (!copyTarget) return;
    copyBusy = true;
    try {
      let account: string, calendar: string, name: string;
      if (copyTarget.startsWith('new:')) {
        account = copyTarget.slice(4);
        name = `TimeStack · ${spaceName(copySpace)}`;
        calendar = await backend.mirrorCalendar(account, name);
      } else {
        const rest = copyTarget.slice(4), i = rest.indexOf(':');
        account = rest.slice(0, i); calendar = rest.slice(i + 1);
        name = app.calendars.find((c) => c.remote === calendar)?.name ?? 'Calendar';
      }
      app.settings.mirrors = [...S.mirrors, { id: `${Date.now().toString(36)}`, kind: copyKind, space: copySpace, account, calendar, name }];
      changed();
      await new Promise((r) => setTimeout(r, 300));
      const problems = await backend.mirrorNow();
      toast(problems.length ? problems.join(' ') : copyKind === 'live' ? `${spaceName(copySpace)} is copied to ${name}.` : `${spaceName(copySpace)} shows as busy in ${name}.`);
    } catch (e) { fail(e); } finally { copyBusy = false; }
  }
</script>

<div class="sgroup">
  <p class="sintro" style="margin:0 0 8px">Live sync keeps a space’s own events in a “TimeStack · Space” calendar at Google, Microsoft or a CalDAV account, so your phone shows them. Busy holds put “Busy” at the times of one space’s events into another calendar, without details. Copies are brought up to date after every sync.</p>
  {#each S.mirrors as m (m.id)}
    <div class="srow"><div class="tx"><b>{m.kind === 'live' ? 'Live sync' : 'Busy holds'} · {spaceName(m.space)}</b><span>{m.kind === 'live' ? 'Into' : 'As busy time in'} {m.name} ({app.accounts.find((a) => a.id === m.account)?.name ?? 'account removed'})</span></div><div class="ctl"><button class="btn ghost sm" onclick={() => { app.settings.mirrors = S.mirrors.filter((x) => x.id !== m.id); changed(); }}>Stop</button></div></div>
  {/each}
  {#if copyAccounts.length}
    <div class="srow"><div class="tx"><b>Start a copy<Help about="Start a copy" text={HELP.startCopy} /></b><span>{copyKind === 'live' ? 'Your phone sees this space’s events.' : 'Others see you as busy, with no details.'}</span></div><div class="ctl">
      <select class="ssel" aria-label="Copy kind" bind:value={copyKind}><option value="live">Live sync</option><option value="busy">Busy holds</option></select>
      <select class="ssel" aria-label="Copy space" bind:value={copySpace}>{#each app.spaces as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
      <select class="ssel" aria-label="Copy target" bind:value={copyTarget}>{#each copyTargets as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
      <button class="btn" disabled={copyBusy} onclick={startCopy}>{copyBusy ? 'Starting…' : 'Start'}</button></div></div>
  {:else}<div class="notyet"><Icon name="info" size={14} /><span>Add a Google, Microsoft or CalDAV account to keep copies there.</span></div>{/if}
</div>
