//! The language of what TimeStack shows outside its window: the tray menu,
//! notifications and the sign-in page. They read the window's own catalogs
//! (`ui/src/locales`), keyed by the US English text. The language comes from
//! Settings › Language and time › Language: Windows' own languages by
//! default, or the one chosen there.
//!
//! Feature doc: docs/features/13-accessibility-and-language.md

use std::collections::HashMap;
use std::sync::RwLock;

use serde_json::Value;

/// US English, the original: its texts are the keys themselves.
const ENGLISH: &str = "en-US";

/// The translated texts the program uses, taken from each catalog by build.rs.
const CATALOGS: [(&str, &str); 10] = [
    ("de", include_str!(concat!(env!("OUT_DIR"), "/lang-de.json"))),
    ("fr", include_str!(concat!(env!("OUT_DIR"), "/lang-fr.json"))),
    ("es", include_str!(concat!(env!("OUT_DIR"), "/lang-es.json"))),
    ("pt-BR", include_str!(concat!(env!("OUT_DIR"), "/lang-pt-BR.json"))),
    ("it", include_str!(concat!(env!("OUT_DIR"), "/lang-it.json"))),
    ("nl", include_str!(concat!(env!("OUT_DIR"), "/lang-nl.json"))),
    ("ja", include_str!(concat!(env!("OUT_DIR"), "/lang-ja.json"))),
    ("ko", include_str!(concat!(env!("OUT_DIR"), "/lang-ko.json"))),
    ("zh-CN", include_str!(concat!(env!("OUT_DIR"), "/lang-zh-CN.json"))),
    ("ar", include_str!(concat!(env!("OUT_DIR"), "/lang-ar.json"))),
];

/// The language shown and its catalog (empty for US English).
struct Shown {
    lang: &'static str,
    catalog: HashMap<String, Value>,
}

static SHOWN: RwLock<Option<Shown>> = RwLock::new(None);

/// The language for a Language setting: a language TimeStack offers, or for
/// `system` the first of Windows' languages it offers (Portuguese of Portugal
/// reads the Brazilian text, English of anywhere US English; Traditional
/// Chinese does not read the Simplified text), else US English.
/// The same rule as the window's (`resolveLanguage` in ui/src/lib/i18n.svelte.ts).
pub fn resolve(setting: &str, preferred: &[String]) -> &'static str {
    let ids = || std::iter::once(ENGLISH).chain(CATALOGS.iter().map(|(id, _)| *id));
    if setting != "system" {
        return ids().find(|id| *id == setting).unwrap_or(ENGLISH);
    }
    for want in preferred {
        if let Some(id) = ids().find(|id| id.eq_ignore_ascii_case(want)) {
            return id;
        }
        if traditional_chinese(want) {
            continue;
        }
        let base = want.split('-').next().unwrap_or_default();
        if let Some(id) = ids().find(|id| id.split('-').next().is_some_and(|b| b.eq_ignore_ascii_case(base))) {
            return id;
        }
    }
    ENGLISH
}

/// Whether a language tag is Chinese written in Traditional characters:
/// zh-Hant, zh-TW, zh-HK, zh-MO and the tags under them.
fn traditional_chinese(tag: &str) -> bool {
    let mut parts = tag.split('-');
    parts.next().is_some_and(|l| l.eq_ignore_ascii_case("zh"))
        && parts.next().is_some_and(|p| ["hant", "tw", "hk", "mo"].iter().any(|t| p.eq_ignore_ascii_case(t)))
}

/// Follows the language the window shows; an unknown one is US English.
/// Returns the language now in use.
pub fn set(lang: &str) -> &'static str {
    let (id, text) = CATALOGS.iter().find(|(id, _)| *id == lang).map_or((ENGLISH, None), |(id, text)| (*id, Some(*text)));
    if current() == id {
        return id;
    }
    let catalog = text.and_then(|t| serde_json::from_str::<HashMap<String, Value>>(t).ok()).unwrap_or_default();
    if let Ok(mut shown) = SHOWN.write() {
        *shown = Some(Shown { lang: id, catalog });
    }
    id
}

/// The language in use, such as `de` or `en-US`.
pub fn current() -> &'static str {
    SHOWN.read().ok().and_then(|s| s.as_ref().map(|s| s.lang)).unwrap_or(ENGLISH)
}

/// Whether the language in use is written right to left.
pub fn rtl() -> bool {
    current() == "ar"
}

/// A text in the language in use.
pub fn t(key: &str) -> String {
    tv(key, &[])
}

/// A text in the language in use, with its `{places}` filled.
pub fn tv(key: &str, vars: &[(&str, &str)]) -> String {
    let found = SHOWN.read().ok().and_then(|s| s.as_ref().and_then(|s| s.catalog.get(key)?.as_str().map(str::to_owned)));
    fill(found.as_deref().unwrap_or(key), vars)
}

