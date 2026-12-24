<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import Tip from '../components/Tip.svelte';
  import { tr, langNow, trn } from '../lib/i18n.svelte';
  import PersonMail from '../components/PersonMail.svelte';
  import { app, contactsOf, hasContacts, loadPeople, newMail, fail, toast, openItem, ensureRange } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { Account, KeyInfo, Person } from '../lib/types';
  import { rise } from '../lib/motion';
  import { addKey } from '../lib/time';

  // Feature doc: docs/features/38-contacts.md
  let q = $state('');
  let edit = $state<Person | null>(null);
  let err = $state('');
  let saving = $state(false);
  let keyInfo = $state<KeyInfo | null>(null);
  let keyErr = $state('');
  let fileInput = $state<HTMLInputElement>();
  let nameInput = $state<HTMLInputElement>();

  const shown = $derived(app.people.filter((p) => !q.trim() || [p.name, p.company, ...p.emails, ...p.phones].some((x) => x.toLowerCase().includes(q.trim().toLowerCase()))));
  const sel = $derived(app.people.find((p) => p.id === app.personOpen) ?? null);
  const initials = (n: string) => n.split(/[\s,@.]+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase();
  const blank = (): Person => ({ id: '', name: '', emails: [''], phones: [''], company: '', title: '', birthday: null, address: '', links: [''], notes: '', favorite: false, key: '', updated: 0 });

  // Accounts whose contacts sync. Someone is in one of their address books, or on this PC only.
  const books = $derived(app.accounts.filter((a) => a.contacts));
  const offered = $derived(app.accounts.filter((a) => hasContacts(a) && !a.contacts));
  const bookName = (a: Account) => (a.kind !== 'caldav' && app.accounts.some((x) => x !== a && x.kind === a.kind) ? `${contactsOf(a)} (${a.user})` : contactsOf(a));
  const bookOf = (p: Person) => books.find((a) => a.id === p.link?.account);

  $effect(() => {
    if (!app.peopleRead) void loadPeople();
  });
  // Opened from an email (Add to Contacts): a new person with the name and address filled in.
  $effect(() => {
    const o = app.personOpen;
    if (o?.startsWith('new:')) {
      const [name, address] = o.slice(4).split('\n');
      app.personOpen = null;
      startNew({ name, emails: [address] });
    }
  });

  /** Someone new goes to the first account whose contacts sync, unless Kept in says otherwise. */
  function startNew(p: Partial<Person> = {}) { startEdit({ ...blank(), link: books[0] && { account: books[0].id, id: '' }, ...p }); }
  function startEdit(p: Person) {
    edit = { ...p, emails: p.emails.length ? [...p.emails] : [''], phones: p.phones.length ? [...p.phones] : [''], links: p.links.length ? [...p.links] : [''] };
    err = '';
    keyErr = '';
    keyInfo = null;
    if (p.key) void checkKey(p.key);
    requestAnimationFrame(() => nameInput?.focus());
  }
  async function checkKey(text: string) {
    keyInfo = null;
    keyErr = '';
    if (!text.trim()) return;
    try { keyInfo = await backend.pgpKeyInfo(text); } catch (e) { keyErr = e instanceof Error ? e.message : String(e); }
  }
  async function save() {
    if (!edit || saving) return;
    saving = true;
    err = '';
    try {
      const out = await backend.personSave($state.snapshot({ ...edit, emails: edit.emails.filter((x) => x.trim()), phones: edit.phones.filter((x) => x.trim()), links: edit.links.filter((x) => x.trim()) }) as Person);
      await loadPeople();
      app.personOpen = out.id;
      edit = null;
      toast(tr('Saved {name}.', { name: out.name }));
    } catch (e) { err = e instanceof Error ? e.message : String(e); } finally { saving = false; }
  }
  async function remove(p: Person) {
    try {
      await backend.personDelete(p.id);
      await loadPeople();
      app.personOpen = null;
      const book = bookOf(p);
      toast(book ? tr('Deleted {name}, here and in {service}.', { name: p.name, service: bookName(book) }) : tr('Deleted {name}.', { name: p.name }), { action: tr('Undo'), fn: () => { void backend.personSave(p).then(loadPeople).then(() => { app.personOpen = p.id; }); } });
    } catch (e) { fail(e); }
  }
  async function star(p: Person) {
    try { await backend.personSave({ ...($state.snapshot(p) as Person), favorite: !p.favorite }); await loadPeople(); } catch (e) { fail(e); }
  }
  /** A .vcf file's text: UTF-16 when it starts with its byte order mark, UTF-8 when it is valid UTF-8, else
   *  Windows-1252, as older Outlook writes it (docs/features/38-contacts.md). */
  function vcardText(buf: ArrayBuffer): string {
    const b = new Uint8Array(buf);
    if (b[0] === 0xff && b[1] === 0xfe) return new TextDecoder('utf-16le').decode(buf);
    if (b[0] === 0xfe && b[1] === 0xff) return new TextDecoder('utf-16be').decode(buf);
    try { return new TextDecoder('utf-8', { fatal: true }).decode(buf); } catch { return new TextDecoder('windows-1252').decode(buf); }
  }
  async function importFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    if (f.size > 8 * 1048576) { toast(tr('The file is larger than 8 MB.')); return; }
    try {
      const [added, updated] = await backend.peopleImport(vcardText(await f.arrayBuffer()));
      await loadPeople();
      toast(updated ? tr('Added {people}, filled in {n}.', { people: trn(added, '{n} person', '{n} people'), n: updated }) : tr('Added {people}.', { people: trn(added, '{n} person', '{n} people') }));
    } catch (x) { fail(x); }
    input.value = '';
  }
  async function exportAll() {
    try { const p = await backend.peopleExport(); toast(tr('Saved {file} to your Downloads folder.', { file: p.split(/[\\/]/).pop() ?? '' })); } catch (e) { fail(e); }
  }
  async function useMailKey() {
    if (!edit) return;
    const address = edit.emails.find((x) => x.trim());
    if (!address) { keyErr = tr('Add their email address first.'); return; }
    const k = await backend.pgpAutocryptKey(address).catch(() => null);
    if (k) { edit.key = k; void checkKey(k); } else keyErr = tr('No email from this address has sent a key along.');
  }
  // The birthday: a date, with "Year unknown" keeping only the day and month.
  const bdayDate = (b: string | null) => (b ? (b.startsWith('--') ? `2000-${b.slice(2)}` : b) : '');
  const noYear = (b: string | null) => !!b?.startsWith('--');
  function setBday(v: string, unknownYear: boolean) {
    if (!edit) return;
    edit.birthday = v ? (unknownYear ? `--${v.slice(5)}` : v) : null;
  }
  function bdayText(b: string) {
    const [y, m, d] = b.startsWith('--') ? ['', b.slice(2, 4), b.slice(5, 7)] : b.split('-');
    const date = new Date(2000, Number(m) - 1, Number(d)).toLocaleDateString(langNow(), { month: 'long', day: 'numeric' });
    return y ? `${date}, ${y}` : date;
  }
  function nextBirthday(b: string): string {
    const md = b.startsWith('--') ? b.slice(2) : b.slice(5);
    const y = Number(app.today.slice(0, 4));
    const k = `${y}-${md}`;
    return k >= app.today ? k : `${y + 1}-${md}`;
  }
  async function showBirthday(p: Person) {
    const k = nextBirthday(p.birthday ?? '');
    app.cal.cursor = k;
    await ensureRange();
    openItem(`birthday:${p.id}@${k}`);
  }
  const upcoming = $derived(app.people.filter((p) => p.birthday).map((p) => ({ p, k: nextBirthday(p.birthday ?? '') })).sort((a, b) => a.k.localeCompare(b.k))[0]);
