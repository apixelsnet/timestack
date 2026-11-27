//! People: the address book, birthdays, and vCard files.
//!
//! Feature doc: docs/features/38-contacts.md

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::Id;

/// The most email addresses, phone numbers or links one person keeps.
pub const MAX_LIST: usize = 20;
/// The longest text field kept, in characters.
pub const MAX_TEXT: usize = 2000;
/// The longest one-line field (company, job title, phone number), in characters.
pub const MAX_LINE: usize = 200;
/// The largest public key kept for a person, in bytes of armored text.
pub const MAX_KEY: usize = 64 * 1024;

/// A day of birth: month and day, and the year when it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Birthday {
    /// The year, when known.
    pub year: Option<i16>,
    /// 1 to 12.
    pub month: i8,
    /// 1 to 31.
    pub day: i8,
}

impl Birthday {
    /// Reads `YYYY-MM-DD`, `--MM-DD`, `MM-DD` or `YYYYMMDD`; `None` when it is not a real day.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        let (year, rest) = if let Some(r) = t.strip_prefix("--") {
            (None, r.to_owned())
        } else if t.len() == 8 && t.bytes().all(|b| b.is_ascii_digit()) {
            (t[..4].parse().ok(), format!("{}-{}", &t[4..6], &t[6..]))
        } else if t.len() >= 10 && t.as_bytes().get(4) == Some(&b'-') {
            (t[..4].parse().ok(), t.get(5..10)?.to_owned())
        } else {
            (None, t.to_owned())
        };
        let rest = rest.replace('-', "");
        if rest.len() != 4 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let month: i8 = rest[..2].parse().ok()?;
        let day: i8 = rest[2..].parse().ok()?;
        // February 29 is a real birthday: checked against a leap year.
        let check_year = year.unwrap_or(2000);
        if !(1..=9999).contains(&check_year) || Date::new(check_year, month, day).is_err() {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// The birthday in `year`: February 29 falls on February 28 in other years.
    #[must_use]
    pub fn in_year(&self, year: i16) -> Option<Date> {
        Date::new(year, self.month, self.day).ok().or_else(|| Date::new(year, self.month, self.day - 1).ok())
    }

    /// The age reached on the birthday in `year`, when the year of birth is known.
    #[must_use]
    pub fn age_in(&self, year: i16) -> Option<i16> {
        self.year.map(|y| year - y).filter(|a| *a > 0)
    }
}

impl std::fmt::Display for Birthday {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.year {
            Some(y) => write!(f, "{y:04}-{:02}-{:02}", self.month, self.day),
            None => write!(f, "--{:02}-{:02}", self.month, self.day),
        }
    }
}

impl Serialize for Birthday {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Birthday {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::parse(&s).ok_or_else(|| serde::de::Error::custom("not a birthday"))
    }
}

fn birthday_or_none<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Birthday>, D::Error> {
    let s: Option<String> = Option::deserialize(d)?;
    Ok(s.as_deref().and_then(Birthday::parse))
}

/// A person in the address book.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    /// Its ID.
    pub id: Id,
    /// The name shown.
    pub name: String,
    /// Email addresses, the first one used by default; lower case.
    #[serde(default)]
    pub emails: Vec<String>,
    /// Phone numbers, as written.
    #[serde(default)]
    pub phones: Vec<String>,
    /// Company or organization.
    #[serde(default)]
    pub company: String,
    /// Job title.
    #[serde(default)]
    pub title: String,
    /// The day of birth, for the Birthdays calendar.
    #[serde(default, deserialize_with = "birthday_or_none")]
    pub birthday: Option<Birthday>,
    /// A postal address, as written.
    #[serde(default)]
    pub address: String,
    /// Web pages: https links only.
    #[serde(default)]
    pub links: Vec<String>,
    /// Notes.
    #[serde(default)]
    pub notes: String,
    /// Kept at the top of the list and first in suggestions.
    #[serde(default)]
    pub favorite: bool,
    /// The person's OpenPGP public key, armored; empty when none
    /// (docs/features/43-encrypted-email.md).
    #[serde(default)]
    pub key: String,
    /// Last change, Unix milliseconds.
    #[serde(default)]
    pub updated: i64,
}

/// Why a person cannot be saved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PersonError {
    /// No name and no address.
    #[error("Add a name or an email address.")]
    Empty,
    /// An entry that is not an email address.
    #[error("{0} is not an email address.")]
    Address(String),
    /// A link that is not a web address.
    #[error("{0} is not a web address starting with https://.")]
    Link(String),
    /// Too much text or too many entries.
    #[error("{0} is too long.")]
    TooLong(&'static str),
    /// Not an OpenPGP public key.
    #[error("The key is not an OpenPGP public key.")]
    Key,
}

fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
}

/// Whether `a` looks like one plain email address: one `@`, a dot in the
/// domain, no spaces, quotes, brackets or separators.
#[must_use]
pub fn is_address(a: &str) -> bool {
    let Some((user, domain)) = a.split_once('@') else { return false };
    !user.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && a.len() <= 254
        && !domain.contains('@')
        && !a.chars().any(|c| c.is_whitespace() || c.is_control() || "<>()[]\\,;:\"'".contains(c))
}

impl Person {
    /// The person cleaned up to be stored: text trimmed to one line where it
    /// should be, addresses lower case and checked, empty entries dropped,
    /// links checked to be https.
    ///
    /// # Errors
    /// [`PersonError`] names what to fix.
    pub fn checked(mut self) -> Result<Self, PersonError> {
        self.name = one_line(&self.name);
        self.company = one_line(&self.company);
        self.title = one_line(&self.title);
        let mut emails: Vec<String> = Vec::new();
        for e in &self.emails {
            let e = one_line(e).to_lowercase();
            if e.is_empty() || emails.contains(&e) {
                continue;
            }
            if !is_address(&e) {
                return Err(PersonError::Address(e));
            }
            emails.push(e);
        }
        self.emails = emails;
        self.phones = self.phones.iter().map(|p| one_line(p)).filter(|p| !p.is_empty()).collect();
        let mut links = Vec::new();
        for l in &self.links {
            let l = one_line(l);
            if l.is_empty() {
                continue;
            }
            if !l.starts_with("https://") || l.len() > 2048 || l.chars().any(char::is_whitespace) {
                return Err(PersonError::Link(l));
            }
            links.push(l);
        }
        self.links = links;
        if self.emails.len() > MAX_LIST || self.phones.len() > MAX_LIST || self.links.len() > MAX_LIST {
            return Err(PersonError::TooLong("A list"));
        }
        if self.company.chars().count() > MAX_LINE || self.title.chars().count() > MAX_LINE {
            return Err(PersonError::TooLong("The company or job title"));
        }
        if self.phones.iter().any(|t| t.chars().count() > MAX_LINE) {
            return Err(PersonError::TooLong("A phone number"));
        }
        for (field, text) in [("The name", &self.name), ("The address", &self.address), ("The notes", &self.notes)] {
            if text.chars().count() > MAX_TEXT {
                return Err(PersonError::TooLong(field));
            }
        }
        self.key = self.key.trim().to_owned();
        if !self.key.is_empty() && (self.key.len() > MAX_KEY || !self.key.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----")) {
            return Err(PersonError::Key);
        }
        if self.name.is_empty() && self.emails.is_empty() {
            return Err(PersonError::Empty);
        }
        if self.name.is_empty() {
            self.name = self.emails[0].clone();
        }
        Ok(self)
    }

    /// Whether `address` is one of the person's.
    #[must_use]
    pub fn has_address(&self, address: &str) -> bool {
        self.emails.iter().any(|e| e.eq_ignore_ascii_case(address.trim()))
    }

    /// Whether the person matches a search: name, an address, company or a phone number.
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self.company.to_lowercase().contains(&q)
            || self.emails.iter().any(|e| e.contains(&q))
            || self.phones.iter().any(|p| p.to_lowercase().contains(&q))
    }
}

// ------------------------------------------------------------ vCard

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "").replace(',', "\\,").replace(';', "\\;")
}

