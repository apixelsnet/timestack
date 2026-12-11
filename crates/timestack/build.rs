//! Windows resources (icon, version information, application manifest)
//! and the Tauri context, from `tauri.conf.json`; and the program's own
//! texts from each catalog of `ui/src/locales`: only those its code asks
//! for with `lang::t`, `lang::tv` and `lang::tn` (src/lang.rs), so the
//! window's whole catalogs are not embedded twice.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const LANGUAGES: [&str; 10] = ["de", "fr", "es", "pt-BR", "it", "nl", "ja", "ko", "zh-CN", "ar"];

fn main() -> Result<(), Box<dyn Error>> {
    tauri_build::build();
    let locales = Path::new("../../ui/src/locales");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed={}", locales.display());
    let mut keys = BTreeSet::new();
    for file in rust_files(Path::new("src"))? {
        texts(&fs::read_to_string(file)?, &mut keys);
    }
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    for lang in LANGUAGES {
        let all: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(&fs::read_to_string(locales.join(format!("{lang}.json")))?)?;
        let used: BTreeMap<&String, &serde_json::Value> = all.iter().filter(|(k, _)| keys.contains(k.as_str())).collect();
        fs::write(out.join(format!("lang-{lang}.json")), serde_json::to_string(&used)?)?;
    }
    Ok(())
}

fn rust_files(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(out)
}

/// The keys in `lang::t("…")`, `lang::tv("…", …)` and `lang::tn(n, "…", "…", …)`;
/// a plural is keyed by its second (`other`) text.
fn texts(code: &str, keys: &mut BTreeSet<String>) {
    for (call, plural) in [("lang::t(", false), ("lang::tv(", false), ("lang::tn(", true)] {
        let mut rest = code;
        while let Some(at) = rest.find(call) {
            rest = &rest[at + call.len()..];
            let Some((first, after)) = literal(rest) else { continue };
            if plural {
                if let Some((other, _)) = literal(after) {
                    keys.insert(other);
                }
            } else {
                keys.insert(first);
            }
        }
    }
}

/// The next string literal in `code` and what follows it; a plural's count,
/// which comes first, is skipped this way.
fn literal(code: &str) -> Option<(String, &str)> {
    let start = code.find('"')?;
    let mut text = String::new();
    let mut chars = code[start + 1..].char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((text, &code[start + 1 + i + 1..])),
            '\\' => match chars.next() {
                Some((_, 'n')) => text.push('\n'),
                Some((_, other)) => text.push(other),
                None => return None,
            },
            _ => text.push(c),
        }
    }
    None
}
