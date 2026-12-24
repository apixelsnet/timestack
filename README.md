<div align="center">
  <img src="crates/timestack/icons/icon.png" width="128" alt="TimeStack logo">
  <h1>TimeStack</h1>
  <p><strong>All your calendars and mail, sorted into spaces.</strong><br>Life, Work, Studio and your own: one calendar and one inbox per part of your life, on Windows.</p>
  <p>
    <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0F6CBD">
    <img alt="Linux and macOS: preview" src="https://img.shields.io/badge/Linux%20%7C%20macOS-preview-7A7574">
    <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-2024-CA5010?logo=rust&logoColor=white">
    <a href="LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache%202.0-498205"></a>
    <a href="https://buymeacoffee.com/pixelsthecoder"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-support-C19C00?logo=buymeacoffee&logoColor=white"></a>
  </p>
  <p>
    <a href="https://apps.microsoft.com/detail/9N7JBBP5X65G"><img src="https://get.microsoft.com/images/en-us%20dark.svg" width="200" alt="Get it from Microsoft"></a>
  </p>
  <p>
    <a href="https://timestack.apixels.net/">Website</a> ·
    <a href="../../releases">Download from GitHub</a> ·
    <a href="docs/SETUP.md">Setup guide</a> ·
    <a href="../../issues">Report a problem</a> ·
    <a href="#support-the-project">Support the project</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/today.png" width="900" alt="The Today page during a focus session: Tick the pixel cat works beside the progress ring and in the title bar, with the focus timer, the day's timeline, tasks, habits and email that needs you">
</p>

> [!NOTE]
> TimeStack is a **preview**. Every feature below is built and tested, but it has not yet been used by many people. Please [report anything](../../issues) that looks wrong.

## Contents

