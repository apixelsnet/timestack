# Contributing

- One short doc per feature in `docs/features/NN-name.md`. A change to a feature updates its doc with a dated **Result** section: the code paths, what was verified, and what was not.
- Branches: `feat/`, `fix/`, `docs/`, `ci/`, `build/`, `chore/`, `refactor/`, `perf/`, `test/`, `style/`, with Conventional Commits titles.
- Rust: the workspace lint table applies everywhere. `thiserror` in libraries, `anyhow` only in the exe, no `unwrap` outside tests, every `unsafe` block in `timestack-win` with a `// SAFETY:` comment.
- UI: Svelte 5 and TypeScript in `ui/`. `npm run check` must pass with no warnings. Design rules: `docs/features/11-design.md`.
- Tests: Rust tests run in `build/ci.sh`; `cd ui && npm run e2e` runs the window against the sample backend; `npm run e2e:app` drives the built exe. Every feature change adds or updates tests.
- Build: `bash build/remote-build.sh` with `TIMESTACK_BUILD_HOST` in `build/local.env` (not committed). `--fmt` formats the Rust code on the server. SQLite comes from SQLite3 Multiple Ciphers (`vendor/README.md`): the build image has it; elsewhere run `bash build/fetch-sqlite3mc.sh` once.
- Text: plain, formal US English.
- Releases: Actions › Release › Run workflow (patch, minor, major or an exact version), or push a tag `v<version>`. The version is the tag: `build/set-version.sh` writes it into `Cargo.toml` and `Cargo.lock` for the build. `.github/workflows/release.yml` builds, packages, signs (with the `MINISIGN_KEY` secret) and publishes. The one-time setup (update key, variables and secrets, Google and Microsoft client IDs) is in [docs/MAINTAINER-GUIDE.md](docs/MAINTAINER-GUIDE.md). A test release: `bash build/sign-release.sh <folder> <key>`, then `timestack update --from <folder>` or `node ui/e2e-app/update.mjs <old exe> <folder>`.
