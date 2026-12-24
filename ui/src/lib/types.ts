// Shapes shared with the Rust side (serde camelCase). Feature doc: docs/features/03-window-shell.md
import { msg } from './lang';

/** A status mark's state: works (green), waiting or needs a look (yellow), does not work (red), not known (gray), something new (accent). */
export type Tone = 'ok' | 'wait' | 'bad' | 'off' | 'new';
export type Nav = 'today' | 'calendar' | 'tasks' | 'mail' | 'contacts' | 'insights' | 'settings';
export type ItemKind = 'event' | 'task' | 'focus';
export type IconName = 'meet' | 'call' | 'fit' | 'food' | 'travel' | 'focus' | 'build' | 'game' | 'health' | 'home' | 'star' | 'task';
export const ICONS: IconName[] = ['meet', 'call', 'fit', 'food', 'travel', 'focus', 'build', 'game', 'health', 'home', 'star', 'task'];

export interface HourRange { from: number; to: number }
export type Schedule = (HourRange | null)[];

export interface Space {
  id: string;
  name: string;
  color: string;
  schedule: Schedule;
  hold: boolean;
  goalHours: number | null;
}

export interface Item {
  id: string;
  kind: ItemKind;
  title: string;
  calendar: string;
  space: string | null;
  date: string;
  endDate: string | null;
  start: number | null;
  end: number | null;
  icon: IconName;
  location: string;
  notes: string;
  tags: string[];
  done: boolean;
  estimate: number | null;
  fromEmail: boolean;
  updated: number;
  repeat: string | null;
  skip: string[];
  /** Days of a repeating item that are done; one time of it has `done` instead. */
  doneOn?: string[];
  series: string | null;
  remote: Remote | null;
  /** The habit it is a session of. */
  habit?: string | null;
  /** For a task kept in step with Google Tasks or Microsoft To Do: where it is there. */
  taskLink?: { account: string; list: string; id: string } | null;
  /** The online meeting's join link (docs/features/41-meeting-links-and-travel.md). */
  meeting?: string;
  /** A Google Meet or Teams link for the calendar to make when the event is saved there. */
  meetingNew?: 'meet' | 'teams' | null;
  /** Minutes to get there, kept free before the start. */
  travel?: number | null;
  /** When it reminds; none for the time in Settings. Kept on this PC. */
  remind?: Remind | null;
  /** The people invited, with their answers (docs/features/45-guests.md). */
  guests?: Guest[];
  /** Who invited you, when the event is someone else's; empty when it is yours. */
  organizer?: string;
}

/** Why a calendar cannot have guests; the app says the same when saving (docs/features/45-guests.md). */
/** A guest's answer as shown. */
export const ANSWERS: Record<Guest['answer'], string> = { none: msg('No answer yet'), accepted: msg('Accepted'), declined: msg('Declined'), maybe: msg('Maybe') };
export const NO_INVITES = msg('This calendar cannot send invitations. Use a Google, Outlook or Fastmail calendar.');
/** Someone invited to an event, and their answer. */
export interface Guest { address: string; name: string; answer: 'none' | 'accepted' | 'declined' | 'maybe' }
/** When guests are busy: start and end in Unix milliseconds; null when not shared. */
export interface FreeBusy { people: { address: string; busy: [number, number][] | null }[]; note: string | null }

export interface Remote { uid: string; href: string; etag: string; recurring: boolean; series?: string }
/** Which times of an event that repeats at Google or Microsoft a change is for. */
/** Which times of a repeating item a change or a deletion is for; the later ones only when it repeats in TimeStack. */
export type Scope = 'one' | 'following' | 'all';
/** When an item reminds: not at all, or so many minutes before it starts (one without a time: before 9:00 of its day). */
export type Remind = 'never' | { before: number };
/** A picture of the unread count for the taskbar icon. */
export interface TaskbarBadge { size: number; rgba: number[]; count: number }

