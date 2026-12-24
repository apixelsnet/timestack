//! People kept in step with an account's address book: what changed on each
//! side since both were last the same, how the two are put together, and how a
//! vCard on a server is changed without losing what TimeStack does not know.
//!
//! Only what [`Field`] names goes to an account. Favorites and encryption keys
//! stay on this PC.
//!
//! Feature doc: docs/features/38-contacts.md

use serde::{Deserialize, Serialize};

use crate::contact::{self, Birthday, Person};

/// A part of a person that is kept in step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// The name.
    Name,
    /// Email addresses.
    Emails,
    /// Phone numbers.
    Phones,
    /// Company.
    Company,
    /// Job title.
    Title,
    /// Birthday.
    Birthday,
    /// Postal address.
    Address,
    /// Web pages.
    Links,
    /// Notes.
    Notes,
}

impl Field {
    /// Every part.
    pub const ALL: [Self; 9] = [
        Self::Name,
        Self::Emails,
        Self::Phones,
        Self::Company,
        Self::Title,
        Self::Birthday,
        Self::Address,
        Self::Links,
        Self::Notes,
    ];

    /// Whether the part is the same for both. The order of a list does not
    /// count: accounts keep their own.
    #[must_use]
    pub fn same(self, a: &Person, b: &Person) -> bool {
        let set = |a: &[String], b: &[String]| a.len() == b.len() && a.iter().all(|x| b.contains(x));
        match self {
            Self::Name => a.name == b.name,
            Self::Emails => set(&a.emails, &b.emails),
            Self::Phones => set(&a.phones, &b.phones),
            Self::Company => a.company == b.company,
            Self::Title => a.title == b.title,
            Self::Birthday => a.birthday == b.birthday,
            Self::Address => a.address.trim() == b.address.trim(),
            Self::Links => set(&a.links, &b.links),
            Self::Notes => a.notes.trim() == b.notes.trim(),
        }
    }

    /// Copies the part from one person to another.
    fn copy(self, from: &Person, to: &mut Person) {
        match self {
            Self::Name => to.name.clone_from(&from.name),
            Self::Emails => to.emails.clone_from(&from.emails),
            Self::Phones => to.phones.clone_from(&from.phones),
            Self::Company => to.company.clone_from(&from.company),
            Self::Title => to.title.clone_from(&from.title),
            Self::Birthday => to.birthday = from.birthday,
            Self::Address => to.address.clone_from(&from.address),
            Self::Links => to.links.clone_from(&from.links),
            Self::Notes => to.notes.clone_from(&from.notes),
        }
    }
}

/// The parts in which two people differ.
#[must_use]
pub fn differs(a: &Person, b: &Person) -> Vec<Field> {
    Field::ALL.into_iter().filter(|f| !f.same(a, b)).collect()
}

/// A person when both sides were last in step. The two can differ: an account
/// may keep fewer addresses or write a number its own way, which is no change
/// made by anyone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// As the account had them.
    pub there: Person,
    /// As they were here.
    pub here: Person,
    /// The account's version of them.
    #[serde(default)]
    pub etag: String,
    /// When the account says they last changed, Unix milliseconds; 0 when it does not.
    #[serde(default)]
    pub stamp: i64,
    /// When TimeStack last wrote them there, Unix milliseconds. An account can
    /// take minutes to list what was just written.
    #[serde(default)]
    pub written: i64,
}

impl Seen {
    /// What was changed here and not sent yet.
    #[must_use]
    pub fn to_send(&self, mine: &Person) -> Vec<Field> {
        differs(mine, &self.here)
    }

    /// Puts what changed there into the person here. What was changed here
    /// meanwhile stays, and is still to be sent.
    #[must_use]
    pub fn merge(&self, mine: &Person, theirs: &Person) -> (Person, Self) {
        let ours = self.to_send(mine);
        let mut out = mine.clone();
        for f in differs(theirs, &self.there) {
            if !ours.contains(&f) {
                f.copy(theirs, &mut out);
            }
        }
        let mut here = out.clone();
        for f in ours {
            f.copy(&self.here, &mut here);
        }
        (out, Self { there: theirs.clone(), here, ..self.clone() })
    }

