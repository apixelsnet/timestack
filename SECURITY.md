# Security

- TimeStack runs as the signed-in user, never elevated.
- On Linux, secrets are kept in the Secret Service (GNOME Keyring or KWallet), and on macOS in the Keychain, under the service "TimeStack".
- Account passwords are kept in Windows Credential Manager as generic credentials named `TimeStack/<account id>` (encrypted for your Windows user, not roaming), never in TimeStack's files, backups, sync server or log, and never handed to the window: the window can save a password but not read one back. Copies TimeStack makes while reading or writing one are wiped from memory after use.
- Where passwords and tokens may go (`crates/timestack-core/src/net.rs`):
  - Mail (IMAP and SMTP) only over TLS: `imaps://`, `smtps://`, or `smtp://` with STARTTLS that must succeed, and certificates are checked. An unencrypted `imap+plain://` or `smtp+plain://` connection is accepted only to this PC (`127.0.0.1`, for a mail bridge); the end-to-end tests alone may use one on the local network, with `TIMESTACK_TEST_PLAIN_LAN=1`.
  - CalDAV only over HTTPS (plain HTTP only to this PC), and only to the account's own server or another server of the same provider (iCloud answers from `pNN-caldav.icloud.com`). An address from the server, or a redirect, that points anywhere else, or to plain HTTP, is refused before anything is sent.
  - The sync server over HTTPS, or plain HTTP only to this PC or a home-network address written as an IP address (a name could be pointed anywhere).
  - A server address, calendar link or sync server address with a user name or password written into it (`https://name:password@…`) is refused, so a password cannot end up in the database or a message.
  - Error messages and the log leave out web addresses, so a private calendar link (a secret address) is not written to the log.
- Google and Microsoft sign-in uses OAuth 2.0 with PKCE and a loopback redirect on `127.0.0.1` with a random state; the listener closes after one answer or 5 minutes. `TIMESTACK_MOCK_PROVIDER`, for tests, accepts only `http://127.0.0.1:` addresses.
- Email HTML is cleaned (no scripts, forms, frames or event handlers) and shown in a sandboxed frame without scripts whose content policy blocks remote images unless you show them. Links in mail open in your browser, and only http, https and mailto links. Attachments open only when you click them, from `%LOCALAPPDATA%\TimeStack\attachments`.
- Backups are sealed with XChaCha20-Poly1305 under a 256-bit key derived from your password with Argon2id (a random salt and nonce per file; the header is authenticated). A wrong password or a changed file is refused. The backup password is kept in Credential Manager as `TimeStack/backup-password`.
- Updates are accepted only when `release.toml` carries a minisign signature from the key built into TimeStack; the program must match the signed size and SHA-256 and report the signed version before it replaces the old one. Only newer versions are installed. The signing key is kept outside the repository.
- AI keys are kept in Credential Manager as `TimeStack/ai-<provider>`. AI answers are shown as text and suggestions only; dates found by AI are validated before they are offered, and nothing is saved, sent or moved without your click. The MCP server is read-only, speaks only over the standard input and output of the app that starts it (no network port), and refuses to answer while it is off in Settings.
- The sync server stores passwords as Argon2id hashes and device tokens as SHA-256 digests; each device can be signed out. Subscribe links use 128-bit random IDs; the booking page shows only free times. The server is meant for your own machine behind HTTPS; it has no email verification or rate limits yet.
- Calendar answers are parsed by TimeStack's own readers (iCalendar, WebDAV XML); nothing from a server is run.
- For notifications it registers, under `HKCU\Software\Classes`, its app ID (`AppUserModelId\net.apixels.timestack`) and the `timestack:` link scheme, which runs `timestack.exe --uri "<link>"`. Links only open TimeStack's own screens or snooze a reminder.
- It writes only to `%LOCALAPPDATA%\TimeStack`, the WebView2 profile in `%LOCALAPPDATA%\net.apixels.timestack`, and, when **Start with Windows** is on, one value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and the notification keys above.
- The window opens only TimeStack's own web pages; links to the outside open in your browser, and only for the project's own pages.
- All `unsafe` code is in `crates/timestack-win`.

Report a vulnerability privately through GitHub's **Report a vulnerability** on the repository's Security tab.