export interface Contact { name: string; address: string }
export interface Attachment { index: number; name: string; mime: string; size: number }
export interface Suggestion { kind: 'invite' | 'reservation' | 'due'; title: string; date: string; start: number | null; end: number | null; location: string; uid: string; organizer: string }
export type Stack = 'people' | 'plans' | 'updates' | 'newsletters' | 'receipts';
export interface Message {
  id: string; account: string; folder: string; remote: string; thread: string; messageId: string;
  from: Contact; to: Contact[]; cc: Contact[]; subject: string; snippet: string; date: number;
  unread: boolean; starred: boolean; pinned: boolean; muted: boolean; stack: Stack;
  snoozed: number | null; tasked: boolean; attachments: Attachment[]; unsubscribe: string | null; images: boolean;
  suggestion: Suggestion | null; needsReply: boolean; inReplyTo: string;
  /** OpenPGP (docs/features/43-encrypted-email.md). */
  protection?: 'plain' | 'signed' | 'encrypted';
}
/** A page of a mail list: `limit` emails (at most 200; 200 when left out) from `offset`. */
export interface MailQuery extends MailFilter { unread: boolean; offset: number; limit?: number }
/** Which emails a list holds, read or not. `plan`: only those with a date found in them. */
export interface MailFilter { folder: string; accounts: string[]; starred: boolean; files: boolean; plan: boolean; query: string; spaceAccounts?: string[] | null }
/** A search kept under a name (Settings › Mail › Saved searches). */
export interface SavedSearch { id: string; name: string; query: string }
/** What marking emails read or unread did: how many of those asked for, every one changed (for Undo), and what failed. */
export interface Marked { emails: number; changed: string[]; failed: number; error: string | null }
/** An email that was moved: its ID before and now, and the folder it was in, for Undo. */
export interface Moved { was: string; id: string; from: string }
/** What downloading a mailbox's older email takes (docs/features/29-storage-backup-and-import.md). */
export interface OlderCost { account: string; name: string; address: string; available: boolean; emails: number; bytes: number; days: number; error: string | null }
/** How far a mailbox's download of older email is. */
export interface OlderStatus { account: string; name: string; state: 'waiting' | 'counting' | 'downloading' | 'tomorrow' | 'done'; done: number; total: number; failed: number; error: string | null }
/** A removed account with email on this PC. With `deleting` off, no one asked for it to be deleted. */
export interface RemovedMail { account: string; name: string; address: string; emails: number; deleting: boolean }
export interface MailBody { html: string; text: string; thread: Message[]; secure?: Opened | null }
/** A signature's result. */
export type SigState = { state: 'none' } | { state: 'verified'; fingerprint: string } | { state: 'unknown' } | { state: 'bad' };
/** An encrypted or signed email as opened. */
export interface Opened { encrypted: boolean; signature: SigState; subject: string | null; attachments: Attachment[]; error: string | null }
/** One of your OpenPGP keys; the private part never comes to the window. */
export interface OwnKey { id: string; address: string; fingerprint: string; created: number; public: string }
/** What a public key says about itself. */
export interface KeyInfo { fingerprint: string; users: string[]; addresses: string[] }
/** Where a recipient's key comes from. */
export type KeySource = 'contact' | 'own' | 'autocrypt' | 'none';
/** A person in Contacts (docs/features/38-contacts.md). `birthday`: YYYY-MM-DD, or --MM-DD without a year. */
export interface Person { id: string; name: string; emails: string[]; phones: string[]; company: string; title: string; birthday: string | null; address: string; links: string[]; notes: string; favorite: boolean; key: string; updated: number;
  /** The account whose address book they are in; `id` is theirs there, empty until they are added. */
  link?: { account: string; id: string } }
