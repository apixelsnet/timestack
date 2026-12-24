// Languages of the window. A text is written in US English in the code, inside tr() (or msg() where it is
// kept in data and translated where it shows), and that English is its key in each catalog:
// ui/src/locales/<language>.json; tr() and the rest are in lang.ts. Plurals use Intl.PluralRules. `npm run check` runs
// ui/scripts/i18n-check.mjs, which fails on a text missing from a catalog.
// Feature doc: docs/features/13-accessibility-and-language.md

import { msg, useSource, type Catalog, type Plural } from './lang';
export { tr, trn, msg, around, langNow, type Plural } from './lang';

/** A language of the window: its id (BCP 47), its own name, its English name, and its direction. */
export interface Language { id: string; name: string; english: string; rtl?: boolean; preview?: boolean }

/** English (United States) is the original; the others are drafts made with AI until a native speaker reviews them. */
export const LANGUAGES: Language[] = [
  { id: 'en-US', name: 'English (United States)', english: 'English (United States)' },
  { id: 'de', name: 'Deutsch', english: 'German', preview: true },
  { id: 'fr', name: 'Français', english: 'French', preview: true },
  { id: 'es', name: 'Español', english: 'Spanish', preview: true },
  { id: 'pt-BR', name: 'Português (Brasil)', english: 'Portuguese (Brazil)', preview: true },
  { id: 'it', name: 'Italiano', english: 'Italian', preview: true },
  { id: 'nl', name: 'Nederlands', english: 'Dutch', preview: true },
  { id: 'ja', name: '日本語', english: 'Japanese', preview: true },
  { id: 'ko', name: '한국어', english: 'Korean', preview: true },
  { id: 'zh-CN', name: '中文（简体）', english: 'Chinese (Simplified)', preview: true },
  { id: 'ar', name: 'العربية', english: 'Arabic', rtl: true, preview: true },
];

// vite.config.ts loads en-US.json as the list of its texts, and each other catalog as its translations in that order.
const texts = () => import('../locales/en-US.json').then((m) => m.default as unknown as string[]);
const catalogs = import.meta.glob<(string | Plural | null)[]>(['../locales/*.json', '!../locales/en-US.json'], { import: 'default' });

/** The catalog of a language: each English text with its translation. */
async function catalogOf(id: string): Promise<Catalog> {
  const load = catalogs[`../locales/${id}.json`];
  if (!load) return {};
  const [english, theirs] = await Promise.all([texts(), load()]);
  const out: Catalog = {};
  english.forEach((t, i) => {
    const translated = theirs[i];
    if (translated != null) out[t] = translated;
  });
  return out;
}

class I18n {
  /** The language showing. */
  lang = $state('en-US');
  catalog = $state<Catalog>({});
}
export const i18n = new I18n();
useSource(i18n);

/** The language a setting means: `system` is Windows' display language, if TimeStack has it. */
/** Windows' languages, most preferred first, as the program reads them; the browser's until it has answered. */
let windowsLanguages: readonly string[] = typeof navigator === 'undefined' ? [] : navigator.languages;
/** Uses the languages chosen in Windows for "Windows language" (an empty list keeps the browser's). */
export function useWindowsLanguages(list: readonly string[]) {
  if (list.length) windowsLanguages = list;
}

/** Chinese written in Traditional characters: zh-Hant, zh-TW, zh-HK, zh-MO and the tags under them. */
const TRADITIONAL = /^zh-(hant|tw|hk|mo)(-|$)/i;

export function resolveLanguage(setting: string, preferred: readonly string[] = windowsLanguages): string {
  if (setting !== 'system') return LANGUAGES.some((l) => l.id === setting) ? setting : 'en-US';
  for (const want of preferred) {
    const exact = LANGUAGES.find((l) => l.id.toLowerCase() === want.toLowerCase());
    if (exact) return exact.id;
    // Portuguese of Portugal reads the Brazilian text; English of anywhere reads US English. Traditional
    // Chinese (Taiwan, Hong Kong, Macao) does not read the Simplified text: it goes on to the next language.
    if (TRADITIONAL.test(want)) continue;
    const base = want.split('-')[0].toLowerCase();
    const near = LANGUAGES.find((l) => l.id.split('-')[0].toLowerCase() === base);
    if (near) return near.id;
  }
  return 'en-US';
}

export const languageOf = (id: string) => LANGUAGES.find((l) => l.id === id) ?? LANGUAGES[0];

/** Shows the window in a language: loads its catalog, then sets `lang` and `dir` on the page. */
export async function setLanguage(setting: string) {
  const id = resolveLanguage(setting);
  i18n.catalog = await catalogOf(id).catch(() => ({}));
  i18n.lang = id;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = id;
    document.documentElement.dir = languageOf(id).rtl ? 'rtl' : 'ltr';
  }
}

/** The notice of a translated language, in it; English beside it is NOTICE itself. */
export const NOTICE = msg('This translation was made with the help of AI and may contain mistakes. English (United States) is the original.');

/** The Translation problem form on GitHub, with the language and the page filled in. Nothing is sent from the app. */
export const reportUrl = (page: string) =>
  `https://github.com/apixelsnet/timestack/issues/new?template=6-translation.yml&language=${encodeURIComponent(`${languageOf(i18n.lang).english} (${i18n.lang})`)}&page=${encodeURIComponent(page)}`;
