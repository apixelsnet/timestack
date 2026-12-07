// Texts in the language of the window: tr(), trn(), msg() and around(). A plain module, so pure modules
// (time, recur, insights, progress) and their tests can use it; i18n.svelte.ts hands it the window's
// reactive language and catalog, and until then (or outside the window) every text is US English.
// Feature doc: docs/features/13-accessibility-and-language.md

/** The forms of a plural, by Intl.PluralRules category; `other` is always there. */
export type Plural = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };
/** A language's texts, keyed by their US English. */
export type Catalog = Record<string, string | Plural>;

/** Where the language and its texts are read from. */
export interface Source { lang: string; catalog: Catalog }
let source: Source = { lang: 'en-US', catalog: {} };

/** Reads the language from `s` from now on: the window's reactive state, so what shows follows a change. */
export function useSource(s: Source) { source = s; }
/** The language showing, as a BCP 47 id. */
export const langNow = () => source.lang;

/** Fills `{name}` places; numbers are written as the language writes them. */
const fill = (text: string, vars?: Record<string, string | number>) =>
  vars ? text.replace(/\{(\w+)\}/g, (all, k: string) => (k in vars ? (typeof vars[k] === 'number' ? (vars[k] as number).toLocaleString(source.lang) : String(vars[k])) : all)) : text;

/** A text in the language showing, with `{name}` places filled in. */
export function tr(text: string, vars?: Record<string, string | number>): string {
  const found = source.catalog[text];
  return fill(typeof found === 'string' ? found : text, vars);
}

/** A text with a number: `one` for 1 in English, `other` for the rest; `{n}` is the number. */
export function trn(n: number, one: string, other: string, vars?: Record<string, string | number>): string {
  const found = source.catalog[other];
  const all = { ...vars, n };
  if (found && typeof found === 'object') return fill(found[new Intl.PluralRules(source.lang).select(n)] ?? found.other, all);
  return fill(n === 1 ? one : other, all);
}

/** A translated text cut at a place, for a number shown in bold inside it: the text before and after `{n}`. */
export function around(text: string, place = 'n'): [string, string] {
  const at = text.indexOf(`{${place}}`);
  return at < 0 ? [text, ''] : [text.slice(0, at), text.slice(at + place.length + 2)];
}

/** Marks a text kept in data, translated with tr() where it shows. */
export function msg(text: string): string { return text; }
