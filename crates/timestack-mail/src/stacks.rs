//! Sorting inbox mail into stacks, and noticing what needs a reply.
//!
//! Feature doc: docs/features/16-mail-organizing.md

use timestack_core::mail::Stack;

use crate::parse::Parsed;

fn has_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// Words in an address that only machines send from.
const ROBOT: [&str; 12] = [
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "do_not_reply",
    "notifications@",
    "notification@",
    "alerts@",
    "updates@",
    "automation@",
    "mailer-daemon",
];

/// Tools that send their notifications from one address under the name of
/// the person who acted ("Ana Silva (Jira)" from `jira@example.atlassian.net`).
const TOOLS: &[&str] = &["jira", "confluence", "bitbucket", "gitlab", "asana", "trello", "notion", "figma", "linear", "clickup"];

/// Whether an address only sends machine mail: a no-reply or notification
/// address, or a tool's (`jira@…`), whatever name it shows.
#[must_use]
pub fn robot_sender(address: &str) -> bool {
    let a = address.trim().to_lowercase();
    let local = a.split('@').next().unwrap_or_default();
    has_any(&a, &ROBOT) || TOOLS.contains(&local)
}

/// The stack for a message.
#[must_use]
pub fn classify(p: &Parsed) -> Stack {
    let from = p.from.address.as_str();
    let subject = p.subject.to_lowercase();
    let body: String = p.text.chars().take(4000).collect::<String>().to_lowercase();
    if p.calendar.is_some()
        || has_any(
            &subject,
            &["invitation:", "updated invitation", "reservation", "booking", "itinerary", "flight", "your trip", "check-in"],
        )
    {
        return Stack::Plans;
    }
    if has_any(&subject, &["receipt", "your order", "order confirmation", "invoice", "payment received", "shipped", "delivery"]) {
        return Stack::Receipts;
    }
    if p.list {
        return Stack::Newsletters;
    }
    if robot_sender(from) || p.auto_submitted || has_any(&body, &["unsubscribe", "manage your notification"]) {
        return Stack::Updates;
    }
    Stack::People
}

/// Subjects that only an email with a code has.
const CODE: &[&str] = &[
    "verification otp",
    "otp verification",
    "your otp",
    "one-time password",
    "one time password",
    "one-time passcode",
    "one time passcode",
    "one-time code",
    "one time code",
    "one-time pin",
    "your verification code",
    "your security code",
    "your login code",
    "your sign-in code",
    "your access code",
    "your authentication code",
    "is your code",
];

/// Subjects of such an email that people use too ("Login code is broken").
const MAYBE_CODE: &[&str] = &[
    "verification code",
    "security code",
    "login code",
    "sign-in code",
    "sign in code",
    "access code",
    "authentication code",
    "passcode",
    "sign-in link",
    "login link",
    "magic link",
    "verify your email",
    "confirm your email",
    "email verification",
    "email address verification",
    "reset your password",
    "password reset",
];

/// What the text of such an email says, and people rarely do.
const CODE_TEXT: &[&str] = &[
    "expires in",
    "will expire",
    "valid for",
    "do not share",
    "don't share",
    "never share",
    "enter this code",
    "use this code",
    "enter the following code",
    "use the following code",
    "your code is",
    "code is:",
    "didn't request",
    "did not request",
    "ignore this email",
];

/// Whether an email only brings a one-time code, or a link to sign in or to
/// confirm an address: used at once, then worth nothing. A reply, a forward
/// or a question is from a person. `text` is read only when the subject
/// leaves it open.
#[must_use]
pub fn one_time_code(subject: &str, text: impl FnOnce() -> String) -> bool {
    let subject = subject.trim().to_lowercase();
    if subject.contains('?') || ["re:", "fw:", "fwd:"].iter().any(|p| subject.starts_with(p)) {
        return false;
    }
    if has_any(&subject, CODE) {
        return true;
    }
    let otp = subject.split(|c: char| !c.is_alphanumeric()).any(|w| w == "otp");
    (otp || has_any(&subject, MAYBE_CODE))
        && has_any(&text().chars().take(4000).collect::<String>().to_lowercase().replace('\u{2019}', "'"), CODE_TEXT)
}

/// Whether a word has a question mark of its own, not one of a link such as
/// `https://example.com/?id=1`.
fn asks(word: &str) -> bool {
    let w = word.to_lowercase();
    w.contains('?') && !w.contains("://") && !w.contains("www.") && !w.contains("mailto:")
}

