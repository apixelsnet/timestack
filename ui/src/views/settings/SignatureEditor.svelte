<script lang="ts">
  // A signature with your details, and its header and footer (docs/features/40-templates-and-signatures.md).
  // Every value is plain text, escaped when the HTML is built; links must be https, mailto or tel.
  import Icon from '../../components/Icon.svelte';
  import MailFrame from '../../components/MailFrame.svelte';
  import { blocks, MAX_LOGO, safeLink, safeLogo } from '../../lib/mailtools';
  import { PALETTE } from '../../lib/settings-index';
  import { app, saveUi, settingsChanged } from '../../lib/state.svelte';
  import type { SigProfile } from '../../lib/types';
  import { tr, msg } from '../../lib/i18n.svelte';

  const list = $derived(app.settings.sigProfiles ?? []);
  const one = $derived(list.filter((p) => p.id === app.sigId));
  // Opened again after a restart, or deleted meanwhile: back to the list.
  $effect(() => { if (!one.length) { app.section = 'mail-names'; saveUi(); } });
  let logoErr = $state('');
  const DETAILS: [keyof SigProfile, string, string][] = [['fullName', msg('Name'), 'Alex Morgan'], ['pronouns', msg('Pronouns'), 'she/her'], ['title', msg('Job title'), msg('Product designer')], ['department', msg('Department'), msg('Design')], ['company', msg('Company'), 'Contoso'], ['phone', msg('Phone'), '+1 555 0100'], ['mobile', msg('Mobile'), '+1 555 0101'], ['email', msg('Email'), 'alex@contoso.com'], ['website', msg('Website'), 'https://contoso.com']];
  const LAYOUTS: [SigProfile['layout'], string][] = [['plain', msg('Simple')], ['line', msg('Line')], ['card', msg('Card')], ['custom', msg('Custom')]];

  function update(id: string, patch: Partial<SigProfile>) {
    app.settings.sigProfiles = list.map((p) => (p.id === id ? { ...p, ...patch } : p));
    settingsChanged();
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
    if (!/^image\/(png|jpeg|gif|webp)$/.test(f.type)) { logoErr = tr('Choose a PNG, JPEG, GIF or WebP picture.'); return; }
    if (f.size > (MAX_LOGO * 3) / 4 - 100) { logoErr = tr('The picture is larger than 48 KB. Make it smaller first.'); return; }
    const url = await new Promise<string>((ok) => { const r = new FileReader(); r.onload = () => ok(String(r.result)); r.readAsDataURL(f); });
    if (!safeLogo(url)) { logoErr = tr('The picture could not be read.'); return; }
    update(p.id, { logo: url });
  }
  const preview = (p: SigProfile) => { const b = blocks(p, false); return `${b.header}<p>${tr('Your message.')}</p>${b.sig}${b.footer}`; };
</script>

