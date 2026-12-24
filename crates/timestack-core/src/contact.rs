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
    /// The account whose address book the person is in, when they are kept in
    /// step with one ([`crate::contact_sync`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<PersonLink>,
    /// Last change, Unix milliseconds.
    #[serde(default)]
    pub updated: i64,
}

/// Where a person is kept besides this PC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonLink {
    /// The account.
    pub account: Id,
    /// The person's ID or address there; empty until they are added there.
    #[serde(default)]
    pub id: String,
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

/// Whether `l` is a link kept for a person: https, in one piece.
#[must_use]
pub fn is_link(l: &str) -> bool {
    l.starts_with("https://") && l.len() <= 2048 && !l.chars().any(char::is_whitespace)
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
            if !is_link(&l) {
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

    /// A person read from an account, cleaned up to be stored: what
    /// [`Self::checked`] would refuse is left out or cut instead. `None` when
    /// nothing is left to show them by.
    #[must_use]
    pub fn cleaned(mut self) -> Option<Self> {
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        let line = |s: &str, n: usize| cut(&one_line(s), n);
        let mut emails: Vec<String> = Vec::new();
        for e in &self.emails {
            let e = one_line(e).to_lowercase();
            if is_address(&e) && !emails.contains(&e) && emails.len() < MAX_LIST {
                emails.push(e);
            }
        }
        self.emails = emails;
        let list = |all: &[String], keep: fn(&str) -> bool, n: usize| {
            let mut out: Vec<String> = Vec::new();
            for t in all {
                let t = line(t, n);
                if !t.is_empty() && keep(&t) && !out.contains(&t) && out.len() < MAX_LIST {
                    out.push(t);
                }
            }
            out
        };
        self.phones = list(&self.phones, |_| true, MAX_LINE);
        self.links = list(&self.links, is_link, 2048);
        self.company = line(&self.company, MAX_LINE);
        self.title = line(&self.title, MAX_LINE);
        self.address = cut(self.address.replace("\r\n", "\n").trim(), MAX_TEXT);
        self.notes = cut(self.notes.replace("\r\n", "\n").trim(), MAX_TEXT);
        self.name = line(&self.name, MAX_TEXT);
        if self.name.is_empty() {
            self.name = [self.emails.first(), Some(&self.company), self.phones.first()]
                .into_iter()
                .flatten()
                .find(|s| !s.is_empty())
                .cloned()?;
        }
        Some(self)
    }

    /// Takes what this person lacks from another record of them: addresses,
    /// numbers and pages are put together, empty fields are filled in.
    pub fn fill_in(&mut self, other: &Self) {
        for e in &other.emails {
            if !self.has_address(e) {
                self.emails.push(e.clone());
            }
        }
        for (mine, theirs) in [(&mut self.phones, &other.phones), (&mut self.links, &other.links)] {
            for t in theirs {
                if !mine.contains(t) {
                    mine.push(t.clone());
                }
            }
        }
        for (mine, theirs) in [
            (&mut self.company, &other.company),
            (&mut self.title, &other.title),
            (&mut self.address, &other.address),
            (&mut self.notes, &other.notes),
            (&mut self.key, &other.key),
        ] {
            if mine.is_empty() {
                mine.clone_from(theirs);
            }
        }
        self.birthday = self.birthday.or(other.birthday);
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

pub(crate) fn unescape(v: &str) -> String {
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

pub(crate) fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "").replace(',', "\\,").replace(';', "\\;")
}

/// Splits a structured value at unescaped `;`.
pub(crate) fn parts(v: &str) -> Vec<String> {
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

/// Decodes a vCard 2.1 quoted-printable value (`=C3=BC`, `=0D=0A`), as
/// Outlook writes names and notes with accents. The bytes are UTF-8 when the
/// charset says so or when they are valid UTF-8, else Windows-1252.
fn quoted_printable(v: &str, utf8: bool) -> String {
    let b = v.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'='
            && let Some(x) = v.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            bytes.push(x);
            i += 3;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) if utf8 => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        Err(e) => e.as_bytes().iter().map(|&c| windows_1252(c)).collect(),
    };
    text.replace("\r\n", "\n")
}

/// A Windows-1252 byte as a character: Latin-1, except 0x80 to 0x9F.
fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“',
        '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// Whether a property's parameters mark it as preferred: `PREF` (2.1),
/// `TYPE=pref` or `type=INTERNET,pref` (3.0, as Apple writes it) or `PREF=1` (4.0).
fn preferred(params: &[String]) -> bool {
    params.iter().any(|p| match p.split_once('=') {
        None => p == "PREF",
        Some(("TYPE", v)) => v.split(',').any(|t| t == "PREF"),
        Some(("PREF", v)) => v == "1",
        _ => false,
    })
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
    read_cards(text, |p| p.checked().ok())
}

/// The lines of a vCard file, unfolded: a line starting with a space or a tab
/// continues the one before, and so does any line after a quoted-printable one
/// ending in `=` (vCard 2.1's soft line break, as Outlook writes long notes and
/// addresses).
pub(crate) fn unfold(text: &str) -> Vec<String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines: Vec<String> = Vec::new();
    let mut soft = false;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(last) = lines.last_mut() {
            if soft {
                last.pop();
                last.push_str(raw);
                soft = is_quoted_printable(last) && last.ends_with('=');
                continue;
            }
            if let Some(cont) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t')) {
                last.push_str(cont);
                continue;
            }
        }
        lines.push(raw.to_owned());
        soft = is_quoted_printable(raw) && raw.ends_with('=');
    }
    lines
}

