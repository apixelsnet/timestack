// An IMAP server on this PC with one folder, INBOX, that ends connections on
// purpose (docs/features/14, a dropped IMAP connection).
import { createServer } from 'node:net';

/**
 * Starts the server with `count` messages. `mode`:
 * - `drop`: cuts the connection once, at the second batch of messages, then works;
 * - `ok`: works;
 * - `end`: closes the connection, in order, instead of answering SELECT.
 *
 * `bodies` is the UIDs sent with their body, `searches` what was searched for,
 * and `together` the most sign-ins that waited for the folder list at one time.
 * `stores` is the flag changes asked for: they take `slow` ms, and are answered
 * NO with `refuse`. `validity` is the folder's UIDVALIDITY.
 */
export async function droppingServer(count) {
  const seen = { mode: 'drop', bodies: [], searches: [], together: 0, stores: [], slow: 0, refuse: false, validity: 7 };
  const read = new Set();
  const flags = (uid) => (read.has(uid) ? '\\Seen' : '');
  let batches = 0, waiting = 0;
  const all = Array.from({ length: count }, (_, i) => i + 1);
  const raw = (uid) => Buffer.from(`From: Ana <ana@e2e.example>\r\nTo: me@e2e.example\r\nSubject: Batch message ${uid}\r\nMessage-ID: <batch${uid}@e2e>\r\nDate: ${new Date(Date.now() - (count - uid) * 60_000).toUTCString()}\r\n\r\nNumber ${uid}.\r\n`);
  const pick = (set) => {
    const from = set.match(/^(\d+):\*$/);
    // `n:*` always takes in the last message (RFC 3501 6.4.8).
    if (from) return all.filter((u) => u >= Number(from[1]) || u === count);
    const uids = set.split(',').map(Number);
    return all.filter((u) => uids.includes(u));
  };
  const answer = (s, tag, cmd, rest) => {
    if (cmd === 'IDLE') return s.write(`${tag} BAD no IDLE here\r\n`);
    if (cmd === 'LIST') {
      seen.together = Math.max(seen.together, ++waiting);
      setTimeout(() => { waiting -= 1; if (!s.destroyed) s.write(`* LIST (\\HasNoChildren) "/" INBOX\r\n${tag} OK done\r\n`); }, 1500);
      return undefined;
    }
    if (cmd === 'SELECT') {
      if (seen.mode === 'end') return s.end();
      return s.write(`* ${count} EXISTS\r\n* OK [UIDVALIDITY ${seen.validity}] ok\r\n${tag} OK done\r\n`);
    }
    if (cmd === 'UID' && rest.startsWith('SEARCH ')) {
      const query = rest.slice(7);
      seen.searches.push(query);
      const from = query.match(/^UID (\d+:\*)/);
      return s.write(`* SEARCH ${(from ? pick(from[1]) : all).join(' ')}\r\n${tag} OK done\r\n`);
    }
    if (cmd === 'UID' && rest.startsWith('FETCH ')) {
      const body = rest.includes('BODY.PEEK[]');
      if (body && ++batches === 2 && seen.mode === 'drop') return s.destroy();
      for (const uid of pick(rest.split(' ')[1])) {
        if (!body) { s.write(`* ${uid} FETCH (UID ${uid} FLAGS (${flags(uid)}))\r\n`); continue; }
        const text = raw(uid);
        seen.bodies.push(uid);
        s.write(`* ${uid} FETCH (UID ${uid} FLAGS (${flags(uid)}) BODY[] {${text.length}}\r\n`);
        s.write(text);
        s.write(')\r\n');
      }
      return s.write(`${tag} OK done\r\n`);
    }
    if (cmd === 'UID' && rest.startsWith('STORE ')) {
      seen.stores.push(rest);
      const [, set, change] = rest.split(' ');
      const refuse = seen.refuse;
      setTimeout(() => {
        if (s.destroyed) return;
        if (refuse) { s.write(`${tag} NO not now\r\n`); return; }
        if (rest.includes('Seen')) for (const uid of pick(set)) { if (change.startsWith('+')) read.add(uid); else read.delete(uid); }
        s.write(`${tag} OK done\r\n`);
      }, seen.slow);
      return undefined;
    }
    if (cmd === 'LOGOUT') return s.end(`* BYE\r\n${tag} OK done\r\n`);
    return s.write(`${tag} OK done\r\n`);
  };
  const server = createServer((s) => {
    s.on('error', () => {});
    s.write('* OK e2e dropping server ready\r\n');
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      for (let i = buf.indexOf('\r\n'); i >= 0; i = buf.indexOf('\r\n')) {
        const [tag, cmd = '', ...rest] = buf.slice(0, i).split(' ');
        buf = buf.slice(i + 2);
        answer(s, tag, cmd.toUpperCase(), rest.join(' '));
      }
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return { seen, server, port: server.address().port };
}
