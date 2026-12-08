// What works and what does not, for the status marks in Settings and on the rail.
// Feature doc: docs/features/11-design.md (status marks)
import { app } from './state.svelte';
import type { Account, BackupStatus, Tone } from './types';
import { tr, trn } from './lang';

/** The AI provider, address and model now set; a check only counts for these. */
export function aiSig(): string {
  const s = app.settings, p = s.aiProvider;
  return `${p}|${s.aiUrl[p] ?? ''}|${s.aiModel[p] ?? ''}`;
}

/** The last Check connection for the provider, address and model now set, or null. */
export function aiConn() {
  const c = app.aiConn;
  return c && c.sig === aiSig() ? c : null;
}

/** An account's mark: a problem, syncing, not synced yet, or connected. */
export function accountTone(a: Account, syncing: boolean): [Tone, string] {
  if (syncing || a.syncing) return ['wait', tr('Syncing…')];
  if (a.error) return ['bad', tr('Problem')];
  if (a.renew) return ['wait', tr('Sign in again')];
  if (!a.synced) return ['wait', tr('Not synced yet')];
  return ['ok', tr('Connected')];
}

const DAY = 86_400_000;
/** The backup mark: no password, no backup, a backup older than the schedule allows, or backed up. */
export function backupTone(bk: BackupStatus, auto: boolean, every: string, now = Date.now()): [Tone, string] {
  if (!bk.hasPassword) return ['wait', tr('Not set up')];
  if (!bk.last) return ['wait', tr('No backup yet')];
  const limit = !auto ? 30 * DAY : every === 'weekly' ? 8 * DAY : 2 * DAY;
  return now - bk.last > limit ? ['wait', tr('Overdue')] : ['ok', tr('Backed up')];
}

/** Settings sections where something does not work, and why. Drives the red mark beside the section and on the rail. */
export function attention(): Record<string, string> {
  const out: Record<string, string> = {};
  const bad = app.accounts.filter((a) => a.error).length;
  const renew = app.accounts.filter((a) => !a.error && a.renew).length;
  const parts = [
    bad ? trn(bad, '{n} account has a problem', '{n} accounts have a problem') : '',
    renew ? trn(renew, '{n} account needs to be signed in again', '{n} accounts need to be signed in again') : '',
  ].filter(Boolean);
  if (parts.length) out.accounts = parts.join('; ');
  const c = aiConn();
  if (app.settings.aiOn && c && !c.ok) out.ai = tr('AI is not connected');
  return out;
}
