# Build image for TimeStack: the pinned Rust toolchain plus cargo-xwin for the
# Windows MSVC target, cargo-deny for dependency checks, minisign for test
# releases, NSIS and zip for the installer and portable zip, and Node for the
# Svelte front end. The first layers match
# Huedra's image, so the server reuses them.
FROM rust:1.99.1-bookworm

RUN apt-get update \
 && apt-get install -y --no-install-recommends clang lld llvm minisign nsis zip unzip \
    libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev pkg-config \
    xvfb xauth file desktop-file-utils \
 && rm -rf /var/lib/apt/lists/*

RUN rustup component add rustfmt clippy \
 && rustup target add x86_64-pc-windows-msvc

ARG CARGO_XWIN_VERSION=0.23.1
ARG CARGO_DENY_VERSION=0.20.2
ARG CARGO_ABOUT_VERSION=0.9.2
RUN cargo install --locked "cargo-xwin@${CARGO_XWIN_VERSION}" "cargo-deny@${CARGO_DENY_VERSION}" \
 && cargo install --locked --features cli "cargo-about@${CARGO_ABOUT_VERSION}" \
 && rm -rf /usr/local/cargo/registry

# cargo-xwin downloads Microsoft's C runtime and Windows SDK files under
# Microsoft's free terms (docs/features/30-packaging-and-updates.md).
ENV XWIN_ACCEPT_LICENSE=1 \
    XWIN_CACHE_DIR=/xwin-cache

ARG NODE_VERSION=24.16.0
RUN curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
  | tar -xJ -C /usr/local --strip-components=1 \
 && node --version

# appimagetool for the Linux AppImage (run with --appimage-extract-and-run, no FUSE).
ARG APPIMAGETOOL_URL=https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
RUN curl -fsSL "$APPIMAGETOOL_URL" -o /usr/local/bin/appimagetool && chmod +x /usr/local/bin/appimagetool

# SQLite3 Multiple Ciphers, pinned and checked, for the encrypted database
# (vendor/libsqlite3-sys builds it from SQLITE3MC_DIR).
COPY fetch-sqlite3mc.sh /usr/local/bin/fetch-sqlite3mc.sh
RUN fetch-sqlite3mc.sh /opt/sqlite3mc
ENV SQLITE3MC_DIR=/opt/sqlite3mc
