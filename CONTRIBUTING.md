# Contributing

- One short doc per feature in `docs/features/NN-name.md`. A change to a feature updates its doc with a dated **Result** section: the code paths, what was verified, and what was not.
- Branches: `feat/`, `fix/`, `docs/`, `ci/`, `build/`, `chore/`, `refactor/`, `perf/`, `test/`, `style/`, with Conventional Commits titles.
- Rust: the workspace lint table applies everywhere. `thiserror` in libraries, `anyhow` only in the exe, no `unwrap` outside tests, every `unsafe` block in `timestack-win` with a `// SAFETY:` comment.
- UI: Svelte 5 and TypeScript in `ui/`. `npm run check` must pass with no warnings. Design rules: `docs/features/11-design.md`.
- Build: `bash build/remote-build.sh` with `TIMESTACK_BUILD_HOST` in `build/local.env` (not committed). `--fmt` formats the Rust code on the server.
- Text: plain, formal US English.
