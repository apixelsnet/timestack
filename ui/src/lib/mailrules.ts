// Mail rules as Settings shows them; crates/timestack-mail/src/rules.rs applies them.
// Feature doc: docs/features/16-mail-organizing.md
import type { MailRule, Message } from './types';
import { msg, tr } from './lang';

const OFF = 'off:';
export const isOn = (r: MailRule) => !r.then.startsWith(OFF);
export const actionOf = (r: MailRule) => (isOn(r) ? r.then : r.then.slice(OFF.length));
export const setOn = (r: MailRule, on: boolean): MailRule => ({ ...r, then: on ? actionOf(r) : OFF + actionOf(r) });

export const CATEGORIES: [string, string][] = [['updates', msg('Updates')], ['newsletters', msg('Newsletters')], ['receipts', msg('Receipts')], ['people', msg('People')], ['plans', msg('Plans')]];
export const ACTIONS: [string, string][] = [['stack', msg('Move to a category')], ['archive', msg('Archive')], ['read', msg('Mark as read')], ['star', msg('Star')], ['mute', msg('Mute')], ['trash', msg('Delete')], ['spam', msg('Move to Spam')]];

export function actionText(r: MailRule): string {
  const a = actionOf(r);
  if (a.startsWith('stack:')) return tr('Move to {category}', { category: tr(CATEGORIES.find(([v]) => v === a.slice(6))?.[1] ?? a.slice(6)) });
  return tr(ACTIONS.find(([v]) => v === a)?.[1] ?? msg('Unknown action'));
}
export const whenText = (r: MailRule) => (r.field === 'subject' ? tr('Subject contains “{text}”', { text: r.contains }) : tr('Sender contains “{text}”', { text: r.contains }));
export const ruleName = (r: MailRule) => r.name?.trim() || whenText(r);
/** Whether a rule is for an email, as the app decides it. */
export function ruleMatches(field: MailRule['field'], contains: string, m: Pick<Message, 'from' | 'subject'>): boolean {
  const words = contains.trim().toLowerCase();
  return !!words && (field === 'subject' ? m.subject : `${m.from.name} ${m.from.address}`).toLowerCase().includes(words);
}
