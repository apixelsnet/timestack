# 11 — Design

Phase 1.

## Scope
- Windows 11 look: Fluent neutrals, Segoe UI, Fluent-style icons, components, motion. The authority for every screen.

## Notes
- Type scale, and no size outside it: page title 28/600, pane title 20/600, section and card headers 14/600, body 14/400, rows and controls in dense lists 13, captions 12, badges and the smallest labels 11. The time left on the focus timer is 40.
- Corners: 4 px controls, 8 px cards. Spacing: side panes 16 px 10 px; content 24 px 32 px 32 px; setting rows at least 64 px tall, 12 px 16 px padding; pages fill the window, with side padding of `clamp(16px, 3vw, 48px)`.
- Solid colors only: no gradients, no tinted surfaces. Accent `#005FB8` light, `#60CDFF` dark, or the user's choice. Black background swaps the dark panes for `#000000`. Space colors are the user's; text on them is chosen by contrast.
- Motion: Fluent durations (83, 167, 250 ms) and curves (decelerate `cubic-bezier(0,0,0,1)` for arrivals, accelerate for exits, standard `cubic-bezier(.8,0,.2,1)` for moves). Only `transform` and `opacity` animate over time; none with Reduce motion. Helpers in `ui/src/lib/motion.ts`.
- Tokens live at the top of `ui/src/styles/app.css`.

## Design language: pages, lists and forms
Every feature that lists things, or adds or edits them, follows this, and every new one starts from it. Use these components, do not copy their styles, and extend them here first when something is missing. The model is Settings › Mail › Rules (`ui/src/views/settings/MailRules.svelte` and `RuleDialog.svelte`).

**Choose the pattern**

| What it is | Where it goes |
|---|---|
| One switch or menu, or a short pair such as From and To | In its setting row |
| A list of things of the user, such as rules, spaces or accounts | `.glist`; with `PageBar` when things are added there |
| A form of two or more fields that adds or edits something, or anything that asks for a password or key | A window: `FormDialog` |
| A long editor, or one with a preview beside it | A page of its own (`SignatureEditor.svelte`), never a window or inside a row |
| One action that needs choices first | One setting row whose button opens a `FormDialog` |

**Never** put a row of fields and a button beside a label to add something, open an editor inside a list row, give each item of such a list its own card, or show several text buttons in each row.

**Page with a list**
- The way back (`.sback`) when it was opened from another page, the 28 px title, then `PageBar`: what the page is for in a sentence or two, with the page's only primary button at the right edge, in line with the list. The button has the add icon and names the thing: **New rule**, **Add clock**. A second way to add, such as **Import key**, is a standard button before it. When the button is off and the page does not say why, `why` does. Inside a window that has its own primary button, such as the first-start setup, it is a standard button (`plain`).
- `.glist`: one border, 8 px corners, 1 px lines between rows at least 64 px tall. A row has its name (14/600) and one 12 px line with what tells it apart, such as `Sender contains “…” → Move to Updates`. Leave that line out when it would repeat the name. An item that is off has its text at 62 %.
- At the end of the row: a value or status, then the on/off switch, then `RowMenu` (**⋯**). One action used all the time may stay beside it. All others go in the menu, with Edit first and the one that removes last, in `--danger`.
- What can be put back is removed at once, with **Undo** in the message. What cannot be put back is confirmed first with the `confirm` window (`ConfirmDialog.svelte`, red button): what is lost and what is kept, Cancel with the focus, and a button that names it (**Delete key**).
- When order matters: `Sortable` (`ui/src/lib/sortable.svelte.ts`) on a `grip` handle, the Up and Down arrow keys on it, **Move up** and **Move down** in the menu, and the new position said to screen readers. No dragging when some rows may be hidden.
- `SearchList` (with `grouped`) shows its search from 9 items on; `always` is for lists people come to search. An empty list shows `EmptyList`: an icon, a title and what the feature is good for. It has no second button, as the one in `PageBar` is in view.

