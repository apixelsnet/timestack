# 30 — Packaging and updates

Phase 4.

## Scope
- Portable zip, installer and winget.
- Updates: daily check; Ask before installing (default), Install automatically, Off; minisign-signed `release.toml` and release notes on the GitHub `update-channel` release, as in Huedra; Update available dialog; settings are never touched by an update.

## Notes
- Release address and public key are set at build time (`TIMESTACK_UPDATE_URL`, `TIMESTACK_UPDATE_KEY`).

## Done when
A signed test release installs and a tampered one is refused.

## Result (2026-11-25)
Code: `crates/timestack-core/src/update.rs` (signed manifest and notes, version order, SHA-256), `crates/timestack/src/update.rs` (check, install by rename, daily check, `timestack update`), `--after-update` in `crates/timestack/src/main.rs`, portable data folder in `crates/timestack/src/paths.rs`, `ui/src/components/UpdateDialog.svelte`, Settings › About › Check for updates; `build/package.sh`, `build/installer.nsi`, `build/release-notes.sh`, `build/sign-release.sh`, `build/winget.sh`, `.github/workflows/release.yml`.
- Packages: `TimeStack-<version>-setup.exe` (NSIS, per user, no administrator rights: `%LOCALAPPDATA%\Programs\TimeStack`, a Start menu shortcut, an Installed apps entry; uninstalling keeps your data unless "Also delete my TimeStack data" is ticked) and `TimeStack-<version>-portable.zip` (the program and a `data` folder: a `data` folder beside the program keeps everything there). winget manifests are written from the installer by the release workflow for a pull request to winget-pkgs.
- Updates follow Huedra: `release.toml` (version, file, size, SHA-256) and `release-notes.md` signed with minisign, and the program, on the fixed `update-channel` release. The signature is checked before the manifest is read; the download must match the signed size and SHA-256; `timestack.new.exe --version` must print the signed version; only newer versions are offered. Install: the running program is renamed to `timestack.previous.exe`, the new one takes its name, TimeStack starts again (`--after-update` waits for the old one to close), and the next start deletes the previous program. The data folder is never touched.
- Checks: once a day, the first 2 minutes after start. Ask before installing (default): a notification and the Update available dialog (version, up to six changes with their headings, "And N more changes", See the full changelog, Later, Download and install). Install automatically: installs when no event is going on. Off: only Check for updates in Settings › About.
- The address and key are set at build time (`TIMESTACK_UPDATE_URL`, `TIMESTACK_UPDATE_KEY`); a build without them says "Updates are not set up in this build of TimeStack." The release workflow builds with the repository's address and the key variable, signs with the `MINISIGN_KEY` secret, and publishes. SHA-256 uses `sha2` (TimeStack has room under its 15 MB limit), signatures `minisign-verify`.
Verified: Rust tests with keys and signatures made by minisign (signed manifest read; changed manifest, other key, damaged signature and key refused; size and digest mismatch; notes for another version or changed refused; summary; version order; addresses); e2e (Check for updates, the dialog, Later, Download and install on the sample); on this PC with two builds carrying a throwaway key (0.1.0 and 0.1.1) and a portable copy: check found 0.1.1; a changed program ("does not match its signed SHA-256 digest") and a changed manifest ("not signed with TimeStack's key") were refused with nothing replaced; the signed release installed, the new program printed 0.1.1, the next start deleted `timestack.previous.exe`, and the `data` folder stayed. The installer installed silently (files, shortcut, Installed apps entry 0.1.0, the program runs) and uninstalled silently, leaving nothing.
Not verified: a download over HTTPS from the real update channel and the release workflow (no release is published yet; the owner makes the signing key with `minisign -G` and sets the variables and secrets); the daily check and the notification in a running tray; winget submission.