/// Reads the people of a vCard file, each kept as `keep` returns it.
pub(crate) fn read_cards(text: &str, keep: impl Fn(Person) -> Option<Person>) -> Vec<Person> {
    let text = if text.len() > MAX_VCARD { &text[..text.floor_char_boundary(MAX_VCARD)] } else { text };
    let lines = unfold(text);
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
        let base64 = params.iter().any(|p| matches!(p.as_str(), "ENCODING=B" | "ENCODING=BASE64" | "BASE64" | "B"));
        let decoded;
        let value = if params.iter().any(|p| p == "ENCODING=QUOTED-PRINTABLE" || p == "QUOTED-PRINTABLE") {
            decoded = quoted_printable(value, params.iter().any(|p| p == "CHARSET=UTF-8"));
            decoded.as_str()
        } else {
            value
        };
        let first = preferred(&params);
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
                    if let Some(p) = keep(p) {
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
                        if first { p.emails.insert(0, e) } else { p.emails.push(e) }
                    }
                }
            }
            "TEL" => {
                if let Some(p) = cur.as_mut() {
                    let t = unescape(value).trim().trim_start_matches("tel:").to_owned();
                    if !t.is_empty() && p.phones.len() < MAX_LIST {
                        if first { p.phones.insert(0, t) } else { p.phones.push(t) }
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
                    // Apple writes a birthday without a year as the year 1604
                    // (with X-APPLE-OMIT-YEAR=1604).
                    p.birthday = Birthday::parse(value.split('T').next().unwrap_or(value))
                        .map(|b| if b.year == Some(1604) { Birthday { year: None, ..b } } else { b });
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

/// Whether a line's parameters (before the `:`) say quoted-printable.
fn is_quoted_printable(line: &str) -> bool {
    line.split_once(':').is_some_and(|(head, _)| head.to_ascii_uppercase().contains("QUOTED-PRINTABLE"))
}

/// Folds a vCard line at 75 octets, on character boundaries.
pub(crate) fn fold(line: &str, out: &mut String) {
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
    fn vcards_from_outlook_are_read() {
        // Classic Outlook's Save as vCard: version 2.1, a byte order mark,
        // quoted-printable with soft line breaks, a photo and Outlook's own lines.
        let text = "\u{feff}BEGIN:VCARD\r\nVERSION:2.1\r\nN;LANGUAGE=de;CHARSET=utf-8;ENCODING=QUOTED-PRINTABLE:M=C3=BCller;J=C3=BCrgen\r\nFN;CHARSET=utf-8;ENCODING=QUOTED-PRINTABLE:J=C3=BCrgen M=C3=BCller\r\nORG:Contoso GmbH;Vertrieb\r\nTITLE:Account Manager\r\nNOTE;ENCODING=QUOTED-PRINTABLE:First line=0D=0ASecond line that is long enough to be broken by Outlo=\r\nok across two lines\r\nTEL;WORK;VOICE:+49 30 1234567\r\nTEL;CELL;VOICE;PREF:+49 170 1234567\r\nADR;WORK;PREF:;;Hauptstr. 1;Berlin;;10115;Deutschland\r\nLABEL;WORK;PREF;ENCODING=QUOTED-PRINTABLE:Hauptstr. 1=0D=0A=\r\n10115 Berlin\r\nX-MS-OL-DEFAULT-POSTAL-ADDRESS:2\r\nURL;WORK:https://contoso.example\r\nBDAY:19850412\r\nEMAIL;INTERNET:juergen@contoso.example\r\nEMAIL;PREF;INTERNET:jm@contoso.example\r\nPHOTO;TYPE=JPEG;ENCODING=BASE64:\r\n /9j/4AAQSkZJRgABAQEAYABgAAD=\r\n\r\nX-MS-OL-DESIGN;CHARSET=utf-8:<card xmlns=\"http://schemas.microsoft.com/office/outlook/12/electronicbusinesscards\"/>\r\nREV:20261201T120000Z\r\nEND:VCARD\r\n";
        let people = read_vcards(text);
        assert_eq!(people.len(), 1, "one card, with the byte order mark");
        let p = &people[0];
        assert_eq!(p.name, "Jürgen Müller", "quoted-printable UTF-8");
        assert_eq!(
            p.notes, "First line\nSecond line that is long enough to be broken by Outlook across two lines",
            "soft line break"
        );
        assert_eq!(p.emails, ["jm@contoso.example", "juergen@contoso.example"], "the preferred address first");
        assert_eq!(p.phones, ["+49 170 1234567", "+49 30 1234567"], "the preferred number first");
        assert_eq!(p.address, "Hauptstr. 1, Berlin, 10115, Deutschland", "address");
        assert_eq!(p.birthday.map(|b| b.to_string()).as_deref(), Some("1985-04-12"), "basic date");
        assert_eq!(p.company, "Contoso GmbH", "company");
        assert_eq!(p.links, ["https://contoso.example"], "web page");
        // Older Outlook: Windows-1252 bytes in quoted-printable, no charset.
        let old = "BEGIN:VCARD\r\nVERSION:2.1\r\nN;ENCODING=QUOTED-PRINTABLE:Fran=E7ois;Ren=E9e\r\nEMAIL;INTERNET:renee@example.com\r\nNOTE;ENCODING=QUOTED-PRINTABLE:=93Hi=94 =80 5\r\nEND:VCARD\r\n";
        let p = &read_vcards(old)[0];
        assert_eq!(p.name, "Renée François", "Windows-1252");
        assert_eq!(p.notes, "“Hi” € 5", "Windows-1252 punctuation");
    }

    #[test]
    fn vcards_from_apple_contacts_are_read() {
        // macOS and iOS Contacts: version 3.0, grouped items with labels,
        // lower-case type lists, the preferred address not first, and a
        // birthday without a year as 1604.
        let text = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//macOS 15.1//EN\r\nN:Morgan;Alex;;;\r\nFN:Alex Morgan\r\nORG:Contoso;\r\nTITLE:Designer\r\nEMAIL;type=INTERNET;type=HOME:alex@example.com\r\nitem1.EMAIL;type=INTERNET;type=pref:alex@contoso.example\r\nitem1.X-ABLabel:_$!<Other>!$_\r\nTEL;type=CELL;type=VOICE;type=pref:+1 (425) 555-0101\r\nitem2.ADR;type=HOME;type=pref:;;1 Main St;Redmond;WA;98052;United States\r\nitem2.X-ABADR:us\r\nitem3.URL;type=pref:https://alex.example\r\nitem3.X-ABLabel:_$!<HomePage>!$_\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-04-12\r\nPHOTO;ENCODING=b;TYPE=JPEG:/9j/4AAQSkZJRgABAQAAAQABAAD/\r\n 2wBDAAMCAgICAgMCAgIDAwMDBAYEBAQEBAgGBgUGCQgKCgkICQkKDA8MCgsOCwkJDRENDg8QEBEQ\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nN:Lee;Sam;;;\r\nFN:Sam Lee\r\nEMAIL;type=INTERNET,pref:sam@example.com\r\nBDAY;value=date:1990-03-15\r\nEND:VCARD\r\n";
        let people = read_vcards(text);
        assert_eq!(people.len(), 2, "both cards");
        let a = &people[0];
        assert_eq!(a.name, "Alex Morgan", "name");
        assert_eq!(a.emails, ["alex@contoso.example", "alex@example.com"], "type=pref first");
        assert_eq!(a.phones, ["+1 (425) 555-0101"], "phone");
        assert_eq!(a.address, "1 Main St, Redmond, WA, 98052, United States", "grouped address");
        assert_eq!(a.links, ["https://alex.example"], "grouped web page");
        assert_eq!(a.birthday.map(|b| b.to_string()).as_deref(), Some("--04-12"), "1604 means no year");
        assert_eq!(a.company, "Contoso", "company");
        assert_eq!(people[1].emails, ["sam@example.com"], "comma type list");
        assert_eq!(people[1].birthday.map(|b| b.to_string()).as_deref(), Some("1990-03-15"), "date with value=date");
        // vCard 4, as Google Contacts and Thunderbird write it.
        let v4 = read_vcards(
            "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Kim Park\r\nEMAIL;TYPE=work:kim@work.example\r\nEMAIL;PREF=1:kim@example.com\r\nBDAY:--0412\r\nEND:VCARD\r\n",
        );
        assert_eq!(v4[0].emails, ["kim@example.com", "kim@work.example"], "PREF=1 first");
        assert_eq!(v4[0].birthday.map(|b| b.to_string()).as_deref(), Some("--04-12"), "no year");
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