**Window with a form (`FormDialog`)**
- 520 px wide. The 20 px title names the task (**New rule**, **Edit rule**), with one sentence under it only when needed. The fields scroll; the title and the buttons always show, with a line above the buttons.
- One column. Each field (`.ff`, or `.ffs` for a group) has its label (13/600) above it and fills the width; help is a 12 px line under it. Placeholders only show examples. Only a pair read as one, such as a field and its words, shares a line (`.ffrow`).
- Two to six choices that people compare are radio rows in one border (`.opts`), each with a 12 px line when its name is not enough. More, or a plain value, is a menu. Fields that do not apply are not shown.
- Where the result is hard to foresee, show it before saving, such as the emails a rule would match, and say what was checked.
- Cancel, then one primary button that says what happens (**Create rule**, **Save changes**), never OK, Submit or Done. It is disabled until the form is complete, and says so while it works (**Creating…**). Errors show in the window, which stays open with what was entered, except passwords and tokens. A password nobody can reset is typed twice (`NewPassword`).
- The first field has the focus, Enter saves, Tab stays inside, and Esc closes unless it is working. A click outside does not close it. The focus goes back to what opened it, unless the user has moved on.
- It is a kind of `app.dialog`, shown by `App.svelte`, and its code loads when it opens (`FORMS`). A page whose data a window changes reads it again when `app.dialog` is empty.
- Windows that are not a plain form (events, habits, adding an account, plans, older email) and the form in Contacts use `.form` for the same labels above fields, `.modal` with its buttons always in view, and the same names for their buttons. Their windows use `keepFocus` (`ui/src/lib/focus.ts`), which `FormDialog` uses too. Where help is long, it stays in a tip beside the label.

**Page with an editor**: opened from its list, with that list's name on the way back. It says **Changes are saved as you make them.**, has labels above its fields, and a preview beside them when there is one. Back puts the focus on the item's **⋯** (`id="open-<page>"`). Without an item to edit, as after a restart, the list shows.

**What's new window** (`WhatsNew.svelte`, picture: `docs/screenshots/whats-new.png`): every version's highlights use this design; change it here first.
- 760 px wide (`min(760px, 100%)`). The title **What's new in TimeStack <major.minor>** (20/600) with "<n> things to try" beside it in 13 px `--muted`.
- On the left, a 260 px list on `--sunken` with a 1 px `--line` edge: one row per highlight, a 24 px tile with 6 px corners in the highlight's folder color (`--f-*`) and its icon in `--on-color`, then the title (13 px; 600 when picked). The picked row has the `--line` fill and the 3 px `--accent` pill at its start, as in the menus.
- On the right, the picked highlight: a 170 px panel with 8 px corners, solid in its color, holding a 64 px `--surface` tile with 14 px corners and the icon (30 px) in the color, and, when there is one, the key or words to try in a mono 14 px chip with a 1 px border in `--on-color`; then the title (16/600), its text (13 px `--muted`), and **Show me** (primary) at the bottom.
- Below, **See the full changelog** and **Close** (a plain button; the primary one is Show me).
- It is a vertical tab list: Up, Down, Home and End move between highlights, and only the picked one is in the Tab order. Below 720 px the list goes above the preview, and the panel is 120 px.
- Each highlight has a different folder color, in this order where it fits: `--f-inbox`, `--f-snooze`, `--f-draft`, `--f-arch`, `--f-sent`, then `--f-sched` and `--f-star`. Never a gradient, a tint or a picture. Three to six highlights; five is best.

**Words**
- Names are short and familiar: **Trusted senders**, not “Senders whose images always show”. A button that opens a page says what can be done there (**Manage**, **View backups**), not **Open**.
- A description gives a benefit, result, limit or useful number, and never repeats its label. Without one of these, leave it out. A count goes after it, such as `· 5 senders`, and is left out when it is 0.
- What is said about privacy, sync, network use and limits stays exact.

**Check before it is done**: light, dark and black; 1280 and 900 px wide, and 560 px tall with each window open; a wider font such as Verdana (GitHub runs the UI tests with a wider one); the keyboard alone; and UI tests for adding, editing, removing (with Undo or its confirmation) and the focus.

