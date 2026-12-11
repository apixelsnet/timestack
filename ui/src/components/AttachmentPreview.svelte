<script lang="ts" module>
  /** Attachments the window shows itself (by name or type); the file's own bytes decide in the end. */
  export const previewable = (a: { name: string; mime: string }) =>
    /^(image\/(png|jpeg|gif|webp|bmp)|application\/pdf)$/i.test(a.mime) || /\.(png|jpe?g|gif|webp|bmp|pdf)$/i.test(a.name);
</script>

<script lang="ts">
  // Attachment preview: an image or PDF from an email in the window, read from the email each
  // time and never written to disk. ← and → go through the email's other images and PDFs.
  // Feature doc: docs/features/19-attachments.md
  import { tr } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import { app, fail } from '../lib/state.svelte';
  import { backend } from '../lib/backend';
  import { keepFocus } from '../lib/focus';
  import { scrim, dialog } from '../lib/motion';

  const d = app.dialog?.kind === 'preview' ? app.dialog : null;
  const list = (d?.list ?? []).filter(previewable);
  let at = $state(Math.max(0, list.findIndex((a) => a.index === d?.index)));
  const cur = $derived(list[at]);
  const IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp', 'image/bmp'];
  let shown = $state<{ kind: 'image' | 'pdf'; url: string } | null>(null);
  let err = $state('');
  const id = $props.id();
  const close = () => { app.dialog = null; };

  $effect(() => {
    const a = cur;
    if (!d || !a) return;
    let url = '', gone = false;
    shown = null; err = '';
    backend.mailAttachmentPreview(d.id, a.index).then((p) => {
      if (gone) return;
      // Only the types the program found in the file's first bytes; a PDF is a blob of that type
      // alone, so nothing else can be framed.
      if (IMAGES.includes(p.mime)) shown = { kind: 'image', url: `data:${p.mime};base64,${p.data}` };
      else if (p.mime === 'application/pdf') {
        url = URL.createObjectURL(new Blob([Uint8Array.from(atob(p.data), (c) => c.charCodeAt(0))], { type: 'application/pdf' }));
        shown = { kind: 'pdf', url };
      } else err = tr('This file cannot be shown here. Open it in its app.');
    }).catch((e) => { if (!gone) err = String(e); });
    return () => { gone = true; if (url) URL.revokeObjectURL(url); };
  });
  const go = (step: number) => { if (list.length > 1) at = (at + step + list.length) % list.length; };
  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); go(1); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); go(-1); }
  }
  const size = (n: number) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`);
  function openInApp() {
    if (!d || !cur) return;
    void backend.mailAttachment(d.id, cur.index).catch(fail);
  }
</script>

{#if d && cur}
  <div class="scrim" role="presentation" in:scrim|global out:scrim|global={{ out: true }} onclick={(e) => { if (e.target === e.currentTarget) close(); }}>
    <div class="modal pview" role="dialog" aria-modal="true" aria-labelledby={id} tabindex="-1" onkeydown={keys} {@attach keepFocus} in:dialog|global>
      <div class="pv-h">
        <Icon name="clip" size={16} />
        <h3 {id}>{cur.name}</h3><small>{size(cur.size)}{list.length > 1 ? ` · ${tr('{n} of {total}', { n: at + 1, total: list.length })}` : ''}</small>
        <span class="grow"></span>
        {#if list.length > 1}<button type="button" class="btn ghost sm" aria-label={tr('Previous file')} onclick={() => go(-1)}>‹</button><button type="button" class="btn ghost sm" aria-label={tr('Next file')} onclick={() => go(1)}>›</button>{/if}
        <button type="button" class="btn sm" onclick={openInApp}>{tr('Open in its app')}</button>
        <button type="button" class="btn ghost sm" aria-label={tr('Close')} onclick={close}>✕</button>
      </div>
      <div class="pv-b">
        {#if err}<p class="empty" role="alert">{err}</p>
        {:else if !shown}<p class="empty" role="status">{tr('Loading the file…')}</p>
        {:else if shown.kind === 'image'}<img src={shown.url} alt={cur.name} />
        {:else}<iframe src={shown.url} title={cur.name}></iframe>{/if}
      </div>
    </div>
  </div>
{/if}
