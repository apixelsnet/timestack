# Security

- TimeStack runs as the signed-in user, never elevated.
- Account passwords are kept in Windows Credential Manager as generic credentials named `TimeStack/<account id>`, never in TimeStack's files or log.
- Google and Microsoft sign-in uses OAuth 2.0 with PKCE and a loopback redirect on `127.0.0.1` with a random state; the listener closes after one answer or 5 minutes. `TIMESTACK_MOCK_PROVIDER`, for tests, accepts only `http://127.0.0.1:` addresses.
- Calendar answers are parsed by TimeStack's own readers (iCalendar, WebDAV XML); nothing from a server is run.
- For notifications it registers, under `HKCU\Software\Classes`, its app ID (`AppUserModelId\net.apixels.timestack`) and the `timestack:` link scheme, which runs `timestack.exe --uri "<link>"`. Links only open TimeStack's own screens or snooze a reminder.
- It writes only to `%LOCALAPPDATA%\TimeStack`, the WebView2 profile in `%LOCALAPPDATA%\net.apixels.timestack`, and, when **Start with Windows** is on, one value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and the notification keys above.
- The window opens only TimeStack's own web pages; links to the outside open in your browser, and only for the project's own pages.
- All `unsafe` code is in `crates/timestack-win`.

Report a vulnerability privately through GitHub's **Report a vulnerability** on the repository's Security tab.
