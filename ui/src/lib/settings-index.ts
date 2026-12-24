// Settings pages and the words "Find a setting" searches.
// Feature doc: docs/features/03-window-shell.md
import { msg, tr } from './i18n.svelte';

export const SECTION_GROUPS: [string, [string, string, string][]][] = [
  [msg('General'), [['general', msg('General'), 'sliders'], ['appearance', msg('Appearance'), 'palette'], ['access', msg('Accessibility'), 'eye'], ['lang', msg('Language and time'), 'globe'], ['keys', msg('Keyboard'), 'keyboard'], ['notifications', msg('Notifications'), 'bell'], ['progress', msg('Progress'), 'star'], ['privacy', msg('Privacy and security'), 'lock']]],
  [msg('Spaces and accounts'), [['spaces', msg('Spaces'), 'layers'], ['accounts', msg('Accounts'), 'person']]],
  [msg('Apps'), [['calset', msg('Calendar'), 'cal'], ['mailset', msg('Mail'), 'inbox'], ['ai', msg('AI'), 'spark']]],
  [msg('Data'), [['storage', msg('Storage'), 'disk'], ['backup', msg('Backup and restore'), 'backup'], ['import', msg('Import'), 'import']]],
  ['', [['about', msg('About'), 'info']]],
];
/** Pages opened from a page: that page, and their own name. */
export const SUBPAGES: Record<string, { parent: string; name: string }> = {
  'notice-mail': { parent: 'notifications', name: msg('Email by space') },
  'notice-sounds': { parent: 'notifications', name: msg('Sounds') },
  'mail-images': { parent: 'mailset', name: msg('Trusted senders') },
  'mail-searches': { parent: 'mailset', name: msg('Saved searches') },
  'mail-rules': { parent: 'mailset', name: msg('Rules') },
  'mail-names': { parent: 'mailset', name: msg('Names and signatures') },
  'mail-signature': { parent: 'mail-names', name: msg('Edit signature') },
  'mail-templates': { parent: 'mailset', name: msg('Templates') },
  'mail-encryption': { parent: 'mailset', name: msg('Encryption') },
  'cal-clocks': { parent: 'calset', name: msg('World clock') },
  'acct-calendars': { parent: 'accounts', name: msg('Calendars and spaces') },
  'acct-copies': { parent: 'accounts', name: msg('Copies in other calendars') },
  'backup-restore': { parent: 'backup', name: msg('Restore a backup') },
};
/** The name of every page; those opened from a page after the name of that one. */
export const SECTION_NAME: Record<string, string> = Object.fromEntries(SECTION_GROUPS.flatMap((g) => g[1].map((x) => [x[0], x[1]])));
for (const [id, p] of Object.entries(SUBPAGES)) SECTION_NAME[id] = `${SECTION_NAME[p.parent]} › ${p.name}`;
/** The name of a page in the language showing; those opened from a page after the name of that one. */
export function pageName(id: string): string {
  const p = SUBPAGES[id];
  return p ? `${pageName(p.parent)} › ${tr(p.name)}` : tr(SECTION_NAME[id] ?? id);
}

