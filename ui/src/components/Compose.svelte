<script lang="ts">
  import { onMount } from 'svelte';
  import { app, mailAccounts, sendMail, freeTimesText, fail, addressesOf } from '../lib/state.svelte';
  import { rise, pop, fade, MS } from '../lib/motion';

  // Feature doc: docs/features/15-mail-writing.md
  const c = app.compose!;
  let body = $state<HTMLDivElement>();
  let to = $state<HTMLInputElement>();
  let laterOpen = $state(false);
  let err = $state('');
  onMount(() => { if (body) body.innerHTML = c.html; (c.to ? body : to)?.focus(); });

  // From lists every address of every mailbox: "<account id> <address>"; its own address sends as `from: ''`.
  const ownOf = (id: string) => app.accounts.find((a) => a.id === id)?.user ?? '';
  const fromValue = $derived(`${c.account} ${c.from || ownOf(c.account)}`);
  function pickFrom(v: string) {
    const [account, address] = v.split(' ');
    c.account = account;
    c.from = address === ownOf(account) ? '' : address;
  }

  const cmd = (name: string, value?: string) => { document.execCommand(name, false, value); body?.focus(); };
  function link() { const url = prompt('Link address'); if (url && /^(https?:|mailto:)/.test(url)) cmd('createLink', url); }
  function insertFree() { body?.focus(); document.execCommand('insertText', false, freeTimesText()); }
  async function attach(e: Event) {
    const files = (e.target as HTMLInputElement).files;
    if (!files) return;
    for (const f of Array.from(files)) {
      if (f.size > 20 * 1048576) { err = `${f.name} is larger than 20 MB.`; continue; }
      c.files = [...c.files, { name: f.name, mime: f.type || 'application/octet-stream', data: Array.from(new Uint8Array(await f.arrayBuffer())) }];
    }
  }
  async function send(at: number | null) {
    c.html = body?.innerHTML ?? '';
    if (!/@/.test(c.to + c.cc)) { err = 'Add at least one recipient.'; return; }
    c.sendAt = at;
    await sendMail({ ...c }).catch(fail);
  }
  const LATER: [string, () => Date][] = [
    ['In 1 hour', () => new Date(Date.now() + 3600_000)],
    ['Tomorrow at 8:00', () => { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); return d; }],
    ['Monday at 8:00', () => { const d = new Date(); d.setDate(d.getDate() + ((8 - d.getDay()) % 7 || 7)); d.setHours(8, 0, 0, 0); return d; }],
  ];
  function keys(e: KeyboardEvent) { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void send(null); } }
</script>

<svelte:window onkeydown={keys} />

<form class="compose" autocomplete="off" in:rise={{ y: 24, duration: MS.slow }} out:rise={{ y: 16, out: true }} onsubmit={(e) => { e.preventDefault(); void send(null); }}>
  <div class="compose-h"><b>{c.title}</b><span class="grow"></span><span style="font-size:11.5px;color:var(--faint)"><span class="kbd">Ctrl</span>+<span class="kbd">Enter</span> send</span><button type="button" class="btn ghost icon" aria-label="Close" onclick={() => { c.html = body?.innerHTML ?? ''; app.compose = null; }}>✕</button></div>
  <div class="cf"><label for="cFrom">From</label><select id="cFrom" value={fromValue} onchange={(e) => pickFrom(e.currentTarget.value)}>{#each mailAccounts() as a (a.id)}{#each addressesOf(a) as addr (addr)}<option value={`${a.id} ${addr}`}>{a.name} · {addr}</option>{/each}{/each}</select></div>
  <div class="cf"><label for="cTo">To</label><input id="cTo" bind:this={to} bind:value={c.to} placeholder="Name or address" /></div>
  <div class="cf"><label for="cCc">Cc</label><input id="cCc" bind:value={c.cc} /></div>
  <div class="cf"><label for="cSubj">Subject</label><input id="cSubj" bind:value={c.subject} /></div>
  <div class="ctools"><button type="button" aria-label="Bold" onclick={() => cmd('bold')}><b>B</b></button><button type="button" aria-label="Italic" onclick={() => cmd('italic')}><i>I</i></button><button type="button" onclick={() => cmd('insertUnorderedList')}>• List</button><button type="button" onclick={link}>Link</button><span class="grow"></span><button type="button" onclick={insertFree}>Insert free times</button></div>
  <div class="cbody" id="cBody" bind:this={body} contenteditable="true" role="textbox" tabindex="0" aria-multiline="true" aria-label="Message" data-ph="Write your message"></div>
  {#if c.files.length}<div class="atts" style="padding:0 12px">{#each c.files as f, i (i)}<span class="att">{f.name}<button type="button" class="btn ghost sm" aria-label="Remove {f.name}" onclick={() => (c.files = c.files.filter((_, j) => j !== i))}>✕</button></span>{/each}</div>{/if}
  <div class="cfoot">
    <button type="submit" class="btn primary">Send</button>
    <span style="position:relative"><button type="button" class="btn" aria-expanded={laterOpen} onclick={() => (laterOpen = !laterOpen)}>Send later</button>
      {#if laterOpen}<div class="menu up" role="menu" style="position:absolute;bottom:36px;left:0" in:pop out:fade={{ out: true }}>{#each LATER as [label, when] (label)}<button type="button" role="menuitem" onclick={() => { laterOpen = false; void send(when().getTime()); }}>{label}</button>{/each}</div>{/if}</span>
    <label class="btn ghost" style="cursor:pointer">Attach<input type="file" multiple hidden onchange={attach} /></label>
    <span class="grow err-text" role="alert">{err}</span>
    <button type="button" class="btn ghost" onclick={() => (app.compose = null)}>Discard</button>
  </div>
</form>
