# vendor

## libsqlite3-sys (encrypted SQLite)

`libsqlite3-sys/` is a trimmed copy of [libsqlite3-sys](https://github.com/rusqlite/rusqlite) 0.40.0 (MIT, the rusqlite developers). Instead of plain SQLite it builds [SQLite3 Multiple Ciphers](https://github.com/utelle/SQLite3MultipleCiphers) (MIT, Ulrich Telle), which encrypts every page of the database. The workspace uses it through `[patch.crates-io]` in `Cargo.toml`; rusqlite itself is unchanged.

What differs from the original crate:

- `build.rs` compiles `sqlite3mc.c` (which includes the sqlite3mc amalgamation) with the same SQLite options as the original bundled build, plus: only the ChaCha20-Poly1305 cipher, temporary storage in memory, secure delete, and no loadable extensions.
- `sqlite3mc.c` makes the amalgamation build with clang-cl 14 (the Windows build): it reads the x86 intrinsic headers with their CPU features marked present, then clears them, and supplies Poly1305's 128-bit helpers. The SIMD code is still chosen at run time.
- The bindings are the crate's own for SQLite 3.54.1, the version inside SQLite3 Multiple Ciphers 2.7.1.
- Features are kept by name for rusqlite; bindgen, SQLCipher and OpenSSL are removed.

The amalgamation is not in the repository. `build/fetch-sqlite3mc.sh` downloads the pinned release, checks its SHA-256 and unpacks it into `vendor/sqlite3mc/` (ignored by git); the build image keeps it in `/opt/sqlite3mc` (`SQLITE3MC_DIR`).

To update: change the version, SQLite version and SHA-256 in `build/fetch-sqlite3mc.sh`, copy `sqlite3/bindgen_bundled_version.rs` and `sqlite3/sqlite3.h` from the libsqlite3-sys release that bundles the same SQLite version, then run the full build and the store tests.
