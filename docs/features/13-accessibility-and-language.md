# 13 — Accessibility and language

Phase 1.

## Scope
- Windows contrast themes, text size (100–200 %), reduce motion, stronger borders, underline links, screen reader labels on every control.
- Language: Windows' language, or English (United States), German, French, Spanish, Portuguese (Brazil), Italian, Dutch, Japanese, Korean, Chinese (Simplified) or Arabic (right to left). Every language but English is a **Preview** until a native speaker reviews it.
- A notice that the translation was made with the help of AI, in the chosen language with the English beside it, and **Report a translation problem**, which opens a GitHub issue form with the language and the page filled in. Nothing is sent from the app.
- Date order, 12- or 24-hour time and first day of the week stay settings of their own.

## Notes
- Follows Windows settings until changed here.

## Done when
The app is usable with a screen reader and keyboard only, at 200 % text, in a contrast theme.

## Result (2026-11-25) — first build
Code: Settings › Accessibility and Language and time; `applyLook`.
- Text size (zoom 100–200 %), reduce motion, stronger borders, underline links; 12- or 24-hour time, date format, first day of the week, region (kept for holidays).

Not verified: a screen reader pass.

## Result (2026-12-08) — languages, groundwork
Code: `ui/src/lib/i18n.svelte.ts` (`LANGUAGES`, `resolveLanguage`, `setLanguage`, `tr`, `trn`, `msg`, `NOTICE`, `reportUrl`), `ui/src/locales/<id>.json`, `ui/scripts/i18n-check.mjs` (run by `npm run check`; `npm run i18n` writes `en-US.json`), `ui/src/components/LanguageNotice.svelte`, Settings › Language and time › Language and Settings › About › Translations, the palette's **Report a translation problem**, `.github/ISSUE_TEMPLATE/6-translation.yml`.
- A text's key is its US English, written in the code inside `tr()` (or `msg()` where it is kept in data and translated where it shows); `{name}` places; plurals with `trn()` and `Intl.PluralRules` (Arabic has six forms, Japanese one). Numbers are formatted for the language.
- The setting is `lang`: `system` (the default) takes the first of Windows' languages TimeStack has, by exact id, then by base language (pt-PT reads pt-BR, en-GB reads en-US), else English. The catalog loads before the window shows, and the change is at once.
- `html` gets `lang` and `dir`. The CSS uses logical properties (`inset-inline-start`, `margin-inline-end`, `text-align:start` …), so Arabic mirrors the layout; back, forward, reply, sent and open-outside icons and folded chevrons turn.
- The notice: under the Language menu, and once as a dialog on the first start in a translated language (`langNoticeSeen`); choosing the language in Settings counts as seeing it. The report link carries the page in English, for the people who fix it.
- Translated so far: the window's frame (start screens, title bar, rail, badges), the command palette, keyboard shortcuts, tips, What's new, the folder pane's lists, the Settings menu and search, Language and time, and About › Translations: 183 texts in six languages.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete, same places); `e2e/languages.spec.ts` (German at once and after a restart, back to Windows' language, Arabic right to left, the first-start notice once in French, the report links from Settings, the notice, the palette and About, plural forms in German, Japanese and Arabic); the other e2e tests unchanged in English; Arabic screenshots at 900 px of Settings, Today, Calendar and Mail.

Not verified: the pages' own texts (Today, Calendar, Mail, Contacts, Insights, every Settings page, dialogs, notices), month and day names from `Intl`, and the Rust texts (tray menu, notifications, sign-in page) are still English and come next; a review by native speakers; Windows' language in the exe's WebView2.