/// A person asks something and the message is not a reply from you.
#[must_use]
pub fn needs_reply(p: &Parsed, stack: Stack, mine: &[String]) -> bool {
    if stack != Stack::People || mine.iter().any(|m| m == &p.from.address) {
        return false;
    }
    let fresh: String = p.text.lines().take_while(|l| !l.starts_with('>') && !l.starts_with("On ")).collect::<Vec<_>>().join(" ");
    fresh.split_whitespace().any(asks) && !one_time_code(&p.subject, || p.text.clone())
}

#[cfg(test)]
mod tests {
    use timestack_core::mail::Contact;

    use super::*;

    fn p(from: &str, subject: &str, text: &str, list: bool) -> Parsed {
        Parsed {
            from: Contact { name: String::new(), address: from.into() },
            subject: subject.into(),
            text: text.into(),
            list,
            ..Parsed::default()
        }
    }

    #[test]
    fn stacks_and_replies() {
        assert_eq!(classify(&p("sam@x.com", "Lunch?", "Free on Friday?", false)), Stack::People, "a person");
        assert_eq!(classify(&p("news@x.com", "Weekly digest", "", true)), Stack::Newsletters, "a list");
        assert_eq!(classify(&p("orders@shop.com", "Your order #123 has shipped", "", false)), Stack::Receipts, "an order");
        assert_eq!(classify(&p("no-reply@github.com", "New sign-in", "", false)), Stack::Updates, "a robot");
        assert_eq!(classify(&p("air@x.com", "Your flight to Tokyo", "", false)), Stack::Plans, "a trip");
        // Seen: Jira's weekly digest had no list headers and no "unsubscribe", and was sorted as a person.
        let digest = p("jira@example.atlassian.net", "ana.silva, here is your weekly update for 19 Nov", "Your work", false);
        assert_eq!(classify(&digest), Stack::Updates, "a tool's address");
        assert!(robot_sender("chat-noreply@google.com") && robot_sender("Jira@Example.Atlassian.net"), "any case");
        assert!(!robot_sender("jira.cruz@example.com") && !robot_sender("sam@x.com"), "people");
        let auto = Parsed { auto_submitted: true, ..p("bot@x.com", "Report", "", false) };
        assert_eq!(classify(&auto), Stack::Updates, "Auto-Submitted (RFC 3834)");
        let ask = p("sam@x.com", "Lunch?", "Free on Friday?\n> old question?", false);
        assert!(needs_reply(&ask, Stack::People, &["ana@x.com".into()]), "a question");
        assert!(!needs_reply(&p("sam@x.com", "Hi", "Thanks.\n> earlier?", false), Stack::People, &[]), "quoted question only");
        let link = "The photos: https://x.com/a?id=1 and <https://x.com/?> and www.x.com/?";
        assert!(!needs_reply(&p("sam@x.com", "Photos", link, false), Stack::People, &[]), "a question mark in a link");
        for text in ["Free on Friday?", "\"Free?\" he asked", "Free (or not?)", "Really?!", "Free?Let me know", "Free\u{00a0}?"] {
            assert!(needs_reply(&p("sam@x.com", "Hi", text, false), Stack::People, &[]), "{text}");
        }
        let code = p("verify@x.com", "Your security code", "123456. Didn't ask for it?", false);
        assert!(!needs_reply(&code, Stack::People, &[]), "a code");
    }

    #[test]
    fn one_time_codes() {
        let open = || -> String { panic!("the subject says enough") };
        for s in [
            // Seen on Today, long expired.
            "Partner Center - Action Center - Email Address Verification OTP",
            "Your verification code",
            "123456 is your login code for Example",
            "654321 is your code",
            "One-time password for your account",
        ] {
            assert!(one_time_code(s, open), "{s}");
        }
        let code = || "Enter this code: 123456. It expires in 10 minutes.".to_owned();
        for s in
            ["OTP", "Login code", "Example: security code", "Verify your email address", "Reset your password", "Your magic link"]
        {
            assert!(one_time_code(s, code), "{s}");
            assert!(!one_time_code(s, || "It broke after the last release, can you look?".into()), "from a person: {s}");
        }
        assert!(one_time_code("Passcode", || "Didn\u{2019}t request this? Ignore it.".into()), "a typographic apostrophe");
        for s in ["Re: Your verification code", "Fwd: OTP", "Did you get your verification code?", "Laptop for you", "Lunch"] {
            assert!(!one_time_code(s, code), "{s}");
        }
    }
}