/** Someone to write to, from Contacts or from mail. */
export interface PersonSuggestion { name: string; address: string; person: string | null }
/** An email waiting for a reply (docs/features/39-follow-ups.md). */
export interface FollowUp { id: string; account: string; messageId: string; subject: string; to: string[]; sent: number; due: number; state: 'waiting' | 'due' | 'replied' | 'done'; notified: boolean }
/** A saved reply (docs/features/40-templates-and-signatures.md): plain text with {placeholders}. */
export interface Template { id: string; name: string; subject: string; body: string }
/** A signature with your details, and the header and footer that go with it. */
export interface SigProfile {
  id: string; name: string;
  fullName: string; pronouns: string; title: string; department: string; company: string;
  phone: string; mobile: string; email: string; website: string; address: string;
  links: { label: string; url: string }[];
  layout: 'plain' | 'line' | 'card' | 'custom';
  /** For the Custom layout: text with {placeholders}. */
  custom: string;
  color: string;
  /** A small picture, as a data: link (PNG, JPEG, GIF or WebP, at most 48 KB). */
  logo: string;
  /** "-- " before the signature, as plain-text mail readers expect. */
  dashes: boolean;
  /** Text above your message. */
  header: string;
  /** Text below the signature, such as a notice. */
  footer: string;
  /** Also in replies and forwards. */
  inReplies: boolean;
  /** Header and footer also in replies and forwards. */
  edgesInReplies: boolean;
}
/** A clock on Today and in the calendar (docs/features/42-world-clock.md). */
export interface Clock { zone: string; label: string }
/** `from`: one of the account's addresses; empty or missing for its own. */
/** An email being written, for Write with AI and suggestions: the text around the cursor. */
export interface AiDraft { account: string; to: string; subject: string; before: string; after: string; instruction: string; selection?: string }
/** An email an AI answer names. */
export interface AiSource { id: string; subject: string; from: string; date: number }
/** An answer with the emails it used. */
export interface AiAnswer { answer: string; sources: AiSource[] }
/** Reply ideas for an email, and whether it asks to find a time. */
export interface AiQuick { replies: string[]; meeting: boolean }
/** An event or task read from plain words. */
export interface AiEvent { title: string; date: string; start: number | null; end: number | null; endDate: string | null; location: string; repeat: string | null; task: boolean }
/** What an unread email needs. */
export interface AiMark { id: string; need: 'reply' | 'act' | 'read' | 'skip'; why: string }
/** A task placed in today's free time. */
export interface AiPlanned { id: string; title: string; start: number; end: number }
/** Requests of aiDo and what each returns. */
export interface AiDoKinds { quick: AiQuick; slots: string; quickadd: AiEvent; triage: AiMark[]; askmail: AiAnswer; plan: AiPlanned[]; habit: AiHabit; prep: AiAnswer; review: string }
export interface DraftIn { account: string; from?: string; fromName?: string; to: string; cc: string; subject: string; html: string; inReplyTo: string; sendAt: number | null; files: { name: string; mime: string; data: number[] }[]; calendar: string | null; encrypt?: boolean; sign?: boolean; followUp?: number | null; /** A draft from the server this one takes the place of (opened here to finish). */ replaces?: string }

/** An email waiting in the outbox: during the Undo time, scheduled, or failed and tried again each minute. */
/** Unread and total emails of one account's list (`inbox`, `stack:<name>`, `starred`, or a folder). */
export interface FolderCount { account: string; folder: string; unread: number; total: number }
/** A folder of your own: an IMAP folder, a Gmail label or an Outlook folder. Its id is `f:` and its place on the server. */
export interface OwnFolder { account: string; id: string; name: string; parent: string | null; depth: number }
export interface OutboxItem { id: string; account: string; sendAt: number; sender: string; recipients: string[]; draft: string; error: string | null }

export type AccountKind = 'caldav' | 'ics' | 'google' | 'microsoft' | 'imap';
export interface Account {
  id: string;
  kind: AccountKind;
  name: string;
  url: string;
  user: string;
  space: string | null;
  synced: number;
  error: string | null;
  /** Being synced now (from the app; never stored). */
  syncing?: boolean;
  mail: boolean;
  smtp: string;
  /** IMAP: the sign-in name when it is not the email address. */
  login?: string;
  /** IMAP: other addresses this mailbox sends from. */
  aliases?: string[];
  /** Synced only when asked, not every few minutes. */
  manual?: boolean;
  /** Its contacts are synced (from the app). */
  contacts?: boolean;
  /** Must be signed in again (from the app; of this PC): `tasks` when its sign-in only reads tasks that are kept in step,
   *  `contacts` when its contacts are synced and its sign-in does not allow them. */
  renew?: 'tasks' | 'contacts';
}

export interface Calendar {
  id: string;
  name: string;
  source: 'local' | 'google' | 'microsoft' | 'caldav' | 'ics';
  account: string;
  color: string | null;
  space: string | null;
  visible: boolean;
  readOnly: boolean;
  remote: string;
  /** Its server sends invitations to guests (docs/features/45-guests.md). */
  invites?: boolean;
}

