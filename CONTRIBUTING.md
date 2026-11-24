# Contributing

- One short doc per feature in `docs/features/NN-name.md`. A change to a feature updates its doc with a dated **Result** section: the code paths, what was verified, and what was not.
- Branches: `feat/`, `fix/`, `docs/`, `ci/`, `build/`, `chore/`, `refactor/`, `perf/`, `test/`, `style/`, with Conventional Commits titles.
- Rust: the workspace lint table applies everywhere. `thiserror` in libraries, `anyhow` only in the exe, no `unwrap` outside tests, every `unsafe` block in `timestack-win` with a `// SAFETY:` comment.
- UI: Svelte 5 and TypeScript in `ui/`. `npm run check` must pass with no warnings. Design rules: `docs/features/11-design.md`.
- Tests: Rust tests run in `build/ci.sh`; `cd ui && npm run e2e` runs the window against the sample backend; `npm run e2e:app` drives the built exe. Every feature change adds or updates tests.
- Build: `bash build/remote-build.sh` with `TIMESTACK_BUILD_HOST` in `build/local.env` (not committed). `--fmt` formats the Rust code on the server.
- Text: plain, formal US English.
- Releases: set the version in `Cargo.toml`, move the `Unreleased` changes in `CHANGELOG.md` under it, and push a tag `v<version>`. `.github/workflows/release.yml` builds, packages, signs (with the `MINISIGN_KEY` secret) and publishes. The update key is made once with `minisign -G` and its public line set as the `TIMESTACK_UPDATE_KEY` variable. A test release: `bash build/sign-release.sh <folder> <key>`, then `timestack update --from <folder>` or `node ui/e2e-app/update.mjs <old exe> <folder>`.
