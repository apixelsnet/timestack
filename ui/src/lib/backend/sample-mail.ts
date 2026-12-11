// Made-up mail for `npm run dev` and the e2e tests.
import type { Message } from '../types';
import { addKey, todayKey } from '../time';

/** `secret`: what an encrypted email holds, shown only once a key is added (as the app decrypts it). */
/** `draft`: the composer's copy of a draft written here; a draft in `drafts` without it came from the server. */
export type SampleMail = Message & { html: string; text: string; secret?: { subject: string; html: string; text: string }; draft?: string };

const at = (daysAgo: number, h: number, m = 0) => { const d = new Date(); d.setDate(d.getDate() - daysAgo); d.setHours(h, m, 0, 0); return d.getTime(); };
let n = 0;
function mail(x: Partial<SampleMail> & Pick<SampleMail, 'account' | 'from' | 'subject' | 'text'>): SampleMail {
  n++;
  return {
    id: `m${n}`, folder: 'inbox', remote: `INBOX\n${n}`, thread: `t${n}`, messageId: `m${n}@example.com`, to: [{ name: 'Ana', address: 'ana@example.com' }], cc: [],
    snippet: x.text.replace(/\s+/g, ' ').slice(0, 140), date: at(0, 9), unread: true, starred: false, pinned: false, muted: false, stack: 'people',
    snoozed: null, tasked: false, attachments: [], unsubscribe: null, images: false, suggestion: null, needsReply: false, inReplyTo: '',
    html: `<p>${x.text.replace(/\n\n/g, '</p><p>').replace(/\n/g, '<br>')}</p>`, ...x,
  };
}

/** A reply as Gmail sends it: its own words, then the email it answers in a folded quote. */
function gmailReply(own: string, who: string, quoted: string) {
  return `<div dir="ltr"><p>${own}</p></div><br><div class="gmail_quote gmail_quote_container"><div dir="ltr" class="gmail_attr">On Mon, ${who} wrote:<br></div><blockquote class="gmail_quote" style="margin:0px 0px 0px 0.8ex;border-left:1px solid rgb(204,204,204);padding-left:1ex"><p>${quoted}</p></blockquote></div>`;
}

