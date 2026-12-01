// An IMAP server on this PC with INBOX, Archive, Trash and Sent, where moving a message
// gives it a new UID, and which can refuse to send messages
// (docs/features/14, missed emails; docs/features/16, Undo of a move;
// docs/features/29, older email).
import { createServer } from 'node:net';

/**
 * Starts the server with `count` messages in INBOX, "Folder message 1" to `count`, and
 * `old` ones from 200 days ago, "Old message 1001" on. With them, Archive has a copy of
 * the first and two of its own (2001, 2002), and Sent has only two old ones (3001, 3002).
 *
 * - `refuse`: the messages it does not send. A request for any of them is answered NO.
 * - `bare`: the messages it sends without their text.
 * - `says`: whether it says which UID a moved message got (COPYUID, RFC 4315).
 * - `fetched`: the requests for messages with their text.
 * - `slow`: how many milliseconds each request for messages with their text takes.
 * - `gmail`: whether it says it is Gmail, and then takes Gmail searches.
 * - `uid(n)`: the UID message `n` has in INBOX.
 * - `where(n)`: the folders that hold message `n`.
 * - `marked(flag)`: the messages with this flag, in any folder.
 */
export async function foldersServer(count, old = 0) {
  const folders = Object.fromEntries(['INBOX', 'Archive', 'Trash', 'Sent'].map((name, i) => [name, { validity: 11 + i, next: 100 * i + 1, messages: new Map() }]));
  const add = (folder, n) => { const uid = folder.next++; folder.messages.set(uid, { n, flags: new Set() }); return uid; };
  for (let n = 1001; n <= 1000 + old; n++) add(folders.INBOX, n);
  if (old) for (const [folder, n] of [['Archive', 1001], ['Archive', 2001], ['Archive', 2002], ['Sent', 3001], ['Sent', 3002]]) add(folders[folder], n);
  for (let n = 1; n <= count; n++) add(folders.INBOX, n);
  const date = (n) => new Date(Date.now() - (n > 1000 ? 200 * 86_400_000 + n * 1000 : (count - n + 1) * 60_000));
  const state = {
    refuse: new Set(), bare: new Set(), says: true, fetched: [], slow: 0, gmail: false,
    uid: (n) => [...folders.INBOX.messages].find(([, m]) => m.n === n)?.[0],
    where: (n) => Object.keys(folders).filter((f) => [...folders[f].messages.values()].some((m) => m.n === n)).join(','),
    marked: (flag) => Object.values(folders).flatMap((f) => [...f.messages.values()]).filter((m) => m.flags.has(flag)).map((m) => m.n).sort((a, b) => a - b),
  };
  const raw = (n) => Buffer.from(`From: Ana <ana@e2e.example>\r\nTo: me@e2e.example\r\nSubject: ${n > 1000 ? 'Old' : 'Folder'} message ${n}\r\nMessage-ID: <folder${n}@e2e>\r\nDate: ${date(n).toUTCString()}\r\n\r\nNumber ${n}.\r\n`);

  const server = createServer((s) => {
    let open = folders.INBOX;
    /** The UIDs of a set such as `3,5`, `4:9` or `7:*` that are in the folder. */
    const pick = (set) => {
      const uids = [...open.messages.keys()], last = Math.max(0, ...uids);
      return uids.filter((uid) => set.split(',').some((part) => {
        const [from, to = from] = part.split(':').map((x) => (x === '*' ? last : Number(x)));
        return uid >= Math.min(from, to) && uid <= Math.max(from, to);
      }));
    };
    const search = (query) => {
      const set = query.match(/^UID (\S+)/)?.[1], id = query.match(/^HEADER Message-ID "([^"]*)"/)?.[1];
      let uids = set ? pick(set) : [...open.messages.keys()];
      if (id) uids = uids.filter((uid) => raw(open.messages.get(uid).n).includes(id));
      const since = query.match(/SINCE (\S+)/)?.[1];
      if (since) uids = uids.filter((uid) => date(open.messages.get(uid).n) >= new Date(since.replaceAll('-', ' ')));
      if (query.includes('X-GM-RAW "-in:inbox')) uids = uids.filter((uid) => !state.where(open.messages.get(uid).n).includes('INBOX'));
      return query.includes('UNDELETED') ? uids.filter((uid) => !open.messages.get(uid).flags.has('\\Deleted')) : uids;
    };
    const answer = (tag, cmd, rest, late = false) => {
      const done = (text = 'OK done') => s.write(`${tag} ${text}\r\n`);
      if (cmd === 'IDLE') return done('BAD no IDLE here');
      if (cmd === 'CAPABILITY') { s.write(`* CAPABILITY IMAP4rev1${state.gmail ? ' X-GM-EXT-1' : ''}\r\n`); return done(); }
      if (cmd === 'LOGOUT') return s.end(`* BYE\r\n${tag} OK done\r\n`);
      if (cmd === 'LIST') { for (const f of Object.keys(folders)) s.write(`* LIST (\\HasNoChildren) "/" ${f}\r\n`); return done(); }
      if (cmd === 'SELECT') {
        open = folders[rest.replaceAll('"', '')];
        if (!open) { open = folders.INBOX; return done('NO no such folder'); }
        s.write(`* ${open.messages.size} EXISTS\r\n* OK [UIDVALIDITY ${open.validity}] ok\r\n`);
        return done();
      }
      if (cmd !== 'UID') return done();
      const [what, set, ...more] = rest.split(' ');
      if (what === 'SEARCH') { s.write(`* SEARCH ${search(rest.slice(7)).join(' ')}\r\n`); return done(); }
      if (what === 'FETCH') {
        const uids = pick(set), body = rest.includes('BODY.PEEK[]');
        if (body && state.slow && !late) return setTimeout(() => answer(tag, cmd, rest, true), state.slow);
        if (body) state.fetched.push(set);
        if (body && uids.some((uid) => state.refuse.has(open.messages.get(uid).n))) return done('NO a message could not be read');
        for (const uid of uids) {
          const { n, flags } = open.messages.get(uid);
          const start = `* ${uid} FETCH (UID ${uid} FLAGS (${[...flags].join(' ')})`;
          if (!body) s.write(`${start})\r\n`);
          else if (state.bare.has(n)) s.write(`${start} BODY[] NIL)\r\n`);
          else { const text = raw(n); s.write(`${start} BODY[] {${text.length}}\r\n`); s.write(text); s.write(')\r\n'); }
        }
        return done();
      }
      if (what === 'STORE') {
        for (const uid of pick(set)) for (const flag of more.join(' ').match(/\((.*)\)/)[1].split(' ')) open.messages.get(uid).flags[more[0].startsWith('+') ? 'add' : 'delete'](flag);
        return done();
      }
      if (what === 'MOVE') {
        const target = folders[more.join(' ').replaceAll('"', '')];
        if (!target) return done('NO [TRYCREATE] no such folder');
        // Nothing to move is not an error (RFC 3501 6.4.8).
        for (const uid of pick(set)) {
          const { n } = open.messages.get(uid);
          open.messages.delete(uid);
          const now = add(target, n);
          if (state.says) s.write(`* OK [COPYUID ${target.validity} ${uid} ${now}] moved\r\n`);
        }
        return done();
      }
      return done('BAD unknown command');
    };
    s.on('error', () => {});
    s.write('* OK e2e folders server ready\r\n');
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      for (let i = buf.indexOf('\r\n'); i >= 0; i = buf.indexOf('\r\n')) {
        const [tag, cmd = '', ...rest] = buf.slice(0, i).split(' ');
        buf = buf.slice(i + 2);
        answer(tag, cmd.toUpperCase(), rest.join(' '));
      }
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return { state, server, port: server.address().port };
}