export const SET_INDEX: [string, string][] = [
  ['Start with Windows, startup, autostart', 'general'], ['When Windows starts, tray', 'general'], ['When you close the window, tray', 'general'], ['Keep the window ready', 'general'],
  ['Open on, start screen', 'general'], ['Show tips, hints, help', 'general'], ['Keyboard shortcuts, cheat sheet, ?', 'general'], ['Run setup again, first start, welcome', 'general'], ['Quick add space', 'general'], ['Jump list, taskbar', 'general'], ['Unread email on the icon, badge, taskbar', 'general'], ['Focus timer on the icon, taskbar progress', 'general'], ['Widgets card', 'general'],
  ['Theme, light or dark mode', 'appearance'], ['Black background, OLED', 'appearance'],['Accent color', 'appearance'], ['Density, compact', 'appearance'],
  ['Text size, zoom', 'access'], ['Reduce motion, animations', 'access'], ['Stronger borders, contrast', 'access'], ['Underline links', 'access'],
  ['Time format, 12-hour or 24-hour', 'lang'], ['Date format', 'lang'], ['Language', 'lang'],
  ['Keyboard shortcuts', 'keys'], ['Command palette shortcut, Ctrl+K', 'keys'], ['Quick add shortcut', 'keys'],
  ['App lock, Windows Hello, PIN, fingerprint', 'privacy'], ['Lock now', 'privacy'], ['Lock after, away', 'privacy'], ['Encryption, database', 'privacy'],
  ['Event reminders', 'notifications'], ['Reminder time', 'notifications'], ['Morning digest', 'notifications'], ['New email notifications, how often, combine', 'notifications'], ['Email notifications by space, people only', 'notice-mail'], ['Do not disturb hours, quiet hours', 'notifications'], ['Notification sounds on or off', 'notifications'], ['Sounds of notifications, custom sound, .wav file', 'notice-sounds'],
  ['Progress features, motivation', 'progress'], ['Rest days, streaks', 'progress'], ['Records, personal bests', 'progress'], ['Milestones, badges', 'progress'], ['Mosaic', 'progress'], ['Close the day, end of day', 'progress'], ['Celebrations', 'progress'], ['Companion, pet, cat, flower, owl, blob', 'progress'],
  ['Space colors', 'spaces'], ['Rename a space', 'spaces'], ['Add a space', 'spaces'], ['Delete a space', 'spaces'], ['Order of spaces', 'spaces'], ['Show other spaces as busy', 'spaces'],
  ['Add an account, Google, Microsoft, iCloud, IMAP', 'accounts'], ['Calendar spaces', 'acct-calendars'], ['Copies in other calendars, live sync, busy holds', 'acct-copies'],
  ['Week starts on, first day', 'calset'], ['Calendar view', 'calset'], ['Default event length', 'calset'], ['Second time zone', 'calset'], ['World clock, time zones', 'cal-clocks'], ['Travel time, leave', 'calset'], ['Time between events, buffer', 'calset'],
  ['Folder counts, unread and total, folder pane', 'mailset'], ['Saved searches, search words, from:, is:unread, in:', 'mail-searches'], ['Reading view, conversation, cards, chat', 'mailset'], ['Block remote images', 'mailset'], ['Trusted senders, always show images from a sender, allowed', 'mail-images'], ['Undo send', 'mailset'], ['Mail rules, filters', 'mail-rules'], ['Suggest how to begin', 'ai'], ['Your name, sender name', 'mail-names'], ['Signatures, header, footer, personal details, logo', 'mail-names'], ['Templates, saved replies, canned responses', 'mail-templates'], ['Encryption, OpenPGP, PGP, GnuPG, sign, keys', 'mail-encryption'], ['Remind me if no reply, follow up', 'mailset'], ['Mark as read', 'mailset'],
  ['AI features', 'ai'], ['AI provider, Claude, OpenAI, Gemini, Mistral', 'ai'], ['API key', 'ai'], ['AI model', 'ai'], ['Local model, Ollama, LM Studio', 'ai'], ['AI per space', 'ai'], ['Suggest as I write, autocomplete, Write with AI', 'ai'],
  ['Storage, database size', 'storage'], ['Offline mail, download older email, all mail', 'storage'], ['Attachments download', 'storage'],
  ['Backup', 'backup'], ['Restore a backup', 'backup-restore'], ['Export settings, import settings, new PC, another PC', 'backup'], ['Import, Outlook, Thunderbird, .ics', 'import'],
  ['Version', 'about'], ['Check for updates', 'about'], ['Microsoft Store', 'about'], ['Automatic updates', 'about'], ['Preview builds, beta', 'about'], ['Star on GitHub', 'about'], ['Donate, buy me a coffee, support', 'about'], ['Report a problem', 'about'], ['License', 'about'], ['Privacy policy', 'about'], ['Your data', 'about'], ['Reset settings', 'about'],
];

export const PROVIDERS = [
  { id: 'anthropic', name: 'Anthropic (Claude)', short: 'Claude', key: 'sk-ant-…', url: '', local: false },
  { id: 'openai', name: 'OpenAI', short: 'OpenAI', key: 'sk-…', url: '', local: false },
  { id: 'gemini', name: 'Google Gemini', short: 'Gemini', key: 'AIza…', url: '', local: false },
  { id: 'mistral', name: 'Mistral', short: 'Mistral', key: 'Mistral API key', url: '', local: false },
  { id: 'openrouter', name: 'OpenRouter (many models, one key)', short: 'OpenRouter', key: 'sk-or-…', url: '', local: false },
  { id: 'ollama', name: 'Ollama (on this PC)', short: 'Ollama', key: '', url: 'http://localhost:11434', local: true },
  { id: 'lmstudio', name: 'LM Studio (on this PC)', short: 'LM Studio', key: '', url: 'http://localhost:1234/v1', local: true },
  { id: 'custom', name: 'Other, OpenAI-compatible', short: 'Custom', key: 'API key, if needed', url: 'https://', local: false },
];

export const PALETTE = ['#C4314B', '#E3008C', '#881798', '#5C2E91', '#4F6BED', '#0F6CBD', '#038387', '#498205', '#C19C00', '#CA5010', '#986F0B', '#7A7574'];
export const REPO = 'https://github.com/apixelsnet/timestack';
/** The privacy policy on the website (docs/features/46-website.md). */
export const PRIVACY = 'https://timestack.apixels.net/privacy/';
/** TimeStack's page in the Microsoft Store, opened in the Store app. */
export const STORE = 'ms-windows-store://pdp/?ProductId=9N7JBBP5X65G';
export const SUPPORT = 'https://buymeacoffee.com/pixelsthecoder';
