// What's new: a few highlights of a release, shown once after an update and under About,
// each with Show me. Each title is the bold title of an entry in CHANGELOG.md, so the two stay
// in step (ui/e2e/find-features.spec.ts checks it).
// Feature doc: docs/features/30-packaging-and-updates.md
import { app, saveUi } from './state.svelte';
import { msg } from './i18n.svelte';

/** A highlight: its icon (lib/icons), its folder color token (--f-*), and the key or words to try, if any. */
export interface Highlight { title: string; text: string; icon: string; color: string; key?: string; show: () => void }

const mail = () => { app.nav = 'mail'; saveUi(); };

/** Highlights by version (major.minor); the newest first. */
export const WHATS_NEW: { version: string; highlights: Highlight[] }[] = [
  {
    version: '1.2',
    highlights: [
      { title: msg('Tasks have a page.'), text: msg('Every open task by when it is due, with those overdue first, and a box to add one in plain words.'), icon: 'tasks', color: '--f-sched', show: () => { app.nav = 'tasks'; saveUi(); } },
      { title: msg('A colored folder pane in Mail.'), text: msg('Each folder has a color and shows unread and total. Ctrl+Shift+B folds the pane to icons.'), icon: 'folder', color: '--f-inbox', key: 'Ctrl+Shift+B', show: mail },
      { title: msg('Search words and saved searches in Mail.'), text: msg('Search with from:, has:file, is:unread or in:archive, and keep a search under Searches.'), icon: 'search', color: '--f-snooze', key: 'from: has:file', show: mail },
      { title: msg('Contacts in step with your accounts.'), text: msg('Sync contacts with Google, Outlook or iCloud. Turn it on in the menu of an account.'), icon: 'people', color: '--f-draft', show: () => { app.nav = 'settings'; app.section = 'accounts'; app.setq = ''; saveUi(); } },
      { title: msg('Trends in Insights.'), text: msg('See your time, focus, tasks and habits over the last 4, 8 or 12 weeks.'), icon: 'chart', color: '--f-arch', show: () => { app.nav = 'insights'; saveUi(); } },
      { title: msg('Keyboard shortcuts and tips.'), text: msg('Press ? to see the shortcuts of the page you are on.'), icon: 'keyboard', color: '--f-sent', key: '?', show: () => { app.dialog = { kind: 'shortcuts' }; } },
    ],
  },
];

/** Major and minor of a version: `1.2.0-beta.1` is `1.2`. */
export const minorOf = (v: string) => v.split(/[.+-]/).slice(0, 2).join('.');

/** The highlights of the version running, if it has some. */
export const highlightsOf = (version: string) => WHATS_NEW.find((w) => w.version === minorOf(version));