## Result (2026-12-08) — languages, Today, Calendar and Insights
Code: `ui/src/lib/lang.ts` (`tr`, `trn`, `msg`, `around`; a plain module, so `time.ts`, `recur.ts`, `day.ts` and their tests use it; `i18n.svelte.ts` hands it the window's language), `ui/src/lib/time.ts` (`dow`, `dowLong`, `dowNarrow`, `mon`, `monLong`, `dateText`, `whenText`, `timeText`), `ui/src/lib/recur.ts`, `ui/src/views/Today.svelte`, `Calendar.svelte`, `Insights.svelte`.
- Day and month names, dates and the week range come from `Intl` in the language showing, no longer from English lists; repeat rules are built from translated parts (`{rule} on {days}`, `{rule}, until {date}` …) with the days joined by `Intl.ListFormat`.
- A number shown in bold inside a sentence ("**3** left today") is cut out of the translated text with `around()`, so the word order is the language's own.
- Translated: Today (greeting, brief, tasks, habits, countdowns, focus timer, Close the day), Calendar (views, bar, filters, stacks, event panel, free time, callouts), Insights (weekly review, mosaic, records, milestones), repeat rules and durations: 452 texts in six languages.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete); `e2e/languages.spec.ts` adds Today's date in German, the Calendar view names and two repeat rules; the other 208 e2e tests unchanged in English.

Not verified: Mail, Contacts, the Settings pages, dialogs, notices from `state.svelte.ts`, progress names and the Rust texts (tray menu, notifications, sign-in page) are still English and come next; 12- or 24-hour times still follow the English setting; a review by native speakers.

## Result (2026-12-08) — languages, Mail and Contacts
Code: `ui/src/views/Mail.svelte`, `Contacts.svelte`, `ui/src/components/` (`Compose`, `MailPane`, `MailFrame`, `OlderMail`, `PersonCard`, `PersonMail`, `MoveDialog`, `FolderDialog`, `SearchDialog`, `SearchList`, `MailTemplates`), `ui/src/lib/searchwords.ts`, `mailrules.ts`, `mailtools.ts`, `settings/RuleDialog.svelte`.
- `SearchList` takes `count(n)` and `label` instead of a pair of English nouns, so each list counts with the language's plural forms.
- Search words (`from:`, `is:unread` …) and the names of standard folders the server reports stay as typed; the AI's instructions stay English, only their labels change. Compose's follow-up choices read "{n} days" or "{n} weeks" in the language.
- Translated: Mail (list, reading pane, folder pane and its dialogs, compose, schedule and follow-up, encryption notes, search chips and suggestions, older email), Contacts and the person card, mail rule texts: 891 texts in six languages.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete); `e2e/languages.spec.ts` adds Mail and Contacts in German; the other 214 e2e tests unchanged in English.

Not verified: the Settings pages, the other dialogs, notices from `state.svelte.ts`, progress names and the Rust texts are still English and come next; 12- or 24-hour times still follow the English setting; a review by native speakers.

## Result (2026-12-08) — languages, Settings
Code: `ui/src/views/Settings.svelte`, every dialog in `ui/src/views/settings/`, `ui/src/lib/settings-index.ts` (`pageName()`), `notify.ts`, `help.ts`, `ui/src/components/Help.svelte`, `Welcome.svelte`.
- Stored choices keep their English value (Mark as read, email notifications, rule fields); only the label shown is translated, so a setting chosen in one language reads the same in another.
- Sentences with a link or a page name inside are built from one translated sentence with a `{page}` place, not from pieces. Brand and product names, code (the `gpg` command, `timestack mcp`, the PGP block), and sample names stay as written.
- **Report a translation problem** sends the English page name ("Settings › About"), so reports read the same whatever the language.
- The settings search still matches the English words of each page beside the translated names; the date format setting is not used anywhere yet (it was not before either).
- Translated: every Settings page and dialog, the field help, the notice and digest choices: 774 texts in six languages, 1,663 in all.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete); `e2e/languages.spec.ts` adds the Settings pages in German, with the stored value of Mark as read staying English; the rest of the e2e suite in English.

Not verified: the other dialogs (event editor, plan, first start), notices from `state.svelte.ts`, progress names and the Rust texts (tray, notifications, sign-in page) are still English and come next; 12- or 24-hour times still follow the English setting; a review by native speakers.

