# Privacy

TimeStack keeps everything on your PC, in `%LOCALAPPDATA%\TimeStack` (on Linux `~/.local/share/timestack`, on macOS `~/Library/Application Support/TimeStack`; a portable copy uses the `data` folder beside it): the database (`timestack.db`, encrypted with a key kept in Windows Credential Manager, except in a portable copy) and the log (`logs\`). A pre-release (Get preview builds) keeps its own copy in `%LOCALAPPDATA%\TimeStack Preview` (`timestack-preview` on Linux, `TimeStack Preview` on macOS), so it never changes the release's data; whichever of the two folders was used last is copied into the other when you update between a release and a pre-release, and the folder it replaces is kept once as `<folder>.previous`. Export .ics and Export settings write a file to your Downloads folder (a settings file holds your settings and spaces, no passwords or accounts). Backups are written, encrypted, to the folder you choose (Documents\TimeStack Backups at first). Settings › Import reads Thunderbird's `prefs.js` and Local Folders, and only the files you pick. The window's own storage (WebView2) is in `%LOCALAPPDATA%\net.apixels.timestack`.

TimeStack connects only to the servers of accounts you add:

- **CalDAV accounts** (iCloud, Fastmail, Nextcloud, others): the server address you entered, with your user name and app password, every 2 minutes and when you change an event there.
- **Calendar links**: the link you subscribed to, every hour.
- **Mailboxes (IMAP)**: the incoming and outgoing servers you entered, with your address and password: every 2 minutes, through a waiting connection for new mail, and when you send or change an email. Messages from the offline period are kept in the database.
- **Google accounts**: `accounts.google.com` and `oauth2.googleapis.com` to sign in and renew access, `www.googleapis.com` (Calendar API) and `gmail.googleapis.com` (Gmail API) every 2 minutes and when you change an event or an email, send, or set automatic replies.
- **Microsoft accounts**: `login.microsoftonline.com` to sign in and renew access, and `graph.microsoft.com` (calendars and mail) every 2 minutes and when you change an event or an email, send, or set automatic replies.
- **Copies in other calendars** (live sync, busy holds): the account you pick, after every sync, with the copied events (busy holds send only the times and "Busy").
- **Import tasks**: when you press it, `tasks.googleapis.com` (Google Tasks), `graph.microsoft.com` (To Do) or `api.todoist.com` with the token you paste, which is not kept.
- **Updates**: `github.com` (the update channel release files) once a day unless Updates is Off, and when you choose Check for updates. Nothing about you is sent.
- **AI** (only when AI features is on and you press an AI button, or write an email with Suggest as I write on): the AI provider you chose (`api.anthropic.com`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `openrouter.ai`, or the server you set; Ollama and LM Studio stay on this PC) receives the email thread, or your next two weeks of events and open tasks, or, while you write an email, its To line, subject and text with what you asked for (Write with AI) or, with Suggest as I write on, each time you pause, from the spaces you allow, under your own account and its data terms. Show what will be sent shows the text first.
- **Unsubscribe**: when you press it, the sender's unsubscribe address (a web request or an email).

Connections to these servers may stay open for up to two and a half minutes after a request, so the next sync reuses them; nothing more is sent over them.

The database key, passwords, the backup password, AI keys, and Google and Microsoft refresh tokens are kept in Windows Credential Manager; access tokens only in memory. Nothing else is sent anywhere, and there is no telemetry. The local MCP server (`timestack mcp`, off by default) answers only the AI app that starts it on this PC, read-only.
