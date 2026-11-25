# TimeStack

All your calendars and mail, sorted into spaces. A native Windows app in Rust: a small tray agent and a Tauri 2 window drawn by the WebView2 that Windows 11 already has.

> **Preview.** TimeStack is being built in the open, feature by feature (`docs/features/`). Today it keeps your events, tasks, habits and countdowns on this PC; Google, Microsoft, iCloud and mail accounts come next.

## What works now

| Feature | Where |
| --- | --- |
| **Spaces**: Life, Work, Studio and your own, each with a color, active hours per day, a weekly goal, and auto-switch | Settings › Spaces, title bar |
| **Today**: progress ring, up next, your day with free time and stacks, tasks, habits, countdowns, the week's balance, wins | Today |
| **Calendar**: day, week, month and agenda; free time drawn; overlapping events stacked; load per day; drag to move; second time zone | Calendar |
| **Quick add** in plain words: `Lunch with Sam fri 12:30 1h #life`, `task call the bank fri`, `Tokyo dec 3 all day` | **N**, **Ctrl+Alt+Space** from any app, the Add button, or the tray's New event |
| **Mail** (Gmail, Outlook, and IMAP: Fastmail, iCloud, Yahoo, your own server): stacks, Screener, Attachments, search, safe HTML with images blocked, snooze onto the calendar, pin, mute, email to task, dates found in mail, answering invitations, rules, unsubscribe, automatic replies, Undo send, Send later, keyboard shortcuts | Mail |
| **Reminders**: Windows notifications with Join and Snooze, catch-up after sleep, quiet hours, morning digest; the tray shows what is next | Settings › Notifications |
| **Command palette** over actions, events, tasks, spaces and settings | **Ctrl+K** |
| **Focus timer**, **habits** with streaks and one-click planning into free time, **countdowns** | Today |
| **Tray agent**: starts with Windows (quietly or with the window), single instance | Settings › General |
| **Accounts**: Google and Microsoft 365 / Outlook.com (sign-in in the browser, two-way), iCloud, Fastmail, Nextcloud and other CalDAV servers (two-way), calendar links (.ics, webcal), and .ics file imports | Settings › Accounts |
| **Live sync and busy holds**: keep a space's events in a "TimeStack · Space" calendar for your phone, or show them as Busy in another account's calendar | Settings › Accounts |
| **Export .ics** of a space or of everything | Calendar › Share |
| **Import tasks** from Google Tasks, Microsoft To Do and Todoist | Settings › Accounts |
| **Insights**: a week's balance against goals, planned and done, focus, meetings, overdue tasks, habits, weekly review | Insights |
| **Encrypted backups** to a folder or a shared folder on your home server, every day or week, and restore on a new PC | Settings › Backup |
| **Import** .ics, .eml and .mbox files, and Thunderbird accounts and Local Folders | Settings › Import |
| **AI** (optional, off until you add a key): email summaries, reply drafts, dates found in mail, questions about your plans, a daily brief; Claude, OpenAI, Gemini, Mistral, OpenRouter, Ollama, LM Studio or any OpenAI-compatible server; a read-only local MCP server | Settings › AI, Mail, Today |
| **TimeStack account** on your own sync server: spaces, tasks, habits, countdowns and settings on every PC; private subscribe links; a booking page | Settings › Devices and sharing |
| **Jump list** on the taskbar icon: New event, New email, Today, Start focus | Settings › General |
| **Repeating events**: every day, weekday, week, 2 weeks, month (date or nth weekday), year; delete one time or all | Event editor |
| `timestack add …` and `timestack agenda [--days N]` from any terminal | Command line |
| Light and dark themes, accent color, density, text size, reduced motion, stronger borders, rebindable shortcuts | Settings |

Everything is stored in one SQLite database in `%LOCALAPPDATA%\TimeStack`; passwords for accounts are kept in Windows Credential Manager. No telemetry.

## Install

Download `TimeStack-<version>-setup.exe` (installs for your user, no administrator rights) or `TimeStack-<version>-portable.zip` (unzip anywhere; it keeps its data in the `data` folder beside it) from the [releases](https://github.com/apixelsnet/timestack/releases). TimeStack checks for updates once a day and asks before installing (Settings › About). Every update is signed; settings, mail and calendars are never touched.

On Linux, `TimeStack-<version>-x86_64.AppImage` runs on desktops with WebKitGTK 4.1 (GNOME, KDE); a Flatpak manifest is in `deploy/flatpak`. A macOS build (.dmg) is made by the macOS workflow. Both are previews: they are built and tested here, but not yet run on those desktops.

## Command line

```
timestack                      Start TimeStack (tray icon and window)
timestack add <words>          Add an event, such as: timestack add Lunch with Sam fri 12:30 #life
timestack agenda [--days N]    Show the next N days (1 to 31, default 1)
timestack update [--check]     Install a newer release (or only look for one)
timestack mcp                  Serve the read-only MCP server to an AI app (Settings › AI)
timestack --version            Show the version
```

## Sync server

TimeStack's account and device sync run on your own server: `deploy/sync-server/` has a Dockerfile and a compose file with Postgres. Build the server binary with `build/ci.sh` (`target/release/timestack-server`), copy it next to the compose file, set `POSTGRES_PASSWORD` in `.env`, and run `docker compose up -d --build`. Put it behind HTTPS before using it over the internet.

## Building

The Rust code is built in a container (`build/Dockerfile`): `bash build/remote-build.sh` runs `build/ci.sh` (front end, format, clippy for Linux and Windows, cargo deny, tests, docs, the Windows release build) on a build server and copies `dist/timestack.exe`, the installer, the portable zip and the unsigned release files back. The front end alone: `cd ui && npm ci && npm run dev` serves the window in a browser with sample data.

Google and Microsoft sign-in need client IDs at build time: set `TIMESTACK_GOOGLE_CLIENT_ID` (and `TIMESTACK_GOOGLE_CLIENT_SECRET`, which Google issues for desktop apps) and `TIMESTACK_MS_CLIENT_ID` before `build/remote-build.sh`.

Tests: `cargo test` in the container (part of `build/ci.sh`), `cd ui && npm run e2e` (Playwright against the sample backend, fixed clock), and `npm run e2e:app` (Playwright driving the built `dist/timestack.exe` over WebView2's remote debugging, on a scratch data folder). See [CONTRIBUTING.md](CONTRIBUTING.md).

## Support

TimeStack is free and open source under the [Apache License 2.0](LICENSE). If it helps you, [star it on GitHub](https://github.com/apixelsnet/timestack) or [buy me a coffee](https://buymeacoffee.com/pixelsthecoder).
