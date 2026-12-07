<script lang="ts" module>
  /** Where a plain-text email's quote of an earlier email starts: a `>` line, `On … wrote:` (also over two lines), `-----Original Message-----`, or `From:` followed by `Sent:` or `Date:`. Mirrors `quote_at` in crates/timestack-core/src/mail.rs. */
  export function quoteAt(text: string): number {
    const lines: [number, string][] = [];
    let pos = 0;
    for (const raw of text.split(/(?<=\n)/)) { lines.push([pos, raw.trim()]); pos += raw.length; }
    for (let i = 0; i < lines.length; i++) {
      const [start, t] = lines[i];
      const next = lines[i + 1]?.[1] ?? '';
      const soon = (h: string) => lines.slice(i + 1, i + 5).some(([, l]) => l.startsWith(h));
      const wrapped = next.endsWith('wrote:') && !next.startsWith('On ') && t.length + next.length < 240;
      if (t.startsWith('>') || (t.startsWith('On ') && (t.endsWith('wrote:') || wrapped)) || (t.startsWith('-----') && /original message/i.test(t)) || (t.startsWith('From:') && (soon('Sent:') || soon('Date:')))) return start;
    }
    return -1;
  }

  /** An email laid out by its sender (a newsletter or receipt, with tables and its own backgrounds): shown on white even in the dark theme. */
  export function designed(html: string): boolean {
    return /bgcolor\s*=|background(-color)?\s*:|<table[^>]*(width|bgcolor|background)/i.test(html);
  }
</script>

<script lang="ts">
  // Feature doc: 14-mail-accounts-and-reading (conversations)
  import { backend } from '../lib/backend';
  import { fail } from '../lib/state.svelte';
  import { tr } from '../lib/i18n.svelte';

  /**
   * An email's body in a sandboxed frame without scripts; remote images only when `images`. With `fold`, the
   * earlier email it quotes is hidden behind Show quoted text. With `plain`, a simple email is drawn on the
   * window's own background in its text and link colors (the dark theme's email text), instead of on white.
   */
  let { html, text, images, fold = false, title, min = 240, plain = false }: { html: string; text: string; images: boolean; fold?: boolean; title: string; min?: number; plain?: boolean } = $props();

  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  // The window's colors, read when the email is drawn; a frame in another color scheme would get an opaque white canvas.
  function look(): string {
    if (!plain) return 'body{margin:22px;background:#fff;color:#24232a}a{color:#2f5bd8}blockquote{color:#555}';
    const cs = getComputedStyle(document.documentElement);
    const v = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
    const scheme = cs.colorScheme && cs.colorScheme !== 'normal' ? cs.colorScheme : 'light';
    return `:root{color-scheme:${scheme}}html,body{background:transparent!important;color:${v('--fg', '#1B1B1B')}}body{margin:2px 0}body>:first-child,body>:first-child>p:first-child{margin-top:0}body :not(a){color:inherit!important;background-color:transparent!important}a,a *{color:${v('--accent', '#005FB8')}!important}blockquote{color:${v('--muted', '#5C5C5C')}!important;border-color:${v('--line-strong', '#D1D1D1')}!important}`;
  }
  const doc = $derived.by(() => {
    const img = images ? 'data: cid: https: http:' : 'data: cid:';
    let body = html;
    if (!body) {
      const at = quoteAt(text);
      body = at > 0 && text.slice(0, at).trim()
        ? `<div style="white-space:pre-wrap">${esc(text.slice(0, at).trimEnd())}</div><div class="ts-quote" style="white-space:pre-wrap">${esc(text.slice(at))}</div>`
        : `<div style="white-space:pre-wrap">${esc(text)}</div>`;
    }
    return `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src ${img}; font-src data:"><base target="_blank"><style>body{font:14px/1.6 "Segoe UI",Arial,sans-serif;word-wrap:break-word}img{max-width:100%;height:auto}html.tsq-fold [data-tsq]{display:none!important}${look()}</style></head><body>${body}</body></html>`;
  });

  let frame = $state<HTMLIFrameElement>();
  let hasQuote = $state(false);
  let folded = $state(true);

  /** The parts of an email that quote an earlier one: Gmail, Apple Mail, Thunderbird, Outlook, Yahoo and TimeStack's own `On … wrote:` with a blockquote. */
  function quoteNodes(d: Document): Element[] {
    const out = new Set<Element>();
    d.querySelectorAll('.gmail_quote, .yahoo_quoted, .ts-quote, blockquote[type="cite"], .moz-cite-prefix').forEach((e) => { if (!e.parentElement?.closest('.gmail_quote, .yahoo_quoted')) out.add(e); });
    for (const id of ['divRplyFwdMsg', 'appendonsend']) {
      const start = d.getElementById(id);
      if (!start) continue;
      if (id === 'divRplyFwdMsg') out.add(start);
      for (let n = start.nextElementSibling; n; n = n.nextElementSibling) out.add(n);
      // Outlook puts a rule just before its header.
      const hr = start.previousElementSibling;
      if (hr?.tagName === 'HR') out.add(hr);
    }
    d.querySelectorAll('blockquote').forEach((b) => {
      const prev = b.previousElementSibling;
      if (prev && /wrote:\s*$/.test(prev.textContent ?? '') && !out.has(b)) { out.add(prev); out.add(b); }
    });
    const nodes = [...out].filter((e) => ![...out].some((o) => o !== e && o.contains(e)));
    // The blank lines a mail app puts before its quote fold with it.
    for (const n of [...nodes]) for (let p = n.previousElementSibling; p?.tagName === 'BR'; p = p.previousElementSibling) nodes.push(p);
    return nodes;
  }

  // Measured at zero height, since a frame reports at least its own height as the page's.
  function size() {
    const d = frame?.contentDocument;
    if (!frame || !d) return;
    frame.style.height = '0px';
    frame.style.height = `${Math.max(min, d.documentElement.scrollHeight + 8)}px`;
  }
  function loaded() {
    const d = frame?.contentDocument;
    if (!d) return;
    hasQuote = false;
    if (fold) {
      const nodes = quoteNodes(d);
      nodes.forEach((n) => n.setAttribute('data-tsq', ''));
      d.documentElement.classList.add('tsq-fold');
      // Fold only when the email has words of its own outside the quote.
      if (nodes.length && (d.body.innerText ?? '').trim()) hasQuote = true;
      else d.documentElement.classList.remove('tsq-fold');
      folded = true;
    }
    size();
    d.querySelectorAll('img').forEach((i) => { if (!i.complete) i.addEventListener('load', size, { once: true }); });
    d.addEventListener('click', (e) => {
      const a = (e.target as HTMLElement).closest('a');
      if (!a) return;
      e.preventDefault();
      const href = a.getAttribute('href') ?? '';
      if (/^(https?:|mailto:)/i.test(href)) backend.openUrl(href).catch(fail);
    });
  }
  function toggle() {
    folded = !folded;
    const d = frame?.contentDocument;
    d?.documentElement.classList.toggle('tsq-fold', folded);
    size();
  }
</script>

<div class="paper" class:short={min < 240} class:plain><iframe bind:this={frame} {title} sandbox="allow-same-origin" referrerpolicy="no-referrer" srcdoc={doc} onload={loaded}></iframe></div>
{#if hasQuote}<button type="button" class="quotebtn" aria-expanded={!folded} onclick={toggle}><span aria-hidden="true">•••</span>{folded ? tr('Show quoted text') : tr('Hide quoted text')}</button>{/if}
