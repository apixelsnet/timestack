# 11 — Design

Phase 1.

## Scope
- Windows 11 look: Fluent neutrals, Segoe UI, Fluent-style icons, components, motion. The authority for every screen.

## Notes
- Type scale: page title 28/600, pane title 20/600, section and card headers 14/600, body 14/400, captions 12.
- Corners: 4 px controls, 8 px cards. Spacing: side panes 16 px 10 px; content 24 px 32 px 32 px; setting rows at least 64 px tall, 12 px 16 px padding; settings content at most 900 px wide.
- Solid colors only: no gradients, no tinted surfaces. Accent `#005FB8` light, `#60CDFF` dark, or the user's choice. Space colors are the user's; text on them is chosen by contrast.
- Motion 150–250 ms ease-out; none with Reduce motion.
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
