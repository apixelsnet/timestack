//! The rules of TimeStack's sync server that need no database: passwords,
//! device tokens, and the booking page (free times and its HTML).
//!
//! Feature doc: docs/features/32-accounts-and-devices.md

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Hashes a password (Argon2id, PHC string).
///
/// # Errors
/// When there is no random source.
pub fn hash_password(password: &str) -> Result<String, String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| e.to_string())?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| e.to_string())?;
    Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string()).map_err(|e| e.to_string())
}

/// Whether a password matches its hash.
#[must_use]
pub fn verify_password(password: &str, stored: &str) -> bool {
    PasswordHash::new(stored).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A new device token or link ID: `bytes` random bytes in hex.
///
/// # Errors
/// When there is no random source.
pub fn new_token(bytes: usize) -> Result<String, String> {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(hex(&b))
}

/// What the server keeps of a token: its SHA-256.
#[must_use]
pub fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// A plausible email address.
#[must_use]
pub fn valid_email(e: &str) -> bool {
    let e = e.trim();
    e.len() <= 254
        && !e.contains(char::is_whitespace)
        && e.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.'))
}

/// A link name for a booking page: 3 to 40 lowercase letters, digits and dashes.
#[must_use]
pub fn valid_slug(s: &str) -> bool {
    (3..=40).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
}

/// A free stretch the owner's TimeStack uploaded: a day and minutes in the owner's time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Start (minutes after midnight).
    pub from: u16,
    /// End (minutes after midnight).
    pub to: u16,
}

/// A time someone asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Start (minutes after midnight).
    pub start: u16,
    /// Length in minutes.
    pub minutes: u16,
}

/// Start times of `minutes` length, every `step` minutes, inside the
/// windows and clear of times already asked for.
#[must_use]
pub fn slots(windows: &[Window], minutes: u16, taken: &[Taken], step: u16) -> Vec<(String, u16)> {
    let mut out = Vec::new();
    let step = step.max(5);
    for w in windows {
        let mut t = w.from.div_ceil(step) * step;
        while t + minutes <= w.to {
            let clash = taken.iter().any(|k| k.date == w.date && t < k.start + k.minutes && k.start < t + minutes);
            if !clash {
                out.push((w.date.clone(), t));
            }
            t += step;
        }
    }
    out
}

/// HTML-escapes text.
#[must_use]
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn hhmm(m: u16) -> String {
    let (h, mm) = (m / 60, m % 60);
    let ap = if h < 12 { "AM" } else { "PM" };
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    format!("{h12}:{mm:02} {ap}")
}

const STYLE: &str = "body{font:14px/1.5 'Segoe UI',system-ui,sans-serif;margin:0;background:#f3f3f3;color:#1a1a1a}main{max-width:640px;margin:32px auto;background:#fff;border:1px solid #e0e0e0;border-radius:8px;padding:24px}h1{font-size:20px;margin:0 0 4px}p{margin:4px 0 16px;color:#616161}fieldset{border:0;padding:0;margin:0 0 16px}legend{font-weight:600;margin-bottom:6px}.day{margin-bottom:10px}.times{display:flex;flex-wrap:wrap;gap:6px}label.t{border:1px solid #d1d1d1;border-radius:4px;padding:4px 10px;cursor:pointer}label.t:has(input:checked){background:#0f6cbd;color:#fff;border-color:#0f6cbd}label.t input{position:absolute;opacity:0}input[type=text],input[type=email],textarea{width:100%;box-sizing:border-box;border:1px solid #d1d1d1;border-radius:4px;padding:6px 8px;font:inherit;margin:2px 0 10px}button{background:#0f6cbd;color:#fff;border:0;border-radius:4px;padding:8px 16px;font:inherit;cursor:pointer}a{color:#0f6cbd}@media(prefers-color-scheme:dark){body{background:#1f1f1f;color:#f0f0f0}main{background:#292929;border-color:#3d3d3d}p{color:#b3b3b3}input,textarea{background:#1f1f1f;color:#f0f0f0;border-color:#525252}}";

