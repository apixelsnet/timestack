<script lang="ts">
  // Your names and signatures (docs/features/40-templates-and-signatures.md).
  import EmptyList from '../../components/EmptyList.svelte';
  import PageBar from '../../components/PageBar.svelte';
  import RowMenu from '../../components/RowMenu.svelte';
  import { backend } from '../../lib/backend';
  import { blankProfile } from '../../lib/mailtools';
  import { addressesOf, app, saveUi, settingsChanged, toast } from '../../lib/state.svelte';
  import type { SigProfile } from '../../lib/types';
  import { tr } from '../../lib/i18n.svelte';

  const S = $derived(app.settings);
  const changed = () => settingsChanged();
  const list = $derived(app.settings.sigProfiles ?? []);
  const open = (id: string) => { app.sigId = id; app.section = 'mail-signature'; saveUi(); };
  async function add() {
    const first = list.length === 0;
    const p = blankProfile(await backend.newId(), first ? tr('Work') : tr('Signature {n}', { n: list.length + 1 }));
    const acc = app.accounts.find((a) => a.mail);
    if (acc) { p.fullName = app.settings.senderNames?.[acc.id] ?? ''; p.email = acc.user; }
    app.settings.sigProfiles = [...list, p];
    // With one address only, the first signature is its own; with more, each address picks one below,
    // so details meant for one mailbox never go out from another.
    const all = app.accounts.filter((x) => x.mail).flatMap((a) => addressesOf(a));
    if (first && all.length === 1) app.settings.sigUse = { ...(app.settings.sigUse ?? {}), [all[0].toLowerCase()]: { fresh: p.id, reply: p.id } };
    settingsChanged();
    open(p.id);
  }
  function remove(p: SigProfile) {
    const before = $state.snapshot(app.settings.sigUse ?? {});
    const at = list.findIndex((x) => x.id === p.id);
    app.settings.sigProfiles = list.filter((x) => x.id !== p.id);
    app.settings.sigUse = Object.fromEntries(Object.entries(app.settings.sigUse ?? {}).map(([k, v]) => [k, { fresh: v.fresh === p.id ? '' : v.fresh, reply: v.reply === p.id ? '' : v.reply }]));
    settingsChanged();
    toast(tr('Deleted “{name}”.', { name: p.name }), { action: tr('Undo'), fn: () => { const l = [...(app.settings.sigProfiles ?? [])]; l.splice(at, 0, p); app.settings.sigProfiles = l; app.settings.sigUse = before; settingsChanged(); } });
  }
  const use = (addr: string) => app.settings.sigUse?.[addr.toLowerCase()] ?? { fresh: '', reply: '' };
  function setUse(addr: string, patch: Partial<{ fresh: string; reply: string }>) {
    app.settings.sigUse = { ...(app.settings.sigUse ?? {}), [addr.toLowerCase()]: { ...use(addr), ...patch } };
    settingsChanged();
  }
</script>

<PageBar text={tr('Choose the name and signature people see on your email. Your signature is left out of what AI gets when it helps you write.')} add="New signature" onadd={add} />
{#if list.length}
  <div class="glist">
    {#each list as p (p.id)}
      <div class="srow"><div class="tx"><b>{p.name}</b><span>{[p.fullName, p.title, p.company].filter(Boolean).join(' · ') || tr('No details yet')}</span></div><div class="ctl">
        <RowMenu id={p.id === app.sigId ? 'open-mail-signature' : undefined} about={p.name} actions={[{ text: tr('Edit'), run: () => open(p.id) }, { text: 'Delete', danger: true, run: () => remove(p) }]} /></div></div>
    {/each}
  </div>
  <div class="sgroup" style="margin-top:24px"><h3>{tr('Signature for each address')}</h3>
    <p class="sintro" style="margin:0 0 8px">{tr('None also leaves out the header and footer.')}</p>
    {#each app.accounts.filter((a) => a.mail) as a (a.id)}
      {#each addressesOf(a) as addr (addr)}
        <div class="srow"><div class="tx"><b>{addr}</b><span>{a.name}</span></div><div class="ctl">
          <label class="pair">{tr('New email')}<select class="ssel" aria-label={tr('Signature for new email from {address}', { address: addr })} value={use(addr).fresh} onchange={(e) => setUse(addr, { fresh: e.currentTarget.value })}><option value="">{tr('None')}</option>{#each list as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
          <label class="pair">{tr('Replies')}<select class="ssel" aria-label={tr('Signature for replies from {address}', { address: addr })} value={use(addr).reply} onchange={(e) => setUse(addr, { reply: e.currentTarget.value })}><option value="">{tr('None')}</option>{#each list as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
        </div></div>
      {/each}
    {/each}
  </div>
{:else}<EmptyList icon="draft" title={tr('No signatures yet')} text={tr('Add your contact details, links and logo to email you send, with a header or footer such as a legal notice.')} />{/if}

<div class="sgroup" style="margin-top:24px"><h3>{tr('Your name')}</h3>
  <p class="sintro" style="margin:0 0 8px">{tr('Email with a name is less often taken for spam.')}</p>
  {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{a.user}</span></div><div class="ctl"><input class="sinput" maxlength="80" aria-label={tr('Your name for {account}', { account: a.name })} placeholder={tr('Such as Alex Morgan')} value={S.senderNames?.[a.id] ?? ''} onchange={(e) => { app.settings.senderNames = { ...(S.senderNames ?? {}), [a.id]: (e.target as HTMLInputElement).value.trim() }; changed(); }} /></div></div>
  {:else}<p class="sintro">{tr('Add a mailbox under Accounts to set your name.')}</p>{/each}
</div>
<div class="sgroup"><h3>{tr('Plain-text signature')}</h3>
  <p class="sintro" style="margin:0 0 8px">{tr('Used in new email from an address that has no signature above.')}</p>
  {#each app.accounts.filter((a) => a.mail) as a (a.id)}<div class="srow"><div class="tx"><b>{a.name}</b><span>{(S.sigs[a.id] ?? '').trim().split('\n')[0] || tr('No signature')}</span></div><div class="ctl"><button type="button" class="btn" aria-label={tr('Edit the plain-text signature for {account}', { account: a.name })} onclick={() => { app.dialog = { kind: 'plainsig', account: a.id }; }}>{tr('Edit')}</button></div></div>
  {:else}<p class="sintro">{tr('Add a mailbox under Accounts to set its signature.')}</p>{/each}
</div>

<style>
  .pair{display:flex; gap:6px; align-items:center; font-size:12.5px; color:var(--muted)}
</style>