/** The time of day a habit is for (docs/features/23-habits.md). */
export type HabitPart = 'any' | 'morning' | 'afternoon' | 'evening';
export interface Habit { id: string; title: string; space: string; perWeek: number; minutes: number; done: string[]; part?: HabitPart }
/** The times AI chose for a habit, by their place in the ones it was given, and why. */
export interface AiHabit { pick: number[]; why: string }
export interface Countdown { id: string; title: string; date: string; space: string }
/** One run of the focus timer (docs/features/37-progress.md). `start` is null for minutes carried over from the old day totals. */
export interface FocusSession { id: string; date: string; start: number | null; minutes: number; label: string; space: string | null; finished: boolean }
/** The focus timer that is running, or paused with `pausedLeft` seconds left (docs/features/22-focus-timer.md). `endsAt` is in Unix ms, `total` in seconds. */
export interface FocusRun { id: string; date: string; start: number | null; total: number; endsAt: number; pausedLeft: number | null; label: string; space: string | null; /** A break: not recorded. */ rest?: boolean }
/** A checked-off task, as progress counts it. */
export interface DoneTask { date: string; space: string | null; calendar: string }
export interface QuickAdd { title: string; date: string; start: number | null; minutes: number; space: string | null; task: boolean; /** An RRULE value. */ repeat: string | null }

export interface Bootstrap {
  version: string;
  dataDir: string;
  device: string;
  today: string;
  settings: Partial<Settings>;
  spaces: Space[];
  calendars: Calendar[];
  habits: Habit[];
  countdowns: Countdown[];
  focus: FocusSession[];
  /** The focus timer that is running or paused. */
  focusRun: FocusRun | null;
  accounts: Account[];
  providers: { google: boolean; microsoft: boolean };
  dbBytes: number;
  /** The database file is encrypted on disk. */
  encrypted: boolean;
  /** A portable copy, whose database is left unencrypted. */
  portable: boolean;
  /** The Microsoft Store copy, which the Store updates. */
  store: boolean;
  /** The Store copy on Windows 11, whose Widgets board can show its card (Windows 10 has none). */
  widgets: boolean;
}

export interface LockStatus { locked: boolean; available: boolean }

/** What the app is doing while it opens the data (crates/timestack/src/startup.rs). */
export type StartupStatus =
  | { state: 'opening' }
  | { state: 'upgrading'; done: number; total: number }
  | { state: 'indexing' }
  | { state: 'compacting' }
  | { state: 'ready' }
  | { state: 'failed'; message: string };

export interface Keys { palette: string; quick: string; global: string }

