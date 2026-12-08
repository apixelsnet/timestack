// Checks the catalogs of ui/src/locales against the texts of the code (docs/features/13-accessibility-and-language.md).
// Every literal in tr('…'), trn(n, '…', '…') and msg('…') must be a key of en-US.json, and every key of
// en-US.json a key of each other catalog, with the same {places}. `--write` rewrites en-US.json from the code.
// The program's own texts (tray, notifications, sign-in page) come from lang::t, lang::tv and lang::tn in crates/.
import { readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', 'src');
const crates = join(root, '..', '..', 'crates');
const rustFiles = (dir) => readdirSync(dir).flatMap((f) => {
  const p = join(dir, f);
  return statSync(p).isDirectory() ? (f === 'target' ? [] : rustFiles(p)) : f.endsWith('.rs') && f !== 'build.rs' ? [p] : [];
});
const locales = join(root, 'locales');
const files = (dir) => readdirSync(dir).flatMap((f) => {
  const p = join(dir, f);
  return statSync(p).isDirectory() ? (f === 'locales' ? [] : files(p)) : /\.(svelte|ts)$/.test(f) && !f.endsWith('.d.ts') ? [p] : [];
});

const STR = String.raw`'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|\`(?:[^\`\\$]|\\.)*\``;
const unquote = (s) => s.slice(1, -1).replace(/\\(.)/g, (_, c) => ({ n: '\n', t: '\t' })[c] ?? c);
const one = new RegExp(String.raw`\b(?:tr|msg)\(\s*(${STR})`, 'g');
const plural = new RegExp(String.raw`\btrn\([^'"\`]*?,\s*(${STR})\s*,\s*(${STR})`, 'g');

const RSTR = String.raw`"(?:[^"\\]|\\.)*"`;
const rustOne = new RegExp(String.raw`\blang::tv?\(\s*(${RSTR})`, 'g');
const rustPlural = new RegExp(String.raw`\blang::tn\([^"]*?,\s*(${RSTR})\s*,\s*(${RSTR})`, 'g');

const found = new Map();
for (const f of files(root)) {
  const text = readFileSync(f, 'utf8');
  for (const m of text.matchAll(one)) if (!found.has(unquote(m[1]))) found.set(unquote(m[1]), unquote(m[1]));
  for (const m of text.matchAll(plural)) found.set(unquote(m[2]), { one: unquote(m[1]), other: unquote(m[2]) });
}

for (const f of rustFiles(crates)) {
  const text = readFileSync(f, 'utf8');
  for (const m of text.matchAll(rustOne)) if (!found.has(unquote(m[1]))) found.set(unquote(m[1]), unquote(m[1]));
  for (const m of text.matchAll(rustPlural)) found.set(unquote(m[2]), { one: unquote(m[1]), other: unquote(m[2]) });
}

const enPath = join(locales, 'en-US.json');
if (process.argv.includes('--write')) {
  const out = Object.fromEntries([...found].sort(([a], [b]) => a.localeCompare(b, 'en')));
  writeFileSync(enPath, JSON.stringify(out, null, 2) + '\n');
  console.log(`en-US.json: ${found.size} texts.`);
}

const en = JSON.parse(readFileSync(enPath, 'utf8'));
const problems = [];
for (const k of found.keys()) if (!(k in en)) problems.push(`en-US.json lacks "${k}" (run: npm run i18n)`);
for (const k of Object.keys(en)) if (!found.has(k)) problems.push(`en-US.json has "${k}", which the code no longer uses (run: npm run i18n)`);

const places = (v) => [...new Set((typeof v === 'string' ? v : Object.values(v).join(' ')).match(/\{\w+\}/g) ?? [])].sort().join();
for (const f of readdirSync(locales).filter((x) => x.endsWith('.json') && x !== 'en-US.json')) {
  const cat = JSON.parse(readFileSync(join(locales, f), 'utf8'));
  for (const [k, v] of Object.entries(en)) {
    const t = cat[k];
    if (t === undefined) { problems.push(`${f} lacks "${k}"`); continue; }
    if (typeof v === 'string' ? typeof t !== 'string' : typeof t !== 'object' || typeof t.other !== 'string') { problems.push(`${f}: "${k}" is not ${typeof v === 'string' ? 'a text' : 'a plural with "other"'}`); continue; }
    if (places(t) !== places(v)) problems.push(`${f}: "${k}" has places ${places(t) || 'none'}, not ${places(v) || 'none'}`);
  }
  for (const k of Object.keys(cat)) if (!(k in en)) problems.push(`${f} has "${k}", which en-US.json does not`);
}

if (problems.length) {
  console.error(problems.slice(0, 40).join('\n') + (problems.length > 40 ? `\n… and ${problems.length - 40} more` : ''));
  process.exit(1);
}
console.log(`Catalogs: ${found.size} texts, every language complete.`);