    /// After parts of `mine` were written there and the account answered with
    /// `theirs`. What else changed there meanwhile is not taken as seen: the
    /// version is forgotten, so they are read again.
    #[must_use]
    pub fn sent(&self, mine: &Person, theirs: &Person, fields: &[Field]) -> Self {
        let mut next = self.clone();
        for f in Field::ALL {
            if fields.contains(&f) {
                f.copy(theirs, &mut next.there);
                f.copy(mine, &mut next.here);
            } else if !f.same(theirs, &self.there) {
                next.etag.clear();
            }
        }
        next
    }

    /// Makes one of a person here and the same person there: each side gets
    /// what it lacks, and where both have something, this PC's stays.
    #[must_use]
    pub fn join(mine: &Person, theirs: &Person) -> (Person, Self) {
        let mut out = mine.clone();
        out.fill_in(theirs);
        (out, Self { there: theirs.clone(), here: theirs.clone(), ..Self::default() })
    }
}

// ------------------------------------------------------------ vCards on a server

/// A line's property name in upper case without its group, and the group.
fn property(line: &str) -> (String, Option<&str>) {
    let head = line.split([':', ';']).next().unwrap_or_default();
    match head.rsplit_once('.') {
        Some((group, name)) => (name.to_ascii_uppercase(), Some(group)),
        None => (head.to_ascii_uppercase(), None),
    }
}

fn value_of(line: &str) -> &str {
    line.split_once(':').map_or("", |(_, v)| v)
}

/// Whether a vCard is a group of people (`KIND:group`), not a person.
#[must_use]
pub fn is_group(card: &str) -> bool {
    contact::unfold(card).iter().any(|l| {
        matches!(property(l).0.as_str(), "KIND" | "X-ADDRESSBOOKSERVER-KIND") && value_of(l).trim().eq_ignore_ascii_case("group")
    })
}

/// The person of a vCard on a server; what cannot be kept is left out. So is an
/// encryption key: whoever can write to the address book could swap it.
#[must_use]
pub fn from_card(card: &str) -> Option<Person> {
    let p = contact::read_cards(card, Person::cleaned).into_iter().next()?;
    Some(Person { key: String::new(), ..p })
}