## Done when
Every screen uses only the tokens and components named here, and every list or form follows the design language above.

**Right to left.** Write CSS with logical properties (`inset-inline-start`, `margin-inline-end`, `padding-inline-start`, `border-inline-start`, `text-align:start`), never `left`/`right`, so a right-to-left language mirrors the layout. An icon that points along the line (back, forward, reply, sent, open outside, a folded chevron) turns under `html[dir="rtl"]`; a clock, a check or a star does not. Text in another language inside a page carries its own `lang` and `dir`.

**Translation notice** (`.notyet.langnote`): the info note of a setting, with the translated text, the English beside it in `--muted` at 13 px with `lang="en-US" dir="ltr"`, and the **Report a translation problem** link button.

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
- **Chat**: bubbles with 8 px corners, at most 70 % of the pane (640 px); the person's own on the right in `--accent` with `--on-accent` text, others on the left in `--sunken` with a 28 px avatar; a centered 12 px `--faint` day line between days. Under a bubble: sender and time in 12 px `--faint`, then Reply, Reply all, Forward and Open as email, shown on hover or keyboard focus (always under the open email). Open as email widens the bubble's column to the email on white.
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
- Shown in place of the window's skeleton during a long upgrade on start (docs/features/03): centered on the surface, at most 440 px wide. A 40 px square with 8 px corners in the sunken color holds the `mail` icon in the accent color, then a 20 px semibold heading (**Getting your mail ready**, or **Freeing disk space**), a muted paragraph, a 4 px progress bar (accent on sunken, 2 px corners) and a 13 px line in tabular figures ("1,583 of 2,500 emails", "Building the indexes for lists and search", or "Almost done"). While the indexes are built and the file is compacted the bar is indeterminate: a 30 % segment slides across, and stands still when reduced motion is on.

Verified: e2e on the sample (`ui/e2e/startup.spec.ts`); a screenshot in light at 1100 x 700.
Not verified: screenshots in dark and black.

## Result (2026-11-30) — short events and free time labels
Code: `.ev.tight`, `.ev.tall`, `.ev.stackcard.tight`, `.freeblk` and `.todaypage` in `ui/src/styles/app.css`; `ui/src/views/Calendar.svelte`.
- Event cards are drawn as at least 30 minutes (21 px, 16 px in compact density). Under 38 px (`tight`): one 12 px line, 7 px side padding, and the times after the title only when both fit. From two lines of room (`tall`), the title wraps up to the lines that fit above the times, then an ellipsis. In week view, cards under 38 px and cards side by side show no icon, except tasks. A short stack shows only "Stack · N", over one offset layer instead of two.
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

## Result (2026-12-01) — design language for lists and forms
Code: `FormDialog`, `NewPassword`, `RowMenu`, `PageBar` and `EmptyList` in `ui/src/components/`; `grouped` and `always` in `SearchList.svelte`; `ui/src/lib/sortable.svelte.ts` (moved out of `SpaceEditor.svelte`, which uses it too); the `more` icon; "A page with a list…" in `ui/src/styles/app.css`; `FORMS` in `ui/src/App.svelte`.
- Rules, World clock, Copies in other calendars and Import tasks follow it. Their rows of three or four fields, which took most of the line or wrapped at 900 px, are gone. The owner preferred this design to editing in place and to a side-by-side view, and approved it on these four.
- The focus goes back when a window's closing animation ends, so it is left alone when something else has it by then.
- Encryption, Templates, Names and signatures, Automatic replies, and the password and folder of backups follow it too, since the owner approved the first four. The signature editor is the first page opened from a page that was opened from a page; the list at the left still marks Mail.
- Then the rest, as the owner asked for one consistent design: Spaces (also in the first-start setup), connected accounts, Trusted senders, Calendars and spaces, Restore a backup, AI keys, and the mailbox of imported email. Events, habits, countdowns, addresses, adding an account, the setup's backup step and people in Contacts have their labels above their fields. Their buttons say **Create event**, **Create habit**, **Save changes** and so on, not **Save**.
- Checked and left as they are: the pair of hours of Do not disturb, the accent colors, and the spaces AI can see, which are one choice each. **Remove** stays in view for trusted senders, as it is the one thing to do there.

