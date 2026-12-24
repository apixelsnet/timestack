# 46 — Website

## Scope
- A homepage and a privacy policy, for people who look for TimeStack and for Google's verification of **Sign in with Google**, which asks for both on a domain of the project's own.

## Notes
- Static pages in `site/`: no scripts, cookies, analytics or requests to other servers. Colors, corners and type are those of the app (docs/features/11-design.md).
- `site/privacy/index.html` is the policy; [PRIVACY.md](../../PRIVACY.md) is the full technical list. A change to what TimeStack reads, keeps or sends updates both, and the date of the policy. The policy must also be true for the version in the Microsoft Store: what comes later says from which version.
- The homepage says what each Google permission is for. A new permission is added there, and in the Google Cloud project (docs/MAINTAINER-GUIDE.md, part 4).

## Done when
Both pages are on the project's domain over HTTPS, and Google accepts them.

## Result (2026-12-24) — the homepage and the privacy policy
Code: `site/index.html`, `site/privacy/index.html`, `site/style.css`, `build/site.sh`, `.github/workflows/website.yml`.
- The homepage opens with a week in which choosing a space turns the others into gray busy time, as in the app (CSS only); then what TimeStack does, where data stays, and a table of the Google permissions with their reasons.
- The policy has what Google asks for: the data accessed, its use, storage, protection, sharing, how long it is kept and how to delete it, Limited Use, and that Google data trains no AI models.
- `build/site.sh` puts the pages together with the icon and the README's pictures in `dist/site`, and fails when a local link or picture is missing. The Website workflow publishes that folder with GitHub Pages when it changes on `main`. Links are relative, so the site works at `/timestack/` and at the root of a domain.
- The pictures of the README are new: a dot of the sample data mark was left in the title bar.

Verified: both pages in Chromium in light and dark, 1280 and 390 px wide: the space switch, the links between them, nothing wider than the window, no failed request and none to another server.
Not verified: a custom domain; Google's review.

## Result (2026-12-24) — the site on its domain, and the policy in the app
Code: `PRIVACY` in `ui/src/lib/settings-index.ts`; `Settings.svelte` (About › Details), `Dialogs.svelte` (Add account); `LINKS`, `is_ours` in `crates/timestack/src/commands/mod.rs`.
- The site is at <https://timestack.apixels.net/>, over HTTPS only; the address at GitHub leads there. The domain is set in the repository's settings (Pages), not in a file.
- **Privacy policy** in Settings › About, and beside the words about passwords in the window that adds an account, opens the policy in the browser. Google asks for it in the app, near the sign-in. The program opens only the project's own pages, now with the website among them.

Verified: both pages, their pictures and the redirects at the new address; `ui/e2e/privacy-policy.spec.ts`; Rust test `links_open_only_the_projects_own_pages`.
Not verified: Google's review.