## Result (2026-12-08) — languages, dialogs and notices
Code: `ui/src/components/` (`Dialogs.svelte`, `EventEditor.svelte`, `HabitPlan.svelte`, `SpaceEditor.svelte`, `EncryptionKeys.svelte`, `UpdateDialog.svelte`, `AiPreview.svelte`, `LockScreen.svelte`, `NewPassword.svelte`, `Welcome.svelte`, `OlderMail.svelte`, `Palette.svelte`, `Compose.svelte`), `ui/src/lib/state.svelte.ts`, `progress.ts`, `health.ts`, `habits.ts`, `ui/src/App.svelte`.
- Notices from `state.svelte.ts`, `mail-state.svelte.ts` and `progress-state.svelte.ts` (sent, deleted, added, focus, habit logged, older email, Mark as read) are whole translated sentences with places; their button (Show, Undo) is stored as the English key and translated where the notice is drawn, as is the compose window's title (New mail, Draft).
- Record and milestone names, the account and backup marks and the Settings attention text follow the language; milestone counts use the plural rules of each language.
- Dates inside notices, key dates in Encryption, the plan dialog's days and world clock times use the language's own names; thousands separators in counts follow the language.
- Brand and service names in the account dialogs (Google, Microsoft, Fastmail, iCloud Mail and others) stay as written. Text that leaves the PC (the quote line of a reply, free times put into an email) stays English for now.
- Translated: 319 texts in six languages, 1,982 in all.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete); `e2e/languages.spec.ts` adds quick add in German, with the notice and its Show button in German; the full e2e suite (217 tests).

Not verified: the Rust texts (tray, Windows notifications, sign-in page) are still English; 12- or 24-hour times and date order still follow the English setting; a review by native speakers.

## Result (2026-12-08) — languages, date order and 12-hour clock
Code: `ui/src/lib/time.ts` (`dayIn`, `fmtDay`, `useDayOrder`, `fmtT`), `ui/src/lib/state.svelte.ts`, `ui/src/views/Settings.svelte`, `Mail.svelte`, `Insights.svelte`, `Today.svelte`.
- **Date format** now does what it says: short days (notices, mail day headers, invitations, Insights tiles, the next repeat on Today) follow the language's own order, day before month (Tue 24 Nov), or year-month-day (Tue 2026-11-24). Its choices show the sample day in each order, in the language.
- The 12-hour clock writes AM and PM as the language does (午前 and 午後, ص and م) through Intl; English keeps AM and PM as before. The 24-hour clock is the same in every language.

Verified on this PC (Chromium, sample backend): `npm run check`; `e2e/languages.spec.ts` adds Date format changing a notice's date to "Fri 27 Nov" and the 12-hour clock in Japanese on Today; the settings and quick add tests in English.

