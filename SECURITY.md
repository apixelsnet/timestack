# Security

- TimeStack runs as the signed-in user, never elevated.
- On Linux, secrets are kept in the Secret Service (GNOME Keyring or KWallet), and on macOS in the Keychain, under the service "TimeStack".
- Account passwords are kept in Windows Credential Manager as generic credentials named `TimeStack/<account id>`, never in TimeStack's files or log.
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
