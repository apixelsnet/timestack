// Update test on the real program (docs/features/30-packaging-and-updates.md).
// Needs two builds with the same throwaway update key: the old program, and a
// folder with a signed newer release (release.toml, release-notes.md, their
// .minisig files and timestack.exe), as build/sign-release.sh makes them.
//
//   node e2e-app/update.mjs <old timestack.exe> <release folder>
//
// Works on a portable copy in a temporary folder; removes what it adds.
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [oldExe, release] = process.argv.slice(2);
if (!oldExe || !release) throw new Error('usage: node e2e-app/update.mjs <old timestack.exe> <release folder>');
const results = [];
const check = (name, ok, detail = '') => { results.push(ok); console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` (${detail})` : ''}`); };
const run = (exe, args) => {
  try { return { code: 0, out: execFileSync(exe, args, { stdio: ['ignore', 'pipe', 'pipe'] }).toString().trim() }; }
  catch (e) { return { code: e.status ?? 1, out: `${e.stdout ?? ''}${e.stderr ?? ''}`.trim() }; }
};
const reg = (key, value) => { try { execFileSync('reg', ['query', key, ...(value ? ['/v', value] : [])], { stdio: 'ignore' }); return true; } catch { return false; } };
const RUN = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run';
const KEYS = ['HKCU\\Software\\Classes\\AppUserModelId\\net.apixels.timestack', 'HKCU\\Software\\Classes\\timestack'];
const before = { run: reg(RUN, 'TimeStack'), keys: KEYS.map((k) => reg(k)) };

const dir = mkdtempSync(join(tmpdir(), 'timestack-update-'));
const exe = join(dir, 'timestack.exe');
cpSync(oldExe, exe);
mkdirSync(join(dir, 'data'));
try {
  const old = run(exe, ['--version']).out;
  check('the old program', /^TimeStack \d+\.\d+\.\d+$/.test(old), old);
  const newVersion = readFileSync(join(release, 'release.toml'), 'utf8').match(/version = "([^"]+)"/)[1];

  const c = run(exe, ['update', '--check', '--from', release]);
  check('check finds the signed release', c.out.includes(`TimeStack ${newVersion} is available.`), c.out);
  check('a portable copy keeps its data beside it', existsSync(join(dir, 'data', 'timestack.db')));

  const bad = mkdtempSync(join(tmpdir(), 'timestack-bad-'));
  cpSync(release, bad, { recursive: true });
  const prog = readFileSync(join(bad, 'timestack.exe'));
  prog[prog.length - 100] ^= 1;
  writeFileSync(join(bad, 'timestack.exe'), prog);
  const t = run(exe, ['update', '--from', bad]);
  check('a changed program is refused', t.code !== 0 && t.out.includes('SHA-256') && run(exe, ['--version']).out === old, t.out);
  check('nothing is left behind', !existsSync(join(dir, 'timestack.new.exe')) && !existsSync(join(dir, 'timestack.previous.exe')));
  writeFileSync(join(bad, 'release.toml'), readFileSync(join(release, 'release.toml'), 'utf8').replace(/size = \d+/, `size = ${prog.length + 1}`));
  const m = run(exe, ['update', '--from', bad]);
  check('a changed manifest is refused', m.code !== 0 && m.out.includes("not signed with TimeStack's key"), m.out);
  rmSync(bad, { recursive: true, force: true });

  const u = run(exe, ['update', '--from', release]);
  check('the signed release installs', u.code === 0 && u.out.includes(`Updated to TimeStack ${newVersion}`), u.out);
  check('the new program runs', run(exe, ['--version']).out === `TimeStack ${newVersion}`);
  check('the old one is kept aside until the next start', existsSync(join(dir, 'timestack.previous.exe')));
  const again = run(exe, ['update', '--from', release]);
  check('then it is up to date', again.out.includes(`TimeStack ${newVersion} is up to date.`), again.out);

  const app = spawn(exe, ['--tray'], { stdio: 'ignore' });
  let gone = false;
  for (let i = 0; i < 30 && !gone; i++) { await new Promise((r) => setTimeout(r, 500)); gone = !existsSync(join(dir, 'timestack.previous.exe')); }
  check('the next start deletes the old program', gone);
  check('settings and data are kept', existsSync(join(dir, 'data', 'timestack.db')) && readdirSync(dir).sort().join(',') === 'data,timestack.exe', readdirSync(dir).join(','));
  app.kill();
  try { execFileSync('taskkill', ['/F', '/IM', 'timestack.exe'], { stdio: 'ignore' }); } catch { /* gone */ }
} catch (e) {
  check('run', false, String(e?.message ?? e));
} finally {
  await new Promise((r) => setTimeout(r, 800));
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  if (!before.run && reg(RUN, 'TimeStack')) try { execFileSync('reg', ['delete', RUN, '/v', 'TimeStack', '/f'], { stdio: 'ignore' }); } catch { /* gone */ }
  KEYS.forEach((k, i) => { if (!before.keys[i]) try { execFileSync('reg', ['delete', k, '/f'], { stdio: 'ignore' }); } catch { /* gone */ } });
}
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