Not verified: long dates (the calendar's day header, the reading pane) keep the language's own order whatever Date format says; the Rust texts are still English.

## Result (2026-12-08) — languages, tray, notifications and sign-in page
Code: `crates/timestack/src/lang.rs` (new), `crates/timestack/build.rs`, `reminders.rs`, `notices.rs`, `people.rs`, `app.rs`, `commands/mod.rs` (`language_shown`), `providers.rs`; `crates/timestack-calendar/src/oauth.rs` (`PageWords`); `crates/timestack-core/src/reminders.rs` (`day_digest`), `mailnotify.rs` (`Many` carries the count and senders); `ui/src/lib/state.svelte.ts` (`showLanguage`), `ui/scripts/i18n-check.mjs`.
- The program reads the window's own catalogs: `crates/timestack/build.rs` takes from each only the texts the program's code asks for, so the window's catalogs are not embedded twice and the program stays under 15 MB. So the tray menu and tooltip, reminders (Join, Snooze 10 minutes, "In 10 minutes"), habit check-ins, the morning digest, update and follow-up notices, new email notices and the page the browser shows after sign-in follow the language. Plural forms use the same rules as the window.
- The window tells the program which language it shows each time it changes; see the next Result for how the program finds it at start.
- The catalog check also reads `lang::t`, `lang::tv` and `lang::tn` in `crates/`, so the program's texts are in `en-US.json` and every catalog: 31 new texts, 2,013 in all.
- The tray menu changes at its next refresh, within 20 seconds of a language change. The window's frame on Windows (title bar buttons, the jump list) is still English.

Verified on this PC: `npm run check` (every catalog complete); remote build (`build/ci.sh`: fmt, clippy Linux and Windows, tests including `lang` plural rules and the German catalog, Windows release build).

Not verified: the tray, notifications and sign-in page on a running Windows PC in another language; error messages from the program (sync and sign-in failures) are still English.

## Result (2026-12-08) — Windows language from the first start
Code: `crates/timestack-win/src/languages.rs` (new; WinRT `GlobalizationPreferences.Languages`, no `unsafe`), `crates/timestack/src/lang.rs` (`resolve`), `app.rs`, `commands/mod.rs` (`windows_languages`, `language_shown`); `ui/src/lib/i18n.svelte.ts` (`useWindowsLanguages`), `ui/src/lib/state.svelte.ts` (`showLanguage`).
- Settings › Language and time › **Language** is **Windows language** until another is chosen there. It means the first of the languages chosen in Windows (Settings › Time & language › Language & region) that TimeStack offers; Portuguese of Portugal reads the Brazilian text and English of anywhere US English; otherwise US English.
- The window and the program read the same list from Windows, with the same rule, so the window, the tray menu and notifications agree from the very first start, before the window has opened. The program no longer keeps the window's last language in its database (the `lang.shown` meta of the previous Result is not written).
- Choosing a language in Settings changes the window at once and the program with it; choosing **Windows language** again goes back to Windows' choice.

Verified on this PC (Chromium, sample backend, which answers with the browser's languages): `npm run check`; `e2e/languages.spec.ts` adds a PC set to German starting in German with the notice once, choosing English, then Windows language again; remote build with `lang::resolve` tests (German, Portuguese of Portugal, British English, a language TimeStack lacks, a chosen language).

Not verified: `GlobalizationPreferences.Languages` on a Windows PC set to another language.

## Result (2026-12-11) — Italian, Dutch, Korean and Chinese (Simplified)

Four more preview languages, translated with the help of AI like the others: `ui/src/locales/it.json`, `nl.json`, `ko.json` and `zh-CN.json`, every text of en-US, with the same `{places}`.

- Window: `LANGUAGES` in `ui/src/lib/i18n.svelte.ts` lists Italiano, Nederlands, 한국어 and 中文（简体）. Italian and Dutch have one and other plural forms; Korean and Chinese only other (`Intl.PluralRules`).
- Windows language: Italian of Switzerland and Dutch of Belgium read Italian and Dutch; zh-Hans and Singapore Chinese read Chinese (Simplified). Chinese written in Traditional characters (zh-Hant, zh-TW, zh-HK, zh-MO) does not get the Simplified text: TimeStack goes on to the next language chosen in Windows, else English (`TRADITIONAL` in `resolveLanguage`, `traditional_chinese` in `crates/timestack/src/lang.rs`).
- Tray, notifications and sign-in page: `crates/timestack/build.rs` (`LANGUAGES`) and `lang.rs` (`CATALOGS`, `category`: Korean and Chinese have only other).
- Style: Italian and Dutch speak to the reader informally (tu, je), as German and French do; Korean uses the polite 합니다 form; Chinese uses full-width punctuation.
- The Translation problem form (`.github/ISSUE_TEMPLATE/6-translation.yml`) names the new languages.

Verified on this PC (Chromium, sample backend): `npm run check` (every catalog complete, same places); `e2e/languages.spec.ts` adds plural forms in Italian, Dutch, Korean and Chinese, the Windows-language rules above, and Settings, the rail and the notice in Chinese and Korean; the full e2e suite; screenshots of Settings, Today and Mail in Chinese at 1100 px, with no text cut off. The Rust tests (`lang.rs`) run in the remote build.

Not verified: a review by native speakers; Korean and Chinese text in the tray menu and notifications on Windows (the fonts are Windows' own, Malgun Gothic and Microsoft YaHei, which Segoe UI falls back to).

## Result (2026-12-24) — catalogs without the English texts
Code: `catalogs` in `ui/vite.config.ts`; `catalogOf` in `ui/src/lib/i18n.svelte.ts`.
- The exe held every English text once in each of the ten catalogs, and `en-US.json`, which nothing read. The build now makes `en-US.json` the list of its texts and each other catalog the list of its translations in that order; `setLanguage` loads the two side by side and joins them. The files in `ui/src/locales` stay as they are, so translating does not change.
- The window's files are 239 KB smaller in the exe, compressed as Tauri embeds them (816 KB before, 577 KB now), which keeps it under the 15 MB of `build/ci.sh`. English loads no catalog, as before; another language loads two files in place of one.

Verified: `ui/e2e/languages.spec.ts` on the development server; on the built files the 10 of its 13 tests that do not import source modules; each built catalog compared with its file, text by text.