</script>

<div class="cside">
  <div class="mlist-h">
    <div class="ttl"><h2>{tr('Contacts')}</h2><span class="grow"></span>
      <button class="btn sm" onclick={() => startNew()}><Icon name="add" size={13} />{tr('New')}</button>
    </div>
    <label class="search"><Icon name="search" size={14} /><span class="sr">{tr('Search contacts')}</span><input bind:value={q} placeholder={tr('Search')} autocomplete="off" /></label>
    <div class="ctools">
      <button class="btn ghost sm" onclick={() => fileInput?.click()}><Icon name="import" size={13} />{tr('Import .vcf')}</button>
      <button class="btn ghost sm" onclick={exportAll}><Icon name="export" size={13} />{tr('Export .vcf')}</button>
      <input type="file" accept=".vcf,text/vcard,text/x-vcard" hidden bind:this={fileInput} onchange={importFile} />
    </div>
  </div>
  <div class="plist" role="list" aria-label={tr('People')}>
    {#each shown as p (p.id)}
      <div role="listitem"><button class="prow" aria-current={app.personOpen === p.id && !edit} onclick={() => { edit = null; app.personOpen = p.id; }}>
        <span class="av" style="--c:var(--accent)">{initials(p.name)}</span>
        <span class="pt"><b>{p.name}</b><small>{p.emails[0] ?? p.phones[0] ?? p.company}</small></span>
        {#if p.favorite}<Icon name="star" size={13} />{/if}
        {#if p.key}<span title={tr('Has an encryption key')}><Icon name="lock" size={13} /></span>{/if}
      </button></div>
    {:else}
      <p class="empty" style="padding:16px">{app.people.length ? tr('No one matches.') : tr('No one yet. Add people with New, import a .vcf file, or choose Add to Contacts on an email.')}</p>
    {/each}
  </div>
</div>

<div class="cmain">
  <Tip id="contacts" style="margin-bottom:12px" text={tr('Choose a person for their recent email and files. Ctrl+K finds people too.')} />
  {#if edit}
    <form class="pcard" in:rise={{ y: 8 }} onsubmit={(e) => { e.preventDefault(); void save(); }} aria-label={edit.id ? tr('Edit {name}', { name: edit.name }) : tr('New person')}>
      <h3>{edit.id ? tr('Edit {name}', { name: edit.name }) : tr('New person')}</h3>
      <div class="form">
        <label for="pName">{tr('Name')}</label><input id="pName" class="sinput" bind:this={nameInput} bind:value={edit.name} />
        {#if books.length}
          {@const there = bookOf(edit)}
          <label for="pBook">{tr('Kept in')}</label>
          {#if edit.id && there && app.people.find((p) => p.id === edit?.id)?.link}<input id="pBook" class="sinput" readonly value={bookName(there)} />{:else}
            <select id="pBook" class="ssel" value={there?.id ?? ''} onchange={(e) => { if (edit) edit.link = e.currentTarget.value ? { account: e.currentTarget.value, id: '' } : undefined; }}>
              {#each books as a (a.id)}<option value={a.id}>{bookName(a)}</option>{/each}<option value="">{tr('This PC only')}</option>
            </select>{/if}
        {/if}
        <label for="pEmail0">{tr('Email')}</label>
        <div class="multi">{#each edit.emails as _, i (i)}<div class="line"><input id={`pEmail${i}`} class="sinput" type="email" aria-label={tr('Email {n}', { n: i + 1 })} bind:value={edit.emails[i]} />{#if edit.emails.length > 1}<button type="button" class="btn ghost sm" aria-label={tr('Remove email {n}', { n: i + 1 })} onclick={() => { if (edit) edit.emails = edit.emails.filter((__, j) => j !== i); }}>✕</button>{/if}</div>{/each}<button type="button" class="btn ghost sm" onclick={() => edit?.emails.push('')}>{tr('Add an email')}</button></div>
        <label for="pPhone0">{tr('Phone')}</label>
        <div class="multi">{#each edit.phones as _, i (i)}<div class="line"><input id={`pPhone${i}`} class="sinput" type="tel" aria-label={tr('Phone {n}', { n: i + 1 })} bind:value={edit.phones[i]} />{#if edit.phones.length > 1}<button type="button" class="btn ghost sm" aria-label={tr('Remove phone {n}', { n: i + 1 })} onclick={() => { if (edit) edit.phones = edit.phones.filter((__, j) => j !== i); }}>✕</button>{/if}</div>{/each}<button type="button" class="btn ghost sm" onclick={() => edit?.phones.push('')}>{tr('Add a phone')}</button></div>
        <label for="pCompany">{tr('Company')}</label><input id="pCompany" class="sinput" bind:value={edit.company} />
        <label for="pTitle">{tr('Job title')}</label><input id="pTitle" class="sinput" bind:value={edit.title} />
        <label for="pBday">{tr('Birthday')}</label>
        <div class="line"><input id="pBday" class="sinput" type="date" value={bdayDate(edit.birthday)} onchange={(e) => setBday(e.currentTarget.value, noYear(edit?.birthday ?? null))} />
          <label class="chk"><input type="checkbox" checked={noYear(edit.birthday)} disabled={!edit.birthday} onchange={(e) => setBday(bdayDate(edit?.birthday ?? null), e.currentTarget.checked)} />{tr('Year unknown')}</label></div>
        <label for="pAddr">{tr('Address')}</label><textarea id="pAddr" class="sinput" rows="2" bind:value={edit.address}></textarea>
        <label for="pLink0">{tr('Web pages')}</label>
        <div class="multi">{#each edit.links as _, i (i)}<div class="line"><input id={`pLink${i}`} class="sinput" type="url" placeholder="https://" aria-label={tr('Web page {n}', { n: i + 1 })} bind:value={edit.links[i]} />{#if edit.links.length > 1}<button type="button" class="btn ghost sm" aria-label={tr('Remove web page {n}', { n: i + 1 })} onclick={() => { if (edit) edit.links = edit.links.filter((__, j) => j !== i); }}>✕</button>{/if}</div>{/each}<button type="button" class="btn ghost sm" onclick={() => edit?.links.push('')}>{tr('Add a web page')}</button></div>
        <label for="pNotes">{tr('Notes')}</label><textarea id="pNotes" class="sinput" rows="3" bind:value={edit.notes}></textarea>
        <label for="pKey">{tr('Encryption key')}</label>
        <div class="multi">
          <textarea id="pKey" class="sinput mono" rows="3" placeholder="-----BEGIN PGP PUBLIC KEY BLOCK-----" bind:value={edit.key} onchange={() => { if (edit) void checkKey(edit.key); }}></textarea>
          <div class="line"><button type="button" class="btn ghost sm" onclick={useMailKey}>{tr('Use the key from their email')}</button>{#if edit.key}<button type="button" class="btn ghost sm" onclick={() => { if (edit) { edit.key = ''; keyInfo = null; keyErr = ''; } }}>{tr('Remove the key')}</button>{/if}</div>
          {#if keyInfo}<small class="keyok"><Icon name="stOk" size={12} />{tr('Fingerprint {fingerprint} · {addresses}', { fingerprint: keyInfo.fingerprint.replace(/(.{4})/g, '$1 ').trim(), addresses: keyInfo.addresses.join(', ') })}</small>{/if}
          {#if keyErr}<small class="err-text" role="alert">{keyErr}</small>{/if}
          <small class="hint">{tr('Compare the fingerprint with the person, by phone or in person, before you rely on the key.')}</small>
        </div>
      </div>
      <div class="pfoot"><span class="grow err-text" role="alert">{err}</span><button type="button" class="btn" onclick={() => (edit = null)}>{tr('Cancel')}</button><button class="btn primary" disabled={saving}>{edit.id ? tr('Save changes') : tr('Create person')}</button></div>
    </form>
  {:else if sel}
    {@const p = sel}
    <div class="pcard" in:rise={{ y: 8 }}>
      <div class="phead"><span class="av big" style="--c:var(--accent)">{initials(p.name)}</span><div><h3>{p.name}</h3>{#if p.title || p.company}<span class="sub">{[p.title, p.company].filter(Boolean).join(' · ')}</span>{/if}</div>
        <span class="grow"></span><button class="btn ghost icon" aria-label={p.favorite ? tr('Remove from favorites') : tr('Add to favorites')} aria-pressed={p.favorite} onclick={() => star(p)}><Icon name={p.favorite ? 'star' : 'starO'} size={16} /></button></div>
      <div class="rows">
        {#each p.emails as e (e)}<div class="row"><span>{tr('Email')}</span><span><button class="linkish" onclick={() => newMail({ to: `${p.name} <${e}>` })}>{e}</button></span></div>{/each}
        {#each p.phones as t (t)}<div class="row"><span>{tr('Phone')}</span><span>{t}</span></div>{/each}
        {#if p.birthday}<div class="row"><span>{tr('Birthday')}</span><span>{bdayText(p.birthday)} · <button class="linkish" onclick={() => showBirthday(p)}>{tr('Show in calendar')}</button></span></div>{/if}
        {#if p.address}<div class="row"><span>{tr('Address')}</span><span style="white-space:pre-wrap">{p.address}</span></div>{/if}
        {#each p.links as l (l)}<div class="row"><span>{tr('Web')}</span><span><button class="linkish" onclick={() => backend.openUrl(l).catch(fail)}>{l.replace(/^https:\/\//, '')}</button></span></div>{/each}
        {#if p.notes}<div class="row"><span>{tr('Notes')}</span><span style="white-space:pre-wrap">{p.notes}</span></div>{/if}
        {#if books.length}{@const book = bookOf(p)}<div class="row"><span>{tr('Kept in')}</span><span>{book ? bookName(book) : tr('This PC only')}</span></div>{/if}
        <div class="row"><span>{tr('Encryption')}</span><span>{p.key ? tr('Email to them can be encrypted.') : tr('No key: email to them cannot be encrypted.')}</span></div>
      </div>
      {#if p.emails.length}{#key p.id}<PersonMail addresses={p.emails} />{/key}{/if}
      <div class="pfoot">
        {#if p.emails[0]}<button class="btn primary" onclick={() => newMail({ to: `${p.name} <${p.emails[0]}>` })}><Icon name="mail" size={14} />{tr('Write')}</button>{/if}
        <button class="btn" onclick={() => startEdit(p)}>{tr('Edit')}</button>
        <span class="grow"></span>
        <button class="btn ghost" style="color:var(--danger)" onclick={() => remove(p)}>{tr('Delete')}</button>
      </div>
    </div>
  {:else}
    <div class="pempty"><Icon name="people" size={28} /><p>{app.people.length ? tr('Choose someone to see their details.') : tr('Contacts keeps the people you write to: their addresses, numbers, birthdays and encryption keys.') + (books.length ? '' : ' ' + tr('It stays on this PC.'))}</p>
      {#each offered as a (a.id)}<button type="button" class="linkish" onclick={() => { app.dialog = { kind: 'contacts', account: a }; }}>{tr('Sync contacts with {service}', { service: bookName(a) })}</button>{/each}
      {#if upcoming}<small>{tr('Birthdays show on the Birthdays calendar. Next: {name}, {when}.', { name: upcoming.p.name, when: upcoming.k === app.today ? tr('today') : upcoming.k === addKey(app.today, 1) ? tr('tomorrow') : bdayText(`--${upcoming.k.slice(5)}`) })}</small>{/if}
    </div>
  {/if}
</div>

<style>
  .cside{width:340px; flex:none; border-inline-end:1px solid var(--line); display:flex; flex-direction:column; min-width:0; background:var(--surface)}
  .ctools{display:flex; gap:4px; flex-wrap:wrap}
  .plist{flex:1; overflow:auto}
  .prow{display:flex; gap:10px; align-items:center; width:100%; padding:9px 14px; border:0; border-bottom:1px solid var(--line); background:var(--surface); text-align:start; color:var(--fg); cursor:pointer}
  .prow:hover{background:var(--raised)}
  .prow[aria-current="true"]{background:var(--sunken); box-shadow:inset 3px 0 0 var(--accent)}
  .prow :global(svg){color:var(--faint); flex:none}
  .pt{flex:1; min-width:0; display:flex; flex-direction:column}
  .pt b{font-size:14px; font-weight:600; overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .pt small{font-size:12px; color:var(--muted); overflow:hidden; text-overflow:ellipsis; white-space:nowrap}
  .cmain{flex:1; min-width:0; overflow:auto; background:var(--raised); padding:20px}
  .pcard{max-width:640px; background:var(--surface); border:1px solid var(--line); border-radius:8px; padding:18px; display:flex; flex-direction:column; gap:14px}
  .pcard h3{margin:0; font-size:20px; font-weight:600}
  .phead{display:flex; gap:12px; align-items:center}
  .phead .sub{font-size:13px; color:var(--muted)}
  .av.big{width:48px; height:48px; font-size:14px}
  .rows{display:flex; flex-direction:column; gap:8px}
  .row{display:grid; grid-template-columns:110px 1fr; gap:10px; font-size:14px}
  .row > span:first-child{color:var(--muted)}
  .pfoot{display:flex; gap:8px; align-items:center}
  .multi{display:flex; flex-direction:column; gap:6px; align-items:flex-start}
  .multi .line{width:100%}
  .multi .line .sinput{flex:1}
  .line{display:flex; gap:6px; align-items:center}
  .chk{display:flex; gap:6px; align-items:center; font-weight:400; color:var(--fg); font-size:13px}
  .mono{font-family:Consolas, monospace; font-size:12px}
  .keyok{display:flex; gap:6px; align-items:center; color:var(--muted); font-size:12px}
  .hint{color:var(--faint); font-size:12px}
  .linkish{border:0; background:none; padding:0; color:var(--accent); cursor:pointer; font:inherit; text-align:start}
  .linkish:hover{text-decoration:underline}
  .pempty{display:flex; flex-direction:column; align-items:center; gap:8px; color:var(--muted); text-align:center; margin-top:15vh; padding:0 20px}
  .pempty p{max-width:420px; margin:0}
  .pempty small{color:var(--faint)}
</style>