/// A text that counts something, in the plural form the language uses for `n`;
/// keyed, like the window's, by the English `other` form.
pub fn tn(n: i64, one: &str, other: &str, vars: &[(&str, &str)]) -> String {
    let found = SHOWN.read().ok().and_then(|s| {
        let s = s.as_ref()?;
        let forms = s.catalog.get(other)?;
        let form = forms.get(category(s.lang, n)).or_else(|| forms.get("other"))?;
        form.as_str().map(str::to_owned)
    });
    let english = if n == 1 { one } else { other };
    let count = n.to_string();
    let mut all: Vec<(&str, &str)> = vec![("n", count.as_str())];
    all.extend_from_slice(vars);
    fill(found.as_deref().unwrap_or(english), &all)
}

/// The plural category of `n` in a language, as Unicode CLDR names them.
fn category(lang: &str, n: i64) -> &'static str {
    match lang {
        "ja" | "ko" | "zh-CN" => "other",
        "fr" | "pt-BR" => {
            if n == 0 || n == 1 {
                "one"
            } else {
                "other"
            }
        }
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            _ => match n.rem_euclid(100) {
                3..=10 => "few",
                11..=99 => "many",
                _ => "other",
            },
        },
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

fn fill(text: &str, vars: &[(&str, &str)]) -> String {
    let mut out = text.to_owned();
    for (name, value) in vars {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_categories_follow_each_language() {
        assert_eq!(category("de", 1), "one");
        assert_eq!(category("de", 0), "other");
        assert_eq!(category("fr", 0), "one");
        assert_eq!(category("pt-BR", 1), "one");
        assert_eq!(category("ja", 1), "other");
        assert_eq!(category("ko", 1), "other");
        assert_eq!(category("zh-CN", 1), "other");
        assert_eq!(category("it", 1), "one");
        assert_eq!(category("nl", 0), "other");
        assert_eq!(category("ar", 0), "zero");
        assert_eq!(category("ar", 2), "two");
        assert_eq!(category("ar", 5), "few");
        assert_eq!(category("ar", 11), "many");
        assert_eq!(category("ar", 100), "other");
    }

    #[test]
    fn the_windows_language_is_used_unless_one_is_chosen() {
        let win = |tags: &[&str]| tags.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        assert_eq!(resolve("system", &win(&["de-DE", "en-US"])), "de");
        assert_eq!(resolve("system", &win(&["pt-PT"])), "pt-BR");
        assert_eq!(resolve("system", &win(&["en-GB", "fr-FR"])), "en-US");
        assert_eq!(resolve("system", &win(&["ko-KR", "ja-JP"])), "ko");
        assert_eq!(resolve("system", &win(&["sv-SE", "ja-JP"])), "ja");
        assert_eq!(resolve("system", &win(&["sv-SE"])), "en-US");
        assert_eq!(resolve("system", &win(&["zh-Hans-CN"])), "zh-CN");
        assert_eq!(resolve("system", &win(&["zh-SG"])), "zh-CN");
        assert_eq!(resolve("system", &win(&["zh-TW", "ja-JP"])), "ja");
        assert_eq!(resolve("system", &win(&["zh-Hant-HK"])), "en-US");
        assert_eq!(resolve("system", &win(&["nl-BE"])), "nl");
        assert_eq!(resolve("system", &win(&["it-CH"])), "it");
        assert_eq!(resolve("system", &[]), "en-US");
        assert_eq!(resolve("fr", &win(&["de-DE"])), "fr");
        assert_eq!(resolve("xx", &win(&["de-DE"])), "en-US");
    }

    #[test]
    fn places_are_filled() {
        assert_eq!(fill("Hello {name}, {name}", &[("name", "Sam")]), "Hello Sam, Sam");
    }

    #[test]
    fn every_catalog_parses_and_texts_follow_the_language() {
        for (id, text) in CATALOGS {
            assert!(serde_json::from_str::<HashMap<String, Value>>(text).is_ok(), "{id} does not parse");
        }
        set("de");
        assert_eq!(t("Quit TimeStack"), "TimeStack beenden");
        assert_eq!(tn(1, "In {n} minute", "In {n} minutes", &[]), "In 1 Minute");
        assert_eq!(tn(5, "In {n} minute", "In {n} minutes", &[]), "In 5 Minuten");
        set("ko");
        assert_eq!(t("Quit TimeStack"), "TimeStack 끝내기");
        assert_eq!(tn(5, "In {n} minute", "In {n} minutes", &[]), "5분 후");
        set("nl");
        assert_eq!(tn(1, "In {n} minute", "In {n} minutes", &[]), "Over 1 minuut");
        set("xx");
        assert_eq!(current(), "en-US");
        assert_eq!(t("Quit TimeStack"), "Quit TimeStack");
        assert_eq!(tn(1, "In {n} minute", "In {n} minutes", &[]), "In 1 minute");
    }
}
