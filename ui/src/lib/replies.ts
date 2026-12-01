// Automatic replies (docs/features/16-mail-organizing.md).
import { backend } from './backend';
import { app, settingsChanged, toast } from './state.svelte';

/** Changes them here, and at Gmail and Outlook, which reply on their own. */
export async function setReplies(patch: Partial<typeof app.settings.ooo>) {
  const o = { ...app.settings.ooo, ...patch };
  app.settings.ooo = o;
  settingsChanged();
  if (!app.accounts.some((a) => a.mail && (a.kind === 'google' || a.kind === 'microsoft'))) return;
  const problems = await backend.mailAutoReply(o.on, o.from, o.to, o.msg, []).catch((e) => [String(e)]);
  if (problems.length) toast(problems.join(' '));
}
