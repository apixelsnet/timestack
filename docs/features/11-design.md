# 11 — Design

Phase 1.

## Scope
- Windows 11 look: Fluent neutrals, Segoe UI, Fluent-style icons, components, motion. The authority for every screen.

## Notes
- Type scale: page title 28/600, pane title 20/600, section and card headers 14/600, body 14/400, captions 12.
- Corners: 4 px controls, 8 px cards. Spacing: side panes 16 px 10 px; content 24 px 32 px 32 px; setting rows at least 64 px tall, 12 px 16 px padding; settings content at most 900 px wide.
- Solid colors only: no gradients, no tinted surfaces. Accent `#005FB8` light, `#60CDFF` dark, or the user's choice. Black background swaps the dark panes for `#000000`. Space colors are the user's; text on them is chosen by contrast.
- Motion: Fluent durations (83, 167, 250 ms) and curves (decelerate `cubic-bezier(0,0,0,1)` for arrivals, accelerate for exits, standard `cubic-bezier(.8,0,.2,1)` for moves). Only `transform` and `opacity` animate over time; none with Reduce motion. Helpers in `ui/src/lib/motion.ts`.
- Tokens live at the top of `ui/src/styles/app.css`.

## Done when
Every screen uses only the tokens and components named here.

## Result (2026-11-25) — first build
Code: `ui/src/styles/app.css` (the prototype's tokens and components, light and dark), `ui/src/lib/look.ts`, `ui/src/lib/icons.ts`, `crates/timestack/icons/` (app icon: three stacked bars on Windows blue).
- Tokens are the CSS variables at the top of `app.css` (not a separate `tokens.css`).

Verified in Chromium and in the exe: light and dark themes, accent, density.

## Result (2026-11-25) — Insights
`ui/src/views/Insights.svelte` uses cards (8 px corners), solid space colors for bars (planned is the space color mixed 35% into the sunken neutral; done is the solid color), 28 px numbers for each card's figure, and the new `chart` icon in `ui/src/lib/icons.ts` for the rail.

## Result (2026-11-25) — first-start setup
Component: `ui/src/components/Welcome.svelte`, a modal on the usual scrim, 640 px wide. Welcome and You are ready use the 28 px display title with a 56 px accent tile (8 px corners); the steps use the 20 px dialog title, `srow` setting rows, the account choices as 4 px-corner tiles in two columns, and a progress bar of four 24×4 px segments (accent when reached). Solid colors only.

## Result (2026-11-25) — space switcher and lock screen
Code: `.spaces` and `.spc` in `ui/src/styles/app.css`, the switcher in `ui/src/App.svelte`, `ui/src/components/LockScreen.svelte`.
- The space switcher is a Windows 11 selector bar: text items (13 px) with a 4 px hover corner and no fill; the selected one is semibold with a 3 px bar in its space color on the title bar's bottom edge. Color marks are 8 px squares with 2 px corners; All has the layers icon. No capsule shapes or tinted fills.
- The lock screen: the app's background only, a 56 px accent square with the lock icon, "TimeStack is locked" at 28 px and one Unlock button.
- Settings › Privacy and security shows the encryption status as an icon and a word, not a badge.

Verified: the switcher in light and dark in Chromium; e2e on the sample.

## Result (2026-11-25) — sortable rows
Settings › Spaces and the setup use a sortable row: a 20×32 px drag handle (the filled six-dot `grip` icon, muted, `grab` cursor) at the start of the row, and a 32 px ghost icon button (trash) for Delete at the end. While dragged, the row keeps its place in the flow, gains a 1 px accent border and `--shadow`, and the rows it passes slide by one row height in 150 ms (no motion when reduced motion is on). Solid colors only.

## Result (2026-11-25) — pages fill the window
Settings, Insights and the calendar agenda no longer stop at a fixed width (900, 1100 and 820 px); they fill the window as it is resized, with side padding of `clamp(16px, 3vw, 48px)`. Rows keep the label on the left and the control on the right edge, as in Windows 11 Settings. Insights scrolls on its own.
Verified: in Chromium at 1685 and 900 px wide (Settings, Insights); e2e on the sample.
Not verified: the agenda at very wide sizes in the exe.

## Result (2026-11-26) — sign-in page in the browser
Code: `page!` in `crates/timestack-calendar/src/oauth.rs`. The page Google or Microsoft redirects to is served by TimeStack itself, so it carries a copy of the tokens it needs (bg, fg, muted, accent, danger; light and dark) inline: the lock screen's layout, a 56 px tile with 8 px corners (accent with a check when signed in, danger with an exclamation mark when not), the 28/600 display title and a muted line. Solid colors only. Keep it in step with the tokens in `app.css`.

## Result (2026-11-26) — navigation icons and motion
Code: `gear`, `keyboard`, `sliders` and `chart` in `ui/src/lib/icons.ts`, `data-icon` in `ui/src/components/Icon.svelte`, "navigation: selection pill and icon motion" in `ui/src/styles/app.css`.
- The gear is redrawn with eight even teeth (one every 45 degrees, tips at radius 6.6, roots at 4.9, hole 2.2); it was hand-drawn with uneven teeth and looked lopsided at 20 px. The keyboard's keys are centered on the grid, and the sliders' knobs mirror each other (10.5 and 5.5). The chart's three bars are separate paths.
- The selected item in the rail and in Settings has a Windows 11 selection pill: 3 × 18 px (rail) or 3 × 16 px (Settings), 2 px corners, accent, on the left edge, growing from its middle in 250 ms; its icon is in the accent color. It replaces the full-height 3 px inset edge.
- Hover: rail icons rise 1 px, Settings icons grow to 110%; the gear and the sun turn 45 degrees (one tooth or ray, so they look the same when they stop), the AI spark turns 90 degrees, the bell rings, the Insights bars rise one after another, and the Add plus turns 90 degrees. Pressing sinks the icon to 88%; a newly selected icon pops in (300 ms). Easing `cubic-bezier(.2,0,0,1)`, 150–450 ms.
- No motion with Reduce motion (Settings › Accessibility) or the Windows animation setting (`prefers-reduced-motion`); the pill and the accent icon still show.

Verified: in Chromium on the sample, light and dark (the pill, accent icons, an enlarged sheet of every rail and Settings icon on a center grid, the gear and Insights hover caught mid-motion); e2e (66 pass).
Not verified: in the exe on this PC.

## Result (2026-11-26) — motion everywhere, loading and interaction states
Code: `ui/src/lib/motion.ts` (Svelte transitions and `flip` on Fluent curves), "motion", "loading" and "hover, press, focus" at the end of `ui/src/styles/app.css`; used in `App.svelte`, the dialogs (`Palette`, `Dialogs`, `EventEditor`, `UpdateDialog`, `AiPreview`, `Welcome`, `Compose`) and the views `Today`, `Calendar` and `Mail`.
- Smooth at any refresh rate: every animation moves only `transform` or `opacity`, so the compositor draws each frame at the display's own rate (60, 144, 240 Hz) with no layout or paint between. Svelte transitions run as Web Animations. Progress bars scale instead of changing width; the calendar's time line moves by `transform`.
- Comes and goes: dialogs and the command palette rise 12 px from 98 % over a fading backdrop (250 ms) and fade out (120 ms; clicks pass through while they leave). The toast rises 16 px; one replaced by a newer toast leaves at once, so only one shows. Menus grow from their corner. Compose rises from the bottom; the event details panel slides in from the right.
- Sections rise 12 px as they arrive. The calendar's next or previous period slides 40 px in from its side (clipped, so no scroll bar flashes); a new view fades in. The time line glides each minute and its dot sends out a slow ring.
- Lists: mail rows slide away when archived or deleted and the rest close the gap; new mail drops in; a new folder, search or space fades in without row motion. On Today, rows keep their identity, so when the time line passes an item or a stack opens, rows slide to their place. Check marks pop in.
- Calendar: events lift 1 px on hover (the `translate` property, apart from a drag's `transform`). A dragged event glides from slot to slot, shows the times it will get, and on release takes its new place in the same frame, so it never jumps back while saving. A stack fans its items out one after another (40 ms apart) and settles back when closed.
- Bars in Today's This week and in Insights grow in; the Today ring eases to its new value; the selected space's bar grows from its middle; switch thumbs grow under the pointer.
- Loading: the start shows placeholders in the shape of the window (title bar, rail, cards), after 150 ms; an email being opened shows placeholder lines. They pulse in opacity; no gradients.
- States: buttons and rows change color in 83 ms; every button, chip, segment and list row has a pressed color (`--line`); disabled buttons are at 50 %. Rows inside scrolling lists draw the focus ring inside their edge; text boxes and the search fields show focus as an accent underline. Scrolling panes keep room for the scroll bar (`scrollbar-gutter: stable`); scroll bars are thin, a `--scroll` thumb on a clear track.
- Solid colors: Today's time line and the Up next card are solid.

Verified: in Chromium on the sample (1440 × 900): every `@keyframes` rule and every Svelte transition animates only `opacity` and `transform` (read from the style sheets and from `Element.animate`); frame times during palette, view, week, detail, month and email changes had no frame over 25 ms (median 2.8 ms, uncapped); with `prefers-reduced-motion` no animation runs and dialogs close at once; the calendar still scrolls sideways at 700 px wide; Today, Calendar and Mail screenshots checked for layout; e2e (68 pass; the drag tests wait for the section's entrance to finish before measuring).
Not verified: in the exe (WebView2) on this PC, or on a high refresh rate display.

## Result (2026-11-26) — help tips
Code: `ui/src/components/Help.svelte`, the texts in `ui/src/lib/help.ts`, the `help` icon in `ui/src/lib/icons.ts`, "help tips" in `ui/src/styles/app.css`.
- A help tip is a 20 px ghost button with the `help` icon (a question mark in a 6.2 px circle, `--faint`, 4 px corners; hover and open `--sunken` with `--fg`, pressed `--line`) after a field's label. Its name is "More about" and the field's name. In a `.form`, the label and the button sit together in `.flabel`.
- The tip: up to 320 px wide, `--surface` with a 1 px `--line-strong` border, 4 px corners, `--shadow`, 12 px text, line breaks kept. It opens below the button (above it when there is no room), kept 8 px inside the window, and is moved to the window's root so a scrolling dialog cannot clip it. It fades in over 83 ms (none with Reduce motion).
- Hover (after 300 ms) or keyboard focus shows it; a click keeps it open until a second click, a click elsewhere, scrolling or Esc. Esc closes the tip only, not the dialog under it.
- Where: Add a mailbox (every field), Add a CalDAV account, Subscribe to a calendar link, the Space of an account, Addresses; Settings › Accounts (Import tasks From, Start a copy), Mail (New rule), AI (Provider, API key, Server address, Model, Suggest as I write, Local MCP server), Backup and restore (Backup password, Backup folder); the first-start setup's backup step; the Calendar side pane (Share, Show only). Texts are plain US English for people who have never set up a mail server, with the names of buttons and settings copied from the source.

Verified: in Chromium on the sample (1440 × 900): the tips in Add a mailbox (nine) and Settings › AI with Ollama (four), the Password tip above the dialog unclipped, Esc closing the tip while the dialog stays, the Calendar's Show only tip in the dark theme solid after its fade; `npm run check`, `npm run build`; e2e 66 pass. The two that fail (the focus timer's toast, the Addresses dialog in mail.spec) fail the same way on main without this change. Tests that find a field by its label now match it exactly, as the tip's name contains the field's name.
Not verified: in the exe (WebView2) on this PC; with a screen reader.

## Result (2026-11-26) — a dialog opened while another closes
Code: the `Dialogs` mount in `ui/src/App.svelte`. Opening a dialog during the last one's closing animation (120 ms) brought the closing dialog back, as Svelte resumes a leaving block and `Dialogs` reads `app.dialog` once; for example Addresses right after Add mailbox showed Add a mailbox again. The dialog is now keyed on `app.dialog`, so each one starts fresh while the old one fades out.
- E2E tests find a toast as `.toast:not([inert])`: a toast that is leaving stays in the page, marked `inert`, for its fade-out, and two toasts at once broke strict locators.
Verified: e2e 68 pass, and 136 of 136 with each test run twice; `npm run check`.
Not verified: in the exe on this PC.

## Result (2026-11-27) — clicks outside a dialog
Code: the scrims of `ui/src/components/Dialogs.svelte` and `EventEditor.svelte`. As with a Windows 11 content dialog, a click outside a dialog with fields (Add a mailbox, CalDAV, calendar link, habit, countdown, Addresses, the event editor) does nothing; Cancel or Esc closes it. Dialogs with nothing to lose (the account choices, the repeating-event delete question), the command palette and the update offer still close on a click outside.
Verified: e2e on the sample.
Not verified: in the exe on this PC.

## Result (2026-11-26) — progress components
Code: Insights and Today styles (`ui/src/views/Insights.svelte`, the "progress" block of `ui/src/styles/app.css`).
- Milestone: an 8 px-corner row with a 40 px medal square; earned medals are solid accent with the on-accent icon, the next one is `--sunken` with a dashed `--line-strong` border and muted icon. No pills.
- Mosaic tiles: 10 px (week) and 12 px (26 weeks) squares, 2 px corners, solid space colors; empty days `--sunken`, days still to come a dashed `--line` outline.
- Records: rows of name and value with the day below, in columns of at least 260 px.
- The ring pulses (scale 1 to 1.06, 600 ms, standard curve) when the day is done; none with Reduce motion.
Verified: screenshots of Today, Insights and Settings › Progress in light and dark at 1440 × 1000.

## Result (2026-11-27) — companion
Code: `ui/src/components/Companion.svelte`, `ui/src/lib/companion.ts`.
- Pixel sprites are the one place with drawn art: solid colors only, whole-pixel scales (never fractional), soft brown outlines, no gradients. They sit beside content and never over it.
- Motion: frame changes every 120 ms (not a transition), none with Reduce motion.
Verified: screenshots in light and dark.

## Result (2026-11-27) — AI in the composer
Code: `.cbody .ghost`, `.ctools .aiwrite` and `.aicompose` in `ui/src/styles/app.css`; `ui/src/components/Compose.svelte`.
- A suggestion is the next words in `--faint` right after the cursor, followed by a 10.5 px `.kbd` "Tab"; it cannot be selected or clicked.
- **Write with AI** in the composer toolbar has the 13 px `spark` icon. Its box (`.aicompose`) sits under the cursor's line, inside the message, 12 px from each side: `--surface`, 1 px `--line-strong` border, 8 px corners, `--shadow`, an accent `spark`, a borderless text box, a small primary **Write** button and a ghost ✕. It pops in and fades out as menus do.

Verified: screenshots in Chromium on the sample (light theme).
- The rewrite bar (`.airewrite`) has the same shape as the Write with AI box and sits right above the selection (below it when the selection is at the top): an accent `spark`, ghost small buttons Shorter, More formal, Friendlier, Fix spelling, and a borderless "Or say how…" box.
- Reply ideas (`.aireplies`) are small standard buttons under the email, with **Offer my free times** (13 px `cal` icon) and a text box to tell AI what to reply. The inbox marks are the list's own tag (`.pill.need`, accent, `spark`), cut with an ellipsis.
- "Ask AI: …" (`.aiaskmail`) is a full-width 4 px-corner row under the mail search box, `--raised`, with an Enter key sign. Answers use the existing AI box; the emails they used (`.aisrc`) are 4 px-corner bordered rows with the subject in 600 weight and sender and time muted.
- Plan my day's suggestion (`.aiplan`) is an 8 px-corner `--raised` panel inside the Tasks card with times in tabular figures; the weekly review's text (`.aireview`) is 14 px body text above the figures.

Verified: screenshots in Chromium on the sample (mail reader with reply ideas and marks, an answer in the mail list, the rewrite bar, Plan my day).

## Result (2026-11-27) — status marks
Code: `ui/src/components/Status.svelte`, `ui/src/lib/health.ts`, `stOk`, `stWait`, `stBad`, `stNew`, `stOff` in `ui/src/lib/icons.ts`, "Status marks" in `ui/src/styles/app.css`.
- A status mark is a 16 px icon and a 13/600 word in the state's color, with no fill or badge: green `--free` with a check (works: Connected, Up to date, Backed up, Encrypted), yellow `--warn` with a clock (waiting or worth a look: Checking…, Syncing…, Not synced yet, Not set up, No backup yet, Overdue, Not encrypted), red `--danger` with an exclamation mark (does not work: Not connected, Problem, Check failed, Failed), accent with an up arrow (Update available) and a dashed `--faint` circle (Not checked). Each state differs by shape as well as color.
- While something runs, the icon fades between 100 % and 35 % opacity (1 s, standard curve); none with Reduce motion.
- A row whose check failed has a `--danger` border, and the reason under its title in `--danger` (`.err-text`).
- While an account or the last AI check does not work, a 12 px red mark sits at the end of that Settings section's name and at the top right of the rail's Settings button; its hover text and screen reader text say what is wrong.
- Used in Settings › AI (Check connection), Accounts (a Status row with Sync now, and one mark per account), Backup and restore (Back up now), About (Check for updates) and Privacy and security (Encryption).

Verified: e2e on the sample (`ui/e2e/status.spec.ts`: every AI state, a check that no longer counts after the key or model changes, an account problem with its reason and the marks on Settings, backup, update and encryption marks); screenshots in Chromium, light and dark; `npm run check`.
Not verified: the Windows build.

## Result (2026-11-27) — reading views
Code: "Conversations and the reading view" in `ui/src/styles/app.css`; the reader in `ui/src/views/Mail.svelte`; `ui/src/components/MailFrame.svelte`. Design canvas: the private artifact "TimeStack mail reading view".
- Settings › Mail › **Reading view** picks one of three; **Stacked** is the default.
- Every view shares one header for an open email: a 36 px avatar in the account's space color, the sender (or You, with the name and address it went from) in 600 weight, the address in `--faint`, a muted To line, and the date in `--faint`. A folded email is one line: 28 px avatar, the sender in a 140 px column, the start of the text muted with an ellipsis, the day.
- **Stacked**: no boxes. Emails sit on the pane, divided by 1 px `--line` rules; the text is indented 48 px under the sender. Reply, Reply all and Forward are 32 px ghost icon buttons in the header. In the dark theme a simple email takes the window's own text and link colors on its background; a 32 px ghost **sun** button shows it on white, as sent.
- **Cards**: each email on an 8 px-corner `--surface` card with a 1 px `--line` border, 8 px apart; the text on a white 4 px-corner sheet; Reply, Reply all and Forward as small standard buttons under it.
- **Chat**: bubbles with 8 px corners, at most 70 % of the pane (640 px); the person's own on the right in `--accent` with `--on-accent` text, others on the left in `--sunken` with a 28 px avatar; a centered 12 px `--faint` day line between days. Under a bubble: sender and time in 11.5 px `--faint`, then Reply, Reply all, Forward and Open as email, shown on hover or keyboard focus (always under the open email). Open as email widens the bubble's column to the email on white.
- An email laid out by its sender (tables, its own backgrounds) is always on white, as sent, in every view and theme, with no sun button.
- "N more emails" (`.convo-more`) is a dashed `--line-strong` 8 px row with accent 600 text (a plain ruled row in Stacked). Show quoted text (`.quotebtn`) is a 4 px-corner bordered 12 px button with a bold "•••".
- Hover `--sunken`, pressed `--line`; the chat actions fade in 83 ms. Solid colors only.

Verified: screenshots in Chromium on the sample, every view in light and dark, single email and conversation, and the designed newsletter in the dark theme.

## Result (2026-11-27) — selecting emails
Code: "Selecting emails" in `ui/src/styles/app.css`; the list in `ui/src/views/Mail.svelte`.
- A 24 px check box in the accent color sits over the 36 px avatar; it shows on hover, on keyboard focus and while any email is picked, and the avatar hides under it. A picked row is `--sunken`.
- The selection bar takes the place of the chips: an 18 px Select all box, "N selected" in 13/600, then 32 px ghost icon buttons (check, unread, star, archive, trash, each with a tooltip and a label for screen readers) and a small ghost Cancel. Mark all as read is a small ghost button with a check at the end of the chips.

Verified: e2e on the sample.

## Result (2026-11-28) — contacts and mail tools
Code: `ui/src/views/Contacts.svelte`, `ui/src/components/SigProfiles.svelte`, `ui/src/components/MailTemplates.svelte`, the suggestions and Templates menu in `ui/src/components/Compose.svelte`, `.travelblk` in `ui/src/styles/app.css`, the World clock card in `ui/src/views/Today.svelte`.
- **Contacts** follows Mail's layout: a 340 px list (search, Import .vcf, Export .vcf) beside a raised area with one 8 px card (640 px at most); avatars are the accent circle with initials, the current row has the 3 px accent edge.
- **Address suggestions**: a listbox under To or Cc (8 px card, shadow), each row the name in semibold and the address with "Contacts" in muted text; the row picked is on `--sunken`.
- **Signatures**: the editor's fields on the left, a live preview in a sandboxed frame on the right (below them under 1,100 px); the layout is a segmented control (Simple, Line, Card, Custom) and the color one of the 12 space colors as 22 px squares. In email, signatures use Segoe UI 13 px, `#242424` text, `#616161` muted text, a 2 px rule in the chosen color (Line) or a 1 px `#e0e0e0` 8 px card (Card); the footer is 11 px over a 1 px rule.
- **Travel time**: a dashed `--line-strong` outline with no fill above the event, 10.5 px faint text with the travel icon.
- **World clock**: a grid of 1 px outlined 8 px tiles with the time at 20 px semibold in tabular figures, the name and Today, Tomorrow or Yesterday.

## Result (2026-11-28) — split Send button and icon toolbars
Code: `ui/src/components/Compose.svelte` (`.sendgrp`, `.remwrap`, `.mhead`, `.dstate`), `ui/src/lib/icons.ts` (`chevron`, `refresh`), `ui/src/styles/app.css` (`.btn.spin`).
- A split button: the primary button and a narrow primary chevron button joined (outer corners 4 px, a 1 px `--accent-hover` line between); its menu opens upward with a faint heading. Icon-only buttons carry `aria-label` and a title; a toggled one (reminder, Encrypt, Sign) is accent-colored. Status text beside them is 12 px `--faint`.
- New icons: `chevron` (down) and `refresh` (a turning arrow, which spins while busy unless motion is reduced).

Verified: screenshots on the sample in the dark theme; e2e suite.

## Result (2026-11-28) — scroll bars and black background
Code: the token blocks and the `*` rule at the top of `ui/src/styles/app.css`, `applyLook()` in `ui/src/lib/look.ts`, the Black background row in `ui/src/views/Settings.svelte`, `black` in `ui/src/lib/types.ts`.
- `:root` now declares `color-scheme: light`. The page's `<meta name="color-scheme" content="light dark">` let WebView2 draw dark scroll bars and form controls when Windows was dark and Light was chosen.
- Scroll bars everywhere are `scrollbar-width: thin` with a `--scroll` thumb on a transparent track: `#B3B3B3` light, `#6E6E6E` dark, `#4A4A4A` black. The title bar's space list keeps none.
- **Black background** (Settings › Appearance, a switch, off by default; hidden while Light is chosen) sets `data-black` on `<html>`. While the dark theme shows (Dark, or the Windows setting with Windows dark) it replaces `--bg`, `--surface` and `--raised` with `#000000`, `--sunken` with `#1A1A1A`, `--line` with `#262626`, `--line-strong` with `#3A3A3A` and `--hatch` with 8 % white. Cards, menus and dialogs are told apart by their 1 px lines, as shadows do not show on black. Text, accent and space colors are the dark theme's. Light ignores it.

Verified: in Chromium on the sample (1280 × 800) with the system in dark: Light gives `color-scheme: light` and light thin scroll bars on Settings; Dark with Black background gives `#000000` panes on Settings › Appearance and Mail (list, reading pane, email text); the Windows setting with the switch on is black, Light with it on stays light. `npm run check`, `npm run build`. Not verified: the exe in WebView2 on this PC, e2e.

## Result (2026-11-29) — Settings › Accounts groups
Code: the `accounts` section of `ui/src/views/Settings.svelte`; `.acct-row .acct-ic` and `.sgroup > .stbl` in `ui/src/styles/app.css`.
- Settings › Accounts has headed groups: **Sync** (Status with Sync now, Add an account), **Connected accounts** (one row per account), Import tasks, Copies in other calendars, and **Calendars and spaces** (the table). Each account row starts with a 32 px square, 4 px corners, in its space's color (the surface's sunken color for every space) with a 16 px icon: `mail` for a mailbox, `globe` for a calendar link, `cal` for other calendars. The row's second line says the space ("Work space", or "Every space") and when it last synced.
- Mail lists end with a centered **Show more** ghost button while more emails are there.

Verified: e2e on the sample (`ui/e2e/mail-pages.spec.ts`: the five group headings in order, an icon on each account row, Add account under Sync and not among the accounts; Show more at the end of a long list); `npm run check`.
Not verified: screenshots in light, dark and black.

## Result (2026-11-29) — the progress screen while the data opens
Code: the `.prep` screen in `ui/src/App.svelte`; `.boot.prep`, `.prep-card`, `.prep-ic`, `.prep-bar`, `.prep-n` and `@keyframes prep-busy` in `ui/src/styles/app.css`.
- Shown in place of the window's skeleton during a long upgrade on start (docs/features/03): centered on the surface, at most 440 px wide. A 40 px square with 8 px corners in the sunken color holds the `mail` icon in the accent color, then a 20 px semibold heading (**Getting your mail ready**, or **Freeing disk space**), a muted paragraph, a 4 px progress bar (accent on sunken, 2 px corners) and a 12.5 px line in tabular figures ("1,583 of 2,500 emails", "Building the indexes for lists and search", or "Almost done"). While the indexes are built and the file is compacted the bar is indeterminate: a 30 % segment slides across, and stands still when reduced motion is on.

Verified: e2e on the sample (`ui/e2e/startup.spec.ts`); a screenshot in light at 1100 x 700.
Not verified: screenshots in dark and black.

## Result (2026-11-30) — short events and free time labels
Code: `.ev.tight`, `.ev.tall`, `.ev.stackcard.tight`, `.freeblk` and `.todaypage` in `ui/src/styles/app.css`; `ui/src/views/Calendar.svelte`.
- Event cards are drawn as at least 30 minutes (21 px, 16 px in compact density). Under 38 px (`tight`): one 11.5 px line, 7 px side padding, and the times after the title only when both fit. From two lines of room (`tall`), the title wraps up to the lines that fit above the times, then an ellipsis. In week view, cards under 38 px and cards side by side show no icon, except tasks. A short stack shows only "Stack · N", over one offset layer instead of two.
- Free time labels sit below the events, never over them, with 15 px lines (11 px lines and 10.5 px text where there is less than 22 px).
- The Today page's class is `todaypage`; `today` marks only the current day in the calendar.

Verified: as in docs/features/08 (2026-11-30).
Not verified: screenshots in light and black.

## Result (2026-11-30) — progress of Mark all as read
Code: `.btn.marking` in `ui/src/styles/app.css`; `ui/src/views/Mail.svelte`.
- While emails are marked, a status takes the place of the **Mark all as read** button: the turning `refresh` icon (13 px) and "Marking 1,200 of 4,500…" in the muted color and tabular figures. It is not a button, so a screen reader reads it out.

Verified: e2e on the sample (`ui/e2e/mail-read-all.spec.ts`).
Not verified: screenshots in light, dark and black; with a screen reader.

## Result (2026-11-30) — the count on the Mail button
Code: `.nav .badgeat` and `.nav .badge` in `ui/src/styles/app.css`; `ui/src/App.svelte`.
- The count starts 33 px from the button's left edge, so a wide one grows away from the icon. Above 999 it is 999+, with 2 px at its sides and slightly tighter letters. One too wide for the rail starts further left. One digit stays where it was.
- Found by the checks on GitHub, whose font is wider: 999+ went 5 px past the rail. Reproduced on this PC with Verdana.

Verified: e2e on the sample (`ui/e2e/mail-counts.spec.ts`: with the app's font and a wide one, 999+ leaves more than half of the icon visible and stays inside the rail).
Not verified: black background; text scaling; with a screen reader.

## Result (2026-11-30) — the dialog for older email
Code: `.older` and `.cost` in `ui/src/styles/app.css`; `ui/src/components/OlderMail.svelte`.
- A bordered list with a row per mailbox: a 16 px check box, its name over its address, and its count and size at the end in tabular figures. A row that cannot be chosen is muted and says why. The cost is a `.callout` with a short list, shown once a mailbox is chosen. The primary button stays off until then.
- Settings › Storage has a row per download with its progress and **Stop**. Sizes of 1 GB and more are in GB.

Verified: e2e on the sample (`ui/e2e/mail-older.spec.ts`: it fits a 900 px high window without sideways scrolling); screenshots in light, before the wording about Google's limit changed.
Not verified: dark and black; a narrow window; text scaling; with a screen reader.

## Result (2026-11-30) — pages opened from a Settings page
Code: `.sback`, `.syncst` and `.srow .prep-bar` in `ui/src/styles/app.css`; `ui/src/components/SearchList.svelte`.
- A row with a standard button opens a page. The page starts with a small ghost button, a back arrow and the name of the page it belongs to, then its own 28 px title.
- A searchable list has a search box (at most 420 px wide, with the 14 px search icon inside), the number found beside it in tabular figures, and a line on * and ? under it.
- The title bar shows a download as a 14 px download icon and text, in the style of its other status text. In a window at most 720 px wide, only the icon shows. The progress bar in Settings is the one of a data upgrade, at most 420 px wide.

Verified: screenshots in black at 1280 and 1000 px.
Not verified: light; a narrow window; text scaling; stronger borders; with a screen reader.