export interface Settings {
  theme: 'system' | 'light' | 'dark';
  /** Pure black panes whenever the dark theme shows, for OLED screens. */
  black: boolean;
  /** A color such as #C4314B, `windows` for the accent color of Windows, or empty for Windows blue. */
  accent: string;
  density: 'comfortable' | 'compact';
  weekStart: number;
  h12: boolean;
  dateFmt: 'us' | 'iso' | 'eu';
  /** The window's language: `system` (Windows' display language, when TimeStack has it) or an id of LANGUAGES (docs/features/13-accessibility-and-language.md). */
  lang: string;
  /** Translated languages whose notice was shown once. */
  langNoticeSeen: string[];
  startView: Nav;
  autostart: boolean;
  startMode: 'tray' | 'open';
  onClose: 'tray' | 'quit';
  keepReady: boolean;
  qaSpace: string;
  calView: 'last' | 'day' | 'week' | 'month' | 'agenda';
  evLen: number;
  tz2: string;
  remind: boolean;
  lead: number;
  digest: boolean;
  digestAt: string;
  quiet: boolean;
  quietFrom: number;
  quietTo: number;
  sound: boolean;
  /** The sound of each kind of notification; Windows' own for those not here. */
  sounds: Partial<Record<NoticeKind, string>>;
  /** The names of the sound files chosen. */
  soundNames: Partial<Record<NoticeKind, string>>;
  /** At least this many minutes between two notifications of new email; 0 as it arrives. */
  mailEvery: number;
  /** By space: 'All email', 'Important people only' or 'Off'. */
  mailNotify: Record<string, string>;
  blockImages: boolean;
  /** Senders whose remote images always show while images are blocked (lowercase addresses). */
  imagesFrom: string[];
  /** Counts in the folder pane: unread and total ("14 / 41"), or unread only. */
  folderCounts: 'both' | 'unread';
  /** The note on what an @mention does was shown. */
  mentionSeen: boolean;
  /** Saved searches, in the folder pane's order. */
  savedSearches: SavedSearch[];
  /** Lists pinned to the top of the folder pane: a list (`inbox`, `stack:people`, `archive`), or `<account>|<folder>`. */
  mailFavorites: string[];
  /** Sections of the folder pane opened or folded by the person: `favorites`, `space`, `acct:<id>`. */
  mailPane: Record<string, boolean>;
  /** The folder pane folded to icons (Ctrl+Shift+B); it also folds by itself in a window under 1000 px. */
  mailPaneNarrow: boolean;
  /** First-visit hints, one per page (docs/features/03-window-shell.md). */
  showTips: boolean;
  /** Hints already closed, by id. */
  tipsSeen: string[];
  /** The version whose What's new was shown (major.minor); empty before the first. */
  whatsNewSeen: string;
  /** How an email and its conversation show: stacked on one page (the default), as cards, or as chat bubbles. */
  mailView: 'stacked' | 'cards' | 'chat';
  undoSecs: number;
  markRead: string;
  busyOthers: boolean;
  aiOn: boolean;
  aiProvider: string;
  aiModel: Record<string, string>;
  aiUrl: Record<string, string>;
  aiSpaces: Record<string, boolean>;
  aiPreview: boolean;
  /** Suggestions while writing an email (Settings › AI › Suggest as I write). */
  aiSuggest: boolean;
  /** An opening in gray in an empty email, and the first reply idea in an empty quick reply. */
  aiOpening: boolean;
  aiSeen: string[];
  mcpOn: boolean;
  updates: 'ask' | 'install' | 'off';
  beta: boolean;
  keys: Keys;
  jumplist: boolean;
  widgets: boolean;
  taskbarFocus: boolean;
  taskbarBadge: boolean;
  textSize: number;
  reduceMotion: boolean;
  strongBorders: boolean;
  underlineLinks: boolean;
  offlineMail: string;
  attDl: string;
  backupAuto: boolean;
  backupEvery: string;
  backupKeep: string;
  focusMin: number;
  mailRules: MailRule[];
  ooo: { on: boolean; from: string; to: string; msg: string; mbs: Record<string, boolean> };
  sigs: Record<string, string>;
  /** The name shown with each mailbox's address on email you send, by account ID. */
  senderNames: Record<string, string>;
  mirrors: Mirror[];
  backupDir: string;
  /** The first-start setup was finished or skipped on this PC. */
  welcomed: boolean;
  /** Ask for Windows Hello before showing anything (docs/features/36-app-lock.md). */
  appLock: boolean;
  /** Lock after this many minutes without input; 0 only when the window opens or is hidden. */
  lockAfter: number;
  /** Progress features (docs/features/37-progress.md). Off hides all of them and keeps streaks strict. */
  progress: boolean;
  /** Records and milestones, on Insights and as a toast when one is set. */
  records: boolean;
  /** Missed days a month that keep a daily streak going (also one week off in four for weekly ones); 0 is strict. */
  restDays: number;
  /** When Today offers to close the day, as HH:MM; empty for never. */
  dayClose: string;
  /** The mosaic on Insights. */
  mosaic: boolean;
  /** A short message when the day, a habit's week or the inbox is done. */
  celebrate: boolean;
  /** Milestones already announced; null until the first look, which announces none. */
  milestonesSeen: string[] | null;
  /** The pixel companion on Today, or off. */
  companion: 'off' | 'cat' | 'sprout' | 'blob' | 'owl';
  /** Also show the companion beside the focus timer in the title bar. */
  companionBar: boolean;
  /** Saved replies (docs/features/40-templates-and-signatures.md). */
  templates: Template[];
  /** Signatures with your details, header and footer. */
  sigProfiles: SigProfile[];
  /** Which signature each address uses, for new email and for replies; '' for none. */
  sigUse: Record<string, { fresh: string; reply: string }>;
  /** Encrypted email: put "..." as the outer subject (docs/features/43-encrypted-email.md). */
  pgpHideSubject: boolean;
  /** Send your public key along (Autocrypt) when you have one. */
  pgpAutocrypt: boolean;
  /** Sign email by default when you have a key. */
  pgpSign: boolean;
  /** Encrypt by default when every recipient has a key. */
  pgpAuto: boolean;
  /** Remind me if no reply: the days a new email starts with; 0 for off. */
  followUpDays: number;
  /** World clocks on Today (docs/features/42-world-clock.md). */
  clocks: Clock[];
  /** Travel minutes a new event with a place starts with; 0 for none. */
  travelDefault: number;
  /** Minutes kept free after each event when finding free time. */
  bufferMin: number;
}