export function sampleMail(): SampleMail[] {
  n = 0;
  const today = todayKey();
  return [
    mail({ account: 'mb-life', from: { name: 'Sam Lee', address: 'sam@example.com' }, subject: 'Lunch on Friday?', text: 'Hi Ana,\n\nAre you free for lunch on Friday at 12:30? The noodle place again?\n\nSam', date: at(0, 8, 42), needsReply: true, thread: 'lunch' }),
    mail({ account: 'mb-life', from: { name: 'Ana', address: 'ana@example.com' }, to: [{ name: 'Sam Lee', address: 'sam@example.com' }], folder: 'sent', unread: false, subject: 'Lunch next week', text: 'Sam, lunch next week? Ana', date: at(3, 18), thread: 'lunch' }),
    mail({ account: 'mb-work', from: { name: 'Priya Shah', address: 'priya@contoso.com' }, subject: 'Invitation: Roadmap review', text: 'Priya invited you to Roadmap review.', date: at(0, 7, 55), stack: 'plans',
      suggestion: { kind: 'invite', title: 'Roadmap review', date: addKey(today, 6), start: 900, end: 960, location: 'Room 2', uid: 'rr-1', organizer: 'priya@contoso.com' } }),
    mail({ account: 'mb-life', from: { name: 'SkyHigh Air', address: 'bookings@skyhigh.example' }, subject: 'Your flight to Tokyo', text: 'Booking confirmed: SH 123 to Tokyo Haneda. Your e-ticket is attached.', date: at(1, 20), stack: 'plans',
      attachments: [{ index: 0, name: 'e-ticket.pdf', mime: 'application/pdf', size: 84213 }, { index: 1, name: 'boarding-pass.png', mime: 'image/png', size: 40960 }],
      suggestion: { kind: 'reservation', title: 'Flight SH123 to Tokyo Haneda', date: addKey(today, 9), start: 630, end: 690, location: 'SFO', uid: '', organizer: '' } }),
    mail({ account: 'mb-life', from: { name: 'City Power', address: 'billing@citypower.example' }, subject: 'Your electricity bill', text: 'Amount due $41.20. Payment is due on the 3rd of next month.', date: at(2, 6), stack: 'receipts', unread: false,
      attachments: [{ index: 0, name: 'bill-november.pdf', mime: 'application/pdf', size: 30122 }],
      suggestion: { kind: 'due', title: 'Your electricity bill', date: addKey(today, 9), start: null, end: null, location: '', uid: '', organizer: '' } }),
    mail({ account: 'mb-work', from: { name: 'GitHub', address: 'noreply@github.com' }, subject: '[timestack] New pull request #12', text: 'A new pull request was opened.', date: at(0, 6, 30), stack: 'updates' }),
    mail({ account: 'mb-life', from: { name: 'The Weekly Rust', address: 'news@weekly.example' }, subject: 'This week in Rust', text: 'Ten links you should read this week.', date: at(1, 9), stack: 'newsletters',
      unsubscribe: 'https://weekly.example/unsubscribe', images: true, html: '<table width="100%" cellpadding="0" cellspacing="0" bgcolor="#F4F1EA"><tr><td style="background-color:#1B3A5C;color:#FFFFFF;padding:20px 24px"><h2 style="margin:0;color:#FFFFFF">This week in Rust</h2></td></tr><tr><td style="padding:16px 24px;color:#333333"><p>Ten links you should read this week.</p><img src="https://weekly.example/banner.png" alt="Banner"></td></tr></table>' }),
    mail({ account: 'mb-work', from: { name: 'Kim Park', address: 'kim@contoso.com' }, subject: 'Q4 numbers', text: 'Numbers attached. Can you check slide 3 before Thursday?', date: at(0, 10, 5), needsReply: true,
      attachments: [{ index: 0, name: 'q4.xlsx', mime: 'application/vnd.ms-excel', size: 51200 }] }),
    mail({ account: 'mb-life', from: { name: 'Alex Rivera', address: 'alex.rivera@newmail.example' }, subject: 'Hello from the climbing club', text: 'Hi! I got your address from Sam. Want to join on Saturday?', date: at(0, 9, 30) }),
    mail({ account: 'mb-work', from: { name: 'Facilities', address: 'facilities@contoso.com' }, subject: 'Parking garage closed Monday', text: 'The garage is closed on Monday for cleaning.', date: at(4, 11), folder: 'f:Projects/Office', unread: false }),
    mail({ account: 'mb-work', from: { name: 'Ana', address: 'ana@contoso.com' }, to: [{ name: 'Jordan Blake', address: 'jordan@contoso.com' }], folder: 'sent', unread: false, subject: 'Venue for the team offsite', text: 'Jordan, can you look for a venue for the offsite in March? About 20 people, two days.', date: at(6, 11), thread: 'offsite', stack: 'people' }),
    mail({ account: 'mb-work', from: { name: 'Jordan Blake', address: 'jordan@contoso.com' }, to: [{ name: 'Ana', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Re: Venue for the team offsite', text: 'Sure. Lakeside Lodge or the Harbor Center, which do you prefer?', date: at(5, 11), thread: 'offsite', stack: 'people', html: gmailReply('Sure. Lakeside Lodge or the Harbor Center, which do you prefer?', 'Ana', 'Jordan, can you look for a venue for the offsite in March? About 20 people, two days.') }),
    mail({ account: 'mb-work', from: { name: 'Ana', address: 'ana@contoso.com' }, to: [{ name: 'Jordan Blake', address: 'jordan@contoso.com' }], folder: 'sent', unread: false, subject: 'Re: Venue for the team offsite', text: 'Lakeside Lodge, if it has a room for 20.', date: at(4, 11), thread: 'offsite', stack: 'people', html: gmailReply('Lakeside Lodge, if it has a room for 20.', 'Jordan Blake', 'Sure. Lakeside Lodge or the Harbor Center, which do you prefer?') }),
    mail({ account: 'mb-work', from: { name: 'Jordan Blake', address: 'jordan@contoso.com' }, to: [{ name: 'Ana', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Re: Venue for the team offsite', text: 'It does. March 12 and 13 are free there.', date: at(3, 11), thread: 'offsite', stack: 'people', html: gmailReply('It does. March 12 and 13 are free there.', 'Ana', 'Lakeside Lodge, if it has a room for 20.') }),
    mail({ account: 'mb-work', from: { name: 'Ana', address: 'ana@contoso.com' }, to: [{ name: 'Jordan Blake', address: 'jordan@contoso.com' }], folder: 'sent', unread: false, subject: 'Re: Venue for the team offsite', text: 'Great, please book those days.', date: at(2, 11), thread: 'offsite', stack: 'people', html: gmailReply('Great, please book those days.', 'Jordan Blake', 'It does. March 12 and 13 are free there.') }),
    mail({ account: 'mb-work', from: { name: 'Jordan Blake', address: 'jordan@contoso.com' }, to: [{ name: 'Ana', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Re: Venue for the team offsite', text: 'Booked for March 12 and 13. See you there.', date: at(1, 11), thread: 'offsite', stack: 'people', html: gmailReply('Booked for March 12 and 13. See you there.', 'Ana', 'Great, please book those days.') }),
    mail({ account: 'mb-work', from: { name: '', address: 'noreply-dmarc-support@google.com' }, to: [{ name: '', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Report domain: contoso.com Submitter: google.com Report-ID: 154413867', text: '', html: '', messageId: 'report-154413867@google.com', thread: 'report-154413867@google.com', date: at(2, 7, 59), stack: 'updates', attachments: [{ index: 0, name: 'google.com!contoso.com!1795651200!1795737599.zip', mime: 'application/zip', size: 717 }] }),
    mail({ account: 'mb-work', from: { name: '', address: 'noreply-dmarc-support@google.com' }, to: [{ name: '', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Report domain: contoso.com Submitter: google.com Report-ID: 154413867', text: '', html: '', messageId: 'report-154413867@google.com', thread: 'report-154413867@google.com', date: at(2, 7, 59), stack: 'updates', attachments: [{ index: 0, name: 'google.com!contoso.com!1795651200!1795737599.zip', mime: 'application/zip', size: 717 }] }),
    mail({ account: 'mb-work', from: { name: '', address: 'noreply-dmarc-support@google.com' }, to: [{ name: '', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: 'Report domain: contoso.com Submitter: google.com Report-ID: 154413867', text: '', html: '', messageId: 'report-154413867@google.com', thread: 'report-154413867@google.com', date: at(2, 7, 59), stack: 'updates', attachments: [{ index: 0, name: 'google.com!contoso.com!1795651200!1795737599.zip', mime: 'application/zip', size: 717 }] }),
    mail({ account: 'mb-work', from: { name: 'Priya Shah', address: 'priya@contoso.com' }, to: [{ name: 'Ana', address: 'ana@contoso.com' }], folder: 'archive', unread: false, subject: '...', text: '', html: '', snippet: 'Encrypted email', protection: 'encrypted', date: at(2, 15), thread: 'enc1', messageId: 'enc1@contoso.com',
      secret: { subject: 'Salary bands for next year', html: '<p>Hi Ana,</p><p>The new salary bands are in. Please keep them to yourself until Monday.</p><p>Priya</p>', text: 'Hi Ana, the new salary bands are in.' } }),
    // A draft started on another device: on the server, so it opens in Compose to finish here.
    mail({ account: 'mb-work', from: { name: 'Ana', address: 'ana@contoso.com' }, to: [{ name: 'Priya Shah', address: 'priya@contoso.com' }], cc: [{ name: 'Jordan Blake', address: 'jordan@contoso.com' }], folder: 'drafts', remote: 'Drafts\n7', unread: false,
      subject: 'Notes for the roadmap review', text: 'Priya,\n\nMy notes so far: the calendar sync first, then email.', date: at(0, 8, 10) }),
  ];
}