{#each one as p (p.id)}
  <p class="sintro">{tr('Changes are saved as you make them.')}</p>
        <div class="cols">
          <div class="fields">
            <label>{tr('Signature name')}<input class="sinput" maxlength="60" value={p.name} onchange={(e) => update(p.id, { name: e.currentTarget.value.trim() || tr('Signature') })} /></label>
            <div class="grid">{#each DETAILS as [k, l, ph] (k)}<label>{tr(l)}<input class="sinput" maxlength="200" placeholder={tr(ph)} value={String(p[k] ?? '')} onchange={(e) => update(p.id, { [k]: e.currentTarget.value.trim() })} /></label>{/each}</div>
            <label>{tr('Address')}<textarea class="sinput" rows="2" maxlength="500" value={p.address} onchange={(e) => update(p.id, { address: e.currentTarget.value })}></textarea></label>
            <div class="sub"><b>{tr('Links')}</b>
              {#each p.links as l, i (i)}<div class="line"><input class="sinput" aria-label={tr('Link {n} text', { n: i + 1 })} placeholder="LinkedIn" maxlength="60" value={l.label} onchange={(e) => setLink(p, i, { label: e.currentTarget.value })} /><input class="sinput" aria-label={tr('Link {n} address', { n: i + 1 })} placeholder="https://" value={l.url} onchange={(e) => setLink(p, i, { url: e.currentTarget.value.trim() })} />{#if l.url && !safeLink(l.url)}<span class="err-text">{tr('Use https://')}</span>{/if}<button class="btn ghost sm" aria-label={tr('Remove link {n}', { n: i + 1 })} onclick={() => update(p.id, { links: p.links.filter((_, j) => j !== i) })}>✕</button></div>{/each}
              {#if p.links.length < 8}<button class="btn ghost sm" onclick={() => update(p.id, { links: [...p.links, { label: '', url: '' }] })}>{tr('Add a link')}</button>{/if}
            </div>
            <div class="sub"><b>{tr('Layout')}</b>
              <div class="seg" role="group" aria-label={tr('Layout')}>{#each LAYOUTS as [v, l] (v)}<button type="button" aria-pressed={p.layout === v} onclick={() => update(p.id, { layout: v })}>{tr(l)}</button>{/each}</div>
              {#if p.layout === 'custom'}<label>{tr('Custom text')}<textarea class="sinput" rows="4" maxlength="2000" value={p.custom} onchange={(e) => update(p.id, { custom: e.currentTarget.value })}></textarea><small class="hint">{tr('Use {words} and {last}.', { words: '{name}, {pronouns}, {title}, {department}, {company}, {phone}, {mobile}, {email}, {website}, {address}', last: '{date}' })}</small></label>{/if}
            </div>
            <div class="sub"><b>{tr('Color')}</b>
              <div class="line">{#each PALETTE as c (c)}<button type="button" class="sw" style="background:{c}" aria-label={tr('Color {color}', { color: c })} aria-pressed={p.color.toLowerCase() === c.toLowerCase()} onclick={() => update(p.id, { color: c })}></button>{/each}</div>
            </div>
            <div class="sub"><b>{tr('Picture')}</b>
              <div class="line">{#if p.logo}<img src={safeLogo(p.logo)} alt={tr('Your logo')} style="max-height:36px;max-width:100px" /><button class="btn ghost sm" onclick={() => update(p.id, { logo: '' })}>{tr('Remove')}</button>{/if}<label class="btn sm" style="cursor:pointer"><Icon name="import" size={13} />{p.logo ? tr('Change') : tr('Add a logo or photo')}<input type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden onchange={(e) => pickLogo(p, e)} /></label></div>
              {#if logoErr}<small class="err-text" role="alert">{logoErr}</small>{/if}
              <small class="hint">{tr('Sent inside the email (at most 48 KB), so it shows without loading anything.')}</small>
            </div>
            <label class="chk"><input type="checkbox" checked={p.dashes} onchange={(e) => update(p.id, { dashes: e.currentTarget.checked })} />{tr('Put “-- ” before the signature, for plain-text mail readers')}</label>
            <label>{tr('Header, above your message')}<textarea class="sinput" rows="2" maxlength="1000" placeholder={tr('Such as: Confidential. Please do not forward.')} value={p.header} onchange={(e) => update(p.id, { header: e.currentTarget.value })}></textarea></label>
            <label>{tr('Footer, below the signature')}<textarea class="sinput" rows="3" maxlength="3000" placeholder={tr('Such as a legal notice or your office hours')} value={p.footer} onchange={(e) => update(p.id, { footer: e.currentTarget.value })}></textarea></label>
            <label class="chk"><input type="checkbox" checked={p.inReplies} onchange={(e) => update(p.id, { inReplies: e.currentTarget.checked })} />{tr('Add the signature to replies and forwards')}</label>
            <label class="chk"><input type="checkbox" checked={p.edgesInReplies} onchange={(e) => update(p.id, { edgesInReplies: e.currentTarget.checked })} />{tr('Add the header and footer to replies and forwards')}</label>
          </div>
          <div class="pv"><b>{tr('Preview')}</b><MailFrame html={preview(p)} text="" images={false} title={tr('Preview of {name}', { name: p.name })} min={120} /></div>
        </div>
{/each}

<style>
  .cols{display:grid; grid-template-columns:minmax(0, 1fr) minmax(240px, 0.8fr); gap:16px}
  @media (max-width: 1100px){ .cols{grid-template-columns:1fr} }
  .fields{display:flex; flex-direction:column; gap:16px}
  .fields label{display:flex; flex-direction:column; gap:6px; font-size:13px; font-weight:600}
  .fields label.chk{flex-direction:row; align-items:center; gap:8px; font-weight:400; color:var(--fg)}
  .grid{display:grid; grid-template-columns:repeat(auto-fill, minmax(180px, 1fr)); gap:8px}
  .sub{display:flex; flex-direction:column; gap:6px}
  .sub > b{font-size:13px; font-weight:600}
  .line{display:flex; gap:6px; align-items:center; flex-wrap:wrap}
  .line .sinput{flex:1; min-width:120px}
  .sw{width:22px; height:22px; border-radius:4px; border:2px solid transparent; cursor:pointer}
  .sw[aria-pressed="true"]{border-color:var(--fg)}
  .hint{color:var(--faint); font-size:12px; font-weight:400}
  .pv{display:flex; flex-direction:column; gap:6px; position:sticky; top:0; align-self:start}
  .pv b{font-size:13px; font-weight:600}
  textarea{font-family:inherit; resize:vertical}
  .fields .sinput{font-weight:400}
</style>
