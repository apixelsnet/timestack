// Why an email is in its stack, in a line the reader shows: the same rules as
// crates/timestack-mail/src/stacks.rs, and the person's own rules first.
// Feature doc: docs/features/16-mail-organizing.md
import type { MailRule, Message } from './types';

/** Words in an address that only machines send from (stacks.rs `ROBOT`). */
const ROBOT = ['noreply', 'no-reply', 'no_reply', 'donotreply', 'do-not-reply', 'do_not_reply', 'notifications@', 'notification@', 'alerts@', 'updates@', 'automation@', 'mailer-daemon'];
/** Tools that send notifications under the name of the person who acted (stacks.rs `TOOLS`). */
const TOOLS = ['jira', 'confluence', 'bitbucket', 'gitlab', 'asana', 'trello', 'notion', 'figma', 'linear', 'clickup'];

export const STACK_NAMES: Record<string, string> = { people: 'People', plans: 'Plans', updates: 'Updates', newsletters: 'Newsletters', receipts: 'Receipts' };

/** Whether an address only sends machine mail. */
export function robotSender(address: string): boolean {
  const a = address.trim().toLowerCase();
  return ROBOT.some((w) => a.includes(w)) || TOOLS.includes(a.split('@')[0]);
}

/** The person's rule that puts mail from this sender, or with this subject, in a stack: the last
 * that matches, as rules.rs `apply` lets it win. A rule that is off starts with `off:`. */
export function ruleFor(m: Message, rules: MailRule[]): MailRule | undefined {
  const hay = (r: MailRule) => (r.field === 'subject' ? m.subject : `${m.from.name} ${m.from.address}`).toLowerCase();
  return rules.filter((r) => r.then.startsWith('stack:') && !!r.contains.trim() && hay(r).includes(r.contains.trim().toLowerCase())).at(-1);
}

/** The rule that sends a sender's mail to People from now on. */
export const peopleRule = (m: Message): MailRule => ({ field: 'from', contains: m.from.address.toLowerCase(), then: 'stack:people', name: `${m.from.name || m.from.address} to People` });

/** "In Updates: sent by an automated sender." for an inbox email not in People; null otherwise. */
export function stackWhy(m: Message, rules: MailRule[]): string | null {
  if (m.folder !== 'inbox' || m.stack === 'people') return null;
  const where = `In ${STACK_NAMES[m.stack] ?? m.stack}`;
  const rule = ruleFor(m, rules);
  if (rule && rule.then === `stack:${m.stack}`) return `${where}: your rule “${rule.name || `${rule.field === 'from' ? 'From' : 'Subject'} contains ${rule.contains}`}” puts it here.`;
  switch (m.stack) {
    case 'plans': return `${where}: it is an invitation or a booking.`;
    case 'receipts': return `${where}: the subject mentions an order, a receipt or a delivery.`;
    case 'newsletters': return `${where}: it comes from a mailing list.`;
    case 'updates': return robotSender(m.from.address) ? `${where}: sent by an automated sender.` : `${where}: it reads like a notification${m.unsubscribe ? ' and has an unsubscribe link' : ''}.`;
    default: return `${where}.`;
  }
}
