// Shapes shared with the Rust side (serde camelCase). Feature doc: docs/features/03-window-shell.md

export type Nav = 'today' | 'calendar' | 'mail' | 'insights' | 'settings';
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
  series: string | null;
  remote: Remote | null;
}

export interface Remote { uid: string; href: string; etag: string; recurring: boolean }

export interface Contact { name: string; address: string }
export interface Attachment { index: number; name: string; mime: string; size: number }
export interface Suggestion { kind: 'invite' | 'reservation' | 'due'; title: string; date: string; start: number | null; end: number | null; location: string; uid: string; organizer: string }
export type Stack = 'people' | 'plans' | 'updates' | 'newsletters' | 'receipts';
export interface Message {
  id: string; account: string; folder: string; remote: string; thread: string; messageId: string;
  from: Contact; to: Contact[]; cc: Contact[]; subject: string; snippet: string; date: number;
  unread: boolean; starred: boolean; pinned: boolean; muted: boolean; stack: Stack; screened: boolean;
  snoozed: number | null; tasked: boolean; attachments: Attachment[]; unsubscribe: string | null; images: boolean;
  suggestion: Suggestion | null; needsReply: boolean; inReplyTo: string;
}
export interface MailQuery { folder: string; accounts: string[]; unread: boolean; starred: boolean; files: boolean; query: string; offset: number }
export interface MailBody { html: string; text: string; thread: Message[] }
export interface DraftIn { account: string; to: string; cc: string; subject: string; html: string; inReplyTo: string; sendAt: number | null; files: { name: string; mime: string; data: number[] }[]; calendar: string | null }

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
  mail: boolean;
  smtp: string;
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
}

export interface Habit { id: string; title: string; space: string; perWeek: number; minutes: number; done: string[] }
export interface Countdown { id: string; title: string; date: string; space: string }
export interface QuickAdd { title: string; date: string; start: number | null; minutes: number; space: string | null; task: boolean }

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
  accounts: Account[];
  providers: { google: boolean; microsoft: boolean };
  dbBytes: number;
  /** The database file is encrypted on disk. */
  encrypted: boolean;
  /** A portable copy, whose database is left unencrypted. */
  portable: boolean;
}

export interface LockStatus { locked: boolean; available: boolean }

export interface Keys { palette: string; quick: string; global: string }

export interface Settings {
  theme: 'system' | 'light' | 'dark';
  accent: string;
  density: 'comfortable' | 'compact';
  weekStart: number;
  h12: boolean;
  dateFmt: 'us' | 'iso' | 'eu';
  region: string;
  lang: string;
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
  mailNotify: Record<string, string>;
  blockImages: boolean;
  undoSecs: number;
  markRead: string;
  screener: boolean;
  autoSwitch: boolean;
  busyOthers: boolean;
  aiOn: boolean;
  aiProvider: string;
  aiModel: Record<string, string>;
  aiUrl: Record<string, string>;
  aiSpaces: Record<string, boolean>;
  aiPreview: boolean;
  aiSeen: string[];
  mcpOn: boolean;
  feeds: Record<string, string>;
  booking: { on: boolean; slug: string; title: string; minutes: number[]; space: string };
  updates: 'ask' | 'install' | 'off';
  beta: boolean;
  keys: Keys;
  jumplist: boolean;
  widgets: boolean;
  taskbarFocus: boolean;
  textSize: number;
  reduceMotion: boolean;
  strongBorders: boolean;
  underlineLinks: boolean;
  offlineMail: string;
  attDl: string;
  backupAuto: boolean;
  backupEvery: string;
  backupKeep: string;
  balTab: 'goals' | 'actual';
  focusMin: number;
  mailRules: MailRule[];
  ooo: { on: boolean; from: string; to: string; msg: string; mbs: Record<string, boolean> };
  sigs: Record<string, string>;
  mirrors: Mirror[];
  backupDir: string;
  /** The first-start setup was finished or skipped on this PC. */
  welcomed: boolean;
  /** Ask for Windows Hello before showing anything (docs/features/36-app-lock.md). */
  appLock: boolean;
  /** Lock after this many minutes without input; 0 only when the window opens or is hidden. */
  lockAfter: number;
}

export interface CloudStatus { url: string | null; email: string | null; last: number | null }
export interface CloudDevice { device: string; name: string; seen: number; me: boolean }
export interface AiFound { title: string; date: string; start: number | null; end: number | null; kind: 'event' | 'due' }
export type NoteLine = { kind: 'heading' | 'item'; text: string };
export interface UpdateOffer { version: string; notes: NoteLine[]; more: number; changelog: string | null }
export interface UpdateStatus { available: boolean; current: string; offer: UpdateOffer | null; checked: number | null }
export interface TbAccount { name: string; address: string; imap: string; smtp: string }
export interface TbProfile { name: string; accounts: TbAccount[]; folders: [string, string, number][] }
export interface BackupFile { path: string; name: string; bytes: number; at: number }
export interface BackupStatus { dir: string; hasPassword: boolean; last: number | null; files: BackupFile[] }

export interface Mirror { id: string; kind: 'live' | 'busy'; space: string; account: string; calendar: string; name: string }

export interface MailRule { field: 'from' | 'subject'; contains: string; then: string }

export const KEY_DEFAULTS: Keys = { palette: 'Ctrl+K', quick: 'N', global: 'Ctrl+Alt+Space' };

export function defaultSettings(): Settings {
  return {
    theme: 'system', accent: '', density: 'comfortable', weekStart: 1, h12: false, dateFmt: 'us', region: 'US', lang: 'en-US',
    startView: 'today', autostart: true, startMode: 'tray', onClose: 'tray', keepReady: false, qaSpace: 'active',
    calView: 'last', evLen: 30, tz2: '', remind: true, lead: 10, digest: true, digestAt: '07:30', quiet: true, quietFrom: 22,
    quietTo: 7, sound: true, mailNotify: {}, blockImages: true, undoSecs: 10, markRead: 'When opened', screener: true,
    autoSwitch: false, busyOthers: true, aiOn: false, aiProvider: 'anthropic', aiModel: { anthropic: 'claude-opus-5-5' },
    aiUrl: {}, aiSpaces: {}, aiPreview: true, aiSeen: [], mcpOn: false, feeds: {}, booking: { on: false, slug: '', title: 'Book a time with me', minutes: [30], space: 'work' }, updates: 'ask', beta: false, keys: { ...KEY_DEFAULTS }, jumplist: true,
    widgets: true, taskbarFocus: true, textSize: 100, reduceMotion: false, strongBorders: false, underlineLinks: false,
    offlineMail: '90', attDl: 'opened', backupAuto: true, backupEvery: 'daily', backupKeep: '30', balTab: 'goals', focusMin: 25,
    mailRules: [], ooo: { on: false, from: '', to: '', msg: 'I am away and will reply when I am back.', mbs: {} }, sigs: {}, mirrors: [], backupDir: '', welcomed: false, appLock: false, lockAfter: 15,
  };
}
