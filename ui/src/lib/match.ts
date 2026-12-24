// Finding things by typed words: every word, in any order, without accents or case. When nothing
// has them all, words of four letters or more may have one mistake ("calender", "setings").
// Feature doc: docs/features/12-command-palette.md

const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const split = (s: string) => fold(s).split(/[^\p{L}\p{N}?+]+/u).filter(Boolean);

/** Whether one letter added, left out, changed or swapped with the next turns `a` into `b`. */
function oneOff(a: string, b: string): boolean {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  if (a.length === b.length) return a.slice(i + 1) === b.slice(i + 1) || (a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2));
  return a.length > b.length ? a.slice(i + 1) === b.slice(i) : a.slice(i) === b.slice(i + 1);
}
/** Whether a word, or its beginning, is `w` with one mistake. The first letter has to be right. */
const close = (w: string, word: string) => w[0] === word[0] && [w.length - 1, w.length, w.length + 1].some((n) => n <= word.length && oneOff(w, word.slice(0, n)));

/**
 * The entries of `list` that have every word of `query`, those with a word starting that way first.
 * `loose`: a word may have one mistake.
 */
export function find<T>(query: string, list: T[], textOf: (x: T) => string, loose = false): T[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return list;
  const hits: { x: T; starts: number }[] = [];
  for (const x of list) {
    const text = fold(textOf(x)), own = split(textOf(x));
    if (!words.every((w) => text.includes(w) || (loose && w.length >= 4 && own.some((o) => close(w, o))))) continue;
    hits.push({ x, starts: words.filter((w) => own.some((o) => o.startsWith(w))).length });
  }
  return hits.sort((a, b) => b.starts - a.starts).map((h) => h.x);
}