Verified: e2e on the sample (164 pass). Tests cover a rule from start to end (preview, focus, Tab, Esc, Enter, Edit, off, arrow keys, dragging, Delete with Undo, its window 560 px tall), spaces, templates, keys (a refused import), asking before an encryption key, account or AI key is removed, passwords typed twice, restoring, reply dates, the backup folder, the focus on the way to and from the signature editor, and Tab and the focus in the window to add an account. One-time checks, not kept as tests, opened the changed pages and most windows in light, dark and black, with Segoe UI and Verdana, at 1280 × 800 and 900 × 560 (pages of the first two steps at 900 × 800): nothing was outside, cut off or scrolled sideways. The window for a new copy was checked only in light, and made with the keyboard alone. Screenshots were looked at for most changed pages and windows in light, and for some in black and dark.
Verified in the release exe: `e2e:app` (94 pass, none failed; on this PC, the backup, app lock and AI key checks are skipped) uses the windows of spaces, copies, imports, events and removing an account.
Not verified: the other new windows in the exe; the windows for plans, older email, countdowns, editing a space, restoring, and the other kinds of account at 900 px or with Verdana; the new event window with Verdana; text scaling; stronger borders; a screen reader.

## Result (2026-12-01) — what returns while it leaves can be used again
Code: `ui/src/lib/motion.ts`, `[inert]` and `.cdown` in `ui/src/styles/app.css`.
- Seen in a test: with the "need you" filter turned on and off quickly, the rows that came back could not be clicked. The transitions that leave set `pointer-events: none` on the element, which nothing took back. Svelte makes what is leaving `inert`, and takes that back when it returns, so `[inert]` has the style now, and no transition sets one. This is the same for rows, menus, windows and messages.
- Countdowns (07-today.md): a solid tile in the color of the space for the last week, with `--on-color` for its text, and a star on the day. The classes are `cd-week` and `cd-today`. Short names such as `now` can already be in use.
- **Mark all as read** asks first in the `confirm` window when it takes in more than can be seen (16-mail-organizing.md). Its message with Undo shows for up to 20 seconds.

Verified: e2e (`ui/e2e/mail-read-all.spec.ts`: the filter turned on, off and on again, then emails selected).
Not verified: a test for windows and menus that return while they leave.

## Result (2026-12-01) — what has no space, the title of a mail list, and links
Code: `ui/src/styles/app.css`; the list in `ui/src/views/Mail.svelte`.
- Seen in screenshots of the exe: the initials of senders could not be seen for a mailbox without a space. `--c` comes from the space, and its text is `--on-color`, which showed on nothing. The same was true of icons on Today and in the agenda, and of stacks in the calendar. The check box of a task had no border. Every `var(--c)` has a color now: `--work` for events, as their cards had, and `--muted` for the rest. Use `var(--c,var(--muted))` in new styles.
- The title of a mail list is whole, on two lines if it has to be. **What needs me** and **Mark all as read** are on a line of their own under the filters. With emails selected, **What needs me** stays there.
- `.linkbtn` (a button that looks like a link) is in `app.css`, for every page and window. It was only in Settings, so **See the full changelog** in the update window looked like a button of the browser.

Verified: e2e (`ui/e2e/removed-mail.spec.ts`: contrast of at least 4.5 in light, dark and black; titles at six widths, with the font of the app and a wide one; the link), which failed before. Screenshots were looked at in light and black. The exe on this PC, in light: sender initials of a mailbox without a space, **All inboxes** whole, **Mark all as read** on its own line, and the link in Accounts.
Not verified: **See the full changelog** in the exe's update window; the exe in dark themes; custom space colors.

