// What's new: a few highlights of a release, shown once after an update and under About,
// each with Show me. Each title is the bold title of an entry in CHANGELOG.md, so the two stay
// in step (ui/e2e/find-features.spec.ts checks it).
// Feature doc: docs/features/30-packaging-and-updates.md
import { app, newMail, saveUi } from './state.svelte';
import { msg } from './i18n.svelte';

export interface Highlight { title: string; text: string; show: () => void }

const mail = () => { app.nav = 'mail'; saveUi(); };

/** Highlights by version (major.minor); the newest first. */
export const WHATS_NEW: { version: string; highlights: Highlight[] }[] = [
  {
    version: '1.2',
    highlights: [
      { title: msg('A colored folder pane in Mail.'), text: msg('Each folder has a color and shows unread and total. Ctrl+Shift+B folds the pane to icons.'), show: mail },
      { title: msg('Search words and saved searches in Mail.'), text: msg('Search with from:, has:file, is:unread or in:archive, and keep a search under Searches.'), show: mail },
      { title: msg('A person\'s email and files.'), text: msg('Click a sender’s name for their card, with recent email and files.'), show: () => { app.nav = 'contacts'; } },
      { title: msg('@mentions in a new email.'), text: msg('Type @ and a name to mention someone; they are added to To.'), show: () => newMail() },
      { title: msg('Keyboard shortcuts and tips.'), text: msg('Press ? to see the shortcuts of the page you are on.'), show: () => { app.dialog = { kind: 'shortcuts' }; } },
    ],
  },
];

/** Major and minor of a version: `1.2.0-beta.1` is `1.2`. */
export const minorOf = (v: string) => v.split(/[.+-]/).slice(0, 2).join('.');

/** The highlights of the version running, if it has some. */
export const highlightsOf = (version: string) => WHATS_NEW.find((w) => w.version === minorOf(version));
