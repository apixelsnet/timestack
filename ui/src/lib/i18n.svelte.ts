// Languages of the window. A text is written in US English in the code, inside tr() (or msg() where it is
// kept in data and translated where it shows), and that English is its key in each catalog:
// ui/src/locales/<language>.json. Plurals use Intl.PluralRules. `npm run check` runs
// ui/scripts/i18n-check.mjs, which fails on a text missing from a catalog.
// Feature doc: docs/features/13-accessibility-and-language.md

/** A language of the window: its id (BCP 47), its own name, its English name, and its direction. */
export interface Language { id: string; name: string; english: string; rtl?: boolean; preview?: boolean }

/** English (United States) is the original; the others are drafts made with AI until a native speaker reviews them. */
export const LANGUAGES: Language[] = [
  { id: 'en-US', name: 'English (United States)', english: 'English (United States)' },
  { id: 'de', name: 'Deutsch', english: 'German', preview: true },
  { id: 'fr', name: 'Français', english: 'French', preview: true },
  { id: 'es', name: 'Español', english: 'Spanish', preview: true },
  { id: 'pt-BR', name: 'Português (Brasil)', english: 'Portuguese (Brazil)', preview: true },
  { id: 'ja', name: '日本語', english: 'Japanese', preview: true },
  { id: 'ar', name: 'العربية', english: 'Arabic', rtl: true, preview: true },
];

/** The forms of a plural, by Intl.PluralRules category; `other` is always there. */
export type Plural = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };
type Catalog = Record<string, string | Plural>;

const catalogs = import.meta.glob<Catalog>('../locales/*.json', { import: 'default' });

class I18n {
  /** The language showing. */
  lang = $state('en-US');
  catalog = $state<Catalog>({});
}
export const i18n = new I18n();

/** The language a setting means: `system` is Windows' display language, if TimeStack has it. */
export function resolveLanguage(setting: string, preferred: readonly string[] = typeof navigator === 'undefined' ? [] : navigator.languages): string {
  if (setting !== 'system') return LANGUAGES.some((l) => l.id === setting) ? setting : 'en-US';
  for (const want of preferred) {
    const exact = LANGUAGES.find((l) => l.id.toLowerCase() === want.toLowerCase());
    if (exact) return exact.id;
    // Portuguese of Portugal reads the Brazilian text; English of anywhere reads US English.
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
  const load = catalogs[`../locales/${id}.json`];
  const catalog: Catalog = id === 'en-US' || !load ? {} : await load().catch(() => ({}));
  i18n.catalog = catalog;
  i18n.lang = id;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = id;
    document.documentElement.dir = languageOf(id).rtl ? 'rtl' : 'ltr';
  }
}

/** Fills `{name}` places; numbers are written as the language writes them. */
const fill = (text: string, vars?: Record<string, string | number>) =>
  vars ? text.replace(/\{(\w+)\}/g, (all, k: string) => (k in vars ? (typeof vars[k] === 'number' ? (vars[k] as number).toLocaleString(i18n.lang) : String(vars[k])) : all)) : text;

/** A text in the language showing, with `{name}` places filled in. */
export function tr(text: string, vars?: Record<string, string | number>): string {
  const found = i18n.catalog[text];
  return fill(typeof found === 'string' ? found : text, vars);
}

/** A text with a number: `one` for 1 in English, `other` for the rest; `{n}` is the number. */
export function trn(n: number, one: string, other: string, vars?: Record<string, string | number>): string {
  const found = i18n.catalog[other];
  const all = { ...vars, n };
  if (found && typeof found === 'object') return fill(found[new Intl.PluralRules(i18n.lang).select(n)] ?? found.other, all);
  return fill(n === 1 ? one : other, all);
}

/** The notice of a translated language, in it; English beside it is NOTICE itself. */
export const NOTICE = msg('This translation was made with the help of AI and may contain mistakes. English (United States) is the original.');

/** The Translation problem form on GitHub, with the language and the page filled in. Nothing is sent from the app. */
export const reportUrl = (page: string) =>
  `https://github.com/apixelsnet/timestack/issues/new?template=6-translation.yml&language=${encodeURIComponent(`${languageOf(i18n.lang).english} (${i18n.lang})`)}&page=${encodeURIComponent(page)}`;

/** Marks a text kept in data, translated with tr() where it shows. */
export function msg(text: string): string { return text; }
