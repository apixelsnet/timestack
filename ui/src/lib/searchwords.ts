// Search words in mail search, as crates/timestack-core/src/mailsearch.rs reads them:
// the chips under the search box, and the sample backend's search.
// Feature doc: docs/features/10-filters-and-lenses.md

import { langNow, msg, tr } from './lang';

export type SearchWord =
  | { kind: 'text'; value: string }
  | { kind: 'from' | 'to' | 'with' | 'subject' | 'in' | 'space' | 'stack'; value: string }
  | { kind: 'has'; value: 'file' | 'link' }
  | { kind: 'is'; value: 'unread' | 'read' | 'starred' | 'pinned' | 'muted' }
  | { kind: 'after' | 'before'; value: string };

/** One piece of a search, with the text it came from, to take it out again. */
export interface SearchPiece { word: SearchWord; source: string }

export const STACKS = ['people', 'plans', 'updates', 'newsletters', 'receipts'];

/** The search words the search box offers, with what each does. */
export const SEARCH_HELP: [string, string][] = [
  ['from:', msg('Sender name or address')], ['to:', msg('Recipient, Cc included')], ['with:', msg('Sender or recipient')], ['subject:', msg('Words in the subject')],
  ['has:file', msg('With attachments')], ['has:link', msg('With a meeting link')], ['is:unread', msg('Also read, starred, pinned, muted')],
  ['in:', msg('A folder, such as in:archive')], ['after:', msg('A date, such as after:2026-11-01')], ['before:', msg('Before a date')],
  ['space:', msg('The mail of a space')], ['stack:', msg('People, plans, updates, newsletters, receipts')],
];

/** Pieces of a search, `[value, source]`: a value in double quotes stays whole. */
function pieces(q: string): [string, string][] {
  const out: [string, string][] = [];
  let cur = '', raw = '', quoted = false;
  for (const c of q) {
    if (c === '"') { quoted = !quoted; raw += c; continue; }
    if (/\s/.test(c) && !quoted) { if (cur) out.push([cur, raw]); cur = ''; raw = ''; continue; }
    cur += c; raw += c;
  }
  if (cur) out.push([cur, raw]);
  return out;
}

const isDate = (v: string) => /^\d{4}[-/]\d{2}[-/]\d{2}$/.test(v) && !Number.isNaN(new Date(day(v) + 'T00:00').getTime());
const day = (v: string) => { const [y, m, d] = v.split(/[-/]/); return `${y}-${m.padStart(2, '0')}-${d.padStart(2, '0')}`; };

function word(piece: string): SearchWord | null {
  const i = piece.indexOf(':');
  if (i < 0) return null;
  const key = piece.slice(0, i).toLowerCase(), value = piece.slice(i + 1).trim(), lower = value.toLowerCase();
  if (!value) return null;
  switch (key) {
    case 'from': case 'with': case 'subject': case 'in': case 'space': return { kind: key, value };
    case 'to': case 'cc': return { kind: 'to', value };
    case 'has':
      if (['file', 'files', 'attachment', 'attachments'].includes(lower)) return { kind: 'has', value: 'file' };
      if (['link', 'meeting'].includes(lower)) return { kind: 'has', value: 'link' };
      return null;
    case 'is': return ['unread', 'read', 'starred', 'pinned', 'muted'].includes(lower) ? { kind: 'is', value: lower as 'unread' } : null;
    case 'after': case 'before': return isDate(value) ? { kind: key, value: day(value) } : null;
    case 'stack': return STACKS.includes(lower) ? { kind: 'stack', value: lower } : null;
    default: return null;
  }
}

/** The pieces of a search, each understood or text. */
export function parseSearch(q: string): SearchPiece[] {
  return pieces(q).map(([p, source]) => ({ word: word(p) ?? { kind: 'text', value: p }, source }));
}

/** The search without one of its pieces. */
export function withoutPiece(q: string, index: number): string {
  return parseSearch(q).filter((_, i) => i !== index).map((p) => p.source).join(' ');
}

const STATE: Record<string, string> = { unread: msg('Unread'), read: msg('Read'), starred: msg('Starred'), pinned: msg('Pinned'), muted: msg('Muted') };
const FOLDER: Record<string, string> = { inbox: msg('Inbox'), sent: msg('Sent'), drafts: msg('Drafts'), archive: msg('Archive'), spam: msg('Spam'), trash: msg('Trash'), starred: msg('Starred'), snoozed: msg('Snoozed') };
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const shortDate = (v: string) => new Date(v + 'T00:00').toLocaleDateString(langNow(), { month: 'short', day: 'numeric', year: 'numeric' });

/** The chip of a search word, or null for plain text. A word that looks like a search word and is not one says it is searched as text. */
export function chipText(w: SearchWord): string | null {
  switch (w.kind) {
    case 'text': return w.value.includes(':') ? tr('Searched as text: {text}', { text: w.value }) : null;
    case 'from': return tr('From: {value}', { value: w.value });
    case 'to': return tr('To: {people}', { people: w.value });
    case 'with': return tr('With: {value}', { value: w.value.split(',').join(', ') });
    case 'subject': return tr('Subject: {value}', { value: w.value });
    case 'has': return w.value === 'file' ? tr('Has files') : tr('Has a meeting link');
    case 'is': return tr(STATE[w.value]);
    case 'in': return tr('In: {value}', { value: tr(FOLDER[standardFolder(w.value) ?? ''] ?? w.value) });
    case 'after': return tr('After {date}', { date: shortDate(w.value) });
    case 'before': return tr('Before {date}', { date: shortDate(w.value) });
    case 'space': return tr('Space: {value}', { value: w.value });
    case 'stack': return tr('Stack: {value}', { value: tr(cap(w.value)) });
  }
}

/** The standard folder an `in:` name means, if it is one. */
export function standardFolder(name: string): string | null {
  const n = name.toLowerCase();
  if (n === 'inbox') return 'inbox';
  if (['sent', 'sent items', 'sent mail'].includes(n)) return 'sent';
  if (['drafts', 'draft'].includes(n)) return 'drafts';
  if (['archive', 'all mail'].includes(n)) return 'archive';
  if (['spam', 'junk'].includes(n)) return 'spam';
  if (['trash', 'deleted', 'deleted items', 'bin'].includes(n)) return 'trash';
  if (n === 'starred' || n === 'snoozed') return n;
  return null;
}

/** The search word being typed at the end of a search, for suggestions: `from:pri` gives ['from', 'pri']. */
export function typingWord(q: string): [string, string] | null {
  const m = /(?:^|\s)(from|to|cc|with):("?)([^\s"]*)$/i.exec(q);
  return m ? [m[1].toLowerCase(), m[3]] : null;
}
