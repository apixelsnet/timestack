# Security

- TimeStack runs as the signed-in user, never elevated.
- Account passwords are kept in Windows Credential Manager as generic credentials named `TimeStack/<account id>`, never in TimeStack's files or log.
- Calendar answers are parsed by TimeStack's own readers (iCalendar, WebDAV XML); nothing from a server is run.
- It writes only to `%LOCALAPPDATA%\TimeStack`, the WebView2 profile in `%LOCALAPPDATA%\net.apixels.timestack`, and, when **Start with Windows** is on, one value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- The window opens only TimeStack's own web pages; links to the outside open in your browser, and only for the project's own pages.
- All `unsafe` code is in `crates/timestack-win`.

Report a vulnerability privately through GitHub's **Report a vulnerability** on the repository's Security tab.
