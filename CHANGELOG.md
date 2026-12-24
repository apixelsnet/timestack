# Changelog

Changes that matter to people using TimeStack. Versions follow [Semantic Versioning](https://semver.org) (`MAJOR.MINOR.PATCH`).

## Unreleased

### Added
- **Match Windows** in Settings › Appearance › **Accent color** uses the accent color of Windows and follows it when you change it there.
- **Tasks have a page.** Every open task by when it is due (Overdue, Today, Tomorrow, Next 7 days, Later), a box to add one in plain words, and the tasks done in the last 30 days.
- **Calendar keys:** D, W, M and A change the view, T goes to today, ← and → move through time.
- **Drag over empty time** in Calendar to add an event of that length, and drag a task or an all-day item onto a time or another day.
- **A reminder for one event.** **Reminder** in the event window: as in Settings, never, or from 5 minutes to 1 week before. An all-day event can remind at 9:00 on its day or days before.
- **This and later.** Change or delete one time of a repeating event, that one and the later ones, or all. How it repeats can be changed too.
- **Breaks.** When the focus timer ends, take a break of 5, 10 or 15 minutes with one click; its end offers the next focus.
- **On the taskbar icon:** the number of unread emails, and the progress of the focus timer. Both can be turned off in Settings › General.
- **Trends in Insights.** Time in events, focus, meetings, tasks done and habits over the last 4, 8 or 12 weeks, as charts or a table, with the average and how the later weeks compare.
- **Contacts in step with your accounts.** **Sync contacts** with Google Contacts, Outlook, or iCloud, Fastmail, Nextcloud and other CardDAV servers. Turn it on in the menu of an account in Settings › Accounts. Changes go both ways; encryption keys and favorites stay on your PC. **Kept in** shows where a person is, and puts a new one into an account or on this PC only. TimeStack asks Google or Microsoft for your contacts only when you turn this on.
- **Privacy policy** in Settings › About and in the window that adds an account opens TimeStack's privacy policy, now on [its own website](https://timestack.apixels.net/).
- **Right-click** an event, a task, an empty time, a day or an email for its actions, among them **Duplicate** and **Move to tomorrow**.
- **Ctrl+Z** takes back your last change, also after its message is gone.
- **More languages (preview).** Settings › Language and time › **Language** now also offers Italian, Dutch, Korean and Chinese (Simplified), translated with the help of AI like the others, in the window, the tray, notifications and the sign-in page. With **Windows language**, Traditional Chinese (Taiwan, Hong Kong, Macao) is not shown the Simplified text: TimeStack takes the next language chosen in Windows, or English.
- **The Microsoft Store version on Windows 10.** The Store package now installs on Windows 10, version 2004 or later, as well as Windows 11. The Widgets card stays Windows 11 only, so Settings mentions it only there. About now says **Windows 10 and 11, 64-bit**.
- **Print.** Print (Ctrl+P) in Mail prints the email you are reading, with its subject, people and date, and its images only when they show. In Calendar it prints the days you see: the day, the week, the month or the agenda's two weeks, with times, titles and places, and busy time as Busy. Windows' print dialog can also save a PDF.
- **Attachment preview.** An image or PDF in an email opens in a preview in the window, with ← and → through the email's other images and PDFs and **Open in its app**. It is read from the email each time and never saved to disk. Other files open in their app, as before.
- **Block sender.** **Block** in an email moves it and the other email from that sender in the list to Spam, and adds a rule, Block <sender>, that moves their next email there too, with Undo. Rules can now Move to Spam.
- **Habits ask when a session ends.** Under a habit, Today asks "Did you do it?" once a planned session has ended, with **Done** and **Not today**, and a notification asks too, with **Done**. A day you forgot can be logged the next day with **Log yesterday**, or skipped.
- **Logging a habit ticks its session in the calendar**, and ticking the session logs the habit.
- **Sync one account.** The menu of an account in Settings › Accounts has **Sync now**, and **Turn off automatic sync** for an account you want to sync by hand.
- **Change repeating events of Google and Outlook calendars.** Edit a time and choose **This event** or **All events**; **Delete** asks **This time** or **Every time**. Dragging a time moves it alone.
- **Tasks stay in step with Google Tasks and Microsoft To Do.** After you import an account's tasks, changes go both ways: a task changed, checked off or deleted here changes there, and new tasks and changes there come in when the account syncs. **Stop syncing tasks** in the account's menu (Settings › Accounts) ends it. TimeStack now asks to change tasks, not only read them. An account added earlier still brings in its tasks; Today and Settings › Accounts ask to **Sign in again**, and the changes you make here wait on this PC until you do. A change that cannot be sent for another reason, such as no connection, is sent at the next sync. Todoist tasks still come in once.
- **Sign in again** in the menu of a Google or Microsoft account renews its access in place. The account, its calendars and its email stay; signing in as another person is refused.
- **Older email for Outlook.** **Download older email** in Settings › Storage now works for Outlook mailboxes too, with the same cost shown first and the same daily limit.
- **A colored folder pane in Mail.** Each folder has a color, and its count shows unread and total, such as "14 / 41" (Settings › Mail › **Folder counts** shows unread only). Add folders to **Favorites** from their **⋯** menu, open the folders of each account in a section of its own, and find emails sent later in **Scheduled**. In a narrow window, **Folders** opens the pane.
- **Your own folders.** IMAP folders, Gmail labels and Outlook folders sync with the others and show under each account in the folder pane. Make, rename and delete them from there, and move email to them with **Move to** (V) or by dragging it onto a folder.
- **Search words and saved searches in Mail.** Search with `from:`, `to:`, `subject:`, `has:file`, `has:link`, `is:unread`, `in:`, `after:`, `before:`, `space:` and `stack:`; each word shows as a chip you can take out, and the box suggests people after `from:` and `to:`. **Save search** keeps a search under a name, under **Searches** in the folder pane with its unread emails and in the command palette; edit them in Settings › Mail › **Saved searches**.
- **A person's email and files.** A contact in Contacts shows **Recent email** and **Files** with them, each opening in Mail, and **Show all**. In any email, the sender's name opens their card, with the same lists and **Write**, **Search their email** and **Add to Contacts** (or **Open in Contacts**). The search word `with:` finds email from or to someone.
- **Keyboard shortcuts and tips.** Press **?** or **Ctrl+/** for the shortcuts, with those of the page you are on first. Each page shows a short tip the first time; **Settings › General › Show tips** turns them off.
- **What's new after an update.** The highlights of the new version in a list, with the one you pick shown beside it in its own color and **Show me** to try it; once after the update, and from **Settings › About**.
- **The command palette finds more.** Mail folders, people, emails by subject and every setting; each action shows its shortcut, and the commands you ran last come first.
- **Why is this here?** An email in Updates, Newsletters, Plans or Receipts says why it is there, and **Move to People** moves it and the sender's next emails.
- **Quick add examples** to put in the box and change.
- **A narrow folder pane.** **Ctrl+Shift+B** folds the pane of Mail to icons with a dot for unread; in a narrow window it shows that way instead of hiding.
- **Languages (preview).** Settings › Language and time › **Language** is **Windows language** at first, the first of the languages chosen in Windows that TimeStack offers (from the very first start, also in the tray and notifications), or shows TimeStack in German, French, Spanish, Portuguese (Brazil), Japanese or Arabic, which turns the window right to left. These translations were made with the help of AI: a notice says so, in the language with the English beside it, and **Report a translation problem** (also in About and the command palette) opens a GitHub form with the language and page filled in. So far the window's frame, the command palette, shortcuts, tips, What's new, the Settings menu, Today, Calendar, Insights, Mail, Contacts, the Settings pages, the dialogs (first start, accounts, events, habits, spaces, updates) and the notices are translated, with day and month names, dates and repeat rules in the language; and the tray menu, notifications and the page shown after signing in follow the language too. **Date format** (Settings › Language and time) now sets the order of short dates (it was not used before), and the 12-hour clock writes AM and PM in the language.
- **Drafts on your mail server.** A draft now goes to the Drafts folder of its mailbox (IMAP, Gmail or Outlook) a few seconds after you stop writing, so you can finish it in another mail app, and is deleted there when you send or discard it. A draft started on your phone or another computer opens in New email from Drafts; the draft you save from it takes its place. Drafts marked **Encrypt** stay on this PC.
- **@mentions in a new email.** Type @ and a name to mention someone: they show as a chip in the text and are added to To, with **Undo**. Sent, a mention is bold with a link to write to them.
- **Guests on events.** Invite people to events on Google, Outlook and Fastmail calendars: their server emails the invitations, and their answers show. See when guests are free, and **Find a time** offers the next three times when everyone is free. New events can be saved to Google and Outlook calendars from the event window. A person's card shows your upcoming events with them.
- **A Windows Widgets card** in TimeStack from the Microsoft Store: open Widgets (Win+W) and add **TimeStack: Today** to see what is next today, with Today and New event buttons. The Store copy now installs the Windows App Runtime with it.
- **Downloads you can check.** Each release on GitHub has `SHA256SUMS.txt` with the SHA-256 of its files, and a build attestation that `gh attestation verify` checks. See SECURITY.md › Checking a download.

### Changed
- **Motion:** the mark of a choice slides over from the one before, a task you check off is struck through and then moves below the open ones, and a day opens out of its cell in Month. Nothing moves with **Reduce motion**.
- Calendars that sync are kept for 13 weeks back, not 60 days. Google and Outlook calendars are read in full once for it.
- An event of several days is one bar over its days in Month.
- The buttons over an email stay on one row. The less used ones (Pin, Mute, Print, Make a task, Add to Contacts, Block sender) are behind **⋯**.
- A message with a button stays longer, shows the time left, and waits while you point at it.
- **Quick add reads repeats without AI**: `gym every monday 7-8am`, `every weekday`, `every 2 weeks`, and also `tonight`, `noon`, `next week` and `in 3 days`.
- **The command palette** finds words in any order and forgives a typo. New in it: Go to Contacts, Go to Insights, Day view, Agenda view, Print the calendar, Sync now and Lock now.
- A past event keeps an edge in the color of its space, and a done task is struck through in Month and Agenda too.
- A new Outlook mailbox first syncs the last 90 days, as other mailboxes do. Older email comes when you ask for it.

### Fixed
- **Repeating events:** dragging one time changed them all, and a new date for one was not kept. A drag now moves that one, with Undo.
- **Travel time** is kept when an event is saved to a Google or Outlook calendar.
- **Repeating tasks:** checking off one day marked every day done. Each day is now done on its own.
- **Overdue tasks** no longer vanish from Today: they stand above today's tasks, with **Move to today** and **Move all to today**, both with Undo.
- **The focus timer** keeps running when the window is closed to the tray, is recorded when it ends, and tells you with a notification. Quitting TimeStack pauses it.
- **Events before 7:00** were drawn at 7:00 in Day and Week. The calendar has all 24 hours now and opens at 7:00, or at an earlier event. The days and all-day items stay in sight while you scroll.
- In a window narrower than 820 pixels an email did not show when you chose it. It now takes the place of the list, with a button back.
- Enter in the title of an event you were editing saved it and opened the editor again.
- **Event details** in Calendar no longer cover the bar with New event and Search, and stand beside the days when there is room.
- **Stacks** in Calendar cut their last line in half. They show whole lines, with "+2 more" when there is no room.
- **Insights** showed too little for weeks you had not opened in Calendar.
- **Quick add** in the window and `timestack add` read some words differently, and a date such as 3/12 did not follow **Date format**. They read the same now.
- Small gray text is darker in the light theme, and messages that were always in English are translated.
- **Contrast themes** of Windows show what is selected, switched on and today.
- **Signed email from GnuPG to a key made in TimeStack** showed its signature as bad: the key asked for no hash, so GnuPG signed with SHA-1. New keys ask for SHA-512 or SHA-256, and a key you made before is updated the first time it is used; people who saved your old public key get the new one with your next email.
- **.vcf files from Outlook and Apple Contacts** read better: names and notes with accents from Outlook (also in older files), the address and number marked preferred first, and birthdays without a year from Apple.
- **Join** finds the call in links wrapped by Outlook's Safe Links or Google's redirect, in Meet links written without https://, and in Teams links on its newer addresses.
- **Reply ideas on email you are only copied on** are notes from someone copied (a thanks, "Noted.", a question), no longer an answer, a decision or a promise to act for the people it was written to. With qwen3:8b such a reply came up in 49 to 52 of 60 tries; now in none.
- The folder pane of Mail could not be opened in a window narrower than 1180 px.
- serde_json is updated to 1.0.157 for two advisories: very deeply nested JSON from a server could overflow the stack (RUSTSEC-2026-0650), and a check of raw JSON values could be skipped (RUSTSEC-2026-0649).
- Changing an Outlook event no longer cuts its notes to their first lines.
- lettre, which sends email over SMTP, is updated to 0.11.26 for five advisories (RUSTSEC-2026-0665 to RUSTSEC-2026-0669). TimeStack uses none of the affected parts: it sends only its own finished message, to checked addresses.
- serde is updated to 1.0.230, as 1.0.229 was withdrawn by its authors.

## 1.1.0 (2026-12-02)

### Added
- **TimeStack in the Microsoft Store.** New releases are available there first. In the GitHub version, Settings › About has a link to the Store and a guide for switching. The Store version is a purchase and requires Windows 11. The GitHub version remains free, and preview builds are available only there.
- **Countdowns change as the day comes near.** In the last 7 days, they have the color of their space and a dot for each day. On the day, they have a star and, when an event that day has the same name, say when it starts or ends.
- **Fewer notifications of new email.** Emails that arrive close together are one notification, such as "5 new emails", and the next one comes at least 5 minutes later. **New email** in Settings › Notifications changes that, from as it arrives to once an hour.
- **Email by space.** Choose all email, people only or no notifications for each space.
- **Each kind of notification can have its own sound**: another sound of Windows, none, or your own .wav file (Windows 11, version 24H2 or later). The Windows default stays until you choose another. Your own sound does not play while Do Not Disturb is on in Windows.
- **Mark as read** on Today's **Email that needs you**, with Undo.
- **Rules can be named, edited, reordered and turned off.** A new or edited rule shows which of your newest inbox emails would match, and **Delete** has Undo.
- **World clocks can be edited.** Time zones can be searched, and **Remove** has Undo.
- **Plan finds better times for a habit.** It suggests every session left this week, else next week, at most one a day, and adds nothing until you choose **Add**. The times are free, on days without travel, and preferably spread out, in the hours of the habit's space, at your usual days and times, on lighter days, and not right beside something else. You can change or leave out each one, and Undo takes back all that were added. When AI is on, it chooses among those free times, and TimeStack checks its choice. Otherwise, or when its answer cannot be used, the times above stay. **Plan** also lists what is planned already, with **Remove**.
- **A habit has a Best time**: any time, morning, afternoon or evening. The habits card shows the next session.
- **Long lists in Settings can be searched.** Trusted senders, rules, templates, calendars and backups show 50 at a time, with a search. It finds what contains your words. With * (any characters) or ? (one character), it finds what matches as a whole, such as `*@example.com`.
- **The title bar shows a download of older email on every page**, such as "Downloading email 34%", and opens its progress. The message at its start has **Show progress**, Settings › Storage has a progress bar, and a message says when it ends.
- **You decide whether to download older email.** When you choose a longer **Offline mail** period in Settings › Storage, TimeStack first shows how many older emails each IMAP and Gmail mailbox has and what they cost: about how much disk space and internet data, at least how many days, and what else changes. No mailbox is chosen for you. Choose the ones you want and **Download**, change the period without downloading, or cancel. **Download older email** asks again at any time. It runs in the background, at most about 1 GB a day for each mailbox, shows its progress, can be stopped, and goes on after a restart. Older email brings no notifications or automatic replies, and your rules can sort or mute it but do not archive, delete, star or mark it read. Trash, Spam and Drafts are left out. Over IMAP, Gmail's inbox and sent email is not downloaded again from All Mail. Older email cannot be downloaded for Outlook yet.
- **Always show images from a sender.** The bar that says an email's images are blocked has **Always show from this sender** next to **Show images**. **Manage** next to **Trusted senders** in Settings › Mail lists them, each with **Remove**, which has Undo.

### Fixed
- **Notifications open in the version that shows them** when both the Microsoft Store version and the GitHub version are installed. Installing the Microsoft Store version no longer takes over the links of the GitHub version.
- **A new copy of TimeStack makes no automatic backup before it has something to back up.** If the backup password was still on the PC, an empty backup could be the newest one after a new install or a switch to the Microsoft Store version. The backups of the Microsoft Store version have their own name, so it and the GitHub version do not delete each other's.
- **Removing an account deletes its email from this PC.** Earlier versions kept it, and address suggestions used it. TimeStack now says what is deleted, and deletes it in the background while you go on working, also after a restart. Nothing is deleted from your mail server.
- **You decide about email of accounts you removed earlier.** Settings › Storage shows it, and **Delete email** asks first.
- Emails waiting to be sent from a removed account are canceled. They were tried again every minute. An email you take back while it is being sent no longer comes back to be sent.
- A sign-in that is renewed, or other addresses that are saved, just as you remove an account no longer bring some of it back.
- **Sender initials show for mailboxes without a space.** So do icons on Today and in the agenda, stacks in the calendar and the check boxes of tasks.
- The title of a mail list is no longer cut off. **What needs me** and **Mark all as read** have their own line.
- **See the full changelog** in the update window looks like a link.
- **Mark all as read no longer takes in the whole inbox after What needs me.** **What needs me** now shows only the emails that need you, and the button says how many it marks, such as **Mark 2 as read**. This view stays on until you turn it off, also when its last email goes.
- **More than 50 unread emails, or an unknown number in a long list, are marked as read only after a question**, and Undo shows for up to 20 seconds.
- Emails you selected that the view then hides are no longer changed. J, K and the arrow keys stay on the emails that show, and so does the email that opens after Archive or Delete. With emails selected, E, Delete, #, S and U change those, not the open one.
- Emails could not be clicked after the view was turned on and off quickly.
- "Today" fits in its countdown, and **Edit** is on the same line.
- **Email that needs you shows only unread email**, so an email goes once you open it. **Read** is now **Open**, and shows the email also when a search left on in Mail does not find it. One-time codes and sign-in links, email you answered, and events that are over are left out, and a question mark in a link no longer counts as a question. With AI, **What needs me** no longer sends one-time codes.
- **Clicking the notification of an email opens that email.** It opened Today.
- With notifications for people only, newsletters that came in at the same time could hide an email from a person.
- Email that a rule archives, deletes or marks as read no longer brings a notification.
- **No reply yet** waits until the Do not disturb hours end. So does the daily check for an update, unless updates install on their own. Update notifications are silent when notification sounds are off.
- A control character in a subject no longer keeps its notification from showing.
- **Plan no longer puts the sessions of a habit one after another.** It took the first free time from 8:00 each time, and did not count what was planned. Sessions added before count too.
- A habit a few times a week can be edited and deleted. Only every-day habits had **Edit**.
- **Change** on the World clock of Today, and **Settings** on an encrypted email that could not be opened, showed an empty page. They open World clock and Encryption. When the Settings page you last used is not in this version, General opens.
- **Emails are no longer skipped when their server does not send them.** When an IMAP, Gmail or Outlook server refused an email or was too busy, TimeStack went on without it and never asked for it again. It still goes on, so one email cannot hold up the rest, but now asks for it again: in the next syncs, then less and less often, at least once a day, until it comes or is gone. Read or star changes in Gmail that could not be read are asked for again too. The first sync after this update also looks for emails skipped earlier in the time you keep offline (in Gmail, among its 2,000 newest emails). Found emails that are more than a day old are not announced and get no automatic reply; your rules apply to them.
- **Undo after Archive, Delete or Spam moves the email back on IMAP and Outlook.** Both give a moved email another ID, but TimeStack kept the old one. On IMAP, Undo could seem to work until the next sync; on Outlook, it failed without a word. Undo now puts each email back in the folder it was in, not always the inbox, and says when it cannot. A moved email keeps its pin, mute and snooze.
- Archiving a Gmail email that is in Trash or Spam takes it out of there.
- **Large unread counts are readable.** The count on the Mail button covered its icon from 1,000 unread on. It now shows 999+ there, with the exact number when you point at it and for screen readers. The folder list and Settings › Storage show exact numbers with commas, such as 17,595. Counts are of the email on this PC (see Offline mail), so they can be lower than on the server.
- When an IMAP server refuses a search or its list of folders, the sync says so. Before, it looked as if there was nothing new, or no folders.
- **Mark all as read marks only what the list holds.** With **Starred**, **Attachments**, **Has a date** or the "need you" filter on, it marked every unread email of the folder. It also waits for a search you just typed, and cannot be started twice.
- **Marking email as read no longer holds up the app.** It runs in the background and in batches, with its progress in place of the button, and goes on when you change lists or close the window. Many emails go in one request to the mail server. TimeStack looks up copies of an email through an index instead of reading the mailbox for each one, and no longer writes the whole email, attachments included, to mark it. Opening an email does not wait for its server either.
- **Mark all as read has Undo**, which marks unread again only the emails it changed. When some could not be marked, it says how many and why, and they stay unread.
- When a mail server refuses to mark or star an email, TimeStack says so. Before, it showed the change, and the next sync took it back.
- An email you star, archive or move while its server is still being asked for another change keeps both changes. Marks you make during a Gmail or Outlook sync are no longer put back.
- When a mail server has renumbered a folder, marking, moving and deleting stop and say so, instead of possibly changing other emails.
- **Has a date** finds emails beyond the page showing.
- The "need you" filter stays in the inbox. Before, it also narrowed other lists, where it could not be turned off.
- Pin, Mute and Snooze work on imported email.
- **Clicking any event in the calendar opens its details**, also one on a subscribed calendar or in a series kept elsewhere. Before, a click on those did nothing. Notes that a calendar keeps as HTML show as text.
- **Event titles in the calendar are no longer covered.** The label of the free time after a short event sat on top of its title; it now starts below the event. Short meetings back to back sit side by side, titles wrap where there is room, and pointing at an event shows its title, times and place. Today's column lines up with the other days.
- **A dropped IMAP connection no longer passes for a finished sync.** TimeStack connects again once and goes on from where it stopped; if that fails too, the account shows why. A mailbox's first download goes on from its last 20 emails instead of starting over.
- **A closed IMAP connection or a refused request can no longer remove mail from this PC.** TimeStack could take either for an empty folder.
- A change to an account (its space, its addresses) made while it was syncing is kept. Before, the end of the sync undid it.
- Settings › Storage counts the size of email in bytes; it counted the characters of email text, so it could show less than the email takes.
- Email from tools that write in a person's name (Jira's weekly update, "Ana Silva (Jira)") and email marked as machine-sent (`Auto-Submitted`) is sorted with notifications, not with people, so **What needs me** no longer asks you to reply to it. Mail already on this PC counts too.
- **What needs me** marks a notice that someone wrote to you elsewhere ("… messaged you on Google Chat", "… mentioned you") as **To do**.
- **Calendar links** copied from Google Calendar's page for viewing a calendar (an `embed?src=` or `?cid=` link) and from a published Outlook calendar's web page (`calendar.html`) now subscribe to the calendar file behind them. A calendar the server will not share now says it is private and what link to use (for Google: Secret address in iCal format), instead of "the server did not accept the user name or password".
- In a conversation, every email whose images are blocked now says so above its own text, with its own **Show images**. Before, only the email you opened did, so an earlier email (or a second copy) showed its images as broken pictures with no way to show them.
- **TimeStack no longer stops responding in Mail.** Switching spaces, choosing a chip such as Starred, or a sync made the mail list and the unread counts read every email of the folder once per email: minutes in a large mailbox, while the window showed "Not Responding". They now read only indexes and take milliseconds.
- Large emails no longer slow every list: the first start after updating rearranges the mail table once (the bodies and attachments now come last), then compacts the database. Nothing is removed, and search keeps working.
- The window keeps drawing while TimeStack works on the database or on mail: those commands now run off the window's thread.
- **The first start after this update no longer looks stuck.** TimeStack opens its data in the background: the tray icon and the window appear at once, and the window shows **Getting your mail ready** with how many emails are done, then while it builds the indexes and frees disk space, until it opens. The tray icon's tooltip shows the progress too. Opening TimeStack again during it brings up the same window instead of a second copy.
- Saving settings, Lock now, importing and exporting the settings file, and closing the window no longer wait on the database from the window's thread, so they cannot freeze the window while a sync is writing.
- **An IMAP mailbox no longer stays on "Not synced yet" for good.** A mail server that stopped answering mid-sync held that account's sync until TimeStack was restarted, and **Sync now** skipped it without a word. TimeStack now gives up after 2 minutes of silence and shows "the mail server stopped answering for 2 minutes" under the account, without waiting on each of the mailbox's other folders; the next sync tries again.
- **What needs me** no longer marks an email you are only copied on, or an automatic one such as a meeting recap, as "Needs a reply": such a mark is checked on this PC after the AI answers, and dropped unless the email asks you by name. Nothing more is sent to the AI for it.
- **Find dates** reads "tomorrow" and "next Friday" from the day an email was sent, on your PC's clock. Before, it counted from the day in UTC, or from today, and was often a day or a week off.
- The AI now knows when you are only copied on an email, so summaries say who it is for, and email times it reads are on your PC's clock. Your own address is no longer sent with an email thread.
- The morning brief no longer mentions emails to answer: it is given only your events and tasks, and sometimes made up replies that were due.
- **Reply ideas** are not offered for automatic messages (notifications, newsletters, receipts).
- **What needs me** reads the whole of an email a person wrote when its start is not enough (up to 10 of the newest, one request each), so a question at the end of a long email, or "no need to reply", is not missed. Show what will be sent lists those requests too.
- Settings › Accounts shows **Syncing…** on an account while its first sync runs, instead of "Not synced yet", and **Sync now** says which accounts are still syncing instead of "Everything is up to date."

### Changed
- **One design for lists and forms.** Spaces, connected accounts, backups to restore, AI keys, Rules, World clock, Copies in other calendars, Import tasks, Templates, encryption keys, plain-text signatures, Automatic replies, and the password and folder of backups open a window to add or change something, with a label above each field. Signatures are edited on a page of their own, beside their preview. Less-used actions are in **⋯**. The search shows only in lists of more than 8, and always in Trusted senders.
- **Removing an account or an AI key asks first**, and says what happens. Before, an account was removed at once, without Undo.
- The windows for events, habits, countdowns and accounts, and the form in Contacts, have their labels above the fields and buttons that say what they do, such as **Create event**. Tab stays in the window, and the focus goes back when it closes.
- **New passwords are typed twice.** This is for the backup password, also in the first-start setup, and the passphrase of a saved copy of an encryption key, as nobody can reset them. Deleting a key asks first in a window.
- Canceling a new template no longer leaves one behind.
- Many names and descriptions in Settings are clearer.
- **Settings is shorter and loads less.** Trusted image senders, rules, names and signatures, templates, encryption, world clocks, the space of each calendar, copies in other calendars, and restoring a backup open on pages of their own, with Back. Find a setting finds them. Settings, and each of these pages, loads when you open it, so the window loads about 18% less JavaScript when it starts.
- For IMAP and Gmail, syncs read at most the last 90 days on their own, also for a mailbox you add. Before, a new mailbox read the whole Offline mail period (at most 2,000 emails with Google sign-in). **All mail** now means all of it, not the last 10 years.
- In an IMAP folder with more than 2,000 emails on this PC, changes made elsewhere to all but the newest 2,000 show within about an hour, so that each sync stays short.
- Up to four accounts sync at the same time, so a slow server does not hold up the others.
- Mail does less work: typing in the search reads mail once, after a pause; a sync that finds nothing new does not read it again; Starred and Files open from indexes of their own; and checking for read and star changes reads only the emails that changed.
- Mail lists load 50 emails at a time, and more as you scroll to the end (or with **Show more**). **What needs me** and **Ask your mail** still read all your mail.
- Settings › Accounts is split into **Sync**, **Connected accounts** (each with an icon in its space's color, and its space) and **Calendars and spaces**.

## 1.0.0 (2026-11-28)

### Added
- **Sign in with Microsoft**: Microsoft 365 and Outlook.com accounts can now be added in official releases, with their calendars, mail and Microsoft To Do tasks. *(Settings › Accounts › Add account › Microsoft 365 or Outlook.com)*
- **Microsoft Store package**: each release is also packed for the Microsoft Store (MSIX). The Store copy is updated by the Store, keeps its own data, and starts with Windows through the Store's startup setting. *(Settings › About shows "Microsoft Store")*

### Changed
- Settings › About says whether TimeStack is a **Release** or a **Preview build**, instead of always "Preview".

## 0.3.0 (2026-11-28)

### Added
- **Drafts**: an email you are writing is kept in Mail › **Drafts** a moment after each change and when you close it, and opens again from there with a click. Sending it or **Discard** removes the draft. Drafts stay on this PC, without their attachments.
- **Refresh** in Mail checks every account for new mail now, without waiting for the next sync.
- **Encrypted email (OpenPGP)**: make a key for your address or add an Ed25519 key you have (Settings › Mail › Encryption), then **Encrypt** and **Sign** next to Send. Email is encrypted to every recipient's key (from Contacts, or sent along in their email) and to yours, with the subject hidden as "..." by default. Encrypted email opens with your key, showing whether the sender's signature matches; it is never stored readable and never sent to AI. Works with Thunderbird, Proton Mail, GnuPG and Mailvelope.
- **Contacts**: an address book on your PC, a section of its own: names, email addresses, numbers, company, job title, birthday (with or without the year), address, web pages, notes and favorites. To and Cc suggest people as you type, from Contacts and from your mail. **Add to Contacts** on an email, **Write** on a person, **Import .vcf** and **Export .vcf** for Outlook, Google Contacts and Apple Contacts.
- **Birthdays calendar**: birthdays from Contacts show as all-day events ("Sam Lee turns 36"), read-only, with **Open in Contacts**.
- **Remind me if no reply**: choose a reminder next to Send; the email waits in Mail › **Waiting for reply**, and a notification comes if nobody answers in time, with **Write a follow-up** and **Done**. Settings › Mail sets what a new email starts with.
- **Templates**: saved text put into an email with **Templates**, with {first name}, {name}, {my name}, {date}, {day} and {subject} filled in; save the email you are writing as one. *(Settings › Mail › Templates)*
- **Signatures with your details, header and footer**: name, pronouns, job title, department, company, phone, mobile, email, website, address, links and a logo, in a Simple, Line, Card or Custom layout and a color of your choice, with a line above your message and a notice below it; one per address for new email and for replies, a picker in the email to change it, and a live preview. They are never sent to AI. *(Settings › Mail › Signatures, header and footer)*
- **Online meeting links**: paste a link, or **Add a link** for Google Meet (Google calendars), Microsoft Teams (Microsoft calendars) or Jitsi Meet (any calendar, made on your PC). **Join** shows on the event, on Today's next event and on the reminder, for Zoom, Teams, Meet, Webex, Jitsi and others, also from a link in the place or notes.
- **Travel time**: minutes kept free before an event, shown before it in the day and week views; the reminder says when to leave and Today shows "leave at". Settings › Calendar sets the travel time of new events with a place, and **Time between events** kept free when TimeStack looks for free time.
- **World clock**: clocks for the places you work with on Today; the second time zone now offers every time zone. *(Settings › Calendar)*

- **Select emails and act on them together**: a check box shows over each sender's picture on hover; with emails picked, a bar marks them read or unread, stars, archives or deletes them (Esc or Cancel clears the selection, Shift-click picks a range). **Mark all as read** marks every unread email of the list you are in, including ones beyond the first 200.
- **Conversations on one page**: an email opens with the rest of its conversation, oldest first, as in Gmail and Outlook. Earlier and later emails are rows that open in place with Reply and Forward; **Expand all** opens them all, and a long conversation shows its first email, "N more emails" and the latest ones. In replies, the email they quote is hidden behind **Show quoted text**. Settings › Mail › **Reading view** shows emails **Stacked** on one page (the default), as **Cards**, or as **Chat** bubbles. In the dark theme, Stacked shows simple email in the window's colors, with a sun button to see it on white; email laid out by its sender always shows as sent, on white.
- **See at a glance what works**: Settings shows a status mark, an icon and a word in green, yellow or red, wherever something can work or not. **Check connection** in Settings › AI shows **Connected** in green, **Checking…** in yellow or **Not connected** in red with the reason, and says when the provider, address, model or key changed since the last check. **Accounts** has a Status row and a mark on every account (**Connected**, **Syncing…**, **Problem** with the server's reason in red). **Back up now** shows **Backed up**, **Overdue**, **Not set up** or **Failed**; **Check for updates** shows **Up to date**, **Update available** or **Check failed**; **Encryption** uses the same mark. While an account or the AI connection does not work, a red mark appears beside that page in Settings and on the Settings button.
- **More AI help, where you already are** (when AI features is on; nothing changes without your click):
  - **Rewrite**: select text in an email and choose **Shorter**, **More formal**, **Friendlier** or **Fix spelling**, or type how to change it. Ctrl+Z puts it back.
  - **Reply ideas** under an email: three short replies to put in the quick reply, and **Offer my free times** when the email asks to meet, which drafts a reply with real free times from your calendar. **Or tell AI what to reply** ("say no politely") drafts the reply your way.
  - **What needs me** in the inbox marks unread email that **Needs a reply** or is **To do**, with the reason, and shows only those with one click.
  - **Ask your mail**: type a question in the mail search box ("What did Sam want to talk about?") and press Enter for an answer with the emails it came from.
  - **Quick add with AI**: quick add hands words it cannot read itself ("every other Friday", "at Café Luna", "tomorrow morning") to the AI; Ctrl+Enter sends anything.
  - **Plan my day** on Today places open tasks in today's free time; **Plan these** sets the times.
  - **Prepare** in an event's details sums up what it is about from the event and your email about it.
  - **Write it with AI** on Insights writes the weekly review from the week's figures.
  - With **Suggest as I write** on, reply ideas and What needs me come on their own, after showing once what they send.
  - **Suggest how to begin** (Settings › AI, on at first): an empty email or reply shows a first line in gray from the subject and the email you answer, and an empty quick reply shows a reply in gray; **Tab** takes it.
  - **Send AI requests directly**: the window that shows what a request sends has **Send AI requests directly from now on**, which skips it for every AI request after that (the same as turning off **Show what will be sent** in Settings › AI); a notice with **Settings** says where to turn it back on.
- **AI help while writing email** (when AI features is on): **Write with AI** in a new email or reply, or **/** at the start of a line, asks what to write ("say Friday works and ask where to meet") and puts the answer where the / was, for you to read and change. **Suggest as I write** (Settings › AI, off at first) shows the next few words in gray after the cursor when you pause; **Tab** puts them in, and typing on ignores them. With Ollama or LM Studio it all stays on your PC.
- **Progress** (Settings › Progress, every part can be turned off): **Records** of your bests (most focus in a day and a week, longest focus session and streak, most tasks done, each habit's longest streak) and **Milestones** you earn (focus hours, full focus sessions, focus streaks, tasks done, habit streaks) on Insights, with a short message when you set or earn one; a **Mosaic** on Insights with a tile in its space's color for every 25 minutes of focus, task done and habit logged; **Rest days**, missed days each month that keep a streak going (a weekly habit may miss one week in four), with each habit's best streak beside its current one; **Close the day** on Today from 18:00, with what got done and Move to tomorrow for open tasks; and short messages when the day, a habit's week or the inbox is done. A **Companion** (off at first) can sit beside the progress ring: pick Tick the cat, Sprout the flower, Bit the blob or Hoot the owl. It works with you while the focus timer runs, jumps when something is done, naps until you start the day, and Sprout grows from a seed to a bloom with your focus hours.
- **Help tips**: a **?** beside fields that are hard to fill in without knowing the jargon explains, in plain words, what to type: every field of Add a mailbox, Add a CalDAV account and a calendar link, the space of an account, Import tasks, Copies in other calendars, mail rules, the AI provider, API key, server address and model, the local MCP server, and the backup folder and password (also in the first-start setup). Hover or focus shows it; a click keeps it open.
- **Run AI on your own PC**: a new guide, [docs/LOCAL-AI.md](docs/LOCAL-AI.md), shows how to run AI features free and private with Ollama or LM Studio, and which open-source model fits your PC's memory. Settings › AI links to it with **How to set it up** when Ollama or LM Studio is chosen, and the Model row shows an Ollama model name as an example.
- **Other addresses for a mailbox**: a mailbox added with a password can send from more addresses than its own, such as every address of an iCloud+ custom domain, whose mail all arrives in the one mailbox. Paste them in bulk (one per line, or separated by commas) under **Other addresses** in Add a mailbox, or later with **Addresses** in Settings › Accounts. **From** in a new email lists every address, and replies, automatic replies and invitation answers go out from the address the email was sent to.

- **Send later at a time of your own**: Send later has **Choose a date and time…** besides in 1 hour, tomorrow and Monday.
- **Your name on email you send**: Settings › Mail › **Your name** sets the name shown with each mailbox's address, so email no longer comes from a bare address. The troubleshooting guide says which DNS records keep your email out of spam.
- **Undo send can be Off**, so an email goes the moment you press Send.
- **Every address of a mailbox** is listed under it in Mail.
- **Black background** for OLED screens: pure black instead of dark gray whenever the dark theme shows, from Dark or from the Windows setting. The switch is hidden while Light is chosen. *(Settings › Appearance)*
- **See what is waiting to send**: **Sent** lists emails not sent yet first, under **Waiting to send**: sending (during the Undo time), scheduled, or not sent with the server's reason and when it tries again. **Send now** and **Edit** act on each, and other folders say when an email is not sent yet.

### Changed
- **Compose has one row of controls**: **Send** with an arrow for Send later, then icons for Attach, Remind me if no reply (the bell shows the time you chose), Encrypt, Sign and Discard. Closing Compose keeps the email in Drafts.
- **Replying under an email**: the quick reply box shows only when you ask for it, with **Quick reply** or by picking a reply idea; **Tell AI what to reply** opens its own box. **Cancel** or Esc closes them.
- **Quiet hours are now Do not disturb hours** (Settings › Notifications and the first-start setup).
- **Security text says less about where secrets are kept**: Settings, sign-in and setup no longer name the cipher, Windows Credential Manager or the data folder's path.
- **Sending is faster**: "Sent." comes as soon as the server takes the email; the copy in Sent and the sync that shows it follow right after, instead of first. Sent mail shows up in Sent right away instead of at the next sync.
- **Email is built the way spam filters expect**: the HTML part is a whole document rather than a fragment.
- **AI on your own PC answers in about a second**: TimeStack asks Ollama and LM Studio to answer without thinking first (a thinking model such as Qwen3 took several seconds and could use up its answer on thinking), and removes any thinking a model puts before its answer.
- **Focus time is kept in the database** and in backups, one record per focus session, instead of in the window's storage; minutes from earlier versions move over the first time the new version starts.
- **Lighter syncing**: a sync now writes only the events and emails that changed, instead of rewriting every event of a CalDAV calendar or calendar link each time, and the window reloads only when something changed. Mail lists, unread counts and calendar ranges are read through new indexes, the month view no longer rereads its events on every move, connections to Google, Microsoft and other servers are reused between syncs, and the program is built for speed where it costs little size (the installer grows from 3.3 MB to 3.6 MB). The database is upgraded (schema 4) when the new version first starts; earlier versions cannot open it afterwards.
- **Calendar**: the side pane's **Lenses** are now called **Show only**, with a help tip that says what each filter shows; **Share** has a tip for **Export .ics**.
- **Motion throughout**, in the Windows 11 style and smooth on high refresh rate displays (only position and opacity animate): dialogs, the command palette, menus, Compose, event details and notifications ease in and out; sections rise in as you switch; the calendar's next or previous week, day or month slides in from its side; mail rows slide away when archived or deleted and the rest close the gap; Today's timeline rows slide to their new place; a calendar stack fans out its items; the time line glides each minute. All of it is off with Reduce motion.
- **Moving an event** shows the times it will get while you drag, and the event stays where you drop it while it saves.
- **Loading**: TimeStack starts with placeholders in the shape of the window, and an email shows placeholder lines while it opens.
- **Buttons and rows** respond the same way everywhere: hover and pressed colors, dimmed when unavailable. Keyboard focus is drawn inside list rows so it is never cut off, and text boxes show focus with an accent underline.
- **Navigation**: the selected section and Settings page get a Windows 11 accent pill that grows in and an accent icon; icons move a little on hover (the gear turns, the bell rings, the Insights bars rise) and not at all with Reduce motion. The Settings gear is redrawn evenly, and the keyboard and sliders icons are centered.

### Removed
- **Screener**: the first email from someone new now goes straight to the inbox, like any other email. The Screener folder, its Allow and Block, and Settings › Mail › Screen new senders are gone; email it was holding shows in the inbox.

### Fixed
- **Preview data no longer replaced by an older build**: starting an older TimeStack (a build from source, or the last release) after a preview made the next preview start from the older data, so accounts and email seemed gone. Data a newer build wrote is now never replaced by data an older one used. Data replaced before this fix is in `%LOCALAPPDATA%\TimeStack Preview.previous`.
- **Updating while the other kind of TimeStack runs**: starting a release while a preview was still running (or the other way round) could copy data that was half written, and changes made after the copy stayed behind. Now nothing is copied until the other one has quit. The copy is made beside the folder and swapped in only when complete, so a crash or power cut part way loses nothing, and the last three folders replaced are kept (`TimeStack.previous`, `.previous-2`, `.previous-3`). `timestack add` and `timestack agenda` start from the newer data as the app does. Going back to an older version and then forward again no longer lets older data replace what the newer version wrote.
- **Going back to an older version**: when an older TimeStack cannot open data a newer one wrote, it now says so instead of quitting without a word, and leaves the data as it is.
- **Scroll bars** match the theme: with Light chosen while Windows is dark, they were drawn dark on a dark track. They are now thin, in a gray that suits the theme, on a clear track.
- **Settings › Spaces** no longer says spaces have active hours that TimeStack switches by; it says how to switch space (the buttons at the top, or the keys 1 to 9 and 0 for all). The setup guide no longer describes active hours, holding notifications, weekly goals or the arrow buttons.
- **Mail in a space with no mailbox of its own**: a space whose mailboxes all belong to other spaces showed every account's email; it now shows none and says "No mailbox belongs to Life."
- **The same email delivered more than once** (one Message-ID, several copies in a mailbox, such as a DMARC report sent to several addresses) shows once in the list, the conversation and the unread counts, and reading, archiving or deleting it applies to every copy. The database is upgraded (schema 5) when the new version first starts; earlier versions cannot open it afterwards.
- **An email with no text** (a report that is only an attachment) shows its attachment without an empty frame above it.
- **Security**: an attachment that runs code (a program, script, installer, shortcut or disk image, such as `invoice.pdf.exe`) is no longer opened by a click in an email; TimeStack shows it in its folder instead. Every saved attachment is marked as downloaded from the internet, so Windows SmartScreen and Office's Protected View check it.
- **Security**: a reply no longer loads the remote images of the email it quotes while images are blocked, and the quoted text and sender name are escaped in the composer.
- **Security**: one-click unsubscribe no longer posts to a server on this PC or your local network, and an unsubscribe address must be one email address or an `https://` page.
- **Security**: the AI server address applies only to Ollama, LM Studio and your own server, so a changed setting or an imported settings file cannot send an online provider's key elsewhere; a key is sent only over https (or to this PC), and plain http to a model server only on this PC or your local network.
- **Security**: colors and space ids from settings or a backup are used only when they are plain colors and ids. The build now checks every Rust dependency against the RustSec advisory database.
- **Reply ideas and Draft reply answer the right email**: under a short reply such as "Acknowledged.", they no longer answer the letter you sent ("Yes, I can help with the test."). What AI gets now marks the email to answer apart from your own earlier emails.
- **Importing a settings file** (first-start setup and Settings › Backup and restore) no longer loses the imported settings, such as the theme, to a change that was still waiting to be saved.
- **Show** after adding a repeating event opens its details.
- **Security**: a calendar link, CalDAV server or AI server that sends an endless answer can no longer fill TimeStack's memory: answers are read up to a limit (32 MB for calendars) and cut off beyond it. An update file is cut off at its limit while downloading instead of after.
- **Security**: Outlook calendar, Outlook mail and To Do follow the server's "next page" links only on Microsoft Graph's own address, so a link that points elsewhere can never receive the access token.
- **Google and Microsoft accounts** no longer stop syncing until TimeStack restarts when renewing access never gets an answer: renewing now gives up after 30 seconds and tries again at the next sync.
- **Dialogs** opened right after another one closes, such as **Addresses** just after adding a mailbox, now show what was asked for instead of bringing back the dialog that was closing.
- **Ollama**: Check connection no longer says the model is missing when **Model** is left empty or typed without its tag (`llama3.2` for `llama3.2:latest`), as Ollama lists every model with its tag.
- **iCloud Mail with your own domain**: Add a mailbox has a **Sign-in name** for when the server signs in with another name than the email address. iCloud signs in only with your `@icloud.com` address, so an address on your own domain was refused; now it signs in with the `@icloud.com` address and sends from yours. Settings › Accounts shows the sign-in name under the mailbox.
- **Dialogs keep what you typed**: a click outside Add a mailbox, Add a CalDAV account, a calendar link, a habit, a countdown, Addresses or the event editor no longer closes it and throws away what was typed; Cancel or Esc closes it. A click outside still closes the account choices and the question about deleting a repeating event.
- **A refused mailbox password** now says "the mail server did not accept the user name or password" instead of the server's raw answer (such as `no response: code: None, info: Some(...)`).
- **Adding a mailbox** no longer waits for its first sync: the dialog closes once the mailbox signs in, and the mail arrives after.
- The Add account dialog no longer says that sign-in opens in your browser for a mailbox or CalDAV account; only Google and Microsoft do that.
- **Reply ideas and Suggest how to begin answer the right email**: in a reply to your own email ("Acknowledged." above your quoted letter), AI no longer answers your own letter. It is told which emails in the thread are yours, reads each email's own words apart from the email it quotes, and uses the quoted text only as context.
- **Earlier emails of a thread open**: clicking an earlier email above the one you read, such as one you sent, now shows it instead of "Pick an email to read it here."

## 0.2.1 (2026-11-26)

### Fixed
- **Pre-releases no longer change the release's data**: a pre-release keeps its own copy of your data in `%LOCALAPPDATA%\TimeStack Preview`, made from the release's data when it first starts. Updating to the next release continues from the pre-release's data; going back to an older release by installing it opens the data it had before. Backups from a pre-release are named `TimeStack Preview backup …`, and each kind removes only its own, so a pre-release's Keep no longer deletes release backups.
- **Google and Microsoft sign-in** no longer stays on "Waiting for the browser…" after the browser says you are signed in. The account is added at once and its calendars and mail sync after; the first sync of a large mailbox can take a few minutes, and Settings › Accounts shows "Not synced yet" until it ends. An account is never synced twice at the same time.
- **`timestack agenda`** no longer stops with an error when its output goes to a command that reads only part of it, such as `| head`.

### Changed
- The page your browser shows after signing in now has TimeStack's look, light or dark as Windows is set.

## 0.2.0 (2026-11-25)

### Added
- **Pre-releases** (such as 0.2.0-beta.1, before 0.2.0) for people who turn on **Get preview builds** *(Settings › About)*; everyone else is offered only releases.
- **Export and import settings**: your settings and spaces in one file, to set up another PC the same way; then sign in to your accounts there. *(Settings › Backup and restore, and the first-start setup)*
- **Encrypted database**: everything TimeStack keeps on your PC is encrypted (ChaCha20-Poly1305), with the key in Windows Credential Manager. An existing database is converted on the next start. Portable copies stay unencrypted so they open on any PC.
- **App lock** (optional, off by default): Windows Hello before the window shows anything, when it opens, after a time away, or on Lock now. *(Settings › Privacy and security)*
- **Gmail with an app password** as a mailbox, and help in Add account on where each service makes its app password. Without Google or Microsoft sign-in in a build, Add account points to what still works.
- **First-start setup**: a new install opens on a short setup for spaces, calendars and mail, reminders and startup, and backups, or brings your things from another PC. Skip it at any time, or run it again from Settings › General. Its spaces step has everything Settings › Spaces has: add spaces (or pick a ready name such as Health or Family), delete, rename, color, active hours per day and order.
- **Guides**: a step-by-step [setup guide](docs/SETUP.md) for people using TimeStack, and a [maintainer guide](docs/MAINTAINER-GUIDE.md) for the release key, Google and Microsoft sign-in, releases and the macOS build.
- **Releases started by hand**: Actions › Release › Run workflow picks the next version by Semantic Versioning from the changes since the last release (or takes a bigger bump or an exact version, never a smaller one), optionally as a pre-release (alpha, beta or rc), and tags it.
- **Linux** (preview): the same app on Linux with the Secret Service, desktop notifications, an AppImage and a Flatpak manifest. **macOS** (preview): the Keychain, notifications, and a workflow that builds a signed, notarized .dmg.
- **AI** (optional): Summarize, Draft reply and Find dates in mail, Ask about your plans and Write my brief on Today, Check connection; Anthropic (Claude Opus 5.5 by default), OpenAI, Gemini, Mistral, OpenRouter, Ollama, LM Studio or any OpenAI-compatible server; per-space switches and a preview of what is sent; a read-only local MCP server (`timestack mcp`).
- **Installer and portable zip**, and **updates**: a daily check, Ask before installing (default), Install automatically or Off, signed releases, the Update available dialog with what's new, and `timestack update`.
- **Encrypted backups** (Argon2id and XChaCha20-Poly1305) to a folder, automatic every day or week, with restore; mail older than the offline period frees its space.
- **Import** of .ics, .eml and .mbox files and of Thunderbird accounts and Local Folders.
- **Insights**: hours per space, planned and done, focus, meeting load, tasks, habits and a weekly review, week by week.
- **Jump list** on the taskbar icon: New event, New email, Today, Start focus.
- **Import tasks** from Google Tasks, Microsoft To Do and Todoist (one-way; importing again adds only new ones).
- **Live sync** of a space into a "TimeStack · Space" calendar at Google, Microsoft or CalDAV, and **busy holds** in another account's calendar; **Export .ics**.
- **Spaces** with names and colors, drag to reorder (or the arrow keys on the handle), and Undo after Delete. You pick the space; it filters calendars and mail.
- **Today**: progress ring, up next, the day's timeline with free time and stacks, tasks, habits, countdowns, the week's planned and done hours per space, and wins.
- **Calendar**: day, week, month and agenda views; free time; stacks; load per day; drag to move; event editor; lenses; type filters; a second time zone.
- **Quick add** in plain words (**N**), and the **command palette** (**Ctrl+K**).
- **Focus timer**, **habits** with streaks and planning into free time, and **countdowns**.
- **Tray agent**: start with Windows quietly or with the window, keep running when the window closes, keep the window ready.
- `timestack add` and `timestack agenda` on the command line.
- **Accounts**: CalDAV (iCloud, Fastmail, Nextcloud and others) with two-way sync, calendar links (.ics and webcal://, every hour), and importing .ics files. Passwords are kept in Windows Credential Manager.
- **Google** and **Microsoft 365 / Outlook.com** calendars: sign in through the browser, two-way sync (only changes after the first read).
- **Gmail and Outlook mail** with the Google and Microsoft sign-in; answering invitations by email; rules; one-click unsubscribe; automatic replies (on Gmail and Outlook servers, and by TimeStack for IMAP mailboxes).
- **Mail** for any IMAP mailbox: stacks (People, Plans, Updates, Newsletters, Receipts), the Screener for new senders, Attachments, search, safe HTML with remote images blocked until shown, archive, delete, star, pin, mute, snooze onto the calendar, email to task, invitations, bookings and bills to the calendar, new-mail notifications per space, and writing with Undo send, Send later, files, signatures and Insert free times.
- **Reminders** as Windows notifications with Join (Teams, Zoom, Meet, Webex) and Snooze, missed reminders after sleep, quiet hours, a morning digest (on at 07:30), and the next three items in the tray menu. Reminders and the digest are each one dropdown, with Never or Off as the first choice. *(Settings › Notifications and the first-start setup)*
- **Quick add from any app** with Ctrl+Alt+Space (changeable), and changing an event's end by dragging its bottom edge.
- **Repeating events** in the editor, and deleting one time or every time.
- Settings: General, Appearance, Accessibility, Language and time, Keyboard (rebindable shortcuts), Notifications, Spaces, Accounts, Calendar, Mail, AI, Storage, Backup and restore, Import, About.

### Changed
- **Space switcher**: a plain selector bar with the space color under the selected one, in place of rounded capsules.
- **Settings, Insights and the agenda** fill the window and follow it as you resize, instead of stopping at a fixed width.

### Fixed
- **Passwords go only where they should**: mail only over encrypted connections (plain only to a mail bridge on this PC), CalDAV only over HTTPS and only to the account's own server; addresses with a user name or password in them are refused; error messages and the log leave out web addresses, so private calendar links stay private; passwords are wiped from memory after use.
- After a restore or a sync from another PC, new spaces, habits, countdowns and settings show at once instead of after a restart.
- **Add account** opened from the first-start setup no longer offers Back to a second copy of the list; Cancel returns to the setup, and Back appears only when there is a screen to go back to.