/// The booking page: lengths, free start times by day, and the form.
#[must_use]
pub fn page(slug: &str, title: &str, tz: &str, lengths: &[u16], minutes: u16, free: &[(String, u16)]) -> String {
    let mut lens = String::new();
    for l in lengths {
        let sel = if *l == minutes { " aria-current=\"true\" style=\"font-weight:600\"" } else { "" };
        lens.push_str(&format!("<a href=\"/book/{}?minutes={l}\"{sel}>{l} minutes</a> ", esc(slug)));
    }
    let mut days = String::new();
    let mut current = String::new();
    for (date, start) in free {
        if *date != current {
            if !current.is_empty() {
                days.push_str("</div></div>");
            }
            current.clone_from(date);
            days.push_str(&format!("<div class=\"day\"><div>{}</div><div class=\"times\">", esc(date)));
        }
        days.push_str(&format!(
            "<label class=\"t\"><input type=\"radio\" name=\"slot\" value=\"{}|{start}\" required>{}</label>",
            esc(date),
            hhmm(*start)
        ));
    }
    if !current.is_empty() {
        days.push_str("</div></div>");
    }
    if free.is_empty() {
        days.push_str("<p>No free times in the next two weeks.</p>");
    }
    format!(
        "<!doctype html><html lang=\"en-US\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>{STYLE}</style></head><body><main><h1>{t}</h1><p>Pick a time. Times are in {z}. {lens}</p><form method=\"post\" action=\"/book/{s}\"><input type=\"hidden\" name=\"minutes\" value=\"{minutes}\"><fieldset><legend>Free times</legend>{days}</fieldset><label>Your name<input type=\"text\" name=\"name\" required maxlength=\"100\"></label><label>Your email<input type=\"email\" name=\"email\" required maxlength=\"254\"></label><label>Note (optional)<textarea name=\"note\" rows=\"3\" maxlength=\"1000\"></textarea></label><button>Ask for this time</button></form></main></body></html>",
        t = esc(title),
        z = esc(tz),
        s = esc(slug),
    )
}

/// The page after a request.
#[must_use]
pub fn thanks(title: &str, date: &str, start: u16, minutes: u16) -> String {
    format!(
        "<!doctype html><html lang=\"en-US\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>{STYLE}</style></head><body><main><h1>Thank you</h1><p>You asked for {minutes} minutes on {d} at {h}. It goes on the calendar of {t} the next time their TimeStack syncs.</p></main></body></html>",
        t = esc(title),
        d = esc(date),
        h = hhmm(start),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_tokens_and_names() {
        let h = hash_password("correct horse").unwrap();
        assert!(h.starts_with("$argon2id$"), "{h}");
        assert!(
            verify_password("correct horse", &h) && !verify_password("wrong", &h) && !verify_password("x", "not a hash"),
            "verify"
        );
        let t = new_token(32).unwrap();
        assert_eq!(t.len(), 64, "token");
        assert_eq!(token_hash("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", "SHA-256");
        assert!(valid_email("ana@example.com") && !valid_email("ana@") && !valid_email("a b@example.com"), "email");
        assert!(valid_slug("ana-30") && !valid_slug("Ana") && !valid_slug("ab") && !valid_slug("-ana"), "slug");
    }

    #[test]
    fn booking_slots_and_page() {
        let w = [Window { date: "2026-11-26".into(), from: 545, to: 690 }];
        let taken = [Taken { date: "2026-11-26".into(), start: 600, minutes: 30 }];
        let s = slots(&w, 30, &taken, 30);
        assert_eq!(
            s,
            [("2026-11-26".to_owned(), 570), ("2026-11-26".to_owned(), 630), ("2026-11-26".to_owned(), 660)],
            "aligned, inside, clear of 10:00"
        );
        assert!(slots(&w, 150, &[], 30).is_empty(), "too long for the window");
        let html = page("ana", "Ana <Lee>", "UTC-05:00", &[30, 60], 30, &s);
        assert!(
            html.contains("Ana &lt;Lee&gt;") && html.contains("9:30 AM") && html.contains("value=\"2026-11-26|630\""),
            "page"
        );
        assert!(thanks("Ana", "2026-11-26", 780, 30).contains("1:00 PM"), "thanks");
    }
}
