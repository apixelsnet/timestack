# Privacy

TimeStack keeps everything on your PC, in `%LOCALAPPDATA%\TimeStack`: the database (`timestack.db`) and the log (`logs\`). The window's own storage (WebView2) is in `%LOCALAPPDATA%\net.apixels.timestack`.

TimeStack connects only to the servers of accounts you add:

- **CalDAV accounts** (iCloud, Fastmail, Nextcloud, others): the server address you entered, with your user name and app password, every 2 minutes and when you change an event there.
- **Calendar links**: the link you subscribed to, every hour.
- **Mailboxes (IMAP)**: the incoming and outgoing servers you entered, with your address and password: every 2 minutes, through a waiting connection for new mail, and when you send or change an email. Messages from the offline period are kept in the database.
- **Google accounts**: `accounts.google.com` and `oauth2.googleapis.com` to sign in and renew access, and `www.googleapis.com` (Calendar API) every 2 minutes and when you change an event.
- **Microsoft accounts**: `login.microsoftonline.com` to sign in and renew access, and `graph.microsoft.com` every 2 minutes and when you change an event.

Passwords and Google and Microsoft refresh tokens are kept in Windows Credential Manager; access tokens only in memory. Nothing else is sent anywhere, and there is no telemetry. When Google, Microsoft, mail, updates or AI arrive, they are listed here.