- [Why TimeStack](#why-timestack)
- [Features](#features)
- [Getting started](#getting-started)
- [Frequently asked questions](#frequently-asked-questions)
- [Command line](#command-line)
- [For developers](#for-developers)
- [Support the project](#support-the-project)
- [License](#license) · [Disclaimer](#disclaimer)

## Why TimeStack

Most people have a work calendar, a personal calendar, a family calendar and two or three mailboxes, each in its own app. TimeStack puts them all in one window and sorts them into **spaces**. When you are at work you see your work; in the evening you see your life. Free time is drawn on the calendar, so planning a habit or a focus block takes one click.

TimeStack is a small native program written in Rust. It sits in the tray, starts with Windows, reminds you on time, and keeps everything on your PC. There is no TimeStack account to make and no telemetry.

## Features

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/calendar.png" alt="The week view with events colored by space, tasks in the all-day row, free time drawn as dashed green blocks and overlapping events stacked"></td>
    <td width="50%"><img src="docs/screenshots/quick-add.png" alt="Quick add turning the words Coffee with Priya fri 15:00 45m #work into a Work event on Friday, December 4, from 15:00 to 15:45"></td>
  </tr>
  <tr>
    <td><strong>Calendar.</strong> Every calendar in one week, colored by space, with free time drawn in.</td>
    <td><strong>Quick add.</strong> Type an event in plain words; TimeStack reads the day, time, length and space.</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/mail.png" alt="Mail in the dark theme: all inboxes sorted into People, Plans, Updates, Newsletters and Receipts, with an email open beside the list"></td>
    <td><img src="docs/screenshots/insights.png" alt="Insights: hours per space planned against done, focus time, meetings, tasks, habits, a weekly review and trends over 8 weeks"></td>
  </tr>
  <tr>
    <td><strong>Mail.</strong> All your inboxes in one place, sorted into stacks; shown here in the dark theme.</td>
    <td><strong>Insights.</strong> The week's balance across your spaces, with a weekly review and trends over up to 12 weeks.</td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" width="25%"><img src="docs/screenshots/companion-cat.png" width="160" alt="Tick, a calico pixel cat"></td>
    <td align="center" width="25%"><img src="docs/screenshots/companion-sprout.png" width="160" alt="Sprout, a pixel flower in full bloom"></td>
    <td align="center" width="25%"><img src="docs/screenshots/companion-blob.png" width="160" alt="Bit, a pixel blob in the accent color"></td>
    <td align="center" width="25%"><img src="docs/screenshots/companion-owl.png" width="160" alt="Hoot, a pixel owl"></td>
  </tr>
  <tr>
    <td align="center"><strong>Tick</strong>, a calico cat</td>
    <td align="center"><strong>Sprout</strong>, a flower that grows with your focus hours</td>
    <td align="center"><strong>Bit</strong>, a blob in your space's color</td>
    <td align="center"><strong>Hoot</strong>, an owl</td>
  </tr>
</table>

<p align="center">Pick a pixel companion for Today. It works with you while the focus timer runs, jumps when something is done, and naps after you close the day. <em>(Settings › Progress)</em></p>

<sub>Screenshots show the made-up sample data from <code>ui/src/lib/backend/sample.ts</code>.</sub>

| | |
| --- | --- |
| **Spaces** | Life, Work, Studio and your own, each with a name and a color; drag to reorder. Every calendar and mailbox belongs to a space. *(Settings › Spaces)* |
| **Today** | A progress ring, what is up next, your day with free time, tasks, habits, countdowns, the week's balance, your wins, and a card to close the day. |
| **Calendar** | Day, week, month and agenda views, printed with Print (Ctrl+P), as is an email. Free time is drawn, overlapping events are stacked, click an event for its details, right-click it for more, drag to move or resize (the new time shows as you drag), drag over empty time to add an event, D, W, M, A and T for the views and today, a second time zone from any zone, repeating events (one time or every time, also in Google and Outlook calendars). Online meeting links with Join (paste one, or have Google make a Meet link, Outlook a Teams link, or TimeStack a Jitsi Meet link), travel time kept free before an event, and time between events. Guests on Google, Outlook and Fastmail events, with their answers, when they are free and Find a time; the calendar's server sends the invitations. A birthdays calendar from Contacts. |
| **Tasks** | Every open task by when it is due, from overdue to later, with a box to add one in plain words and those done in the last 30 days. Repeating tasks are done one day at a time. |
| **Quick add in plain words** | `Lunch with Sam fri 12:30 1h #life`, `task call the bank fri`, `gym every monday 7-8am`, `Tokyo dec 3 all day`. Press **N** in the window, or **Ctrl+Alt+Space** from any app; **Examples** shows more. |
| **Find anything** | **Ctrl+K** finds events, tasks, email, people, folders and settings, and runs commands; **?** shows the keyboard shortcuts of the page you are on, and **Ctrl+Z** takes back your last change. Short tips on each page the first time, and What's new after an update. |
| **Mail** | Gmail, Outlook and any IMAP mailbox (Fastmail, iCloud, Yahoo, your own server): stacks, attachments with a preview of images and PDFs, search, snooze onto the calendar, email to task, answering invitations, rules, unsubscribe, Block sender, automatic replies, Undo send, Send later with a Scheduled folder, drafts kept as you write and saved to your mail server, so you can finish them on another device (and those started elsewhere here), and Refresh to check for new mail now. Search words such as `from:`, `is:unread`, `has:file`, `in:` and `after:`, shown as chips, and saved searches in the folder pane and the command palette. A colored folder pane with unread and total counts, Favorites, and the folders of each account, your own folders, Gmail labels and Outlook folders included: make, rename and delete them, and move email with Move to (V) or by dragging it onto a folder. Conversations read on one page, stacked, as cards or as chat bubbles. @mentions that add someone to To, Remind me if no reply, templates, and signatures with your details, a logo, a header and a footer, chosen per address. Encrypted and signed email with OpenPGP, compatible with Thunderbird, Proton Mail and GnuPG. *(Settings › Mail)* |
| **Contacts** | An address book on your PC: addresses, numbers, company, birthdays, web pages, notes and encryption keys; suggestions as you type an address; each person's recent email and files, opening in Mail; a card from the sender's name in any email, with Write, Search their email and Add to Contacts; import and export .vcf files; in step with Google Contacts, Outlook, or iCloud, Fastmail and other CardDAV servers, for the accounts you choose. |
| **Accounts** | Google, Microsoft 365 and Outlook.com, iCloud, Fastmail, Nextcloud and other CalDAV servers, calendar links (.ics, webcal) and .ics files. *(Settings › Accounts)* |
| **Reminders** | Windows notifications with Join and Snooze, at the time you set for all events or for one, up to a week before, catch-up after sleep, Do not disturb hours and a morning digest. New email is combined into fewer notifications, and each kind can have its own sound. *(Settings › Notifications)* |
| **Focus, habits and countdowns** | A focus timer that keeps running with the window closed and offers a break when it ends, habits with streaks planned into your free time, countdowns to the days that matter, and world clocks for the places you work with. |
| **Insights** | The week's hours per space, planned against done, focus time, meetings, overdue tasks and a weekly review, and the trends of the last 4, 8 or 12 weeks. |
| **Progress** | Your records, milestones you earn, a mosaic of tiles for what got done, streaks that allow rest days, closing the day, and a pixel companion to pick (a cat, a flower, a blob or an owl); only ever against your own past, and every part can be turned off. *(Settings › Progress)* |
| **Copies in other calendars** | Keep a space's events in a calendar your phone can see, or show them as Busy in another calendar. Export any space as .ics. |
| **Import** | Tasks from Google Tasks and Microsoft To Do, kept in step both ways, and from Todoist; .ics, .eml and .mbox files; Thunderbird accounts and Local Folders. |
| **Encrypted backups** | To a folder or a shared folder on your home server, every day or week, and restore on a new PC. *(Settings › Backup and restore)* |
| **AI, if you want it** | Off until you add a key. Email summaries, reply drafts and reply ideas, help writing email (describe it after **/**, gray suggestions you take with **Tab**, rewrite a selection), what needs you in the inbox, questions about your email, quick add in plain words, a plan for your day, meeting preparation, a weekly review, dates found in mail, questions about your plans and a daily brief, with Claude, OpenAI, Gemini, Mistral, OpenRouter, Ollama, LM Studio or any OpenAI-compatible server. Nothing is sent without your click. Free and private on your own PC with an open-source model: [Run AI on your own PC](docs/LOCAL-AI.md). *(Settings › AI)* |
| **Settings to another PC** | Export your settings and spaces to a file and import it on another PC; then sign in to your accounts there. *(Settings › Backup and restore)* |
| **Languages** | English (United States), and previews in German, French, Spanish, Portuguese (Brazil), Italian, Dutch, Japanese, Korean, Chinese (Simplified) and Arabic (right to left), following the languages chosen in Windows until you choose one (the tray and notifications too). The previews were translated with the help of AI; **Report a translation problem** opens a GitHub form with the language filled in. *(Settings › Language and time)* |
| **Made for Windows** | Windows 11 look and motion (off with Reduce motion), tray icon, start with Windows, taskbar jump list, unread email and focus progress on the taskbar icon, a Windows Widgets card (Microsoft Store copy on Windows 11), light and dark themes (with a black background for OLED screens), accent color, text size, rebindable shortcuts and the command palette (**Ctrl+K**). |
| **Private** | Everything is stored on your PC, in an encrypted database; passwords are kept in Windows Credential Manager. An optional app lock asks for Windows Hello. See [PRIVACY.md](PRIVACY.md). *(Settings › Privacy and security)* |

## Getting started

### Microsoft Store (recommended)

<a href="https://apps.microsoft.com/detail/9N7JBBP5X65G"><img src="https://get.microsoft.com/images/en-us%20dark.svg" width="200" alt="Get it from Microsoft"></a>

New releases are available in the Microsoft Store first. The Store installs TimeStack and keeps it up to date, and your purchase supports its development. The Microsoft Store version runs on Windows 10 (version 2004 or later) and Windows 11.

Already use the GitHub version? [Switch to the Microsoft Store version](docs/SETUP.md#switch-to-the-microsoft-store-version), and bring your settings and your own events with you.

### GitHub (free)

The GitHub version is free. Each release comes to GitHub after it is available in the Microsoft Store. Preview builds are available only on GitHub.

1. Download **`TimeStack-<version>-setup.exe`** from the newest [release](../../releases).
2. Open it. It installs for your user only and does not need administrator rights.
3. TimeStack opens on a short setup, as in the Microsoft Store version: choose your spaces, connect your calendars and mail, and turn on reminders and backups. Already use TimeStack on another PC? Choose **I already use TimeStack**.

That is all. TimeStack stays in the tray when you close the window, and starts with Windows.

Prefer no installer? Download **`TimeStack-<version>-portable.zip`**, unzip it anywhere (a USB stick works), and start `timestack.exe`. A portable copy keeps all its data in the `data` folder beside it.

**Check a download (optional).** Each release lists the SHA-256 of its files in `SHA256SUMS.txt`, and GitHub keeps a signed record that the Release workflow built them from this repository. With the [GitHub CLI](https://cli.github.com): `gh attestation verify TimeStack-<version>-setup.exe --repo apixelsnet/timestack`. See [SECURITY.md](SECURITY.md#checking-a-download).

**Requirements:** Windows 10 or 11, 64-bit. Linux and macOS are previews, without downloads for now.

The **[setup guide](docs/SETUP.md)** walks through every step: installing, adding each kind of account, mail, backups, a second PC, AI, and fixing common problems.

## Frequently asked questions

**Does TimeStack send my data anywhere?**
Only to the accounts you add (Google, Microsoft, your mail server and so on), to GitHub once a day to look for updates, and to the AI provider you choose, if you choose one. There is no telemetry. The [privacy policy](https://timestack.apixels.net/privacy/) says what is read, kept and sent, and how to delete it; [PRIVACY.md](PRIVACY.md) lists every connection.

**Why does Windows show "Windows protected your PC"?**
This applies only to the GitHub version, which does not yet have a Windows code-signing certificate. Choose **More info**, then **Run anyway**. Every update is signed with the project's own key, and TimeStack installs an update only when that signature is valid.

**Will an update change my settings or mail?**
No. Updates replace only the program. The Microsoft Store keeps its version up to date. The GitHub version checks once a day and asks before installing (**Settings › About**).

**I moved to a new PC. How do I get my things back?**
Calendars and mail come back from their accounts by themselves. Sign in to your accounts again on the new PC and they come back. Import a settings file for your settings and spaces, and restore a backup for the events, tasks, habits, countdowns and focus sessions kept only in TimeStack (both in **Settings › Backup and restore**). The [setup guide](docs/SETUP.md#9-move-to-a-new-pc-or-use-two-pcs) shows how.

**Why does Google or Microsoft sign-in say it is not set up?**
Google and Microsoft sign-in need a client ID that is built into official releases. A build made without it still works with iCloud, Fastmail, CalDAV, IMAP and calendar links.

## Command line

```text
timestack                      Start TimeStack (tray icon and window)
timestack add <words>          Add an event, such as: timestack add Lunch with Sam fri 12:30 #life
timestack agenda [--days N]    Show the next N days (1 to 31, default 1)
timestack update [--check]     Install a newer release (or only look for one)
timestack mcp                  Serve the read-only MCP server to an AI app (Settings › AI)
timestack --version            Show the version
```

## For developers

- **[CONTRIBUTING.md](CONTRIBUTING.md):** how to build, test and send a change.
- **[Maintainer guide](docs/MAINTAINER-GUIDE.md):** the one-time setup for releases (the update signing key, Google and Microsoft sign-in), publishing a release and the macOS build.
- **`docs/features/`:** one short document per feature, with what was built, tested and not yet tested.

The Rust code is built in a container (`build/Dockerfile`): `bash build/remote-build.sh` runs `build/ci.sh` (front end, format, clippy for Linux and Windows, cargo deny, tests, docs and the Windows release build) on a build server and copies `dist/timestack.exe`, the installer and the portable zip back. The window alone: `cd ui && npm ci && npm run dev` serves it in a browser with sample data. Tests: `cargo test` (part of `build/ci.sh`), `cd ui && npm run e2e` (the window against sample data) and `npm run e2e:app` (the built program, end to end).

Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Support the project

If TimeStack is useful to you:

- **Star the repository** on GitHub, so that others can find it.
- **Support development** on [Buy Me a Coffee](https://buymeacoffee.com/pixelsthecoder).
- **Report problems** and ideas in the [issues](../../issues).

## License

TimeStack is licensed under the [Apache License, Version 2.0](LICENSE).

## Disclaimer

- **Preview software.** TimeStack may contain bugs, and its behavior and settings may change between releases. Keep backups turned on.
- **No warranty.** TimeStack is provided "as is", without warranty of any kind, as set out in sections 7 and 8 of the [license](LICENSE). Its authors are not liable for lost events, mail or other data.
- **Not affiliated.** TimeStack is an independent project, not affiliated with, endorsed by or sponsored by Microsoft, Google, Apple, Fastmail, Todoist, Mozilla, Anthropic, OpenAI or any other provider it connects to. Product names and trademarks belong to their owners.
- **AI-assisted development.** Parts of TimeStack's source code and documentation were written with the help of AI tools. Every change is reviewed and tested and must pass the project's automated checks, but mistakes can remain. Please report anything that looks wrong.