/// Splits a structured value at unescaped `;`.
fn parts(v: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut esc = false;
    for c in v.chars() {
        if esc {
            if let Some(last) = out.last_mut() {
                last.push('\\');
                last.push(c);
            }
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ';' {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.into_iter().map(|p| unescape(&p)).collect()
}

/// The largest vCard file read, in bytes.
pub const MAX_VCARD: usize = 8 * 1024 * 1024;
/// The most people read from one file.
pub const MAX_PEOPLE: usize = 10_000;

/// Reads the people of a vCard file (versions 2.1, 3.0 and 4.0). People
/// without a name or an address are skipped, and so is anything that is not
/// plain text: photos and sounds are not read.
#[must_use]
pub fn read_vcards(text: &str) -> Vec<Person> {
    let text = if text.len() > MAX_VCARD { &text[..text.floor_char_boundary(MAX_VCARD)] } else { text };
    // Unfold: a line starting with a space or a tab continues the one before.
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(cont) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t'))
            && let Some(last) = lines.last_mut()
        {
            last.push_str(cont);
            continue;
        }
        lines.push(raw.to_owned());
    }
    let mut out = Vec::new();
    let mut cur: Option<Person> = None;
    let mut given = String::new();
    for line in lines {
        let Some((head, value)) = line.split_once(':') else { continue };
        let mut head_parts = head.split(';');
        let name = head_parts.next().unwrap_or_default();
        // Grouped properties: `item1.EMAIL`.
        let name = name.rsplit('.').next().unwrap_or(name).to_ascii_uppercase();
        let params: Vec<String> = head_parts.map(str::to_ascii_uppercase).collect();
        let base64 = params.iter().any(|p| p == "ENCODING=B" || p == "ENCODING=BASE64");
        match name.as_str() {
            "BEGIN" if value.eq_ignore_ascii_case("VCARD") => {
                cur = Some(Person::default());
                given.clear();
            }
            "END" if value.eq_ignore_ascii_case("VCARD") => {
                if let Some(mut p) = cur.take() {
                    if p.name.is_empty() {
                        p.name.clone_from(&given);
                    }
                    if let Ok(p) = p.checked() {
                        out.push(p);
                    }
                    if out.len() >= MAX_PEOPLE {
                        break;
                    }
                }
            }
            _ if base64 => {}
            "FN" => {
                if let Some(p) = cur.as_mut() {
                    p.name = unescape(value);
                }
            }
            "N" => {
                let n = parts(value);
                let get = |i: usize| n.get(i).map(|s| s.trim().to_owned()).unwrap_or_default();
                given =
                    [get(3), get(1), get(2), get(0), get(4)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            }
            "EMAIL" => {
                if let Some(p) = cur.as_mut() {
                    let e = unescape(value).trim().trim_start_matches("mailto:").to_lowercase();
                    if is_address(&e) && !p.emails.contains(&e) && p.emails.len() < MAX_LIST {
                        p.emails.push(e);
                    }
                }
            }
            "TEL" => {
                if let Some(p) = cur.as_mut() {
                    let t = unescape(value).trim().trim_start_matches("tel:").to_owned();
                    if !t.is_empty() && p.phones.len() < MAX_LIST {
                        p.phones.push(t);
                    }
                }
            }
            "ORG" => {
                if let Some(p) = cur.as_mut() {
                    p.company = parts(value).into_iter().find(|s| !s.trim().is_empty()).unwrap_or_default();
                }
            }
            "TITLE" => {
                if let Some(p) = cur.as_mut() {
                    p.title = unescape(value);
                }
            }
            "BDAY" => {
                if let Some(p) = cur.as_mut() {
                    p.birthday = Birthday::parse(value.split('T').next().unwrap_or(value));
                }
            }
            "NOTE" => {
                if let Some(p) = cur.as_mut() {
                    p.notes = unescape(value).chars().take(MAX_TEXT).collect();
                }
            }
            "URL" => {
                if let Some(p) = cur.as_mut() {
                    let u = unescape(value).trim().to_owned();
                    if u.starts_with("https://") && p.links.len() < MAX_LIST {
                        p.links.push(u);
                    }
                }
            }
            "ADR" => {
                if let Some(p) = cur.as_mut() {
                    let a: Vec<String> =
                        parts(value).into_iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
                    p.address = a.join(", ").chars().take(MAX_TEXT).collect();
                }
            }
            "KEY" => {
                // vCard 4 may carry a binary key as a data: link; only an armored key is kept.
                if let Some(p) = cur.as_mut() {
                    let k = unescape(value);
                    if k.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----") && k.len() <= MAX_KEY {
                        p.key = k;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Folds a vCard line at 75 octets, on character boundaries.
fn fold(line: &str, out: &mut String) {
    let mut width = 0;
    for c in line.chars() {
        if width + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// Writes people as a vCard 3.0 file, which Outlook, Google Contacts and
/// Apple Contacts all read.
#[must_use]
pub fn write_vcards(people: &[Person]) -> String {
    let mut out = String::new();
    for p in people {
        let mut lines = vec!["BEGIN:VCARD".to_owned(), "VERSION:3.0".to_owned(), format!("FN:{}", escape(&p.name))];
        let mut names = p.name.rsplitn(2, ' ');
        let family = names.next().unwrap_or_default();
        let given = names.next().unwrap_or_default();
        lines.push(format!("N:{};{};;;", escape(family), escape(given)));
        lines.extend(p.emails.iter().map(|e| format!("EMAIL;TYPE=INTERNET:{}", escape(e))));
        lines.extend(p.phones.iter().map(|t| format!("TEL:{}", escape(t))));
        if !p.company.is_empty() {
            lines.push(format!("ORG:{}", escape(&p.company)));
        }
        if !p.title.is_empty() {
            lines.push(format!("TITLE:{}", escape(&p.title)));
        }
        if let Some(b) = p.birthday {
            lines.push(format!("BDAY:{b}"));
        }
        if !p.address.is_empty() {
            lines.push(format!("ADR:;;{};;;;", escape(&p.address)));
        }
        lines.extend(p.links.iter().map(|u| format!("URL:{}", escape(u))));
        if !p.notes.is_empty() {
            lines.push(format!("NOTE:{}", escape(&p.notes)));
        }
        if !p.key.is_empty() {
            lines.push(format!("KEY:{}", escape(&p.key)));
        }
        lines.push("END:VCARD".to_owned());
        for l in lines {
            fold(&l, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birthdays_read_and_fall_on_days() {
        let b = Birthday::parse("1990-02-28").unwrap();
        assert_eq!(b.to_string(), "1990-02-28", "round trip");
        assert_eq!(b.age_in(2026), Some(36), "age");
        let leap = Birthday::parse("--02-29").unwrap();
        assert_eq!(leap.year, None, "no year");
        assert_eq!(leap.in_year(2027).unwrap().to_string(), "2027-02-28", "Feb 29 on the 28th in other years");
        assert_eq!(leap.in_year(2028).unwrap().to_string(), "2028-02-29", "Feb 29 in leap years");
        assert_eq!(Birthday::parse("19900315").unwrap().to_string(), "1990-03-15", "vCard 3 basic form");
        assert!(Birthday::parse("1990-02-30").is_none(), "not a day");
        assert!(Birthday::parse("hello").is_none(), "not a date");
    }

    #[test]
    fn people_are_checked() {
        let p = Person {
            name: "  Sam\nLee ".into(),
            emails: vec!["Sam@Example.com".into(), String::new(), "sam@example.com".into()],
            links: vec!["https://sam.example".into()],
            ..Person::default()
        };
        let p = p.checked().unwrap();
        assert_eq!(p.name, "SamLee", "control characters dropped");
        assert_eq!(p.emails, vec!["sam@example.com".to_owned()], "lower case, once");
        let bad = Person { name: "X".into(), emails: vec!["not an address".into()], ..Person::default() };
        assert!(matches!(bad.checked(), Err(PersonError::Address(_))), "bad address");
        let js = Person { name: "X".into(), links: vec!["javascript:alert(1)".into()], ..Person::default() };
        assert!(matches!(js.checked(), Err(PersonError::Link(_))), "only https links");
        assert_eq!(Person::default().checked(), Err(PersonError::Empty), "empty");
        let only = Person { emails: vec!["bo@example.com".into()], ..Person::default() }.checked().unwrap();
        assert_eq!(only.name, "bo@example.com", "the address names a person without a name");
        assert!(!is_address("a@b"), "no dot");
        assert!(!is_address("a,b@c.com"), "separator");
        assert!(!is_address("a@b@c.com"), "two at signs");
        assert!(is_address("first.last+tag@sub.example.org"), "plain address");
    }

    #[test]
    fn vcards_round_trip() {
        let text = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Lee;Sam;;;\r\nitem1.EMAIL;TYPE=INTERNET:sam@example.com\r\nTEL;TYPE=CELL:+1 555 0100\r\nORG:Example\\, Inc.;Sales\r\nBDAY:1990-03-15\r\nNOTE:Line one\\nline two that is\r\n  folded\r\nPHOTO;ENCODING=b;TYPE=JPEG:AAAA\r\nURL:javascript:alert(1)\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:4.0\r\nFN:Bo\r\nEMAIL:bo@example.com\r\nBDAY:--0229\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nNOTE:nobody\r\nEND:VCARD\r\n";
        let people = read_vcards(text);
        assert_eq!(people.len(), 2, "the card without a name or address is skipped");
        let sam = &people[0];
        assert_eq!(sam.name, "Sam Lee", "name from N");
        assert_eq!(sam.company, "Example, Inc.", "escaped comma");
        assert_eq!(sam.notes, "Line one\nline two that is folded", "unfolded");
        assert!(sam.links.is_empty(), "no javascript links");
        assert_eq!(people[1].birthday.map(|b| b.to_string()).as_deref(), Some("--02-29"), "vCard 4 birthday without year");
        let again = read_vcards(&write_vcards(&people));
        assert_eq!(again.len(), 2, "written and read back");
        assert_eq!(again[0].emails, sam.emails, "addresses");
        assert_eq!(again[0].birthday, sam.birthday, "birthday");
        assert_eq!(again[0].company, sam.company, "company");
        assert_eq!(again[0].notes, sam.notes, "notes");
    }
}
