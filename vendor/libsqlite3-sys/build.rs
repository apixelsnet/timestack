//! Builds SQLite3 Multiple Ciphers (sqlite3mc) from its amalgamation and
//! hands rusqlite the bindings for the SQLite version it contains.
//!
//! The amalgamation comes from `SQLITE3MC_DIR`, or `vendor/sqlite3mc` next to
//! this crate; `build/fetch-sqlite3mc.sh` downloads the pinned release there
//! and checks its SHA-256.
//!
//! Only ChaCha20-Poly1305 (sqleet) is compiled in, and temporary files are
//! kept in memory, so nothing of the database reaches the disk unencrypted.

use std::env;
use std::path::{Path, PathBuf};

const SOURCE: &str = "sqlite3mc_amalgamation.c";

fn source_dir() -> PathBuf {
    println!("cargo:rerun-if-env-changed=SQLITE3MC_DIR");
    if let Some(dir) = env::var_os("SQLITE3MC_DIR") {
        return PathBuf::from(dir);
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sqlite3mc")
}

fn main() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    std::fs::copy("sqlite3/bindgen_bundled_version.rs", Path::new(&out_dir).join("bindgen.rs"))
        .expect("could not copy the SQLite bindings");

    let dir = source_dir();
    let source = dir.join(SOURCE);
    assert!(
        source.exists(),
        "{} is missing: run build/fetch-sqlite3mc.sh, or set SQLITE3MC_DIR to the folder that holds it",
        source.display()
    );
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-changed=sqlite3mc.c");
    println!("cargo:include={}", dir.display());

    let mut cfg = cc::Build::new();
    // sqlite3mc.c includes the amalgamation from `dir` (see its header).
    cfg.file("sqlite3mc.c")
        .include(&dir)
        .define("SQLITE_CORE", None)
        .define("SQLITE_DEFAULT_FOREIGN_KEYS", "1")
        .define("SQLITE_ENABLE_API_ARMOR", None)
        .define("SQLITE_ENABLE_COLUMN_METADATA", None)
        .define("SQLITE_ENABLE_DBSTAT_VTAB", None)
        .define("SQLITE_ENABLE_FTS3", None)
        .define("SQLITE_ENABLE_FTS3_PARENTHESIS", None)
        .define("SQLITE_ENABLE_FTS5", None)
        .define("SQLITE_ENABLE_JSON1", None)
        .define("SQLITE_ENABLE_RTREE", None)
        .define("SQLITE_ENABLE_STAT4", None)
        .define("SQLITE_SOUNDEX", None)
        .define("SQLITE_THREADSAFE", "1")
        .define("SQLITE_USE_URI", "1")
        .define("HAVE_USLEEP", "1")
        .define("HAVE_ISNAN", None)
        .define("_POSIX_THREAD_SAFE_FUNCTIONS", None)
        // Temporary tables and sort files stay in memory, never in a plain file.
        .define("SQLITE_TEMP_STORE", "3")
        // Deleted content is overwritten.
        .define("SQLITE_SECURE_DELETE", "1")
        // No extensions loaded from files.
        .define("SQLITE_OMIT_LOAD_EXTENSION", None)
        // One cipher: ChaCha20-Poly1305, the sqlite3mc default.
        .define("HAVE_CIPHER_CHACHA20", "1")
        .define("HAVE_CIPHER_AES_128_CBC", "0")
        .define("HAVE_CIPHER_AES_256_CBC", "0")
        .define("HAVE_CIPHER_SQLCIPHER", "0")
        .define("HAVE_CIPHER_RC4", "0")
        .define("HAVE_CIPHER_ASCON128", "0")
        .define("HAVE_CIPHER_AEGIS", "0")
        .define("CODEC_TYPE", "CODEC_TYPE_CHACHA20")
        .warnings(false);

    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|v| v == "msvc")
        && env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|v| v.split(',').any(|f| f == "crt-static"))
    {
        cfg.static_crt(true);
    }
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        cfg.define("HAVE_LOCALTIME_R", None);
    }
    cfg.compile("sqlite3");
    println!("cargo:lib_dir={out_dir}");
}
