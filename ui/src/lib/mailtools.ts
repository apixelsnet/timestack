// Signatures with your details, headers and footers, saved replies, and
// meeting links: built here as HTML from plain text, every value escaped.
// Feature docs: docs/features/40-templates-and-signatures.md, docs/features/41-meeting-links-and-travel.md
import type { SigProfile, Template } from './types';
import { tr } from './lang';

export const esc = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
const lines = (t: string) => esc(t).replace(/\r?\n/g, '<br>');

/** A color kept as written only when it is a 6-digit hex color. */
export const safeColor = (c: string, fallback = '#0F6CBD') => (/^#[0-9a-f]{6}$/i.test(c) ? c : fallback);
/** A link kept only when it is https, mailto or tel, with nothing that could leave the attribute. */
export function safeLink(url: string): string | null {
  const u = url.trim();
  if (!/^(https:\/\/[^\s"'<>]+|mailto:[^\s"'<>]+@[^\s"'<>]+|tel:\+?[0-9 ()\-.]+)$/i.test(u) || u.length > 2048) return null;
  return u;
}
/** The largest picture kept in a signature, as data: link text. */
export const MAX_LOGO = 66_000;
/** A picture kept only as a small PNG, JPEG, GIF or WebP data: link. */
export const safeLogo = (src: string) => (src.length <= MAX_LOGO && /^data:image\/(png|jpeg|gif|webp);base64,[A-Za-z0-9+/=]+$/.test(src) ? src : '');

export function blankProfile(id: string, name = 'Signature'): SigProfile {
  return { id, name, fullName: '', pronouns: '', title: '', department: '', company: '', phone: '', mobile: '', email: '', website: '', address: '', links: [], layout: 'line', custom: '{name}\n{title} · {company}\n{phone}', color: '#0F6CBD', logo: '', dashes: false, header: '', footer: '', inReplies: true, edgesInReplies: false };
}

/** The values a custom layout can use, as {placeholder} names. */
export const FIELDS: [keyof SigProfile, string][] = [['fullName', 'name'], ['pronouns', 'pronouns'], ['title', 'title'], ['department', 'department'], ['company', 'company'], ['phone', 'phone'], ['mobile', 'mobile'], ['email', 'email'], ['website', 'website'], ['address', 'address']];

/** Fills {placeholders} in plain text; unknown ones stay as written. */
export function fill(text: string, values: Record<string, string>): string {
  return text.replace(/\{([a-z ]+)\}/gi, (m, k: string) => (k.toLowerCase() in values ? values[k.toLowerCase()] : m));
}
function values(p: SigProfile): Record<string, string> {
  const v: Record<string, string> = { date: new Date().toLocaleDateString('en-US', { dateStyle: 'long' }) };
  for (const [k, n] of FIELDS) v[n] = String(p[k] ?? '');
  return v;
}

function linkHtml(text: string, url: string, color: string) {
  const u = safeLink(url);
  return u ? `<a href="${esc(u)}" style="color:${color};text-decoration:none">${esc(text)}</a>` : esc(text);
}
const href = (v: string, kind: 'tel' | 'mailto' | 'web') => (kind === 'tel' ? `tel:${v.replace(/[^\d+]/g, '')}` : kind === 'mailto' ? `mailto:${v}` : v.startsWith('https://') ? v : `https://${v}`);

/** The signature as HTML for the email: every value escaped, links checked, colors and pictures checked. */
export function signatureHtml(p: SigProfile): string {
  const color = safeColor(p.color);
  const muted = '#616161';
  const name = p.fullName.trim();
  const who = [p.title, p.department].map((x) => x.trim()).filter(Boolean).join(', ');
  const contact: string[] = [];
  if (p.phone.trim()) contact.push(linkHtml(p.phone.trim(), href(p.phone.trim(), 'tel'), color));
  if (p.mobile.trim()) contact.push(linkHtml(p.mobile.trim(), href(p.mobile.trim(), 'tel'), color));
  if (p.email.trim()) contact.push(linkHtml(p.email.trim(), href(p.email.trim(), 'mailto'), color));
  if (p.website.trim()) contact.push(linkHtml(p.website.trim().replace(/^https:\/\//, ''), href(p.website.trim(), 'web'), color));
  const links = p.links.filter((l) => l.label.trim() && safeLink(l.url)).map((l) => linkHtml(l.label.trim(), l.url, color));
  const logo = safeLogo(p.logo);
  const dashes = p.dashes ? '<div>-- </div>' : '';
  const base = 'font-family:Segoe UI,Arial,sans-serif;font-size:13px;line-height:1.45;color:#242424';
  if (p.layout === 'plain') {
    const rows = [name && `${esc(name)}${p.pronouns.trim() ? ` (${esc(p.pronouns.trim())})` : ''}`, who && esc(who), p.company.trim() && esc(p.company.trim()), contact.join(' · '), links.join(' · '), p.address.trim() && lines(p.address.trim())].filter(Boolean);
    return `<div style="${base}">${dashes}${rows.join('<br>')}</div>`;
  }
  if (p.layout === 'custom') {
    const text = fill(p.custom, values(p)).split('\n').filter((l) => l.trim()).map(esc).join('<br>');
    return `<div style="${base}">${dashes}${logo ? `<img src="${logo}" alt="" style="max-height:56px;max-width:160px;display:block;margin-bottom:6px">` : ''}${text}</div>`;
  }
  const head = `<b style="font-size:14px;color:${p.layout === 'card' ? color : '#242424'}">${esc(name)}</b>${p.pronouns.trim() ? ` <span style="color:${muted}">(${esc(p.pronouns.trim())})</span>` : ''}`;
  const body = [who && `<span style="color:${muted}">${esc(who)}</span>`, p.company.trim() && `<b>${esc(p.company.trim())}</b>`, contact.join(' <span style="color:#c7c7c7">|</span> '), links.join(' <span style="color:#c7c7c7">|</span> '), p.address.trim() && `<span style="color:${muted}">${lines(p.address.trim())}</span>`].filter(Boolean).join('<br>');
  if (p.layout === 'line') {
    return `<div style="${base}">${dashes}<table cellpadding="0" cellspacing="0" role="presentation"><tr>${logo ? `<td style="padding-right:12px;vertical-align:top"><img src="${logo}" alt="" style="max-height:56px;max-width:120px"></td>` : ''}<td style="border-left:2px solid ${color};padding-left:10px;vertical-align:top">${head}<br>${body}</td></tr></table></div>`;
  }
  return `<div style="${base}">${dashes}<table cellpadding="0" cellspacing="0" role="presentation" style="border:1px solid #e0e0e0;border-radius:8px"><tr>${logo ? `<td style="padding:12px;vertical-align:middle"><img src="${logo}" alt="" style="max-height:64px;max-width:120px"></td>` : ''}<td style="padding:12px 14px;vertical-align:top">${head}<br>${body}</td></tr></table></div>`;
}
export const headerHtml = (p: SigProfile) => (p.header.trim() ? `<div style="font-family:Segoe UI,Arial,sans-serif;font-size:12px;color:#616161">${lines(fill(p.header.trim(), values(p)))}</div>` : '');
export const footerHtml = (p: SigProfile) => (p.footer.trim() ? `<div style="font-family:Segoe UI,Arial,sans-serif;font-size:11px;color:#707070;border-top:1px solid #e0e0e0;margin-top:12px;padding-top:6px">${lines(fill(p.footer.trim(), values(p)))}</div>` : '');

/** The blocks an email gets from a profile, marked so they can be swapped and left out of AI requests. */
export function blocks(p: SigProfile | null, reply: boolean): { header: string; sig: string; footer: string } {
  if (!p) return { header: '', sig: '', footer: '' };
  const edges = !reply || p.edgesInReplies;
  const mark = (part: string, html: string) => (html ? `<div data-ts="${part}">${html}</div>` : '');
  return {
    header: edges ? mark('header', headerHtml(p)) : '',
    sig: !reply || p.inReplies ? mark('sig', signatureHtml(p)) : '',
    footer: edges ? mark('footer', footerHtml(p)) : '',
  };
}

/** A template's text with the email's values put in: {first name}, {name}, {my name}, {date}, {day}, {subject}. */
export function fillTemplate(t: Template, to: { name: string; address: string } | null, myName: string, subject: string): { subject: string; html: string } {
  const now = new Date();
  const full = to?.name.trim() || '';
  const v: Record<string, string> = {
    'first name': full ? full.split(/\s+/)[0] : '', name: full || to?.address || '', 'my name': myName, date: now.toLocaleDateString('en-US', { dateStyle: 'long' }),
    day: now.toLocaleDateString('en-US', { weekday: 'long' }), subject,
  };
  return { subject: fill(t.subject, v), html: lines(fill(t.body, v)) };
}

/** A Jitsi Meet link with a long random room name, made on this PC (no account, nothing sent). */
export function jitsiLink(): string {
  const a = new Uint8Array(16);
  crypto.getRandomValues(a);
  const room = Array.from(a, (b) => 'abcdefghjkmnpqrstuvwxyz23456789'[b % 31]).join('');
  return `https://meet.jit.si/TimeStack-${room}`;
}
/** Call services whose links show Join (as crates/timestack-core/src/meeting.rs). */
const CALL_HOSTS = ['teams.microsoft.com', 'teams.live.com', 'zoom.us', 'zoomgov.com', 'meet.google.com', 'webex.com', 'meet.jit.si', 'whereby.com', 'gotomeeting.com', 'meet.goto.com', 'chime.aws', 'bluejeans.com'];
function hostOf(link: string): string | null {
  const m = /^https:\/\/([^/?#]+)/i.exec(link.trim());
  if (!m || m[1].includes('@') || m[1].includes('\\')) return null;
  const h = m[1].replace(/:\d+$/, '').replace(/\.$/, '').toLowerCase();
  return /^[a-z0-9.-]+$/.test(h) ? h : null;
}
const isHost = (h: string, k: string) => h === k || h.endsWith(`.${k}`);
/** The first call link in a text. */
export function findCall(text: string): string | null {
  for (const w of text.split(/[\s<>"'()[\]]+/)) {
    const l = w.replace(/[.,;:!?]+$/, '');
    const h = hostOf(l);
    if (h && CALL_HOSTS.some((k) => isHost(h, k))) return l;
  }
  return null;
}
/** A meeting link kept only when it is one https link. */
export const checkedLink = (l: string) => (hostOf(l) && !/[\s"]/.test(l.trim()) && l.trim().length <= 2048 ? l.trim() : '');
/** The link to join an item's call: its own, else one in its place or notes. */
export const joinLink = (it: { meeting?: string; location: string; notes: string }) => checkedLink(it.meeting ?? '') || findCall(it.location) || findCall(it.notes);
/** "Join Teams", "Join Zoom", … for the button. */
export function joinLabel(link: string): string {
  const h = hostOf(link) ?? '';
  const name = isHost(h, 'teams.microsoft.com') || isHost(h, 'teams.live.com') ? 'Teams' : isHost(h, 'zoom.us') || isHost(h, 'zoomgov.com') ? 'Zoom' : isHost(h, 'meet.google.com') ? 'Google Meet' : isHost(h, 'webex.com') ? 'Webex' : isHost(h, 'meet.jit.si') ? 'Jitsi Meet' : '';
  return name ? tr('Join {service}', { service: name }) : tr('Join');
}
