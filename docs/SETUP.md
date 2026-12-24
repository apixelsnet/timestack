# TimeStack setup guide

A step-by-step guide to installing TimeStack, connecting your calendars and mail, keeping your data safe, and fixing the most common problems. No technical knowledge is needed.

**Contents**

1. [Before you start](#1-before-you-start)
2. [Download and install](#2-download-and-install)
3. [First start](#3-first-start)
4. [Set up your spaces](#4-set-up-your-spaces)
5. [Connect your calendars](#5-connect-your-calendars)
6. [Connect your mail](#6-connect-your-mail)
7. [Everyday use](#7-everyday-use)
8. [Turn on backups](#8-turn-on-backups)
9. [Move to a new PC, or use two PCs](#9-move-to-a-new-pc-or-use-two-pcs)
10. [AI features (optional)](#10-ai-features-optional)
11. [Updates](#11-updates)
12. [Troubleshooting](#12-troubleshooting)
13. [Removing TimeStack](#13-removing-timestack)
14. [Asking for help](#14-asking-for-help)

---

## 1. Before you start

| Check | How |
| --- | --- |
| **Windows version** | Press **Win+R**, type `winver`, press **Enter**. You need Windows 10 or Windows 11, 64-bit. |
| **Your account details** | Have the sign-in details of the calendars and mailboxes you want to add. For iCloud and Fastmail you will make an *app password* ([section 5](#5-connect-your-calendars) shows how). |

TimeStack does not need administrator rights, and no other software is needed.

---

## 2. Download and install

**Recommended: [get TimeStack from the Microsoft Store](https://apps.microsoft.com/detail/9N7JBBP5X65G).** New releases are available there first, the Store keeps TimeStack up to date, and your purchase supports its development. It runs on Windows 10 (version 2004 or later) and Windows 11. Install it, open it, and go on to [section 3](#3-first-start).

For the free GitHub version, follow the steps below.

### Step 1: Download

1. Open the project's [releases page](../../../releases).
2. Find the newest release at the top.
3. Under **Assets**, download one of these:

| File | Choose it when |
| --- | --- |
| **`TimeStack-<version>-setup.exe`** | You want TimeStack installed like any other app, with a Start menu entry. **Recommended.** |
| `TimeStack-<version>-portable.zip` | You want no installer, or want to carry TimeStack on a USB stick. It keeps everything in a `data` folder beside the program. |

`SHA256SUMS.txt` beside them lists the SHA-256 of each file, for anyone who wants to check a download ([SECURITY.md](../SECURITY.md#checking-a-download)).

### Step 2: Install

**With the installer:**

1. Open the downloaded `TimeStack-<version>-setup.exe`.
2. If Windows shows **"Windows protected your PC"**, choose **More info**, then **Run anyway**. (TimeStack does not yet have a paid Windows signing certificate. Its updates are signed with the project's own key.)
3. Follow the installer. It installs into your own user folder, so it never asks for an administrator password.
4. TimeStack is now in the Start menu as **TimeStack**.

**With the portable zip:**

1. Right-click the zip and choose **Extract All…**.
2. Choose a folder you own, for example **Documents\TimeStack** or a USB stick.
3. Open the folder and start **`timestack.exe`**.

> [!IMPORTANT]
> In a portable copy, keep the `data` folder next to `timestack.exe`. It holds your events, settings and offline mail. An installed TimeStack encrypts this data with a key that stays on the PC; a portable copy leaves it unencrypted so it opens on any PC, so keep the stick safe.

---

## 3. First start

The first time TimeStack starts, it opens on a short **setup**. It walks through the next sections of this guide in four steps: your spaces, your calendars and mail, reminders and startup, and backups. Choose **Set up TimeStack** to go through it, or **Skip setup** to do it later. To run it again: **Settings › General › Run setup again**.

Already use TimeStack on another PC? Choose **I already use TimeStack**, then import your settings file or restore a backup, and sign in to your accounts again ([section 9](#9-move-to-a-new-pc-or-use-two-pcs)).

After the setup:

- The **TimeStack window** shows **Today**.
- A **TimeStack icon** appears in the tray, at the right end of the taskbar. If you cannot see it, click the small **^** arrow there.
- TimeStack adds itself to Windows start-up, so reminders arrive from the moment you sign in.

**Closing the window does not quit TimeStack.** It keeps running in the tray so it can remind you of events. To open the window again, click the tray icon or start TimeStack from the Start menu. To quit, right-click the tray icon and choose **Quit TimeStack**.

You can change this under **Settings › General**: **Start with Windows**, **When Windows starts**, and **When you close the window**.

---

## 4. Set up your spaces

A **space** is one part of your life. Life, Work and Studio are there from the start. Each calendar and mailbox belongs to a space, so switching space shows only what belongs there.

The first step of the setup shows the same list as below, so everything here can be done there too.

1. Choose **Settings** at the bottom of the bar on the left of the window.
2. Choose **Spaces**.
3. For each space you can:
   - choose **⋯**, then **Edit**, to change its name and color (12 colors, or **Custom** for any color);
   - drag it by its handle to change the order of the space buttons at the top of the window (or focus the handle and press the Up and Down arrow keys, or choose **⋯**, then **Move up** or **Move down**).
4. To make a new space, choose **New space**, type a name or choose a suggested one, such as **Health** or **Family**, choose a color, then **Create space**. To remove one, choose **⋯** next to it, then **Delete**; **Undo** in the message that follows puts it back.

Switch space at the top of the window, or with the keys 1 to 9 in the order of the buttons; 0 shows all spaces.

---

## 5. Connect your calendars

Open **Settings › Accounts** and choose **Add account**. Pick the kind of account:

| Choice | For |
| --- | --- |
| **Google** | Gmail and Google Calendar |
| **Microsoft 365 or Outlook.com** | Outlook mail and calendar, work or personal |
| **iCloud, Fastmail or another CalDAV server** | Calendars with an app password |
| **A calendar link (.ics)** | Holidays, sports, school terms: anything with an .ics or webcal link. Read-only, refreshed every hour. |
| **A calendar file (.ics)** | An .ics file exported from another calendar. Its events are added to this PC. |
| **Any other mailbox (IMAP)** | Mail only (see [section 6](#6-connect-your-mail)) |

### Google or Microsoft

1. Choose **Google** or **Microsoft 365 or Outlook.com**.
2. Choose **Sign in with Google** (or **Sign in with Microsoft**). Your web browser opens the sign-in page.
3. Sign in and allow TimeStack access.
4. The browser says you can close it. Go back to TimeStack: your calendars and mail appear in a moment.

TimeStack never sees your Google or Microsoft password. The sign-in gives it a key, which is kept in Windows Credential Manager.

### iCloud

1. Make an **app-specific password**:
   1. Open [appleid.apple.com](https://appleid.apple.com) and sign in.
   2. Choose **Sign-In and Security**, then **App-Specific Passwords**.
   3. Make a new one called *TimeStack* and copy it. It looks like `abcd-efgh-ijkl-mnop`.
2. In TimeStack, choose **iCloud, Fastmail or another CalDAV server**.
3. Pick **iCloud** as the **Service**. The **Server** is filled in for you.
4. **User name**: your Apple Account email address.
5. **Password**: paste the app-specific password (not your normal Apple password).
6. Pick a **Space** and choose **Add account**.

### Fastmail

1. In Fastmail, open **Settings › Privacy & Security** and make a new app password with access to calendars (and contacts, to sync them, and mail, if you will add mail too).
2. In TimeStack, choose **iCloud, Fastmail or another CalDAV server**, then pick **Fastmail** as the **Service**.
3. Enter your Fastmail address as **User name** and the app password as **Password**, then choose **Add account**.

### Nextcloud or another CalDAV server

As for Fastmail, with your server's address as **Server**. For Nextcloud it ends in `/remote.php/dav/`.

### A calendar link

1. Copy the link from the website (it often ends in `.ics` or starts with `webcal://`).
2. Choose **A calendar link (.ics)**, paste it into **Link**, give it a **Name**, pick a **Space** and choose **Subscribe**.

### Choose the space of each calendar

In **Settings › Accounts**, choose **Manage** next to **Calendars and spaces**. Choose the right space for each calendar, for example **Work** for the work calendar. With many calendars, search for one first.

Calendars sync every 2 minutes, and calendar links every hour. **Sync now** syncs at once. To sync one account, open its menu (**…**) and choose **Sync now**; choose **Turn off automatic sync** there to keep it from syncing on its own.

---

## 6. Connect your mail

**Gmail and Outlook** mail come with the Google or Microsoft account from [section 5](#5-connect-your-calendars). Nothing more is needed.

**Any other mailbox** (Fastmail, Gmail with an app password, iCloud Mail, Yahoo, your own server). You can add as many as you like; **From** in a new email picks which one sends.

1. Make an app password at your mail provider:
   - **iCloud Mail:** account.apple.com › Sign-In and Security › App-Specific Passwords. For several Apple accounts, add each as its own mailbox.
   - **Gmail:** turn on 2-Step Verification, then make one at myaccount.google.com/apppasswords. Signing in with Google ([section 5](#5-connect-your-calendars)) is simpler where it is offered.
   - **Fastmail:** Settings › Privacy & Security. **Yahoo:** Account security.
2. In **Settings › Accounts**, choose **Add account**, then **Any other mailbox (IMAP)**.
3. Pick your provider as the **Service**. For well-known providers, **Incoming** and **Outgoing** are filled in for you. For your own server, ask your provider for these two addresses.
4. Fill in **Name** (the name people see on your mail), **Email address** and **Password**. Leave **Sign-in name** empty unless your provider signs you in with another name than the address.
   - **iCloud Mail with your own domain** (iCloud+ Custom Email Domain): type the address on your domain, such as `me@example.com`, as the **Email address**, and your `@icloud.com` address as the **Sign-in name**. iCloud signs in only with the `@icloud.com` address; mail is sent from the address on your domain, and mail to it arrives in the same mailbox.
   - **More addresses in the same mailbox** (more addresses on your domain, say): list them under **Other addresses**, one per line or separated by commas. You can paste a whole list. To change them later, choose **⋯** next to the mailbox in **Settings › Accounts**, then **Edit addresses**. **From** in a new email then offers each of them, and a reply goes out from the address the email was sent to. Add only addresses your provider lets you send from; for iCloud, the ones set up under Custom Email Domain.
5. Pick a **Space** and choose **Add mailbox**.

Open **Mail** on the left of the window to read it. Images from senders are blocked until you allow them, in one email or always for a sender.

> **Outlook.com, Hotmail and Microsoft 365** accept only Microsoft's own sign-in, not a password, so they cannot be added as an IMAP mailbox. Use **Microsoft 365 or Outlook.com** in [section 5](#5-connect-your-calendars). To see an Outlook calendar without signing in, publish it in Outlook on the web (**Settings › Calendar › Shared calendars › Publish a calendar**) and add its ICS link as **A calendar link (.ics)**. Anyone with that link can see the calendar, so treat it like a password.

> **Your passwords stay safe.** TimeStack keeps them in Windows Credential Manager, sends them only over encrypted connections and only to the account's own server, and never writes them to its files, backups or log.

**Moving from Thunderbird?** Open **Settings › Import**. TimeStack finds your Thunderbird accounts and Local Folders and brings them in.

---

## 7. Everyday use

| To | Do this |
| --- | --- |
| Add an event | Press **N** in the window, or **Ctrl+Alt+Space** in any app, and type in plain words: `Lunch with Sam fri 12:30 1h #life` |
| Add a task | Start with "task": `task call the bank fri` |
| Find anything | **Ctrl+K** opens the command palette: events, tasks, settings and actions |
| See your day | **Today**, or the tray icon |
| Snooze a reminder | **Snooze** on the Windows notification |
| Join an online meeting | **Join** on the notification |
| Focus | Start the focus timer on **Today** |
| See how your week went | **Insights** |

From a terminal you can also type `timestack add Dentist tue 9am` or `timestack agenda --days 7`.

---

## 8. Turn on backups

Calendars and mail are safe at Google, Microsoft and your other accounts. **Backups keep everything else**: your settings, spaces, habits, countdowns, focus sessions and the events kept only on this PC.

1. Open **Settings › Backup and restore**.
2. Under **Password**, choose **Set password**. Type a password twice, then choose **Set password**. Backups are encrypted with it.
   > [!WARNING]
   > Write the backup password down somewhere safe, such as your password manager. Without it, nobody can open a backup, including you.
3. Under **Where**, choose **Change** next to **Backup folder**, enter the folder's path, and choose **Save changes**. Pick a folder that is not only on this PC: a USB drive, a OneDrive or Dropbox folder, or a shared folder on your home server.
4. Choose **Back up now** once to check that it works.
5. Set **Back up automatically** to **Every day** or **Every week**, and choose how many to **Keep**.

---

## 9. Move to a new PC, or use two PCs

> Copying the data folder to another PC does not work for an installed TimeStack: the data is encrypted with a key that stays on the old PC. Use the steps below instead.

Your calendars and mail live in their own accounts, so on each PC you sign in to them again. Your settings travel in a file you carry yourself.

### Your settings and spaces: a settings file

1. On the old PC, open **Settings › Backup and restore** and choose **Export settings**. A file named **TimeStack settings** with today's date appears in Downloads.
2. Copy it to the new PC (a USB stick, email to yourself, OneDrive).
3. On the new PC, choose **I already use TimeStack › Choose the settings file** in the setup, or **Import settings** in **Settings › Backup and restore**.

The file holds your settings and spaces, and no passwords or accounts. Choices that belong to one PC (start with Windows, the backup folder, the app lock) stay as they are on the new PC.

### Your calendars and mail: sign in again

On the new PC, add each account again in **Settings › Accounts** ([section 5](#5-connect-your-calendars) and [section 6](#6-connect-your-mail)). Their calendars and mail come back by themselves.

### TimeStack's own events, tasks, habits and countdowns: a backup

1. Install TimeStack on the new PC ([section 2](#2-download-and-install)).
2. Open **Settings › Backup and restore**.
3. Choose **Change** next to **Backup folder**, enter the path of the folder that has your backups, and choose **Save changes**.
4. Next to **Restore a backup**, choose **View backups**.
5. Choose **Restore** next to the backup you want, type the **Backup password**, and choose **Restore backup**.

Account passwords are never put in backups or settings files, for your safety.

### Two PCs at once

Set up both the same way with a settings file. Each PC gets calendars and mail from your accounts, so those stay the same on both. Events and tasks you keep only in TimeStack stay on the PC where you made them; to have them on both, put them in a Google, Microsoft or CalDAV calendar instead.

### Lock TimeStack (optional)

To ask for your Windows PIN, fingerprint or face before TimeStack shows anything:

1. Set up Windows Hello first, if you have not: **Windows Settings › Accounts › Sign-in options**.
2. In TimeStack, open **Settings › Privacy and security** and turn on **Lock TimeStack**. Windows asks you to confirm once.
3. Choose **Lock after** (15 minutes at first, or **Only when the window opens**).

TimeStack then locks when you close it to the tray, after that time away, or when you choose **Lock now**. Reminders still arrive while it is locked.

### Switch to the Microsoft Store version

The Microsoft Store version runs on Windows 10 (version 2004 or later) and Windows 11 and is a purchase. New releases are available there first, and the Store keeps it up to date. The GitHub version remains free, and preview builds are available only there.

The two versions keep separate data, even on the same PC. A backup moves your settings, spaces and contacts, and TimeStack's own events, tasks, habits, countdowns and focus sessions. Your accounts are added again, and their mail and calendars sync again.

> [!IMPORTANT]
> **On a preview build?** The Microsoft Store version does not list backups made by a preview build. First update the GitHub version to a release, not a preview build. It continues with the data of your preview build. Then make the backup below.

1. In the GitHub version, open **Settings › Backup and restore**. If there is no **Backup password** yet, set one and keep it safe. Then use **Back up now**, and note the **Backup folder** and the time.
2. Get TimeStack from the Microsoft Store and open it.
3. Choose **I already use TimeStack**, then **Restore a backup**. **Backup and restore** opens. If its **Backup folder** is not the one from step 1, change it. Choose **View backups**, and restore the backup from step 1: its name begins with **TimeStack backup** and has the date and time. Backups that begin with **TimeStack Store backup** are from the Microsoft Store version.
4. Add your accounts in **Settings › Accounts**.
5. Check that everything you need is there.

> [!IMPORTANT]
> **Before you uninstall the GitHub version:** a backup does not have drafts marked Encrypt (other drafts are in your mailbox's Drafts folder), emails waiting to be sent, email you imported from files, snoozed emails, follow-ups or your OpenPGP keys. Send the emails, or copy the encrypted drafts. Keep the files that you imported email from. Save a copy of your own OpenPGP keys under **Settings › Mail › Encryption**: without them, you cannot read email encrypted to you.

On the same PC, both versions use the same backup password, and the same AI keys. If you change or remove one, it changes in both. Each version deletes only its own old backups.

While both versions run, both can notify you of the same events and email. In the GitHub version, turn off **Start with Windows**, then quit it from its tray icon. Once you have everything in the Microsoft Store version, you can uninstall the GitHub version. Leave **Also delete my TimeStack data** unticked until you are sure that you no longer need that data.

---

## 10. AI features (optional)

AI is **off** until you add a key. With it on, TimeStack can summarize email threads, draft replies, write parts of an email from your description, suggest the next words as you write, find dates in mail, answer questions about your plans and write a daily brief. Nothing is sent, accepted or moved without your click.

1. Get an API key from a provider, for example [Anthropic (Claude)](https://console.anthropic.com), OpenAI or Google Gemini. Providers charge for use; check their prices. Or install [Ollama](https://ollama.com) or LM Studio to run a model on this PC, with nothing sent away.
2. Open **Settings › AI** and turn on **AI features**.
3. Under **Provider**, choose your **Provider**, choose **Add key**, paste the **API key**, and choose **Save key**. For Ollama or LM Studio, check the **Server address** instead.
4. Choose **Check connection**. It should say the connection works.
5. Optional: under **Where it can help**, choose which **Spaces** may use AI, turn on **Suggest as I write** for gray suggestions while you write email, and turn on **Show what will be sent** to review each request first.

**Writing email with AI:** in a new email or reply, type **/** at the start of a line (or choose **Write with AI** above the message), describe what to write and press Enter; the text goes where the / was. Select text to make it shorter, more formal, friendlier or correct. With **Suggest as I write** on, the next few words show in gray when you pause; press **Tab** to use them.

**Elsewhere:** under an email, **Reply ideas** and **Offer my free times**, or tell AI what to reply; **What needs me** in the inbox; a question typed in the mail search box; words quick add cannot read ("every other Friday at Café Luna"); **Plan my day** on Today; **Prepare** in an event's details; **Write it with AI** in Insights' weekly review.

The key is kept in Windows Credential Manager.

**Free, on this PC:** [Run AI on your own PC](LOCAL-AI.md) shows how to install Ollama, which open-source model suits your PC's memory, and what to type in **Model**. **Settings › AI** links to it with **How to set it up** when Ollama or LM Studio is chosen.

---

## 11. Updates

TimeStack checks for a new version once a day and **asks before installing** it. To check now: **Settings › About › Check for updates**.

- An update replaces only the program. Your settings, events and mail stay as they are.
- Every update is signed. TimeStack refuses one whose signature is not valid.
- **What's new** under **Settings › About** shows the changes in your version.
- To try new versions early, turn on **Get preview builds** under **Settings › About**. TimeStack then also offers pre-releases, such as **0.2.0-beta.1**, which come before the release (0.2.0) and can have rough edges. With it off, you get only releases.
- A pre-release works on its own copy of your data (`%LOCALAPPDATA%\TimeStack Preview`), made from the release's data when it first starts, so a pre-release never changes what the release uses. When the next release arrives, it continues from the pre-release's data. If you go back to an older release by installing it yourself, it opens the data it had before the pre-release. Nothing is copied while the other kind is still running, and the last three folders replaced are kept beside the folder as `.previous`, `.previous-2` and `.previous-3`. A version too old to open data a newer one wrote says so and leaves it as it is.

---

## 12. Troubleshooting

### Installing and starting

#### Windows says "Windows protected your PC"

Choose **More info**, then **Run anyway**. This appears because TimeStack does not yet have a paid Windows code-signing certificate.

#### Nothing happens when I start TimeStack

It is probably already running in the tray. Click the **^** arrow at the right end of the taskbar and click the TimeStack icon.

#### TimeStack does not start with Windows

Check **Settings › General › Start with Windows**. Then open **Task Manager › Startup apps** and make sure TimeStack is **Enabled**.

### Accounts

#### "Google sign-in is not set up in this build of TimeStack"

This copy of TimeStack was built without Google's or Microsoft's client ID. Download the official release from the releases page. CalDAV accounts, IMAP mailboxes and calendar links work in any build.

#### The browser opened, but TimeStack still waits

Finish the sign-in in the browser and allow access. If you closed the browser tab too early, choose **Cancel** in TimeStack and try again.

#### iCloud, Gmail or Fastmail says the password is wrong

Use an **app password** made for TimeStack, not your normal password ([section 5](#5-connect-your-calendars) and [section 6](#6-connect-your-mail)). Copy it without spaces at the start or end.

For iCloud Mail with an address on your own domain, the server answers "did not accept the user name or password" until your `@icloud.com` address is in **Sign-in name**.

#### "unencrypted connections are only for a mail bridge on this PC"

The incoming or outgoing server starts with `imap+plain://` or `smtp+plain://`, which sends the password as readable text. Use `imaps://` and `smtps://` (or `smtp://` on port 587), which every mail provider supports.

#### Email you send lands in the recipient's spam

TimeStack sends through your provider's server, which signs each message (DKIM). Whether it lands in the inbox mostly depends on your domain's DNS records and its reputation:

1. **Your name**: set it in **Settings › Mail › Names and signatures**, so the email comes from "Alex Morgan" rather than a bare address.
2. **SPF and DKIM**: for an iCloud+ custom domain, iCloud shows the records to add under **Custom Email Domain**. Your provider's setup page lists its own.
3. **DMARC**: add a TXT record named `_dmarc` on your domain, such as `v=DMARC1; p=none; rua=mailto:you@example.com`. Gmail and Yahoo expect one. Once reports show your mail passing, change `p=none` to `p=quarantine`.
4. **Train the filter**: a new domain has no reputation yet. Choosing **Not spam** in the recipient's mailbox, and having them add you as a contact, helps the next emails through.

#### An email to one of a mailbox's other addresses does not arrive

Every address of a mailbox (**⋯** › **Edit addresses** in **Settings › Accounts**) is listed under the mailbox in Mail. TimeStack shows what the provider puts in that mailbox's folders, so check that the provider delivers the address there: for an iCloud+ custom domain, open **iCloud › Custom Email Domain** and make sure the address belongs to you, not to another member of your family group.

#### An account shows "Problem: …"

Open **Settings › Accounts** and read the message next to the account. Most often the password was changed or the sign-in expired: choose **⋯**, **Remove**, then **Remove account**, and add it again. Removing an account from TimeStack deletes nothing on the account's server. Email imported from files may not come back.

### Reminders

#### Reminders do not appear

1. Check **Settings › Notifications** in TimeStack.
2. Open Windows **Settings › System › Notifications** and make sure notifications are on for TimeStack.
3. Check that **Do not disturb** is off in Windows.
4. For email, check **New email** and **Email by space** in **Settings › Notifications**. With **Every 5 minutes at most**, new email can wait up to 5 minutes for its notification.

#### A notification does not play my own sound

Your own sound does not play while **Do Not Disturb** is on in Windows or an app is full screen. If **Settings › Notifications › Sounds** says that the file is not on this PC, choose **Change**, then **Choose a file** again. Your own sound needs Windows 11, version 24H2 or later.

### Backups and settings files

#### I forgot the backup password

A backup cannot be opened without it. There is no way around this, by design. Set a new password and make a new backup; older backups stay locked.

#### "This is not a TimeStack settings file"

Pick the file made by **Export settings** (its name starts with **TimeStack settings**). A backup file (`.tsbackup`) is restored under **Restore** instead.

---

## 13. Removing TimeStack

**Installed with the installer:** open Windows **Settings › Apps › Installed apps**, find **TimeStack** and choose **Uninstall**. Your data is kept in case you install again, unless you tick **Also delete my TimeStack data**.

**Portable copy:** right-click the tray icon, choose **Quit TimeStack**, then delete its folder.

Account passwords stay in Windows Credential Manager. To remove them, open **Credential Manager › Windows Credentials** and remove the entries that start with `TimeStack/`.

---

## 14. Asking for help

Open an [issue](../../../issues) and include:

- what you did, what you expected, and what happened instead;
- the TimeStack version (**Settings › About**) and your Windows version (`winver`);
- the exact text of any error message.

Please do not include passwords, keys, or the content of private email.
