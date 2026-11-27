<script lang="ts">
  import Icon from './Icon.svelte';
  import MailFrame from './MailFrame.svelte';
  import { app, settingsChanged, toast, addressesOf } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import type { SigProfile } from '../lib/types';
  import { blankProfile, blocks, MAX_LOGO, safeLink, safeLogo } from '../lib/mailtools';
  import { PALETTE } from '../lib/settings-index';

  // Signatures with your details, and a header and footer (docs/features/40-templates-and-signatures.md).
  // Every value is plain text, escaped when the HTML is built; links must be https, mailto or tel.
  const list = $derived(app.settings.sigProfiles ?? []);
  let open = $state<string | null>(null);
  let logoErr = $state('');
  const DETAILS: [keyof SigProfile, string, string][] = [['fullName', 'Name', 'Alex Morgan'], ['pronouns', 'Pronouns', 'she/her'], ['title', 'Job title', 'Product designer'], ['department', 'Department', 'Design'], ['company', 'Company', 'Contoso'], ['phone', 'Phone', '+1 555 0100'], ['mobile', 'Mobile', '+1 555 0101'], ['email', 'Email', 'alex@contoso.com'], ['website', 'Website', 'https://contoso.com']];
  const LAYOUTS: [SigProfile['layout'], string][] = [['plain', 'Simple'], ['line', 'Line'], ['card', 'Card'], ['custom', 'Custom']];

  function update(id: string, patch: Partial<SigProfile>) {
    app.settings.sigProfiles = list.map((p) => (p.id === id ? { ...p, ...patch } : p));
    settingsChanged();
  }
  async function add() {
    const first = list.length === 0;
    const p = blankProfile(await backend.newId(), first ? 'Work' : `Signature ${list.length + 1}`);
    const acc = app.accounts.find((a) => a.mail);
    if (acc) { p.fullName = app.settings.senderNames?.[acc.id] ?? ''; p.email = acc.user; }
    app.settings.sigProfiles = [...list, p];
    // With one address only, the first signature is its own; with more, each address picks one below,
    // so details meant for one mailbox never go out from another.
    const all = app.accounts.filter((x) => x.mail).flatMap((a) => addressesOf(a));
    if (first && all.length === 1) app.settings.sigUse = { ...(app.settings.sigUse ?? {}), [all[0].toLowerCase()]: { fresh: p.id, reply: p.id } };
    settingsChanged();
    open = p.id;
  }
  function remove(p: SigProfile) {
    const before = $state.snapshot(app.settings.sigUse ?? {});
    app.settings.sigProfiles = list.filter((x) => x.id !== p.id);
    app.settings.sigUse = Object.fromEntries(Object.entries(app.settings.sigUse ?? {}).map(([k, v]) => [k, { fresh: v.fresh === p.id ? '' : v.fresh, reply: v.reply === p.id ? '' : v.reply }]));
    settingsChanged();
    toast(`Deleted “${p.name}”.`, { action: 'Undo', fn: () => { app.settings.sigProfiles = [...(app.settings.sigProfiles ?? []), p]; app.settings.sigUse = before; settingsChanged(); } });
  }
  function setLink(p: SigProfile, i: number, patch: Partial<{ label: string; url: string }>) {
    update(p.id, { links: p.links.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  }
  async function pickLogo(p: SigProfile, e: Event) {
    logoErr = '';
    const input = e.target as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    if (!/^image\/(png|jpeg|gif|webp)$/.test(f.type)) { logoErr = 'Choose a PNG, JPEG, GIF or WebP picture.'; return; }
    if (f.size > (MAX_LOGO * 3) / 4 - 100) { logoErr = 'The picture is larger than 48 KB. Make it smaller first.'; return; }
    const url = await new Promise<string>((ok) => { const r = new FileReader(); r.onload = () => ok(String(r.result)); r.readAsDataURL(f); });
    if (!safeLogo(url)) { logoErr = 'The picture could not be read.'; return; }
    update(p.id, { logo: url });
  }
  const use = (addr: string) => app.settings.sigUse?.[addr.toLowerCase()] ?? { fresh: '', reply: '' };
  function setUse(addr: string, patch: Partial<{ fresh: string; reply: string }>) {
    app.settings.sigUse = { ...(app.settings.sigUse ?? {}), [addr.toLowerCase()]: { ...use(addr), ...patch } };
    settingsChanged();
  }
  const preview = (p: SigProfile) => { const b = blocks(p, false); return `${b.header}<p>Your message.</p>${b.sig}${b.footer}`; };
</script>

<div class="sgroup"><h3>Signatures, header and footer</h3>
  <p class="sintro">Your details at the end of email you send, a line above your message and a notice below it, in a layout of your choice. Make one for work and one for home, and choose which each address uses. They stay on this PC and are never sent to AI.</p>
  {#each list as p (p.id)}
    <div class="srow"><div class="tx"><b>{p.name}</b><span>{[p.fullName, p.title, p.company].filter(Boolean).join(' · ') || 'No details yet'}</span></div><div class="ctl"><button class="btn ghost sm" aria-expanded={open === p.id} onclick={() => (open = open === p.id ? null : p.id)}>{open === p.id ? 'Close' : 'Edit'}</button><button class="btn ghost sm" onclick={() => remove(p)}>Delete</button></div></div>
    {#if open === p.id}
      <div class="sedit">
        <div class="cols">
          <div class="fields">
            <label>Signature name<input class="sinput" maxlength="60" value={p.name} onchange={(e) => update(p.id, { name: e.currentTarget.value.trim() || 'Signature' })} /></label>
            <div class="grid">{#each DETAILS as [k, l, ph] (k)}<label>{l}<input class="sinput" maxlength="200" placeholder={ph} value={String(p[k] ?? '')} onchange={(e) => update(p.id, { [k]: e.currentTarget.value.trim() })} /></label>{/each}</div>
            <label>Address<textarea class="sinput" rows="2" maxlength="500" value={p.address} onchange={(e) => update(p.id, { address: e.currentTarget.value })}></textarea></label>
            <div class="sub"><b>Links</b>
              {#each p.links as l, i (i)}<div class="line"><input class="sinput" aria-label="Link {i + 1} text" placeholder="LinkedIn" maxlength="60" value={l.label} onchange={(e) => setLink(p, i, { label: e.currentTarget.value })} /><input class="sinput" aria-label="Link {i + 1} address" placeholder="https://" value={l.url} onchange={(e) => setLink(p, i, { url: e.currentTarget.value.trim() })} />{#if l.url && !safeLink(l.url)}<span class="err-text">Use https://</span>{/if}<button class="btn ghost sm" aria-label="Remove link {i + 1}" onclick={() => update(p.id, { links: p.links.filter((_, j) => j !== i) })}>✕</button></div>{/each}
              {#if p.links.length < 8}<button class="btn ghost sm" onclick={() => update(p.id, { links: [...p.links, { label: '', url: '' }] })}>Add a link</button>{/if}
            </div>
            <div class="sub"><b>Layout</b>
              <div class="seg" role="group" aria-label="Layout">{#each LAYOUTS as [v, l] (v)}<button type="button" aria-pressed={p.layout === v} onclick={() => update(p.id, { layout: v })}>{l}</button>{/each}</div>
              {#if p.layout === 'custom'}<label>Custom text<textarea class="sinput" rows="4" maxlength="2000" value={p.custom} onchange={(e) => update(p.id, { custom: e.currentTarget.value })}></textarea><small class="hint">Use {'{name}'}, {'{pronouns}'}, {'{title}'}, {'{department}'}, {'{company}'}, {'{phone}'}, {'{mobile}'}, {'{email}'}, {'{website}'}, {'{address}'} and {'{date}'}.</small></label>{/if}
            </div>
            <div class="sub"><b>Color</b>
              <div class="line">{#each PALETTE as c (c)}<button type="button" class="sw" style="background:{c}" aria-label="Color {c}" aria-pressed={p.color.toLowerCase() === c.toLowerCase()} onclick={() => update(p.id, { color: c })}></button>{/each}</div>
            </div>
            <div class="sub"><b>Picture</b>
              <div class="line">{#if p.logo}<img src={safeLogo(p.logo)} alt="Your logo" style="max-height:36px;max-width:100px" /><button class="btn ghost sm" onclick={() => update(p.id, { logo: '' })}>Remove</button>{/if}<label class="btn sm" style="cursor:pointer"><Icon name="import" size={13} />{p.logo ? 'Change' : 'Add a logo or photo'}<input type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden onchange={(e) => pickLogo(p, e)} /></label></div>
              {#if logoErr}<small class="err-text" role="alert">{logoErr}</small>{/if}
              <small class="hint">Sent inside the email (at most 48 KB), so it shows without loading anything.</small>
            </div>
            <label class="chk"><input type="checkbox" checked={p.dashes} onchange={(e) => update(p.id, { dashes: e.currentTarget.checked })} />Put “-- ” before the signature, for plain-text mail readers</label>
            <label>Header, above your message<textarea class="sinput" rows="2" maxlength="1000" placeholder="Such as: Confidential. Please do not forward." value={p.header} onchange={(e) => update(p.id, { header: e.currentTarget.value })}></textarea></label>
            <label>Footer, below the signature<textarea class="sinput" rows="3" maxlength="3000" placeholder="Such as a legal notice or your office hours" value={p.footer} onchange={(e) => update(p.id, { footer: e.currentTarget.value })}></textarea></label>
            <label class="chk"><input type="checkbox" checked={p.inReplies} onchange={(e) => update(p.id, { inReplies: e.currentTarget.checked })} />Add the signature to replies and forwards</label>
            <label class="chk"><input type="checkbox" checked={p.edgesInReplies} onchange={(e) => update(p.id, { edgesInReplies: e.currentTarget.checked })} />Add the header and footer to replies and forwards</label>
          </div>
          <div class="pv"><b>Preview</b><MailFrame html={preview(p)} text="" images={false} title="Preview of {p.name}" min={120} /></div>
        </div>
      </div>
    {/if}
  {/each}
  <div class="srow"><div class="tx"><b>New signature</b><span>With your name, title, numbers, links, a logo, a header and a footer.</span></div><div class="ctl"><button class="btn" onclick={add}>New signature</button></div></div>
  {#if list.length}
    <h3 style="margin-top:12px">Which signature each address uses</h3>
    <p class="sintro">An address with None gets no signature, header or footer.</p>
    {#each app.accounts.filter((a) => a.mail) as a (a.id)}
      {#each addressesOf(a) as addr (addr)}
        <div class="srow"><div class="tx"><b>{addr}</b><span>{a.name}</span></div><div class="ctl">
          <label class="pair">New email<select class="ssel" aria-label="Signature for new email from {addr}" value={use(addr).fresh} onchange={(e) => setUse(addr, { fresh: e.currentTarget.value })}><option value="">None</option>{#each list as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
          <label class="pair">Replies<select class="ssel" aria-label="Signature for replies from {addr}" value={use(addr).reply} onchange={(e) => setUse(addr, { reply: e.currentTarget.value })}><option value="">None</option>{#each list as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></label>
        </div></div>
      {/each}
    {/each}
  {/if}
</div>

<style>
  .sedit{padding:4px 14px 14px}
  .cols{display:grid; grid-template-columns:minmax(0, 1fr) minmax(240px, 0.8fr); gap:16px}
  @media (max-width: 1100px){ .cols{grid-template-columns:1fr} }
  .fields{display:flex; flex-direction:column; gap:10px}
  .fields label{display:flex; flex-direction:column; gap:4px; font-size:12.5px; color:var(--muted); font-weight:600}
  .fields label.chk{flex-direction:row; align-items:center; gap:8px; font-weight:400; color:var(--fg)}
  .grid{display:grid; grid-template-columns:repeat(auto-fill, minmax(180px, 1fr)); gap:8px}
  .sub{display:flex; flex-direction:column; gap:6px}
  .sub > b{font-size:12.5px; color:var(--muted)}
  .line{display:flex; gap:6px; align-items:center; flex-wrap:wrap}
  .line .sinput{flex:1; min-width:120px}
  .sw{width:22px; height:22px; border-radius:4px; border:2px solid transparent; cursor:pointer}
  .sw[aria-pressed="true"]{border-color:var(--fg)}
  .hint{color:var(--faint); font-size:12px; font-weight:400}
  .pv{display:flex; flex-direction:column; gap:6px; position:sticky; top:0; align-self:start}
  .pv b{font-size:12.5px; color:var(--muted)}
  .pair{display:flex; gap:6px; align-items:center; font-size:12.5px; color:var(--muted)}
  textarea{font-family:inherit; resize:vertical}
</style>
