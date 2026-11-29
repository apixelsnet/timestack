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

/// A person asks something and the message is not a reply from you.
#[must_use]
pub fn needs_reply(p: &Parsed, stack: Stack, mine: &[String]) -> bool {
    if stack != Stack::People || mine.iter().any(|m| m == &p.from.address) {
        return false;
    }
    let fresh: String = p.text.lines().take_while(|l| !l.starts_with('>') && !l.starts_with("On ")).collect::<Vec<_>>().join(" ");
    fresh.contains('?')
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
    }
}