/// A new vCard for a person, with the parts that are kept in step.
#[must_use]
pub fn new_card(p: &Person, uid: &str) -> String {
    edit_card(&format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nEND:VCARD\r\n"), p, &Field::ALL)
}

fn birthday_line(b: Birthday, version4: bool) -> String {
    match (b.year, version4) {
        // vCard 3.0 needs a year; Apple's way of leaving it out is understood widely.
        (None, false) => format!("BDAY;X-APPLE-OMIT-YEAR=1604:1604-{:02}-{:02}", b.month, b.day),
        _ => format!("BDAY:{b}"),
    }
}

/// Writes parts of a person into their vCard. Every other line stays: the
/// photo, labels, further addresses, and properties TimeStack does not know.
#[must_use]
pub fn edit_card(card: &str, p: &Person, fields: &[Field]) -> String {
    let lines = contact::unfold(card);
    let on = |f: Field| fields.contains(&f);
    let version4 = lines.iter().any(|l| property(l).0 == "VERSION" && value_of(l).trim() == "4.0");
    // The address read is the last one, so that is the one written.
    let last_address = lines.iter().rposition(|l| property(l).0 == "ADR");
    let (mut emails, mut phones, mut links) = (p.emails.clone(), p.phones.clone(), p.links.clone());
    let take = |list: &mut Vec<String>, v: &str| list.iter().position(|x| x == v).map(|i| list.remove(i)).is_some();
    let mut dropped: Vec<String> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let mut department = String::new();
    for (i, line) in lines.iter().enumerate() {
        let (name, group) = property(line);
        let text = contact::unescape(value_of(line));
        let keep = match name.as_str() {
            "REV" => false,
            "FN" | "N" => !on(Field::Name),
            "EMAIL" if on(Field::Emails) => {
                let e = text.trim().trim_start_matches("mailto:").to_lowercase();
                // An address TimeStack cannot keep is not one that was removed here.
                take(&mut emails, &e) || (!contact::is_address(&e) && !e.is_empty())
            }
            "TEL" if on(Field::Phones) => take(&mut phones, text.trim().trim_start_matches("tel:")),
            "URL" if on(Field::Links) => take(&mut links, text.trim()) || !contact::is_link(text.trim()),
            "ORG" if on(Field::Company) => {
                department = value_of(line).split_once(';').map(|(_, rest)| format!(";{rest}")).unwrap_or_default();
                false
            }
            "TITLE" => !on(Field::Title),
            "BDAY" => !on(Field::Birthday),
            "NOTE" => !on(Field::Notes),
            "ADR" => !(on(Field::Address) && Some(i) == last_address),
            "END" => false,
            _ => !line.trim().is_empty(),
        };
        if keep {
            kept.push(line.clone());
        } else if let Some(g) = group {
            dropped.push(format!("{g}."));
        }
    }
    // A label (`item1.X-ABLabel`) goes with the line it was for.
    kept.retain(|l| !dropped.iter().any(|g| l.starts_with(g.as_str())));
    let esc = contact::escape;
    if on(Field::Name) {
        let (given, family) = p.name.rsplit_once(' ').unwrap_or(("", &p.name));
        kept.push(format!("FN:{}", esc(&p.name)));
        kept.push(format!("N:{};{};;;", esc(family), esc(given)));
    }
    if on(Field::Emails) {
        kept.extend(
            emails.iter().map(|e| if version4 { format!("EMAIL:{}", esc(e)) } else { format!("EMAIL;TYPE=INTERNET:{}", esc(e)) }),
        );
    }
    if on(Field::Phones) {
        kept.extend(phones.iter().map(|t| format!("TEL:{}", esc(t))));
    }
    if on(Field::Company) && !(p.company.is_empty() && department.is_empty()) {
        kept.push(format!("ORG:{}{department}", esc(&p.company)));
    }
    if on(Field::Title) && !p.title.is_empty() {
        kept.push(format!("TITLE:{}", esc(&p.title)));
    }
    if on(Field::Birthday)
        && let Some(b) = p.birthday
    {
        kept.push(birthday_line(b, version4));
    }
    if on(Field::Address) && !p.address.is_empty() {
        kept.push(format!("ADR:;;{};;;;", esc(&p.address)));
    }
    if on(Field::Links) {
        kept.extend(links.iter().map(|u| format!("URL:{}", esc(u))));
    }
    if on(Field::Notes) && !p.notes.is_empty() {
        kept.push(format!("NOTE:{}", esc(&p.notes)));
    }
    kept.push("END:VCARD".to_owned());
    let mut out = String::new();
    for l in kept {
        contact::fold(&l, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, emails: &[&str]) -> Person {
        Person { name: name.into(), emails: emails.iter().map(|e| (*e).to_owned()).collect(), ..Person::default() }
    }

    fn seen(p: &Person) -> Seen {
        Seen { there: p.clone(), here: p.clone(), ..Seen::default() }
    }

    #[test]
    fn a_change_on_each_side_is_kept() {
        let base = Person { phones: vec!["1".into()], company: "Old".into(), ..person("Sam Lee", &["sam@example.com"]) };
        let s = seen(&base);
        let mine = Person { company: "Mine".into(), favorite: true, key: "K".into(), ..base.clone() };
        assert_eq!(s.to_send(&mine), [Field::Company], "a favorite and a key stay here");
        let theirs = Person { company: "Theirs".into(), phones: vec!["1".into(), "2".into()], ..base };
        let (out, next) = s.merge(&mine, &theirs);
        assert_eq!(
            (out.company.as_str(), out.phones.len()),
            ("Mine", 2),
            "the company was changed on both sides: this PC's stays"
        );
        assert!(out.favorite && out.key == "K", "what only this PC knows stays");
        assert_eq!(next.to_send(&out), [Field::Company], "and is still to be sent");
        let (again, last) = next.merge(&out, &theirs);
        assert_eq!((again, last), (out, next), "reading the same version again changes nothing");
    }

    #[test]
    fn a_change_found_while_writing_is_still_taken() {
        let base = Person { company: "Old".into(), ..person("Sam Lee", &["sam@example.com"]) };
        let s = Seen { etag: "2".into(), ..seen(&base) };
        let mine = Person { company: "Mine".into(), ..base.clone() };
        // The account answers with a title someone just gave them there.
        let theirs = Person { title: "Lead".into(), ..mine.clone() };
        let next = s.sent(&mine, &theirs, &[Field::Company]);
        assert!(next.to_send(&mine).is_empty() && next.etag.is_empty(), "sent, and to be read again");
        assert_eq!(next.merge(&mine, &theirs).0.title, "Lead");
        assert_eq!(s.sent(&mine, &mine, &[Field::Company]).etag, "2", "nothing else changed: the version holds");
    }

    #[test]
    fn what_an_account_writes_its_own_way_is_no_change() {
        let sent = person("Sam", &["a@example.com", "b@example.com", "c@example.com", "d@example.com"]);
        // Outlook keeps three addresses.
        let there = person("Sam", &["a@example.com", "b@example.com", "c@example.com"]);
        let s = Seen { there: there.clone(), here: sent.clone(), ..Seen::default() };
        assert!(s.to_send(&sent).is_empty(), "nothing to send again");
        let (out, _) = s.merge(&sent, &there);
        assert_eq!(out.emails.len(), 4, "and nothing lost here");
        let swapped = person("Sam", &["b@example.com", "a@example.com", "c@example.com"]);
        assert!(differs(&there, &swapped).is_empty(), "the order of a list is the account's own");
    }

    #[test]
    fn the_same_person_on_both_sides_becomes_one() {
        let mine = Person { phones: vec!["1".into()], notes: "Mine".into(), ..person("Sam Lee", &["sam@example.com"]) };
        let theirs = Person {
            company: "Contoso".into(),
            notes: "Theirs".into(),
            ..person("Samuel", &["sam@example.com", "sl@example.com"])
        };
        let (out, s) = Seen::join(&mine, &theirs);
        assert_eq!((out.name.as_str(), out.company.as_str(), out.notes.as_str()), ("Sam Lee", "Contoso", "Mine"));
        assert_eq!(out.emails.len(), 2);
        assert_eq!(s.to_send(&out), [Field::Name, Field::Phones, Field::Notes], "what the account lacks goes there");
        let (same, s) = Seen::join(&theirs, &theirs);
        assert!(same == theirs && s.to_send(&same).is_empty(), "someone new from there: nothing to send");
    }

    #[test]
    fn a_person_from_an_account_is_cleaned_not_refused() {
        let p = Person {
            emails: vec!["Sam@Example.com".into(), "/o=ExchangeLabs/cn=x".into(), "sam@example.com".into()],
            links: vec!["http://example.com".into(), "https://example.com".into()],
            ..Person::default()
        };
        let p = p.cleaned().unwrap();
        assert_eq!((p.name.as_str(), p.emails.len(), p.links.len()), ("sam@example.com", 1, 1));
        let phone = Person { phones: vec![" +1 555 ".into()], ..Person::default() }.cleaned().unwrap();
        assert_eq!(phone.name, "+1 555", "shown by the number");
        assert_eq!(Person::default().cleaned(), None);
    }

    const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nN:Lee;Sam;;;\r\nFN:Sam Lee\r\nORG:Contoso;Sales\r\n\
        item1.EMAIL;type=INTERNET;type=pref:sam@example.com\r\nitem1.X-ABLabel:Club\r\nitem2.EMAIL:old@example.com\r\nitem2.X-ABLabel:Old\r\n\
        TEL;type=CELL:+1 555 0100\r\nADR;type=HOME:;;1 First St;Springfield;;;\r\nADR;type=WORK:;;2 Second St;;;;\r\nURL:http://old.example.com\r\n\
        PHOTO;ENCODING=b;TYPE=JPEG:/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAMCAgMCAgMDAwMEAwMEBQgFBQQE\r\n BQoHBwYIDAoMDAsKCwsNDhIQDQ4RDgsLEBYQERMUFRUVDA8XGBYUGBIUFRT\r\n\
        REV:2026-01-01T00:00:00Z\r\nUID:abc\r\nEND:VCARD\r\n";

    #[test]
    fn a_card_keeps_what_timestack_does_not_know() {
        let mut p = from_card(CARD).unwrap();
        assert_eq!((p.emails.len(), p.address.as_str(), p.links.len()), (2, "2 Second St", 0));
        p.emails = vec!["sam@example.com".into(), "new@example.com".into()];
        p.phones.clear();
        p.company = "Fabrikam".into();
        p.birthday = Birthday::parse("--05-04");
        p.address = "3 Third St\nParis".into();
        let out =
            edit_card(CARD, &p, &[Field::Emails, Field::Phones, Field::Company, Field::Birthday, Field::Address, Field::Links]);
        for kept in [
            "PHOTO;ENCODING=b",
            "UID:abc",
            "item1.X-ABLabel:Club",
            "item1.EMAIL;type=INTERNET;type=pref:sam@example.com",
            "FN:Sam Lee",
            "1 First St",
            "URL:http://old.example.com",
            "PRODID",
        ] {
            assert!(out.contains(kept), "{kept} stays");
        }
        for gone in ["old@example.com", "X-ABLabel:Old", "+1 555 0100", "Contoso", "2 Second St", "REV:"] {
            assert!(!out.contains(gone), "{gone} goes");
        }
        assert!(out.contains("ORG:Fabrikam;Sales") && out.contains("BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-04"));
        assert!(differs(&from_card(&out).unwrap(), &p).is_empty(), "it reads back as written");
        assert!(out.lines().all(|l| l.len() <= 75) && out.ends_with("END:VCARD\r\n"));
    }

    #[test]
    fn a_new_card_reads_back() {
        let p = Person {
            phones: vec!["+1 555".into()],
            company: "Contoso; Ltd".into(),
            title: "Lead, design".into(),
            birthday: Birthday::parse("1990-02-03"),
            address: "1 St\nTown".into(),
            links: vec!["https://example.com/a".into()],
            notes: "One\nTwo".into(),
            key: "secret".into(),
            ..person("Zoë Müller", &["zoe@example.com"])
        };
        let card = new_card(&p, "u1");
        assert!(card.contains("UID:u1") && !card.contains("secret"), "a key is not sent");
        assert!(differs(&from_card(&card).unwrap(), &p).is_empty());
        let key = "KEY:-----BEGIN PGP PUBLIC KEY BLOCK-----\\nx\r\nEND:VCARD";
        let keyed = card.replace("END:VCARD", key);
        assert!(!contact::read_vcards(&keyed)[0].key.is_empty(), "a file the person picks may bring a key");
        assert!(from_card(&keyed).unwrap().key.is_empty(), "an account may not");
        assert!(edit_card(&keyed, &p, &[Field::Name]).contains("KEY:-----BEGIN"), "but it stays there");
        assert!(!is_group(&card) && is_group("BEGIN:VCARD\r\nX-ADDRESSBOOKSERVER-KIND:group\r\nFN:Team\r\nEND:VCARD\r\n"));
    }
}
