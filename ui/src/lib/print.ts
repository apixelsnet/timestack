// Printing an email or the days of the calendar: a page laid out for paper, in a frame of its own,
// then the system's print dialog (in the app, WebView2's print preview, which can also save a PDF).
// Feature docs: docs/features/14-mail-accounts-and-reading.md, docs/features/08-calendar-views.md
import type { MailBody, Message } from './types';

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

// Paper: black on white in the window's type, whatever the theme.
const PAPER = `@page{margin:16mm}
html,body{background:#fff;color:#1b1b1b}
body{margin:0;font:10.5pt "Segoe UI",system-ui,sans-serif;line-height:1.45}
h1{font-size:16pt;font-weight:600;margin:0 0 8pt}
.head{border-collapse:collapse;margin:0 0 10pt}.head th{text-align:left;font-weight:600;padding:1pt 10pt 1pt 0;vertical-align:top;color:#5c5c5c}.head td{padding:1pt 0}
hr{border:0;border-top:1px solid #d1d1d1;margin:0 0 12pt}
.text{white-space:pre-wrap}
img{max-width:100%}
.day{break-inside:avoid;margin:0 0 10pt}.day h2{font-size:11.5pt;font-weight:600;margin:0 0 3pt;padding:0 0 2pt;border-bottom:1px solid #d1d1d1}
.day table{border-collapse:collapse;width:100%}.day td{padding:2pt 8pt 2pt 0;vertical-align:top}.day .t{white-space:nowrap;width:1%;color:#5c5c5c}.day .w{color:#5c5c5c}
.none{color:#5c5c5c}`;

/** The frame printed last: kept until the next one, as the print dialog may still be reading it. */
let last: HTMLIFrameElement | null = null;

/**
 * Prints a page. Like the reader, it runs no scripts; remote images load only with `images`
 * (when they show in the reader too).
 */
export function printDoc(title: string, body: string, images = false): void {
  last?.remove();
  const img = images ? 'data: cid: https: http:' : 'data: cid:';
  const f = document.createElement('iframe');
  f.className = 'print-frame';
  f.title = title;
  f.tabIndex = -1;
  f.setAttribute('aria-hidden', 'true');
  f.setAttribute('sandbox', 'allow-same-origin allow-modals');
  f.setAttribute('referrerpolicy', 'no-referrer');
  f.style.cssText = 'position:fixed;right:0;bottom:0;width:0;height:0;border:0;visibility:hidden';
  f.srcdoc = `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src ${img}; font-src data:"><title>${esc(title)}</title><style>${PAPER}</style></head><body>${body}</body></html>`;
  f.addEventListener('load', () => { f.contentWindow?.focus(); f.contentWindow?.print(); }, { once: true });
  document.body.append(f);
  last = f;
}

const people = (list: { name: string; address: string }[]) => list.map((c) => (c.name ? `${c.name} <${c.address}>` : c.address)).join(', ');

/** An email on paper: its subject, From, To, Cc and date, then the email as the sender wrote it. */
export function emailPage(m: Message, b: MailBody, labels: { from: string; to: string; cc: string; date: string }, date: string): string {
  const row = (k: string, v: string) => (v ? `<tr><th>${esc(k)}</th><td>${esc(v)}</td></tr>` : '');
  const head = `<h1>${esc(b.secure?.subject ?? m.subject)}</h1><table class="head">${row(labels.from, people([m.from]))}${row(labels.to, people(m.to))}${row(labels.cc, people(m.cc))}${row(labels.date, date)}</table><hr>`;
  return head + (b.html ? b.html : `<div class="text">${esc(b.text)}</div>`);
}

/** One day of the calendar on paper. */
export interface PrintDay { label: string; items: { time: string; title: string; where: string }[] }

/** Days of the calendar on paper: a heading, then each day with its times, titles and places. */
export function daysPage(title: string, days: PrintDay[], none: string): string {
  const day = (d: PrintDay) => `<section class="day"><h2>${esc(d.label)}</h2>${d.items.length
    ? `<table>${d.items.map((i) => `<tr><td class="t">${esc(i.time)}</td><td>${esc(i.title)}${i.where ? ` <span class="w">· ${esc(i.where)}</span>` : ''}</td></tr>`).join('')}</table>`
    : `<p class="none">${esc(none)}</p>`}</section>`;
  return `<h1>${esc(title)}</h1>${days.map(day).join('')}`;
}