## Result (2026-11-25) — releases started by hand
Code: `.github/workflows/release.yml` (`workflow_dispatch` with a bump of patch, minor or major from the highest `vX.Y.Z` release, or an exact version; the first release is the version in `Cargo.toml`; one release at a time), `build/set-version.sh` (the version into `Cargo.toml` and the workspace crates' entries in `Cargo.lock`); `docs/MAINTAINER-GUIDE.md` (key, variables and secrets, releasing).
- Decided, as in Huedra: the version is the tag, so `Cargo.toml` does not have to be edited before a release; a run started by hand creates the tag on the commit it built (`gh release create --target`), and stops if the version was already released.
Verified: `build/set-version.sh` on a copy of the tree changes the workspace version and exactly the 11 workspace entries in `Cargo.lock`, `cargo metadata --locked` accepts the result in the build container, and a version that is not MAJOR.MINOR.PATCH is refused; the bump picks 0.10.1 after v0.3.1 and v0.10.0, 0.4.0 for minor after v0.3.1, 2.0.0 for major after v1.2.3, and the Cargo.toml version with no release yet; the workflow file parses.
Not verified: a run on GitHub (it needs the update key variables and secrets first).

## Result (2026-11-25) — release runner disk
The first Release run failed linking the tests: "No space left on device" (a GitHub runner has about 14 GB free). The workflow now removes SDKs it does not use (.NET, Android, GHC, CodeQL, Boost) and builds the test binaries without debug information (`CARGO_PROFILE_DEV_DEBUG=0`); release builds are unchanged.

## Result (2026-11-25) — signing key check
The second Release run built and packaged, then stopped at signing: "Wrong password for that key". The workflow now checks the signing key before the build (**Check the signing key**: signs a test file with `MINISIGN_KEY` and `MINISIGN_PASSWORD`, and checks it against `TIMESTACK_UPDATE_KEY`), so a wrong secret fails in a minute with a message naming the secret, instead of after the build. Carriage returns from Windows are removed from the key and password.
Verified: with a throwaway key in the build container, the check passes for the right password, a password or key with Windows line endings, and fails for a wrong password ("do not belong together") and another public key ("not the public half").

## Result (2026-11-25) — faster releases, trial runs
Code: `.github/workflows/release.yml`, `.github/workflows/macos.yml`.
- As in Huedra: the build image's layers are kept in GitHub's cache (Buildx, `type=gha`), and downloads (crates, the Windows SDK, npm packages) and build output are kept between runs (`actions/cache`, keyed on the committed `Cargo.lock` and `build/Dockerfile`; incremental state and docs are trimmed before saving). Actions are pinned to commits.
- Run workflow has **Publish the release** (on by default). A trial run builds, tests and signs, publishes nothing, and keeps the installer and portable zip with the run.
- Artifacts are kept for one day, as in Huedra and Mango: the winget manifests, a trial run's packages, and the macOS .dmg.
Verified: v0.1.0 was published by a run without the caches (39 minutes): both signatures verify with the public key, the program matches the signed size and SHA-256, the portable zip holds the same program, the installer installs and uninstalls silently, and the released program passes the end-to-end run (42 of 42). Two trial runs on GitHub: the first filled the caches (33 minutes; about 2.9 GB of caches), the second took 8½ minutes (build image 1½ minutes instead of 11; check, test, build and package 3½ minutes instead of 24). Trial and winget artifacts expire after one day.
Not verified: updates from an installed copy. The update files are on the update-channel release, but the repository is private, so GitHub answers 404 to a copy of TimeStack that is not signed in; they work once the repository is public.

## Result (2026-11-25) — Semantic Versioning
Code: `build/next-version.sh`, the Pick the version and Date the changelog steps in `.github/workflows/release.yml`.
- The version follows Semantic Versioning, from the Conventional Commits titles and bodies since the last `v<version>` tag that is not on the commit being released: a breaking change is major (minor while 0.y.z), `feat` minor, anything else patch. Run workflow defaults to **auto**; patch, minor, major or an exact version are refused when smaller than that, or not above the last release. A pushed tag is checked the same way.
- After publishing, a `chore(release): <version>` commit on main turns `## Unreleased` into `## <version> (<date>)` and sets the version in `Cargo.toml` and `Cargo.lock`; that commit alone is not a change to release.
- The checkout fetches the whole history and tags.

Verified: the script on this repository (v0.1.0 and a `feat!:` since: auto 0.2.0, patch refused, minor 0.2.0, major 1.0.0, 0.1.5 refused, 0.1.0 not above, 1.2 not a version) and on a scratch repository (first release from Cargo.toml, nothing to release, fix 1.4.3, feat 1.5.0, breaking 2.0.0 with minor refused); the workflow file parses.
Not verified: a release run with the new steps (the next release).

## Result (2026-11-25) — pre-releases
Code: `Version` and `Stage` in `crates/timestack-core/src/update.rs`, `wanted` in `crates/timestack/src/update.rs`, `build/next-version.sh` (third argument: alpha, beta or rc), `build/set-version.sh`, `VERSION_NUM` in `build/package.sh` and `build/installer.nsi`, the `prerelease` input and tag patterns in `.github/workflows/release.yml`.
- Versions are Semantic Versioning with an optional pre-release `-alpha.N`, `-beta.N` or `-rc.N`; a pre-release comes before its release (`0.2.0-alpha.2` < `0.2.0-beta.1` < `0.2.0-rc.1` < `0.2.0`).
- A pre-release is offered only with Get preview builds on (Settings › About), or when the running build is a pre-release itself; a release is offered to everyone.
- The Release workflow's **prerelease** choice makes the next pre-release of the version the changes need, numbered after the ones tagged; going back a stage is refused. A pre-release is a GitHub pre-release and leaves CHANGELOG.md alone; a release is marked the latest.
- The installer's Windows file version uses the numbers only (`0.2.0.0` for `0.2.0-beta.1`).

Verified: core unit tests (order, reading and writing, refused forms); the script on this repository (`auto`, `beta`: 0.2.0-beta.1) and on a scratch repository (beta.1, beta.2, a repeated beta refused, rc.1, beta and alpha after an rc refused, rc.2, 0.2.0 from an rc with no new commits, pushed pre-release and release tags, nothing to release after 0.2.0); the workflow file parses.
Not verified: a release run building a pre-release (the next one).

## Result (2026-11-26) — release and preview data
Code: `crates/timestack-core/src/channel.rs` (`Channel`, `DataMark`, `Folder`, `take_other`), `system_dir`, `carry_over` in `crates/timestack/src/paths.rs`, its call in `run` in `crates/timestack/src/app.rs`, the backup names in `crates/timestack/src/backup.rs`, the data section of `build/installer.nsi`, Get preview builds in Settings › About.
- A release keeps its data in `%LOCALAPPDATA%\TimeStack`, a pre-release in `%LOCALAPPDATA%\TimeStack Preview` (`timestack-preview` on Linux, `TimeStack Preview` on macOS). The build's own version decides; a portable copy and `TIMESTACK_DATA_DIR` are not split.
- Each folder has `last-start.txt`: the version that last started on it and when. On start, before the log or the database opens, a build takes a copy of the other folder (without its logs) when its own has no database or was used less recently, unless a newer build last used the other, or an older build than the one that last used its own. So updating from a release to a pre-release, or from a pre-release to the next release, keeps the data; installing an older release by hand opens the data it had before; the most recently used folder is the one carried on, but never data an older build used over data a newer one wrote (a build from source, or an older release, run after a preview leaves the preview's data alone). The folder replaced is kept once as `<folder>.previous`; a failed copy puts it back.
- Both channels use the same keys in Credential Manager (the database key and account tokens), so a copied database opens and accounts stay signed in; removing an account in one removes its token for both. The WebView2 profile (the last view and space, focus minutes) is shared.
- Backups are named `TimeStack backup …` or `TimeStack Preview backup …`; each channel lists, restores and removes only its own, so Keep in one never deletes the other's.
- Uninstalling with "Also delete my TimeStack data" removes both folders and their `.previous` copies.

Verified: core unit tests (channels and names, notes read back, which folder is taken: first preview, next release, older release, most recent wins, data from before notes); exe tests on scratch folders (release to preview to release with the logs left behind and one `.previous`; an older release keeps its own; nothing to take); the remote build.
Not verified: a real update from a release to a pre-release on this PC (no pre-release is published yet).

## Result (2026-11-26) — release profile
Code: `[profile.release]` in `Cargo.toml`.
- `opt-level = "s"` instead of `"z"`. Sizes of the Windows build: `timestack.exe` 9.93 MB (8.84 MB before), installer 3.60 MB (3.29 MB), portable zip 4.47 MB (4.01 MB), AppImage 6.33 MB (5.94 MB). `opt-level = 3` gave 13.13 MB and a 4.40 MB installer, so it was not taken. Details in 01-foundation.md (2026-11-26).

Verified: the remote build; sizes measured from its output.
Not verified: speed measured side by side.

## Result (2026-11-26) — downloads stop at their limit
Code: `fetch` in `crates/timestack/src/update.rs`.
- `release.toml`, its signature and the program were checked against their size limits only after the whole file was downloaded. Now a declared length over the limit is refused at once, and the download stops as soon as it passes the limit.

Verified: the remote build; code review.
Not verified: a test against an oversized release address (the exe's tests do not run on the Linux build).

## Result (2026-11-27) — update check status
Code: `checkUpdates` and the Check for updates row in `ui/src/views/Settings.svelte`.
- Check for updates shows a status mark: **Not checked**, **Checking…** (yellow), **Up to date** (green), **Update available** (accent) or **Check failed** (red, with the reason in red).

Verified: e2e on the sample (`ui/e2e/status.spec.ts`, `ui/e2e/update.spec.ts`).
Not verified: the Windows build.

## Result (2026-11-28) — older builds no longer replace preview data
Code: `take_other` in `crates/timestack-core/src/channel.rs`.
- A folder is taken from the other channel only when the build that last used the other is at least as new as the one that last used its own. Before, the most recent start won: a 0.2.1 build (a build from source, whose version is the last release's) started after 0.3.0-beta.10 made 0.3.0-beta.11 replace the preview data, with its accounts, by the older release folder's. The replaced data was in `TimeStack Preview.previous`.
- Test: `an_older_release_used_later_never_replaces_preview_data`, beside the existing carry-over tests.

Verified: on this PC, the case above happened and the data came back from `.previous`; the rule's tests in the remote build. Not verified: the released exe starting over those folders.

## Result (2026-11-28) — data folders never lose data across updates and downgrades
Code: `carry_over`, `carry_over_from`, `replace`, `keep_aside`, `lock`, `open_elsewhere` in `crates/timestack/src/paths.rs`; `run` and `start_failed` in `crates/timestack/src/app.rs`; `open` in `crates/timestack/src/cli.rs`; `run` in `crates/timestack/src/mcp.rs`; `show_error` in `crates/timestack-win/src/lib.rs` and `message.rs`; the data section of `build/installer.nsi`.
- Nothing is taken while the other channel's TimeStack runs: its data may be half written. A running TimeStack (the app, and the MCP server while it serves) holds `<folder>.lock` beside its folder; on Windows a database another program has open also counts, which catches builds from before the lock. The start then leaves no note, so a later start takes the data. A second start of a running channel changes nothing.
- The copy is made in `<folder>.incoming` and swapped in only when complete. A start cut short (a crash, a power cut) leaves `.incoming` or `.outgoing` behind: the copy is made again, and a folder moved out is kept like any other.
- Each folder also notes the newest build that ever started on its data (`newest-build.txt`, copied with the data), and that version is the folder's when choosing which to take. 0.2.1 and the 0.3.0 betas rewrite `last-start.txt` even when they cannot open newer data; without this note, going from 0.3.0 back to 0.2.1, then to a beta, then to 0.3.0 again made the release take the beta's older data over what 0.3.0 wrote. A build also never takes data any newer build used, even when an older one started on it last.
- The last three replaced folders are kept: `<folder>.previous`, `.previous-2`, `.previous-3`, newest first. A folder with only logs and the note is not kept.
- `timestack add`, `agenda` and `update` take over the other channel's data as the app does, instead of making an empty database a later start would set aside.
- A build that cannot open data a newer build wrote (after going back to an older version) says so in a message box and changes nothing; other start failures show their reason the same way.
- Uninstalling with "Also delete my TimeStack data" also removes `.previous-2`, `.previous-3`, `.incoming`, `.outgoing` and the lock files.

Verified: exe tests on scratch folders: release to preview to release (folders copied, logs left behind, the replaced copy kept, nothing left beside it); an older release keeps its own; nothing to take; nothing taken while the other channel runs, taken once it quits; a second start of the same channel changes nothing; a start cut short while copying loses nothing; a failed copy leaves the folder and its note as they were; the last three replaced folders are kept; an older build that could not open the data (0.2.1 after 0.3.0, then 0.3.0-beta.12) does not make it look older; data a newer build used is never taken by an older one; and 400 random orders of up to six starts over 0.2.1, 0.3.0-beta.1, 0.3.0-beta.12, 0.3.0, 0.3.1-beta.1, 0.3.1 and 0.4.0-beta.1, each writing to the data it opened, with no write ever lost, no data any newer build wrote ever taken, and no data from older builds taken over newer. The remote build. On this PC, with the released 0.2.1 and 0.3.0-beta.12 exes and this build as 0.3.0 on a scratch `LOCALAPPDATA` (23 of 23 checks): 0.2.1 to beta.12 to 0.3.0 carries the data; 0.3.0 takes nothing while beta.12 runs and takes it once beta.12 quits, keeping the release folder as `.previous`; a command works while the app runs; 0.2.1 then shows the message and changes nothing; beta.12 opens its own data; 0.3.0 again keeps what it wrote. `npm run e2e:app` on this build: 54 passed (the backup steps skip on a PC that already has a backup password, the app lock on one without Windows Hello); it now puts back the registry keys and the autostart value it touches as they were.
Not verified: an update through the installer and the update channel between these versions (the next release).

## Result (2026-11-28) — checks on every pull request
Code: `.github/workflows/checks.yml`; `--checks` in `build/ci.sh`.
- Every pull request and push to main runs two jobs. **Rust**: in the release's container, `build/ci.sh --checks` builds the front end, then runs format, clippy for Linux and Windows with warnings refused, `cargo deny`, the Rust tests and the docs, and stops before the release builds. **Window**: `npm ci`, the Svelte type check, the build, and the end-to-end tests on the sample backend in Chromium; traces of a failure are kept for 3 days.
- Downloads and build output are cached from runs on main only, so pull requests read a warm cache and never write their own. No secret is read.

Verified: the workflow file parses; `build/ci.sh --checks` in the remote build; the first run on GitHub, on the pull request that added it: Rust in 12 minutes, Window in 4.5, both passed.

## Result (2026-11-28) — protected main, release pull request
Code: the Date the changelog step and `permissions` in `.github/workflows/release.yml`; `.github/workflows/labels.yml`, `changelog.yml`, `triage.yml`; `.github/labels.yml`, `.github/release.yml`, `.github/ISSUE_TEMPLATE/`.
- The repository is public. Rulesets: **Protect main** (no deletion or force push; changes only through a pull request whose two Checks jobs pass; the admin role can bypass) and **Protect release tags** (`v*` and `update-channel` can't be moved or deleted). Private vulnerability reporting, secret scanning with push protection, Dependabot alerts and CodeQL (default setup) are on; workflows from outside contributors wait for approval.
- After a release, the workflow pushes `chore/release-<version>` and opens a `chore(release): <version>` pull request (labeled `changelog: skip`) instead of pushing to main, and starts Checks on its branch, since a pull request opened with the workflow's token starts no workflow by itself. A failed step only warns; the release stays published.
- Issues start from five forms (bug, feature, account or provider, documentation, question); Triage adds the `area:` labels picked, Changelog labels each pull request by its title, Labels keeps the labels in line with `.github/labels.yml`.

Verified: every YAML file parses; each label the forms add is in `.github/labels.yml`; the settings and rulesets read back from GitHub. Not verified: the release pull request (the next release).

## Result (2026-12-01) — releases without the AppImage
Releases no longer make an AppImage, which was never published, and its tool, without a fixed version, no longer runs beside `timestack.exe` before signing. The Windows packages are the same. Details in 34-linux.md (2026-12-01).

## Result (2026-12-01) — releases come to the Microsoft Store first
The Release workflow no longer publishes a release on GitHub. **Publish on GitHub** (`.github/workflows/publish.yml`) does that once the Microsoft Store offers it, with the files the Release run signed. Pre-releases are published as before. Both use `build/publish.sh`. The winget manifests of a release are kept for 90 days. See 44-microsoft-store.md, also for what was verified.

## Result (2026-12-01) — a release is tagged when it is published
**Publish on GitHub** now tags a release, and opens the `chore(release)` pull request (`build/date-changelog.sh`). The Release workflow only builds it. Its token can now only write contents, which a pre-release and its tag need. See 44-microsoft-store.md, also for what was verified.

## Result (2026-12-07) — downloads anyone can check
Code: the **Checksums** and **Attest the downloads** steps and the job's permissions in `.github/workflows/release.yml`; the checks and the upload in `build/publish.sh`; SECURITY.md › Checking a download.
- The Release workflow writes `SHA256SUMS.txt` (the installer, the portable zip and `timestack.exe`) and records a build attestation for those three files with `actions/attest-build-provenance` v4.2.2, pinned by commit. Only the release job has `id-token: write` and `attestations: write`; a trial run attests nothing. The file goes with the files kept for **Publish on GitHub**.
- `build/publish.sh` refuses to publish without `SHA256SUMS.txt`, when it does not name exactly the three downloads, or when a hash does not match; it attaches the file to the version's release (pre-releases too). A Release run made before this change can no longer be published with it.

Verified: the checks of `build/publish.sh` on made-up files (good, a changed file, a missing line; lines written by `sha256sum` in text and binary mode); `bash -n`; the workflow parses.
Not verified: a Release run; `gh attestation verify` on a published file (the next pre-release).

## Result (2026-12-07) — What's new
Code: `ui/src/lib/whatsnew.ts`, `ui/src/components/WhatsNew.svelte`; `whatsNew` in `ui/src/App.svelte`; **What's new** in Settings › About.
- On the first start of a version (major.minor) with highlights, **What's new in TimeStack 1.2** opens once: up to five highlights, each with **Show me**, and **See the full changelog**. A new copy shows nothing: its first version counts as seen (`whatsNewSeen`). Settings › About › **What's new** opens it at any time; it used to open the changelog.
- Each highlight's title is the bold title of an entry under **Unreleased** in CHANGELOG.md; the e2e test fails when one is not there. When a version ships, its highlights stay with its number.
Verified: `npm run check`; e2e on the sample (`ui/e2e/find-features.spec.ts`, `ui/e2e/mail-pane.spec.ts`); the whole suite (208 pass); the full remote build.
Not verified: the first start after a real update.

## Result (2026-12-08) — What's new: a list and a preview
Code: `ui/src/lib/whatsnew.ts`, `ui/src/components/WhatsNew.svelte`.
- The window lists the highlights on the left and shows the one picked on the right, in its folder color, with Show me (design: docs/features/11-design.md › What's new window; picture: `docs/screenshots/whats-new.png`).
- **For each new minor version**, add an entry at the top of `WHATS_NEW` with the version and three to six highlights. Each highlight has `title` (the bold title of its CHANGELOG entry, with its period), `text` (one or two sentences), `icon` (a name from `ui/src/lib/icons.ts`), `color` (a `--f-*` token, each highlight a different one), `key` when there is a shortcut or words to type (shown as written, so not words to translate), and `show` (what Show me opens). Wrap `title` and `text` in `msg()` and translate them in every language.

Verified: `npm run check`; `ui/e2e/find-features.spec.ts`.

## Result (2026-12-24) — the highlights of 1.2
Code: `ui/src/lib/whatsnew.ts`.
- Six now, the most the window is made for: the Tasks page first, contacts in step with accounts, and Trends, beside the folder pane, search in Mail and the shortcuts. A person's email and files and @mentions gave way; both are in the changelog.
- The pictures of the README and of this window are new, from the sample data at December 2, 2026, 16:24.

Verified: `ui/e2e/find-features.spec.ts` (each title is in the changelog, and where the new ones lead).
Not verified: the first start after a real update.