export interface AiFound { title: string; date: string; start: number | null; end: number | null; kind: 'event' | 'due' }
export type NoteLine = { kind: 'heading' | 'item'; text: string };
export interface UpdateOffer { version: string; notes: NoteLine[]; more: number; changelog: string | null }
export interface UpdateStatus { available: boolean; current: string; offer: UpdateOffer | null; checked: number | null }
export interface TbAccount { name: string; address: string; imap: string; smtp: string }
export interface TbProfile { name: string; accounts: TbAccount[]; folders: [string, string, number][] }
export interface BackupFile { path: string; name: string; bytes: number; at: number }
export interface BackupStatus { dir: string; hasPassword: boolean; last: number | null; files: BackupFile[] }

export interface Mirror { id: string; kind: 'live' | 'busy'; space: string; account: string; calendar: string; name: string }

/** A kind of notification with a sound of its own. */
export type NoticeKind = 'reminder' | 'mail' | 'followUp' | 'digest' | 'update';
/** Whether sound files can be chosen on this PC, and the kinds of notification that have one. */
export interface OwnSounds { can: boolean; kept: NoticeKind[] }

/** A mail rule. While it is off, `then` starts with `off:`, which older versions do nothing for either. */
export interface MailRule { field: 'from' | 'subject'; contains: string; then: string; name?: string }

export const KEY_DEFAULTS: Keys = { palette: 'Ctrl+K', quick: 'N', global: 'Ctrl+Alt+Space' };

export function defaultSettings(): Settings {
  return {
    theme: 'system', black: false, accent: '', density: 'comfortable', weekStart: 1, h12: false, dateFmt: 'us', lang: 'system', langNoticeSeen: [],
    startView: 'today', autostart: true, startMode: 'tray', onClose: 'tray', keepReady: false, qaSpace: 'active',
    calView: 'last', evLen: 30, tz2: '', remind: true, lead: 10, digest: true, digestAt: '07:30', quiet: true, quietFrom: 22,
    quietTo: 7, sound: true, sounds: {}, soundNames: {}, mailEvery: 5, mailNotify: {}, blockImages: true, imagesFrom: [], folderCounts: 'both', mentionSeen: false, mailPaneNarrow: false, showTips: true, tipsSeen: [], whatsNewSeen: '', savedSearches: [], mailFavorites: [], mailPane: {}, mailView: 'stacked', undoSecs: 10, markRead: 'When opened',
    busyOthers: true, aiOn: false, aiProvider: 'anthropic', aiModel: { anthropic: 'claude-opus-5-5' },
    aiUrl: {}, aiSpaces: {}, aiPreview: true, aiSuggest: false, aiOpening: true, aiSeen: [], mcpOn: false, updates: 'ask', beta: false, keys: { ...KEY_DEFAULTS }, jumplist: true,
    widgets: true, taskbarFocus: true, taskbarBadge: true, textSize: 100, reduceMotion: false, strongBorders: false, underlineLinks: false,
    offlineMail: '90', attDl: 'opened', backupAuto: true, backupEvery: 'daily', backupKeep: '30', focusMin: 25,
    mailRules: [], ooo: { on: false, from: '', to: '', msg: 'I am away and will reply when I am back.', mbs: {} }, sigs: {}, senderNames: {}, mirrors: [], backupDir: '', welcomed: false, appLock: false, lockAfter: 15,
    progress: true, records: true, restDays: 2, dayClose: '18:00', mosaic: true, celebrate: true, milestonesSeen: null, companion: 'off', companionBar: true,
    templates: [], sigProfiles: [], sigUse: {}, pgpHideSubject: true, pgpAutocrypt: true, pgpSign: false, pgpAuto: false, followUpDays: 0, clocks: [], travelDefault: 0, bufferMin: 0,
  };
}

/** What Import settings brought in. */
export interface SettingsImported { settings: number; spaces: number }
