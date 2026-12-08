<script lang="ts">
  // What's new in this version: the highlights in a list, the one picked in a preview in its
  // folder color, with Show me. It opens once after an update and from Settings › About.
  // Feature doc: docs/features/30-packaging-and-updates.md
  import { app, settingsChanged } from '../lib/state.svelte';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';
  import { highlightsOf, minorOf, type Highlight } from '../lib/whatsnew';
  import { backend } from '../lib/backend';
  import { tr, trn } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';

  const news = highlightsOf(app.version);
  // Shown once: opening it counts.
  app.settings.whatsNewSeen = minorOf(app.version);
  settingsChanged();
  const close = () => { app.dialog = null; };
  function show(h: Highlight) { close(); h.show(); }
  const name = (h: Highlight) => tr(h.title).replace(/[.。]$/, '');

  let picked = $state(0);
  const cur = $derived(news?.highlights[picked]);
  const tabs: HTMLButtonElement[] = [];
  // Up and Down (Left and Right too), Home and End move between the highlights, as in a tab list.
  function keys(e: KeyboardEvent) {
    const n = news?.highlights.length ?? 0;
    const to = ({ ArrowDown: picked + 1, ArrowRight: picked + 1, ArrowUp: picked - 1, ArrowLeft: picked - 1, Home: 0, End: n - 1 } as Record<string, number>)[e.key];
    if (to === undefined || !n) return;
    e.preventDefault();
    picked = (to + n) % n;
    tabs[picked]?.focus();
  }
</script>

<div class="scrim" role="presentation" in:scrim out:scrim={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
  <div class="modal wn" role="dialog" in:dialog aria-modal="true" {@attach keepFocus} aria-labelledby="wnT" style="width:min({news ? 760 : 520}px,100%)">
    <div class="modal-h"><div class="wnh"><h3 id="wnT">{tr('What’s new in TimeStack {version}', { version: news?.version ?? minorOf(app.version) })}</h3>{#if news}<span>{trn(news.highlights.length, '{n} thing to try', '{n} things to try')}</span>{:else}<p>{tr('The changelog has the changes of this version.')}</p>{/if}</div></div>
    {#if news && cur}
      <div class="wnbody">
        <div class="wntabs" role="tablist" aria-orientation="vertical" aria-label={tr('Highlights')} tabindex="-1" onkeydown={keys}>
          {#each news.highlights as h, i (h.title)}
            <button bind:this={tabs[i]} type="button" role="tab" id="wnTab{i}" aria-selected={i === picked} aria-controls="wnPanel" tabindex={i === picked ? 0 : -1} class:on={i === picked} style:--c="var({h.color})" onclick={() => (picked = i)}>
              <span class="wnico"><Icon name={h.icon} size={14} /></span><b>{name(h)}</b>
            </button>
          {/each}
        </div>
        <div class="wnpanel" role="tabpanel" id="wnPanel" aria-labelledby="wnTab{picked}" style:--c="var({cur.color})">
          <div class="wnart" aria-hidden="true">
            <span class="wnbig"><Icon name={cur.icon} size={30} /></span>
            {#if cur.key}<span class="wnkey">{cur.key}</span>{/if}
          </div>
          <h4>{name(cur)}</h4>
          <p>{tr(cur.text)}</p>
          <span class="grow"></span>
          <button type="button" class="btn primary wnshow" onclick={() => show(cur)} aria-label={tr('Show me: {title}', { title: name(cur) })}>{tr('Show me')}</button>
        </div>
      </div>
    {/if}
    <div class="modal-f"><button type="button" class="linkbtn" onclick={() => backend.openUrl('https://github.com/apixelsnet/timestack/blob/main/CHANGELOG.md').catch(() => {})}>{tr('See the full changelog')}</button><span class="grow"></span><button class="btn" class:primary={!news} onclick={close}>{tr('Close')}</button></div>
  </div>
</div>

<style>
  .wnh{display:flex; align-items:baseline; gap:10px; flex-wrap:wrap}
  .wnh span{font-size:13px; color:var(--muted)}
  .wnbody{display:flex; min-height:360px; border-top:1px solid var(--line); border-bottom:1px solid var(--line)}
  .wntabs{flex:none; width:260px; padding:10px; background:var(--sunken); border-inline-end:1px solid var(--line); display:flex; flex-direction:column; gap:2px; outline:none}
  .wntabs button{position:relative; display:flex; align-items:center; gap:10px; padding:8px 10px; border:0; border-radius:4px; background:transparent; color:var(--fg); font:inherit; font-size:13px; text-align:start; cursor:pointer}
  .wntabs button:hover{background:var(--line)}
  .wntabs button.on{background:var(--line)}
  .wntabs button.on::before{content:''; position:absolute; inset-inline-start:0; top:10px; bottom:10px; width:3px; border-radius:2px; background:var(--accent)}
  .wntabs b{font-weight:400}
  .wntabs button.on b{font-weight:600}
  .wnico{flex:none; width:24px; height:24px; border-radius:6px; background:var(--c); color:var(--on-color); display:grid; place-items:center}
  .wnpanel{flex:1; min-width:0; padding:20px 24px; display:flex; flex-direction:column; gap:8px}
  .wnart{height:170px; border-radius:8px; background:var(--c); color:var(--on-color); display:flex; align-items:center; justify-content:center; gap:16px; flex-wrap:wrap}
  .wnbig{width:64px; height:64px; border-radius:14px; background:var(--surface); color:var(--c); display:grid; place-items:center}
  .wnkey{font-family:'Cascadia Mono', Consolas, monospace; font-size:14px; border:1px solid currentColor; border-radius:4px; padding:4px 10px}
  .wnpanel h4{margin:6px 0 0; font-size:16px; font-weight:600}
  .wnpanel p{margin:0; font-size:13px; line-height:19px; color:var(--muted)}
  .wnshow{align-self:flex-start}
  .grow{flex:1}
  /* A narrow window: the list above the preview. */
  @media (max-width: 720px) {
    .wnbody{flex-direction:column; min-height:0}
    .wntabs{width:auto; border-inline-end:0; border-bottom:1px solid var(--line)}
    .wnart{height:120px}
  }
  @media (forced-colors: active) {
    .wnico, .wnart, .wnbig{border:1px solid CanvasText}
    .wntabs button.on{outline:2px solid Highlight}
  }
</style>