## Result (2026-12-01) — the Microsoft Store in About
Code: the Microsoft Store group of About in `ui/src/views/Settings.svelte`.
- `.banner.assist` in a group of its own: a 34 px accent icon, a title, a short text, and the only primary button of the page. **Support** is a plain button now. A setting row under it opens the guide. It is on this page only and covers nothing, so it has no way to close it.

Verified: e2e on the sample (`ui/e2e/update.spec.ts`), also in the smallest window (760 by 520). Screenshots of the sample were looked at in light, in dark and in the smallest window, and of the Store copy.
Not verified: black; the exe in a screenshot.

## Result (2026-12-04) — a question under a row
Code: `.hask` in `ui/src/styles/app.css`, used by the habits card in `ui/src/views/Today.svelte`.
- A question about a row (a habit's session that ended) sits under it, indented to its text: sunken background, a 1 px line, 4 px corners, 12 px text, then a primary button for the answer and a ghost button to leave it. It has `role="status"`, so a screen reader reads it when it comes. The habit's tick box is 22 px.
- The menu of an account starts with **Sync now**, then **Turn off automatic sync** or **Turn on automatic sync**.

Verified: e2e (`ui/e2e/habits.spec.ts`, `status.spec.ts`).
Not verified: dark and black; with a screen reader.

## Result (2026-12-04) — theme screenshots
Code: `ui/screens/themes.spec.ts`, `ui/playwright.screens.config.ts`, the `screens` script in `ui/package.json`.
- `cd ui && npm run screens` builds the window, serves it with the sample backend and takes a screenshot of Today, Calendar, Mail, Insights and Settings in the light, dark and black themes (15 files in `ui/screens-out/`, which is git-ignored). For looking over a change to tokens or components in every theme; nothing is compared automatically.

Verified: the 15 screenshots were taken and looked at on this PC (black panes are pure black, dark gray otherwise).
Not verified: screenshots of the exe (WebView2), which shows the same build.

## Result (2026-12-04) — asking to sign in again
Code: `.hask.top` and `.srow .tx .renew-text` in `ui/src/styles/app.css`; `accountTone` in `ui/src/lib/health.ts`.
- A question that belongs to a card rather than a row (Today's tasks card: "Sign in to … again so the changes you make to tasks reach Google Tasks.") is a `.hask` the width of the card (`.top`), with a primary **Sign in again** and a ghost **Not now**.
- In Settings › Accounts, an account that must be signed in again has the wait mark with the word **Sign in again**, and under its text a line in the text color with a **Sign in again** link button. An account with a problem keeps the danger mark.

Verified: e2e (`ui/e2e/tasks-import.spec.ts`).
Not verified: dark and black; with a screen reader.

## Result (2026-12-07) — the folder pane
Code: `ui/src/components/MailPane.svelte`; tokens and `.mnav`, `.fsec`, `.fhead`, `.frow`, `.fold` in `ui/src/styles/app.css`.
- Folder colors are solid tokens, `--f-<tone>`, for the icon only, never a fill: inbox `--accent`; star #8F6A00 / #FCE100; snooze #00787A / #4CC9CC; sched #3A5FCD / #8FA8FF; draft #7A4FBF / #B9A2FF; sent #0F7B0F / #6CCB5F; arch #C24E0C / #FF9A5A; spam #C42B1C / #FF99A4 (light / dark and black); trash `--muted`; stacks and tools `--faint`. Each is at least 3:1 on the pane.
- A row is 32 px, 13 px text, a 16 px icon; stacks are indented to the text. The chosen row is the Windows 11 selection: the gray of hover, 600 weight, and a 3 × 16 px accent pill with 2 px corners at its left edge, no inset line.
- Counts are at the end in 12 px tabular figures: the unread number in the text color and 600, " / " and the total in `--faint`. On hover or focus the count gives way to **⋯** (`RowMenu`); an open menu stays above the rows under it.
- Section heads are 12/600 in `--muted` with a 12 px chevron that turns when folded, and the address under an account's name in 11 px `--faint`.
- Below 1180 px the pane is a drawer opened by **Folders** in the title, closed by a choice or Esc. (Since the next result, the pane shows folded to icons there.)

Verified: `ui/e2e/mail-pane.spec.ts` (contrast and distinct colors in light, dark and black; the drawer at 1000 px); the light and dark screenshots (`npm run screens`).
Not verified: high contrast mode of Windows; a screen reader.

## Result (2026-12-07) — folders of your own, Move to, dropping on a folder
Code: `.fold.own`, `.fold.newfolder`, `.frow.over`, `.movelist` in `ui/src/styles/app.css`; `MoveDialog.svelte`, `FolderDialog.svelte`.
- A folder of your own has the gray `folder` icon (`--f-tool`) and is indented 16 px for each folder it is in. **New folder** ends each account's list in 13 px `--muted`.
- A folder that emails are dragged over takes the hover gray and a 1 px inset accent line; nothing else moves.
- **Move to** is a `FormDialog`: "N emails from <account>", radio rows in one `.opts` border, each with the folder's icon and indented as in the pane, scrolling within 320 px, with **Find a folder** from 9 folders on; **Move** is disabled until a folder is chosen. **New folder** and **Rename folder** are `FormDialog`s with one **Name** field; Delete is the `confirm` window, red **Delete folder**.

Verified: `ui/e2e/mail-pane.spec.ts`.
Not verified: dark and black screenshots of the dialogs; a screen reader.

## Result (2026-12-07) — search words and saved searches
Code: `.qwrap`, `.qhelp`, `.qchips`, `.qx` in `ui/src/styles/app.css`; `SearchDialog.svelte`, `views/settings/SavedSearches.svelte`.
- The search box's list (people, or the search words while it is empty) hangs 4 px under the box, its width, 8 px corners, `--shadow`, at most 320 px tall; a person is 13/600 with the address in 12 px `--muted`; a search word is 13/600 in a 76 px column with what it does in `--faint`.
- A chip for each word understood is the pressed `.chip` with a × at its end; **Save search** follows them as a small ghost button with the `add` icon. With an AI question showing, the chips wait.
- **Searches** in the folder pane comes after Favorites: the gray `search` icon (`--f-tool`), the unread number in bold only, 999+ past 999. **Save search** and **Edit saved search** are `FormDialog`s with **Name** and **Search**, the words understood listed under the search.

Verified: `ui/e2e/mail-search.spec.ts`.
Not verified: dark and black screenshots; a screen reader.

## Result (2026-12-07) — a person's card
Code: `PersonCard.svelte`, `PersonMail.svelte`; `.whobtn`, `.whoav` in `ui/src/styles/app.css`.
- The card from an email is a popover 360 px wide (never wider than the window less 16 px) under the sender's name, above it when there is no room: `--surface`, 1 px `--line`, 8 px corners, `--shadow`, 14 px padding, a 2 px accent ring when focused from the keyboard. Its head is the 34 px accent picture, the name 14/600 and the address 12 px `--muted`; its buttons are small: **Write** primary, **Search their email**, and **Open in Contacts** or **Add to Contacts** ghost.
- **Recent email** and **Files** have 12/600 `--muted` heads; each row is 13 px with a gray 14 px icon, the subject or file name cut with an ellipsis, and the date in 12 px `--faint` tabular figures; hover is the gray of a row. **Show all** is an accent link. Loading shows two skeleton lines.
- The sender's name underlines on hover; nothing else marks it, as in Outlook.

Verified: `ui/e2e/contact-card.spec.ts`.
Not verified: dark and black screenshots; a screen reader.

## Result (2026-12-07) — @mentions
Code: `.msugs` and `.cbody .mention` in `ui/src/components/Compose.svelte`.
- A mention is accent text at 600, no fill and no border, kept on one line. The list of people to mention is the To suggestions list, 300 px wide, under the @ and kept inside the window of the new email.

Verified: `ui/e2e/mail-mentions.spec.ts`.

## Result (2026-12-07) — shortcuts sheet, tips, folded folder pane
Code: `ui/src/components/Shortcuts.svelte`, `Tip.svelte`, `WhatsNew.svelte`, `MailPane.svelte`; `.mnav.folded`, `.palette .qaex`, `.palette.cmd .ci .kbds` in `ui/src/styles/app.css`.
- Keyboard shortcuts: a 640 px dialog, groups in columns of at least 260 px, 12/600 `--muted` heads, keys as `.kbd` with "+", "or", "to" between them in 12 px `--muted`.
- A tip (`.pagetip`; `.tip` is the tooltip): one line, 13 px, `--surface` with a 1 px `--line` border and a 3 px `--accent` left edge, 4 px corners, the info icon in `--accent`, **×** at the end. It fades out when closed.
- The folded folder pane is 52 px: 40 × 34 px icon buttons in the folder colors, the chosen one with the usual pill, a 7 px `--accent` dot for unread, 24 px `--line` rules between the inbox, the stacks, the lists and the tools, and a chevron at the top to unfold. Below 1180 px it replaces the hidden pane; **Folders** (or the chevron) still opens the whole pane as a drawer.
- Why is this here: one line above the email, the stack's icon, the reason, and **Move to People** as a link.
- What's new: a 520 px dialog, one row per highlight (14/600 title, 13 px `--muted` text, **Show me** at the right).
Verified: `npm run check`; e2e on the sample (`ui/e2e/find-features.spec.ts`, `ui/e2e/mail-pane.spec.ts`); the whole suite (208 pass); the full remote build.
Not verified: high contrast mode of Windows.

## Result (2026-12-07) — guests and free/busy
Code: `ui/src/components/GuestsField.svelte`; `.dguests` in `ui/src/styles/app.css`.
- A guest is a chip with a 1 px `--line` border and 4 px corners: the name, then the answer in `--muted` 12 px (Declined in `--danger`), then a 20 px × button.
- Free/busy rows: the name in a 104 px column, then a 16 px bar with a `--line` border; busy times solid `--line-strong`, the event's own time a 1.5 px `--accent` outline with no fill, a guest who does not share a dashed `--line-strong` bar saying "Not shared". The day's first and last hour and the date sit above in 11 px `--muted`.
- Find a time offers up to three small buttons.

Verified: `ui/e2e/event-guests.spec.ts`.

## Result (2026-12-08) — What's new: a list and a preview
Code: `ui/src/components/WhatsNew.svelte`; `icon`, `color` and `key` in `ui/src/lib/whatsnew.ts`. The rule is under Design language › What's new window; this replaces the 520 px list of the earlier Result. Chosen from four designs by the owner.

Verified: `npm run check`; `ui/e2e/find-features.spec.ts` (the tabs are the changelog's titles, the first is picked, Down and End move the preview, Show me opens the shortcuts); screenshots in light, dark and black at 1280 and 640 px wide.
Not verified: high contrast mode of Windows; a wider font.

## Result (2026-12-11) — attachment preview
Code: `.pview`, `.pv-h`, `.pv-b` in `ui/src/styles/app.css`; `ui/src/components/AttachmentPreview.svelte`.
- A large window (up to 1100 × 1000 px, 88% of the window's height), centered: a header row (clip icon, the file name in 14 px semibold, its size and "1 of 2" in muted text, then ‹ ›, **Open in its app** and ✕) over the file on the sunken neutral, fitted inside without being enlarged. A PDF fills the area in the built-in viewer on white.

## Result (2026-12-24) — accent, contrast and contrast themes
Code: `ui/src/lib/look.ts`; `matchWindows` in `ui/src/lib/state.svelte.ts`; `crates/timestack-win/src/accent.rs`, command `windows_accent`; the end of `ui/src/styles/app.css`.
- **Match Windows** (Settings › Appearance › **Accent color**) uses the accent color of Windows, in the shades Windows 11 itself uses: AccentDark1 on light, AccentLight2 on dark. It is read at the start and again when the window comes to the front.
- `--faint` on light is `#6E6E6E` (4.6:1 or more on every pane; `#8A8A8A` was 3.5:1).
- An accent of your own gets a hover color a step away from the text on it; it had none. Text on the accent (today's date, the Add button) uses `--on-accent`, not the text color of spaces.
- A past event keeps a 3 px edge in the color of its space.
- Contrast themes of Windows (`forced-colors`) take every fill away. What only a fill said is said with Highlight: the selected page, space, view and folder, switches and check boxes that are on, today, the time now, and the bars of Insights. Color choices keep their colors.

- Seen: 15 font sizes, among them 10.5, 11.5, 12.5, 13.5 and 21 to 26. They are the six of the scale now, each moved to the nearest.

Verified: `ui/e2e/everyday-fixes.spec.ts` (Match Windows kept after a reload; fills in forced colors); six pages compared before and after the font sizes at 1440 px.
Not verified: the accent color read from Windows in the exe; the four contrast themes of Windows by eye.

## Result (2026-12-24) — right-click menus, messages that wait, one row of buttons
Code: `ui/src/components/ContextMenu.svelte`, `ui/src/components/RowMenu.svelte`; `openMenu`, `toast`, `holdToast` in `ui/src/lib/state.svelte.ts`; `.menu.ctx`, `.toast .left`, `.mread-bar`, `.stackwhy` in `ui/src/styles/app.css`.
- A right-click menu is the menu of **⋯** at the pointer, kept inside the window: a 14 px icon, the action, its key in faint text at the end, a line between groups, Delete and Block last in the danger color. The arrows, Home and End move in it; Escape closes it and gives the focus back.
- A message with a button stays 7 seconds, others 4.5. A 2 px bar at its foot shows the time left. It waits while the pointer or the focus is on it.
- The bar over an email is one row in any width, language, font and text size: `fitRow` (`ui/src/lib/fit.ts`) measures it and sets `data-fit`. The words of its first buttons give way to their icons, then those of Reply and AI; each keeps its name and tip. Then **Unsubscribe** is cut short, and Reply all and Forward are only in **⋯**.
- Seen: the line that says why an email is in its stack had no style. It is 12 px, muted, in line with the email.

Verified: `ui/e2e/everyday-use.spec.ts`; screenshots in light and dark.

## Result (2026-12-24) — marks that slide, a line that is drawn, a day that opens
Code: `marks`, `zoom`, `SETTLE` in `ui/src/lib/motion.ts`; `.seg`, `.strike` in `ui/src/styles/app.css`; `Today.svelte`, `Tasks.svelte`, `Calendar.svelte`.
- The mark of a choice slides over from the one before (250 ms): the surface in a `.seg`, the pill of the rail and of Settings, the bar under a space. `marks` watches `aria-pressed` and `aria-current` on the whole window, so a new `.seg` needs nothing of its own. The surface of a `.seg` is a `::before` under the words.
- A task that is checked off gets its line drawn row by row and keeps its place for 700 ms; then it slides below the open tasks on Today, or leaves its group on Tasks. The text to strike has `data-strike`. The focus stays on it.
- A day chosen in Month opens out of its cell, and Month closes in on the day when you go back from Day or Week. What is scrolled out of sight stays clipped.
- Only `transform` and `opacity` animate; none of it with Reduce motion.

Verified: `ui/e2e/motion.spec.ts` (what starts to move, from where, and nothing with Reduce motion); pictures of each stopped in mid-motion.
Not verified: by eye in the exe, at 144 Hz.

## Result (2026-12-24) — the Tasks page
Code: `ui/src/views/Tasks.svelte`; `tasks` in `ui/src/lib/icons.ts`.
- One column, 860 px at most: a card for each group with its name in 14 px semibold and the count in 12 px muted (both in the danger color for Overdue), lines of 14 px over 12 px muted, and a 20 px box in the color of the space inside a target of 32 × 36 px.
- In a window under 600 px high the rail closes up, so all six pages, Add and Settings fit in 520 px.
