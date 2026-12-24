// The window's only way to the data. In the app it is Rust (tauri.ts); in a
// browser (`npm run dev`, tests) it is the sample backend (sample.ts).
// Feature doc: docs/features/03-window-shell.md
import type { TaskbarBadge, FreeBusy, FolderCount, OwnFolder, OlderCost, OlderStatus, RemovedMail, FollowUp, KeyInfo, KeySource, OwnKey, Person, PersonSuggestion, AiDoKinds, AiDraft, AiFound, BackupStatus, TbProfile, UpdateOffer, UpdateStatus, Account, Bootstrap, Calendar, Countdown, DoneTask, DraftIn, OutboxItem, FocusRun, FocusSession, Habit, Item, MailBody, MailFilter, MailQuery, Marked, Message, Moved, QuickAdd, Settings, Space, LockStatus, SettingsImported, StartupStatus, NoticeKind, OwnSounds, Scope } from '../types';
import { tauriBackend } from './tauri';
import { sampleBackend } from './sample';

export interface Backend {
  readonly kind: 'app' | 'sample';
  bootstrap(): Promise<Bootstrap>;
  ready(): Promise<void>;
  /** The language the window shows, for the tray menu, notifications and the sign-in page. */
  languageShown(lang: string): Promise<void>;
  /** The languages chosen in Windows, most preferred first (BCP-47 tags). */
  windowsLanguages(): Promise<string[]>;
  /** What the app is doing while it opens the data; every other call waits for ready. */
  /** The accent color chosen in Windows, in its shades for light and dark; null where there is none. */
  windowsAccent(): Promise<{ light: string; dark: string } | null>;
  startupStatus(): Promise<StartupStatus>;
  itemsBetween(from: string, to: string): Promise<Item[]>;
  openTasks(): Promise<Item[]>;
  /** Saves an item; for one time of an event that repeats at Google or Microsoft, `scope` says whether every time changes. */
  saveItem(item: Item, scope?: Scope): Promise<Item>;
  /** Deletes an item; with `scope` 'all', every time of an event that repeats at Google or Microsoft. */
  deleteItem(id: string, scope?: Scope): Promise<void>;
  searchItems(query: string): Promise<Item[]>;
  parseQuick(text: string): Promise<QuickAdd>;
  quickAdd(text: string, space: string | null): Promise<Item>;
  newId(): Promise<string>;
  saveSpace(space: Space): Promise<void>;
  deleteSpace(id: string): Promise<void>;
  reorderSpaces(ids: string[]): Promise<void>;
  saveCalendar(calendar: Calendar): Promise<void>;
  saveSettings(settings: Settings): Promise<void>;
  resetSettings(): Promise<void>;
  saveHabit(habit: Habit): Promise<void>;
  deleteHabit(id: string): Promise<void>;
  saveCountdown(countdown: Countdown): Promise<void>;
  deleteCountdown(id: string): Promise<void>;
  /** Progress (docs/features/37-progress.md). */
  saveFocus(session: FocusSession): Promise<void>;
  /** Starts, pauses, lengthens or (null) clears the focus timer; the app ends it on time and records it. */
  saveFocusRun(run: FocusRun | null): Promise<void>;
  /** The focus timer reached its end and was recorded. */
  onFocusDone(handler: (session: FocusSession) => void): void;
  /** A break was started from a notification, and a break ended. */
  onFocusRun(on: { started: (run: FocusRun) => void; breakDone: () => void }): void;
  /** The unread count on the taskbar icon, or none. */
  taskbarBadge(badge: TaskbarBadge | null): Promise<void>;
  doneTasks(): Promise<DoneTask[]>;
  openLink(url: string): Promise<void>;
  openUrl(url: string): Promise<void>;
  openDataFolder(): Promise<void>;
  accounts(): Promise<Account[]>;
  addCalDav(url: string, user: string, password: string, space: string | null): Promise<Account>;
  addIcs(url: string, name: string, space: string | null): Promise<Account>;
  importIcs(text: string, space: string | null): Promise<number>;
  /** Removes an account. Its email is deleted from this PC in the background. */
  removeAccount(id: string): Promise<void>;
  /** The removed accounts with email on this PC. */
  mailRemoved(): Promise<RemovedMail[]>;
  /** Deletes the email of these removed accounts in the background. */
  mailRemovedDelete(accounts: string[]): Promise<void>;
  /** That email is being deleted, or none is left. */
  onRemoved(handler: () => void): void;
  syncNow(): Promise<string[]>;
  /** Syncs one account now, also one synced only when asked; its problem, if any. */
  syncOne(id: string): Promise<string | null>;
  /** Syncs an account every few minutes, or only when asked. */
  setManualSync(id: string, manual: boolean): Promise<void>;
  testReminder(): Promise<void>;
  ownSounds(): Promise<OwnSounds>;
  /** Keeps a copy of a sound file (base64) for a kind of notification; null removes it. */
  keepOwnSound(event: NoticeKind, data: string | null): Promise<void>;
  /** Shows a notification of a kind, to hear its sound. */
  testSound(event: NoticeKind): Promise<void>;
  signIn(provider: 'google' | 'microsoft', space: string | null): Promise<Account>;
  /** Signs an account in again, keeping it and its email; returns what is still missing, if anything. */
  signInAgain(id: string): Promise<string | null>;
  /** `login` is the sign-in name when it is not the address; empty otherwise. */
  addImap(name: string, address: string, login: string, password: string, imap: string, smtp: string, space: string | null, aliases: string): Promise<Account>;
  /** Other addresses a mailbox sends from, as typed or pasted: one per line, or separated by commas. */
  setAliases(id: string, text: string): Promise<Account>;
  mailList(q: MailQuery): Promise<Message[]>;
  /** Unread and total emails by account and list, for the folder pane. */
  mailFolderCounts(accounts: string[]): Promise<FolderCount[]>;
  /** Unread emails a saved search finds, up to 1,000. */
  mailUnreadCount(filter: Pick<MailFilter, 'accounts' | 'query' | 'spaceAccounts'>): Promise<number>;
  /** When guests are busy, `days` days from `from`, as the calendar's server shares it (docs/features/45-guests.md). */
  freeBusy(calendar: string, guests: string[], from: string, days: number): Promise<FreeBusy>;
  /** The folders of your own of these accounts, as their last sync found them. */
  mailFolders(accounts: string[]): Promise<OwnFolder[]>;
  mailFolderNew(account: string, name: string, parent: string | null): Promise<void>;
  mailFolderRename(account: string, folder: string, name: string): Promise<void>;
  /** Deletes a folder and those in it: on IMAP with their emails, Outlook moves them to Deleted Items, Gmail keeps them. */
  mailFolderDelete(account: string, folder: string): Promise<void>;
  /** The emails of Today's Email that needs you, at most three. */
  mailNeeds(accounts: string[]): Promise<Message[]>;
  mailBody(id: string): Promise<MailBody>;
  /** Returns the emails it moved, with their copies. A moved email can have another ID. */
  mailAction(ids: string[], action: string): Promise<Moved[]>;
  /** Moves emails back to the folders they were in (Undo). */
  mailMoveBack(moved: Moved[]): Promise<void>;
  /** Marks every unread email a list holds read, in the background, also beyond the pages shown (Mark all as read). */
  mailReadAll(filter: MailFilter): Promise<Marked>;
  /** Marks these emails read or unread, in the background. `copies`: with their other copies; not for Undo. */
  mailMark(ids: string[], read: boolean, copies: boolean): Promise<Marked>;
  /** How far marking emails is. */
  onMarking(handler: (done: number, total: number) => void): void;
  mailSend(draft: DraftIn): Promise<string>;
  mailUnsend(id: string): Promise<string | null>;
  /** Keeps an email being written in Drafts, on this PC (a new draft without `id`); returns its ID. */
  mailDraftSave(id: string | null, draft: DraftIn): Promise<string>;
  /** The composer's copy of a draft kept on this PC; null for any other email. */
  mailDraftOpen(id: string): Promise<string | null>;
  mailDraftDelete(id: string): Promise<void>;
  mailOutbox(): Promise<OutboxItem[]>;
  mailSendNow(id: string): Promise<boolean>;
  mailAttachment(id: string, index: number): Promise<void>;
  /** An image or PDF attachment to show in the window (docs/features/19-attachments.md); its type comes from its bytes. */
  mailAttachmentPreview(id: string, index: number): Promise<{ mime: string; data: string }>;
  mailToTask(id: string): Promise<Item>;
  mailInvite(id: string, answer: 'yes' | 'maybe' | 'no'): Promise<Item | null>;
  mailUnsubscribe(id: string): Promise<string>;
  mailAutoReply(on: boolean, from: string, to: string, message: string, accounts: string[]): Promise<string[]>;
  mirrorCalendar(account: string, name: string): Promise<string>;
  mirrorNow(): Promise<string[]>;
  exportIcs(space: string | null): Promise<string>;
  importTasks(account: string | null, token: string | null, space: string | null): Promise<{ added: number; skipped: number }>;
  /** Accounts whose tasks are kept in step with Google Tasks or Microsoft To Do. */
  taskSyncAccounts(): Promise<string[]>;
  /** Stops keeping an account's tasks in step; they stay here as they are. */
  stopTaskSync(id: string): Promise<void>;
  backupStatus(): Promise<BackupStatus>;
  backupNow(): Promise<string>;
  backupPassword(password: string): Promise<void>;
  backupRestore(path: string, password: string): Promise<{ spaces: number; items: number; others: number }>;
  mailStorage(): Promise<[number, number]>;
  mailFreeSpace(): Promise<number>;
  /** What downloading the older email of an offline period takes; asks every mailbox's server. */
  mailOlderCount(period: string): Promise<OlderCost[]>;
  /** Downloads the older email of these mailboxes, for the offline period saved before. */
  mailOlderStart(accounts: string[], period: string): Promise<void>;
  mailOlderStop(account: string): Promise<void>;
  mailOlderStatus(): Promise<OlderStatus[]>;
  onOlder(handler: () => void): void;
  importMail(account: string, files: [string, string][]): Promise<[number, number]>;
  importMailPath(account: string, path: string): Promise<[number, number]>;
  thunderbirdScan(): Promise<TbProfile[]>;
  updateStatus(): Promise<UpdateStatus>;
  updateCheck(): Promise<UpdateOffer | null>;
  updateInstall(): Promise<string>;
  onUpdate(handler: (offer: UpdateOffer) => void): void;
  aiKey(provider: string, key: string): Promise<void>;
  aiHasKey(provider: string): Promise<boolean>;
  aiCheck(): Promise<string>;
  aiPreview(kind: string, id: string | null, draft?: AiDraft, note?: string): Promise<string>;
  aiEmail(kind: 'summary' | 'reply' | 'dates', id: string, note?: string): Promise<string | AiFound[]>;
  aiPlans(question: string): Promise<string>;
  /** Write with AI (`write`: the text to put at the cursor) or a suggestion (`suggest`: the next words, or nothing). */
  aiDraft(kind: 'write' | 'suggest' | 'rewrite', draft: AiDraft): Promise<string>;
  /** Reply ideas, free times offered, quick add, triage, questions about mail, a day plan, event preparation, the weekly review. */
  aiDo<K extends keyof AiDoKinds>(kind: K, id: string | null, note: string): Promise<AiDoKinds[K]>;
  programPath(): Promise<string>;
  /** Writes the settings file to Downloads; returns its path. */
  exportSettings(): Promise<string>;
  /** Puts a settings file's settings and spaces in place; this PC's own stay. */
  importSettings(text: string): Promise<SettingsImported>;
  onMail(handler: (event: 'sent' | 'error', detail: string) => void): void;
  onCommand(handler: (command: string) => void): void;
  /** App lock (docs/features/36-app-lock.md). */
  lockStatus(): Promise<LockStatus>;
  lockNow(): Promise<boolean>;
  unlock(): Promise<boolean>;
  lockVerify(): Promise<boolean>;
  onLocked(handler: () => void): void;
  onDataChanged(handler: () => void): void;
  /** A sync ended with nothing new; only the accounts' status changed. */
  onAccountsChanged(handler: () => void): void;
  startCommand(): string | null;
  /** Contacts (docs/features/38-contacts.md). */
  peopleList(): Promise<Person[]>;
  personSave(person: Person): Promise<Person>;
  personDelete(id: string): Promise<void>;
  /** Reads a vCard file's text: [added, updated]. */
  peopleImport(text: string): Promise<[number, number]>;
  /** Syncs an account's contacts from now on, signing it in again first when needed; returns how many people are in step. */
  contactSyncStart(id: string): Promise<number>;
  /** Stops it; everyone stays here and there. */
  contactSyncStop(id: string): Promise<void>;
  /** Writes Contacts to a vCard file in Downloads; returns its path. */
  peopleExport(): Promise<string>;
  /** People for an address being typed: Contacts, then people from mail. */
  peopleSuggest(query: string): Promise<PersonSuggestion[]>;
  /** Emails waiting for a reply (docs/features/39-follow-ups.md). */
  followUps(): Promise<FollowUp[]>;
  followUpDone(id: string): Promise<void>;
  /** Encryption (docs/features/43-encrypted-email.md): your keys, never the private part. */
  pgpKeys(): Promise<OwnKey[]>;
  pgpCreate(address: string, name: string): Promise<OwnKey>;
  pgpImport(armored: string, passphrase: string): Promise<OwnKey>;
  /** Writes the private key, locked with the passphrase, to Downloads; returns its path. */
  pgpExport(id: string, passphrase: string): Promise<string>;
  pgpDelete(id: string): Promise<void>;
  pgpKeyInfo(armored: string): Promise<KeyInfo>;
  /** Whether the sender has a key, and where each recipient's key comes from. */
  pgpRecipients(sender: string, addresses: string[]): Promise<[boolean, [string, KeySource][]]>;
  /** The key an address sent along in its email (Autocrypt). */
  pgpAutocryptKey(address: string): Promise<string | null>;
}

const inApp = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
export const backend: Backend = inApp ? tauriBackend() : sampleBackend();
